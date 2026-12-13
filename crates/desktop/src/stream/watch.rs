use super::*;

/// Watches `user`'s stream in `room` (`watch_stream`): H.264 access units go to `video`
/// (Annex B, one per message), audio plays here. A `watching` event says when it ends.
#[tauri::command]
pub fn watch_start(
    app: AppHandle,
    state: tauri::State<'_, State>,
    streams: tauri::State<'_, Arc<Streams>>,
    room: String,
    user: String,
    volume: f32,
    on_frame: Channel<tauri::ipc::InvokeResponseBody>,
) {
    let video = on_frame;
    let (stop_tx, stop_rx) = bounded::<()>(1);
    let watch = Watch::new(stop_tx, "h264");
    let (id, shown, visible, keyframe, pip) =
        (watch.id, watch.shown.clone(), watch.visible.clone(), watch.keyframe.clone(), watch.pip.clone());
    if let Some(old) = streams.watches.lock().unwrap().insert(user.clone(), watch) {
        let _ = old.stop.send(());
    }
    streams.volume(&user).store(volume.clamp(0., 2.).to_bits(), Ordering::Relaxed);
    let volume = streams.volume(&user);
    let api = state.api();
    let streams = streams.inner().clone();
    thread::spawn(move || {
        let (group_id, user_id) = (room, user);
        let result = (|| -> anyhow::Result<()> {
            let mut failures = 0;
            let mut had_frames = false;
            let mut total_packets = 0;
            let mut connections = 0;
            loop {
                let mut subscriber = None;
                let connect_until = Instant::now() + Duration::from_secs(60);
                let mut attempt = 0u32;
                while subscriber.is_none() {
                    let attempt_started = Instant::now();
                    match sealscreen_engine::realtime::Subscriber::connect(api.clone(), &group_id, &user_id, false) {
                        Ok(s) => subscriber = Some(s),
                        Err(e) => {
                            if had_frames || stop_rx.try_recv().is_ok() {
                                return Ok(());
                            }
                            if attempt_started.elapsed() > Duration::from_secs(5) || Instant::now() >= connect_until {
                                return Err(e);
                            }
                            thread::sleep(Duration::from_millis(1500 + 1000 * u64::from(attempt.min(4))));
                            attempt += 1;
                        }
                    }
                }
                let subscriber = subscriber.expect("assinatura ausente");
                let audio = subscriber.audio.clone();
                let vol = volume.clone();
                thread::spawn(move || {
                    let _ = sealscreen_engine::playback::play_opus(audio, vol);
                });
                // Each connection has its own `received_frame` (the GPUI app's); the web
                // view's decoders start over and announce their first frame again.
                shown.store(false, Ordering::Relaxed);
                if connections > 0 && !forward(&video, &pip, reconnected()) {
                    let _ = subscriber.stop();
                    return Ok(());
                }
                connections += 1;
                let started = Instant::now();
                let mut received_any = false;
                let mut first_sent: Option<Instant> = None;
                let mut key_pending = false;
                let mut stage_gate = Gate::new(true);
                let mut pip_gate = Gate::new(false);
                let mut last_pli = Instant::now();
                let mut hidden_since: Option<Instant> = None;
                let (mut window_bytes, mut window_start, mut window_count) = (0usize, Instant::now(), 0u32);
                let mut last_resume: Option<Instant> = None;
                let playback = (|| -> anyhow::Result<bool> {
                    loop {
                        let received_frame = shown.load(Ordering::Relaxed);
                        // Video nobody can see (chat open instead of the stage, another
                        // stream pinned, window minimized) is paused after a moment.
                        let place = visible.load(Ordering::Relaxed);
                        let on_screen = place & IN_PIP != 0
                            || (place & ON_STAGE != 0 && !streams.minimized.load(Ordering::Relaxed));
                        if on_screen {
                            hidden_since = None;
                            if subscriber.video_paused()
                                && last_resume.is_none_or(|at| at.elapsed() >= Duration::from_secs(3))
                            {
                                last_resume = Some(Instant::now());
                                if subscriber.resume_video().is_ok() {
                                    last_pli = Instant::now();
                                }
                            }
                        } else if received_frame
                            && !subscriber.video_paused()
                            && hidden_since.get_or_insert_with(Instant::now).elapsed() >= HIDDEN_PAUSE
                        {
                            let _ = subscriber.pause_video();
                        }
                        let minimized = streams.minimized.load(Ordering::Relaxed);
                        let pip_on = place & IN_PIP != 0 && pip.lock().unwrap().is_some();
                        if stage_gate.set(stage_on(place, minimized)) | pip_gate.set(pip_on) {
                            key_pending = true;
                        }
                        // The web view asks for a keyframe when it cannot decode.
                        key_pending |= keyframe.swap(false, Ordering::Relaxed);
                        if key_pending
                            && !subscriber.video_paused()
                            && last_pli.elapsed() >= Duration::from_millis(1500)
                        {
                            subscriber.request_keyframe();
                            last_pli = Instant::now();
                            key_pending = false;
                        }
                        let stalled = |first_sent: Option<Instant>, received_any: bool| match first_sent {
                            Some(at) => at.elapsed() >= Duration::from_secs(6),
                            None => !received_any && started.elapsed() >= Duration::from_secs(6),
                        };
                        let data = crossbeam_channel::select! {
                            recv(stop_rx) -> _ => return Ok(true),
                            recv(subscriber.video) -> data => match data { Ok(data) => data, Err(_) => return Ok(false) },
                            default(Duration::from_millis(250)) => {
                                if !shown.load(Ordering::Relaxed) && stalled(first_sent, received_any) {
                                    return Ok(false);
                                }
                                continue;
                            }
                        };
                        received_any = true;
                        window_bytes += data.len();
                        if window_start.elapsed() >= Duration::from_secs(30) {
                            window_count += 1;
                            if window_count <= 20 {
                                stream_log(&format!("assistindo {user_id}: {:.2} Mbps", window_bytes as f64 * 8. / 1e6 / window_start.elapsed().as_secs_f64()));
                            }
                            (window_bytes, window_start) = (0, Instant::now());
                        }
                        if pip_gate.pass(&data) {
                            let mut channel = pip.lock().unwrap();
                            if channel.as_ref().is_some_and(|c| c.send(InvokeResponseBody::Raw(data.clone())).is_err()) {
                                *channel = None;
                            }
                        }
                        if stage_gate.pass(&data) {
                            if video.send(InvokeResponseBody::Raw(data)).is_err() {
                                return Ok(true);
                            }
                            first_sent.get_or_insert_with(Instant::now);
                        }
                        if !shown.load(Ordering::Relaxed) && stalled(first_sent, received_any) {
                            return Ok(false);
                        }
                    }
                })();
                total_packets += subscriber.video_packets_received();
                let stopped = subscriber.stop();
                let received_frame = shown.load(Ordering::Relaxed);
                had_frames |= received_frame;
                match playback? {
                    true => {
                        stopped?;
                        return Ok(());
                    }
                    false => {
                        failures = if received_frame { 0 } else { failures + 1 };
                        if failures >= 3 {
                            if had_frames {
                                return Ok(());
                            }
                            anyhow::bail!(if total_packets == 0 {
                                "a conexão WebRTC abriu, mas a trilha de vídeo não iniciou no Cloudflare Realtime. Pare e inicie novamente a transmissão"
                            } else {
                                "o vídeo H.264 chegou, mas este computador não produziu um quadro a tempo. Tente transmitir em 720p30"
                            });
                        }
                    }
                }
            }
        })();
        if streams.finished(&user_id, id) {
            let _ = app.emit("watch", WatchEnded { user: user_id, error: result.err().map(|e| format!("{e:#}")) });
        }
    });
}

