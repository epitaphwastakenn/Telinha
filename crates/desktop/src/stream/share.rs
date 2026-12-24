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
            let mut monitor = monitor;
            let mut width = width;
            let mut height = height;
            let mut fps = fps;
            let mut quality = shared.share_quality.load(Ordering::Relaxed);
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
                let first = frames.recv_timeout(Duration::from_secs(3)).ok();
                let encoder = match &first {
                    Some(frame) => Some(
                        sealscreen_engine::codec::H264Encoder::new_with_device(
                            width,
                            height,
                            fps,
                            bitrate(width, height, fps, quality),
                            frame.d3d_device().as_ref(),
                        )
                        .context("falha ao iniciar encoder H.264")?,
                    ),
                    None => None,
                };
                Ok((capture, frames, encoder, first))
            })();
            let connected = connecting.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a conexão foi interrompida")));
            let (publisher, (mut capture, mut frames, mut encoder, mut last)) = match (connected, warm) {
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
            if let Some(encoder) = encoder.as_mut() {
                encoder.force_keyframe();
                stream_log(&format!("transmitindo {width}x{height}@{fps}, {} kbps, encoder {}", bitrate(width, height, fps, quality), encoder.describe()));
            }
            while audio_rx.try_recv().is_ok() {}
            let mut stream = StreamInfo {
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
            let mut low_encoder: Option<sealscreen_engine::layers::LowEncoder> = None;
            let mut low_failed = false;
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
            let run_result = (|| -> anyhow::Result<()> {
                let mut frame_dur = Duration::from_secs_f64(1.0 / fps as f64);
                let mut send_failing: Option<Instant> = None;
                let mut activated = false;
                let mut force_idr = false;
                let mut software = false;
                let mut guard = sealscreen_engine::codec::RateGuard::new(bitrate(width, height, fps, quality));
                let mut windows = 0u32;
                let mut stage_gate = Gate::new(false);
                let mut pip_gate = Gate::new(false);
                let (mut calm, mut mute) = (0u32, 0u32);
                loop {
                    let fresh = crossbeam_channel::select! {
                        recv(stop_rx) -> _ => break,
                        recv(ctrl_rx) -> cmd => {
                            let Ok(cmd) = cmd else { continue };
                            match cmd {
                                ShareControl::SetMuted(muted) => {
                                    audio_capture.set_muted(muted);
                                }
                                ShareControl::ReconfigureAudio(target) => {
                                    audio_capture.set_target(target);
                                }
                                ShareControl::SetQuality(level) => {
                                    if level == quality {
                                        continue;
                                    }
                                    quality = level;
                                    encoder = None;
                                    force_idr = true;
                                    guard = sealscreen_engine::codec::RateGuard::new(bitrate(width, height, fps, quality));
                                    stream.bitrate_kbps = bitrate(width, height, fps, quality);
                                    if activated {
                                        let _ = app.emit("share", ShareEvent::Started { stream: stream.clone() });
                                        let (api, group_id, stream) = (api.clone(), group_id.clone(), stream.clone());
                                        thread::spawn(move || {
                                            let _ = api.activate_publisher(&group_id, &stream);
                                        });
                                    }
                                }
                                ShareControl::ReconfigureVideo {
                                    monitor: mut next_mon,
                                    width: mut next_w,
                                    height: mut next_h,
                                    fps: mut next_fps,
                                } => {
                                    while let Ok(queued) = ctrl_rx.try_recv() {
                                        match queued {
                                            ShareControl::SetMuted(m) => audio_capture.set_muted(m),
                                            ShareControl::ReconfigureAudio(t) => audio_capture.set_target(t),
                                            ShareControl::SetQuality(level) => {
                                                if level != quality {
                                                    quality = level;
                                                    encoder = None;
                                                    force_idr = true;
                                                    guard = sealscreen_engine::codec::RateGuard::new(bitrate(width, height, fps, quality));
                                                    stream.bitrate_kbps = bitrate(width, height, fps, quality);
                                                }
                                            }
                                            ShareControl::ReconfigureVideo { monitor: m, width: w, height: h, fps: f } => {
                                                next_mon = m;
                                                next_w = w;
                                                next_h = h;
                                                next_fps = f;
                                            }
                                        }
                                    }
                                    if next_mon == monitor && next_w == width && next_h == height && next_fps == fps {
                                        continue;
                                    }
                                    if let Ok((new_cap, new_frames)) = capture::start_pipeline(
                                        next_mon,
                                        next_fps,
                                        (next_w, next_h),
                                    ) {
                                        let old_cap = std::mem::replace(&mut capture, new_cap);
                                        let _ = old_cap.stop();
                                        frames = new_frames;
                                        monitor = next_mon;
                                        width = next_w;
                                        height = next_h;
                                        fps = next_fps;
                                        frame_dur = Duration::from_secs_f64(1.0 / fps as f64);
                                        encoder = None;
                                        last = None;
                                        force_idr = true;
                                        guard = sealscreen_engine::codec::RateGuard::new(bitrate(width, height, fps, quality));
                                        stream.width = width;
                                        stream.height = height;
                                        stream.fps = fps;
                                        stream.bitrate_kbps = bitrate(width, height, fps, quality);
                                        low_encoder = None;
                                        if let Some(low) = stream.low.as_mut() {
                                            let spec = sealscreen_engine::realtime::LowSpec::of(width, height, fps);
                                            (low.width, low.height, low.fps, low.bitrate_kbps) = (spec.width, spec.height, spec.fps, spec.bitrate_kbps);
                                        }
                                        if activated {
                                            let _ = app.emit("share", ShareEvent::Started { stream: stream.clone() });
                                            let api_upd = api.clone();
                                            let gid_upd = group_id.clone();
                                            let stream_upd = stream.clone();
                                            thread::spawn(move || {
                                                let _ = api_upd.activate_publisher(&gid_upd, &stream_upd);
                                            });
                                        }
                                    }
                                }
                            }
                            continue;
                        }
                        recv(frames) -> frame => match frame {
                            Ok(frame) => Some(frame),
                            Err(_) => {
                                encoder = None;
                                low_encoder = None;
                                last = None;
                                force_idr = true;
                                let mut restarted = capture::start_pipeline(monitor, fps, (width, height));
                                for _ in 0..4 {
                                    if restarted.is_ok() {
                                        break;
                                    }
                                    thread::sleep(Duration::from_millis(500));
                                    restarted = capture::start_pipeline(monitor, fps, (width, height));
                                }
                                (capture, frames) = restarted.context("captura de tela interrompida")?;
                                continue;
                            }
                        },
                        default(Duration::from_millis(100)) => None,
                    };
                    if publisher.connection_dead() {
                        anyhow::bail!("a conexão com o Cloudflare Realtime caiu; a transmissão foi interrompida");
                    }
                    let quiet = fresh.is_none();
                    if fresh.is_some() {
                        last = fresh;
                    }
                    let Some(frame) = &last else { continue };
                    let (preview_stage, preview_pip, preview_key) = shared.preview_outputs().unwrap_or_default();
                    let preview_rising = stage_gate.set(preview_stage) | pip_gate.set(preview_pip);
                    let preview_visible = preview_stage || preview_pip;
                    let wanted = publisher.wants_keyframe() || preview_key || preview_rising;
                    let low_wanted = publisher.wants_low_keyframe();
                    calm = if quiet && !wanted && !low_wanted { calm.saturating_add(1) } else { 0 };
                    let activating = !activated && publisher.ready_to_activate();
                    let mut encoded = Vec::new();
                    if !quiet || wanted || activating || encoder.as_ref().is_none_or(|encoder| calm <= 5 && !encoder.settled()) {
                        if encoder.is_none() {
                            let kbps = bitrate(width, height, fps, quality);
                            let mut enc = if software {
                                sealscreen_engine::codec::H264Encoder::software(fps, kbps)
                            } else {
                                sealscreen_engine::codec::H264Encoder::new_with_device(width, height, fps, kbps, frame.d3d_device().as_ref())
                            }
                            .context("falha ao iniciar encoder H.264")?;
                            stream_log(&format!("encoder {width}x{height}@{fps}, {kbps} kbps: {}", enc.describe()));
                            if force_idr {
                                enc.force_keyframe();
                                force_idr = false;
                            }
                            encoder = Some(enc);
                        }
                        let encoder = encoder.as_mut().unwrap();
                        if wanted {
                            encoder.force_keyframe();
                        }
                        encoded = match encoder.encode_frame(frame) {
                            Err(error) if quiet => {
                                stream_log(&format!("não deu para reenviar a tela parada: {error:#}"));
                                last = None;
                                continue;
                            }
                            encoded => encoded?,
                        };
                        let rate = guard.observe(encoded.iter().map(Vec::len).sum());
                        mute = if encoded.is_empty() { mute + 1 } else { 0 };
                        if mute > fps * 2 && encoder.is_hardware() || rate.is_some() && guard.tripped() && !software {
                            stream_log(&format!("{} gerou {:.1} Mbps em {mute} quadros vazios (limite {} kbps): trocando para OpenH264", encoder.describe(), rate.unwrap_or(0.) / 1e6, bitrate(width, height, fps, quality)));
                            software = true;
                            mute = 0;
                            low_encoder = None;
                            *encoder = sealscreen_engine::codec::H264Encoder::software(fps, bitrate(width, height, fps, quality))
                                .context("falha ao iniciar encoder H.264")?;
                            encoder.force_keyframe();
                            guard = sealscreen_engine::codec::RateGuard::new(bitrate(width, height, fps, quality));
                            continue;
                        }
                        if let Some(bps) = rate {
                            windows += 1;
                            if windows % 15 == 1 {
                                stream_log(&format!("enviando {:.2} Mbps ({})", bps / 1e6, encoder.describe()));
                            }
                        }
                    }
                    let low_due = !quiet || low_wanted || low_encoder.as_ref().is_none_or(|low| calm <= 5 && !low.settled());
                    if let Some(low) = stream.low.as_ref().filter(|_| !low_failed && low_due) {
                        let sent = (|| -> anyhow::Result<()> {
                            if low_encoder.is_none() {
                                low_encoder = Some(sealscreen_engine::layers::LowEncoder::new(sealscreen_engine::realtime::LowSpec { width: low.width, height: low.height, fps: low.fps, bitrate_kbps: low.bitrate_kbps }, fps, frame, software)?);
                                stream_log(&format!("camada leve {}x{}@{}: {}", low.width, low.height, low.fps, low_encoder.as_ref().unwrap().describe()));
                            }
                            let encoder = low_encoder.as_mut().unwrap();
                            if low_wanted {
                                encoder.force_keyframe();
                            }
                            for small in if quiet { encoder.refresh(frame)? } else { encoder.encode(frame)? } {
                                if !publisher.send_low_h264(small, Duration::from_secs_f64(1.0 / low.fps.max(1) as f64)) {
                                    encoder.force_keyframe();
                                }
                            }
                            Ok(())
                        })();
                        if let Err(error) = sent {
                            stream_log(&format!("camada leve desligada: {error:#}"));
                            low_failed = true;
                            low_encoder = None;
                        }
                    }
                    for unit in encoded {
                        if preview_visible {
                            let (stage, pip) = (stage_gate.pass(&unit), pip_gate.pass(&unit));
                            if (stage || pip)
                                && let Some((user, id)) = shared.preview_send(&unit, stage, pip)
                                && shared.finished(&user, id)
                            {
                                let _ = app.emit("watch", WatchEnded { user, error: None });
                            }
                        }
                        match publisher.send_h264(unit, frame_dur) {
                            Ok(()) => {
                                send_failing = None;
                                if !activated && publisher.ready_to_activate() {
                                    api.activate_publisher(&group_id, &stream)?;
                                    let _ = app.emit("share", ShareEvent::Started { stream: stream.clone() });
                                    started = true;
                                    activated = true;
                                }
                            }
                            Err(e) => {
                                if send_failing.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(10) {
                                    return Err(e.context("conexão WebRTC perdida"));
                                }
                            }
                        }
                    }
                }
                Ok(())
            })();
            let _ = audio_stop_tx.send(());
            if let Some(handle) = audio_handle {
                let _ = handle.join();
            }
            audio_capture.join();
            let capture_result = capture.stop();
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
