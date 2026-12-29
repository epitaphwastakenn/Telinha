use super::*;

/// The share dialog's list: just the error, as a failed screen listing reports it.
#[tauri::command]
pub fn share_sources(on_event: Channel<serde_json::Value>) {
    let _ = on_event.send(serde_json::json!({ "kind": "monitors_error", "error": crate::commands::NOT_ON_PHONE }));
}

#[cfg(target_os = "android")]
pub struct Frame {
    data: Vec<u8>,
    pts: i64,
}

#[cfg(target_os = "android")]
#[derive(Default)]
pub struct Feed {
    frames: Mutex<Option<Sender<Frame>>>,
    key: AtomicBool,
    skipping: AtomicBool,
}

#[cfg(target_os = "android")]
#[tauri::command]
#[allow(clippy::too_many_arguments)]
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
    use rejoin::{Line, Rejoin};
    use share::ShareEvent;
    let _ = (monitor, width, audio_processes, layers);
    let (stop_tx, stop_rx) = bounded(1);
    *streams.share_stop.lock().unwrap() = Some(stop_tx);
    let api = state.api();
    let shared = streams.inner().clone();
    thread::spawn(move || {
        let mut started = false;
        let result = (|| -> anyhow::Result<()> {
            let kbps = bitrate(0, height, fps, shared.share_quality.load(Ordering::Relaxed));
            let (frame_tx, frame_rx) = bounded::<Frame>(16);
            *shared.phone.frames.lock().unwrap() = Some(frame_tx);
            let grant = crate::background::projection(&app, height, fps, kbps).map_err(anyhow::Error::msg)?;
            let connect = {
                let (api, group, width, height) = (api.clone(), group.clone(), grant.width, grant.height);
                move || sealscreen_engine::realtime::Publisher::connect(api.clone(), &group, width, height, fps, kbps, false, None)
            };
            let mut publisher = rejoin::first_connection(&connect).context("falha ao conectar ao Cloudflare Realtime")?;
            let mut stream = StreamInfo {
                user_id,
                display_name,
                session_id: publisher.session_id.clone(),
                video_track: publisher.video_track.clone(),
                audio_track: publisher.audio_track.clone(),
                width: grant.width,
                height: grant.height,
                fps,
                bitrate_kbps: kbps,
                channel_id,
                camera_only: false,
                camera_session_id: None,
                camera_track: None,
                camera_width: None,
                camera_height: None,
                low: None,
            };
            stream_log(&format!("transmitindo a tela do celular {}x{}@{fps}, {kbps} kbps", grant.width, grant.height));
            while frame_rx.try_recv().is_ok() {}
            shared.phone.skipping.store(true, Ordering::Relaxed);
            shared.phone.key.store(true, Ordering::Relaxed);
            crate::background::projection_key(&app);
            let run = (|| -> anyhow::Result<()> {
                let mut activated = false;
                let mut first: Option<(i64, Instant)> = None;
                let mut failing: Option<Instant> = None;
                let mut rejoin: Option<Rejoin> = None;
                loop {
                    let broken = failing.is_some_and(|since| since.elapsed() > Duration::from_secs(4));
                    match Rejoin::step(&mut rejoin, &publisher, broken, connect.clone())? {
                        Line::Dropped if started => {
                            let _ = app.emit("share", ShareEvent::Reconnecting);
                        }
                        Line::Recovered => {
                            failing = None;
                            if activated {
                                let _ = app.emit("share", ShareEvent::Started { stream: stream.clone() });
                            }
                        }
                        Line::Fresh(fresh) => {
                            let old = std::mem::replace(&mut publisher, *fresh);
                            thread::spawn(move || old.retire());
                            (stream.session_id, stream.video_track, stream.audio_track) = (publisher.session_id.clone(), publisher.video_track.clone(), publisher.audio_track.clone());
                            (activated, failing) = (false, None);
                            shared.phone.key.store(true, Ordering::Relaxed);
                            crate::background::projection_key(&app);
                        }
                        Line::Steady | Line::Dropped | Line::Down => {}
                    }
                    crossbeam_channel::select! {
                        recv(stop_rx) -> _ => break,
                        recv(frame_rx) -> frame => {
                            let Ok(frame) = frame else { break };
                            if publisher.wants_keyframe() {
                                shared.phone.key.store(true, Ordering::Relaxed);
                            }
                            let (origin, began) = *first.get_or_insert_with(|| (frame.pts, Instant::now()));
                            let at = began + Duration::from_micros(frame.pts.saturating_sub(origin).max(0) as u64);
                            match publisher.send_h264(frame.data, at) {
                                Ok(()) => {
                                    failing = None;
                                    if !activated && publisher.ready_to_activate() {
                                        match api.activate_publisher(&group, &stream) {
                                            Ok(()) => {
                                                let _ = app.emit("share", ShareEvent::Started { stream: stream.clone() });
                                                (started, activated) = (true, true);
                                            }
                                            Err(error) if started && !rejoin::refused(&error) => stream_log(&format!("o servidor não respondeu, tentando de novo: {error:#}")),
                                            Err(error) => return Err(error),
                                        }
                                    }
                                }
                                Err(_) => {
                                    failing.get_or_insert_with(Instant::now);
                                }
                            }
                        }
                        default(Duration::from_millis(500)) => {
                            if publisher.wants_keyframe() {
                                shared.phone.key.store(true, Ordering::Relaxed);
                                crate::background::projection_key(&app);
                            }
                        }
                    }
                }
                Ok(())
            })();
            let stopped = publisher.stop();
            run.and(stopped)
        })();
        *shared.phone.frames.lock().unwrap() = None;
        crate::background::projection_stop(&app);
        let event = match result {
            Ok(()) => ShareEvent::Stopped { error: None },
            Err(e) if started => ShareEvent::Stopped { error: Some(format!("{e:#}")) },
            Err(e) => ShareEvent::Failed { error: format!("{e:#}") },
        };
        let _ = app.emit("share", event);
    });
    Ok(())
}