#[tauri::command]
pub fn watch_stop(streams: tauri::State<'_, Arc<Streams>>, user: String) {
    if let Some(watch) = streams.watches.lock().unwrap().remove(&user) {
        let _ = watch.stop.send(());
    }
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
    for (_, watch) in streams.watches.lock().unwrap().drain() {
        let _ = watch.stop.send(());
    }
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
        Some(watch) => {
            watch.shown.store(true, Ordering::Relaxed);
            !watch.announced.swap(true, Ordering::Relaxed)
        }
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
/// same frames as the main window, through its own channel. Answers what they are
/// (`h264` or `jpeg`) so it knows how to decode them.
#[tauri::command]
pub fn pip_frames(streams: tauri::State<'_, Arc<Streams>>, user: String, on_frame: Frames) -> Result<&'static str, String> {
    let watches = streams.watches.lock().unwrap();
    let watch = watches.get(&user).ok_or("a transmissão não está sendo assistida")?;
    *watch.pip.lock().unwrap() = Some(on_frame);
    // The window's decoder starts at a keyframe.
    watch.keyframe.store(true, Ordering::Relaxed);
    Ok(watch.kind)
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

/// The stream's volume, 0 to 2 (0 when muted).
#[tauri::command]
pub fn watch_volume(streams: tauri::State<'_, Arc<Streams>>, user: String, volume: f32) {
    streams.volume(&user).store(volume.clamp(0., 2.).to_bits(), Ordering::Relaxed);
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
    let (stop_tx, _) = bounded::<()>(1);
    let watch = Watch::new(stop_tx, "h264");
    let preview = SelfPreview {
        user: user.clone(),
        id: watch.id,
        video: on_frame,
        pip: watch.pip.clone(),
        visible: watch.visible.clone(),
        keyframe: watch.keyframe.clone(),
    };
    preview.keyframe.store(true, Ordering::Relaxed);
    if let Some(old) = streams.watches.lock().unwrap().insert(user, watch) {
        let _ = old.stop.send(());
    }
    *streams.self_preview.lock().unwrap() = Some(preview);
    Ok(())
}
