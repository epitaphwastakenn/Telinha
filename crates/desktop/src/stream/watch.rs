use super::*;

#[tauri::command]
pub fn watch_stop(streams: tauri::State<'_, Arc<Streams>>, user: String) {
    streams.watches.lock().unwrap().remove(&user);
    #[cfg(windows)]
    {
        let mut preview = streams.self_preview.lock().unwrap();
        if preview.as_ref().is_some_and(|p| p.user == user) {
            *preview = None;
        }
    }
}

/// Ends the share and every watch (logging out): nothing keeps capturing or playing.
#[tauri::command]
pub fn streams_stop_all(state: tauri::State<'_, State>, streams: tauri::State<'_, Arc<Streams>>) {
    streams.watches.lock().unwrap().clear();
    if let Some(stop) = streams.share_stop.lock().unwrap().take() {
        let _ = stop.send(());
    }
    #[cfg(windows)]
    {
        *streams.self_preview.lock().unwrap() = None;
    }
    streams.web_announced.lock().unwrap().clear();
    let sessions: Vec<(String, WebSession)> = streams.web_sessions.lock().unwrap().drain().collect();
    let camera = streams.camera.lock().unwrap().take();
    if !sessions.is_empty() || camera.is_some() {
        let api = state.api();
        thread::spawn(move || {
            for (session_id, session) in sessions {
                let _ = api.close_subscriber(&session.room, &session_id, &session.mids, &session.subscription_id, &session.publisher_id);
            }
            if let Some(camera) = camera {
                let _ = api.close_camera(&camera.room, &camera.session_id, &camera.mid);
            }
        });
    }
}

/// The web view decoded the first frame of a connection (the GPUI app's `received_frame`):
/// the room is told once (`stream_ready`), the first time only.
#[tauri::command]
pub fn watch_ready(
    state: tauri::State<'_, State>,
    streams: tauri::State<'_, Arc<Streams>>,
    room: String,
    user: String,
) {
    let announce = match streams.watches.lock().unwrap().get(&user) {
        Some(watch) => !watch.announced.swap(true, Ordering::Relaxed),
        None => streams.web_announced.lock().unwrap().insert((room.clone(), user.clone())),
    };
    if announce {
        let api = state.api();
        thread::spawn(move || {
            let _ = api.stream_ready(&room, &user);
        });
    }
}

#[tauri::command]
pub fn watch_keyframe(streams: tauri::State<'_, Arc<Streams>>, user: String) {
    if let Some(watch) = streams.watches.lock().unwrap().get(&user) {
        watch.keyframe.store(true, Ordering::Relaxed);
    }
}

/// Whether the stream is on screen: hidden a while, its video is paused.
#[tauri::command]
pub fn watch_visibility(streams: tauri::State<'_, Arc<Streams>>, user: String, bits: u8) {
    if let Some(watch) = streams.watches.lock().unwrap().get(&user) {
        watch.visible.store(bits, Ordering::Relaxed);
    }
}

/// The picture-in-picture window asks for the video of a stream being watched: it gets the
/// same frames as the main window, through its own channel.
#[tauri::command]
pub fn pip_frames(streams: tauri::State<'_, Arc<Streams>>, user: String, on_frame: Frames) -> Result<(), String> {
    let watches = streams.watches.lock().unwrap();
    let watch = watches.get(&user).ok_or("a transmissão não está sendo assistida")?;
    *watch.pip.lock().unwrap() = Some(on_frame);
    // The window's decoder starts at a keyframe.
    watch.keyframe.store(true, Ordering::Relaxed);
    Ok(())
}

/// The picture-in-picture window is gone: its channel is let go.
#[tauri::command]
pub fn pip_release(state: tauri::State<'_, State>, streams: tauri::State<'_, Arc<Streams>>, user: String) {
    if let Some(watch) = streams.watches.lock().unwrap().get(&user) {
        *watch.pip.lock().unwrap() = None;
    }
    let leaked: Vec<(String, WebSession)> = {
        let mut sessions = streams.web_sessions.lock().unwrap();
        let ids: Vec<String> = sessions.iter().filter(|(_, s)| s.publisher_id == user && s.owner == "pip").map(|(id, _)| id.clone()).collect();
        ids.into_iter().filter_map(|id| sessions.remove(&id).map(|s| (id, s))).collect()
    };
    if !leaked.is_empty() {
        let api = state.api();
        thread::spawn(move || {
            for (session_id, session) in leaked {
                let _ = api.pause_subscriber(&session.room, &session_id, &session.mids, &session.subscription_id, &session.publisher_id);
            }
        });
    }
}

/// Mirrors the stream being shared (`watch_self`): the share's own H.264 goes to `video`
/// while the preview is on screen, no second capture, no network, no audio.
#[cfg(windows)]
#[tauri::command]
pub fn watch_self(
    app: AppHandle,
    streams: tauri::State<'_, Arc<Streams>>,
    user: String,
    monitor: isize,
    fps: u32,
    on_frame: Channel<tauri::ipc::InvokeResponseBody>,
) -> Result<(), String> {
    let _ = (app, monitor, fps);
    if streams.share_stop.lock().unwrap().is_none() {
        return Err("a transmissão não está ativa".into());
    }
    let watch = Watch::new();
    let preview = SelfPreview {
        user: user.clone(),
        id: watch.id,
        video: on_frame,
        pip: watch.pip.clone(),
        visible: watch.visible.clone(),
        keyframe: watch.keyframe.clone(),
    };
    preview.keyframe.store(true, Ordering::Relaxed);
    streams.watches.lock().unwrap().insert(user, watch);
    *streams.self_preview.lock().unwrap() = Some(preview);
    Ok(())
}