#[cfg(target_os = "android")]
mod native {
    use super::*;
    use jni::{JNIEnv, objects::{JByteArray, JObject}, sys::{jboolean, jlong}};
    use tauri::Manager;

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_app_telinha_desktop_ScreenShare_frame<'local>(env: JNIEnv<'local>, _this: JObject<'local>, data: JByteArray<'local>, pts: jlong, key: jboolean) -> jboolean {
        let Some(app) = crate::background::app() else { return 0 };
        let streams = app.state::<Arc<Streams>>();
        let feed = &streams.phone;
        let wanted = feed.key.swap(false, Ordering::Relaxed);
        let key = key != 0;
        if feed.skipping.load(Ordering::Relaxed) && !key {
            return wanted as jboolean;
        }
        let Ok(data) = env.convert_byte_array(&data) else { return wanted as jboolean };
        let frames = feed.frames.lock().unwrap();
        let Some(frames) = frames.as_ref() else { return 0 };
        if frames.try_send(Frame { data, pts }).is_ok() {
            feed.skipping.store(false, Ordering::Relaxed);
            return wanted as jboolean;
        }
        feed.skipping.store(true, Ordering::Relaxed);
        1
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_app_telinha_desktop_ScreenShare_ended<'local>(_env: JNIEnv<'local>, _this: JObject<'local>) {
        let Some(app) = crate::background::app() else { return };
        if let Some(stop) = app.state::<Arc<Streams>>().share_stop.lock().unwrap().take() {
            let _ = stop.send(());
        }
    }
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn share_start(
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
    let _ = (group, channel_id, monitor, width, height, fps, audio_processes, user_id, display_name, layers);
    Err(crate::commands::NOT_ON_PHONE.into())
}

#[tauri::command]
pub fn watch_self(
    user: String,
    monitor: isize,
    fps: u32,
    on_frame: Channel<tauri::ipc::InvokeResponseBody>,
) -> Result<(), String> {
    let _ = (user, monitor, fps, on_frame);
    Err(crate::commands::NOT_ON_PHONE.into())
}

#[tauri::command]
pub fn share_reconfigure_video(monitor: isize, width: u32, height: u32, fps: u32) {
    let _ = (monitor, width, height, fps);
}

#[tauri::command]
pub fn share_reconfigure_audio(mode: String, pids: Vec<u32>) {
    let _ = (mode, pids);
}

#[tauri::command]
pub fn share_set_muted(muted: bool) {
    let _ = muted;
}
