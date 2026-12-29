use super::*;

#[cfg(any(windows, target_os = "android"))]
#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum ShareEvent {
    /// Live: the stream as the room sees it.
    Started { stream: StreamInfo },
    /// Ended after going live (`error` when it broke).
    Stopped { error: Option<String> },
    /// Never went live.
    Failed { error: String },
}

/// Starts sharing `monitor` (an HMONITOR as text) to `room` (`start_share`). `audio`:
/// `None` for the whole desktop, else the processes whose sound goes (empty: none).
#[cfg(windows)]
#[tauri::command]
pub fn share_start(
    app: AppHandle,
    state: tauri::State<'_, State>,
    streams: tauri::State<'_, Arc<Streams>>,
    group: String,
    channel_id: Option<String>,
    monitor: isize,
    width: u32,
    height: u32,
    fps: u32,
    audio_processes: Option<Vec<u32>>,
    user_id: String,
    display_name: String,
    layers: Option<bool>,
) -> Result<(), String> {
    let (stop_tx, stop_rx) = bounded(1);
    let (ctrl_tx, ctrl_rx) = crossbeam_channel::unbounded::<ShareControl>();
    *streams.share_stop.lock().unwrap() = Some(stop_tx);
    *streams.share_ctrl.lock().unwrap() = Some(ctrl_tx);
    let api = state.api();
    let shared = streams.inner().clone();
    let group_id = group;
    let initial_audio_target = match audio_processes {
        None => sealscreen_engine::audio::AudioShareTarget::Desktop,
        Some(pids) if pids.is_empty() => sealscreen_engine::audio::AudioShareTarget::Muted,
        Some(pids) => sealscreen_engine::audio::AudioShareTarget::Processes(pids),
    };
    thread::spawn(move || {
        let mut started = false;
        let result = (|| -> anyhow::Result<()> {
            let _speed = sealscreen_engine::priority::FullSpeed::keep();
            let quality = shared.share_quality.load(Ordering::Relaxed);
            let (audio_tx, audio_rx) = bounded(32);
            let audio_capture = sealscreen_engine::audio::ScreenShareAudio::start(
                initial_audio_target,
                false,
                audio_tx,
            )
            .context("falha ao iniciar captura de áudio")?;
            // Always publish an Opus audio track so muting/unmuting or switching audio
            // sources mid-stream works instantaneously for existing viewers.
            let with_audio = true;
            let low_spec = layers.unwrap_or(false).then(|| sealscreen_engine::realtime::LowSpec::of(width, height, fps));
            let connecting = {
                let (api, group_id) = (api.clone(), group_id.clone());
                thread::spawn(move || {
                    sealscreen_engine::realtime::Publisher::connect(
                        api,
                        &group_id,
                        width,
                        height,
                        fps,
                        bitrate(width, height, fps, quality),
                        with_audio,
                        low_spec,
                    )
                    .context("falha ao conectar ao Cloudflare Realtime")
                })
            };
            let warm = (|| -> anyhow::Result<_> {
                let (capture, frames) = capture::start_pipeline(monitor, fps, (width, height))
                    .context("falha ao iniciar captura do monitor")?;
                let first = frames.recv_timeout(Duration::from_secs(3)).ok().map(Arc::new);
                Ok((capture, frames, first))
            })();
            let connected = connecting.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a conexão foi interrompida")));
            let (publisher, (capture, frames, first)) = match (connected, warm) {
                (Ok(publisher), Ok(warm)) => (Arc::new(publisher), warm),
                (Ok(publisher), Err(error)) => {
                    let _ = publisher.stop();
                    return Err(error);
                }
                (Err(error), Ok((capture, ..))) => {
                    let _ = capture.stop();
                    return Err(error);
                }
                (Err(error), Err(_)) => return Err(error),
            };
            while audio_rx.try_recv().is_ok() {}
            let stream = StreamInfo {
                user_id,
                display_name,
                session_id: publisher.session_id.clone(),
                video_track: publisher.video_track.clone(),
                audio_track: publisher.audio_track.clone(),
                width,
                height,
                fps,
                bitrate_kbps: bitrate(width, height, fps, quality),
                channel_id,
                camera_only: false,
                camera_session_id: None,
                camera_track: None,
                camera_width: None,
                camera_height: None,
                low: publisher.low.clone(),
            };
            let (audio_stop_tx, audio_stop_rx) = bounded::<()>(1);
            let pub_audio = publisher.clone();
            let audio_handle = Some(thread::spawn(move || -> anyhow::Result<()> {
                let mut opus = sealscreen_engine::codec::OpusEncoder::new()?;
                loop {
                    crossbeam_channel::select! {
                        recv(audio_stop_rx) -> _ => break,
                        recv(audio_rx) -> chunk => {
                            let Ok(chunk) = chunk else { break };
                            for packet in opus.push_f32le(&chunk)? {
                                let _ = pub_audio.send_opus(packet);
                            }
                        }
                    }
                }
                Ok(())
            }));
            let mut live = live::Live::new(app.clone(), api.clone(), group_id, shared.clone(), publisher.clone(), stream, (monitor, quality), (capture, frames, first));
            let run_result = live.run(&stop_rx, &ctrl_rx, &audio_capture);
            started = live.activated();
            let _ = audio_stop_tx.send(());
            if let Some(handle) = audio_handle {
                let _ = handle.join();
            }
            audio_capture.join();
            let capture_result = live.close();
            let publisher_result = publisher.stop();
            run_result.and(capture_result).and(publisher_result)
        })();
        let preview = shared.self_preview.lock().unwrap().take();
        if let Some(preview) = preview
            && shared.finished(&preview.user, preview.id)
        {
            let _ = app.emit("watch", WatchEnded { user: preview.user, error: None });
        }
        let event = match result {
            Ok(()) => ShareEvent::Stopped { error: None },
            Err(e) if started => ShareEvent::Stopped { error: Some(format!("{e:#}")) },
            Err(e) => ShareEvent::Failed { error: format!("{e:#}") },
        };
        let _ = app.emit("share", event);
    });
    Ok(())
}

/// Ends the stream (the `share` event `stopped` follows).
#[tauri::command]
pub fn share_stop(streams: tauri::State<'_, Arc<Streams>>) {
    #[cfg(windows)]
    {
        *streams.share_ctrl.lock().unwrap() = None;
    }
    if let Some(stop) = streams.share_stop.lock().unwrap().take() {
        let _ = stop.send(());
    }
}

/// Live-updates monitor, resolution and FPS of the active share without dropping WebRTC.
#[cfg(windows)]
#[tauri::command]
pub fn share_reconfigure_video(
    streams: tauri::State<'_, Arc<Streams>>,
    monitor: isize,
    width: u32,
    height: u32,
    fps: u32,
) {
    if let Some(ctrl) = streams.share_ctrl.lock().unwrap().as_ref() {
        let _ = ctrl.send(ShareControl::ReconfigureVideo { monitor, width, height, fps });
    }
}

/// Live-updates the shared audio source of the active share.
#[cfg(windows)]
#[tauri::command]
pub fn share_reconfigure_audio(
    streams: tauri::State<'_, Arc<Streams>>,
    mode: String,
    pids: Vec<u32>,
) {
    use sealscreen_engine::audio::AudioShareTarget;
    let Some(ctrl) = streams.share_ctrl.lock().unwrap().clone() else {
        return;
    };
    match mode.as_str() {
        "none" => {
            let _ = ctrl.send(ShareControl::ReconfigureAudio(AudioShareTarget::Muted));
        }
        "desktop" => {
            let _ = ctrl.send(ShareControl::ReconfigureAudio(AudioShareTarget::Desktop));
        }
        "all_apps" => {
            thread::spawn(move || {
                let playing_pids = sealscreen_engine::audio::list_audio_applications()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|app| app.playing)
                    .flat_map(|app| app.process_ids)
                    .collect();
                let _ = ctrl.send(ShareControl::ReconfigureAudio(AudioShareTarget::Processes(playing_pids)));
            });
        }
        _ => {
            let _ = ctrl.send(ShareControl::ReconfigureAudio(AudioShareTarget::Processes(pids)));
        }
    }
}

/// Smoothly mutes or unmutes shared audio during a live stream.
#[cfg(windows)]
#[tauri::command]
pub fn share_set_muted(streams: tauri::State<'_, Arc<Streams>>, muted: bool) {
    if let Some(ctrl) = streams.share_ctrl.lock().unwrap().as_ref() {
        let _ = ctrl.send(ShareControl::SetMuted(muted));
    }
}

#[tauri::command]
pub fn share_quality(streams: tauri::State<'_, Arc<Streams>>, level: u8) {
    streams.share_quality.store(level.min(2), Ordering::Relaxed);
    #[cfg(windows)]
    if let Some(ctrl) = streams.share_ctrl.lock().unwrap().as_ref() {
        let _ = ctrl.send(ShareControl::SetQuality(level.min(2)));
    }
}

/// The share dialog stopped listening (its channel is dropped with it).
#[tauri::command]
pub fn share_sources_cancel() {}
