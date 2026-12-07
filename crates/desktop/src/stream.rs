//! Screen sharing and watching, with `sealscreen_engine` exactly as the GPUI app runs it
//! (crates/app/src/main.rs `start_share`, `watch_stream`, `watch_self`). The only change
//! is where watched video goes: instead of decoding H.264 on the CPU, its access units go
//! to the web view (an IPC channel), which decodes them on the GPU with WebCodecs.
//! Audio still plays here, through WASAPI (AAudio on Android), at each stream's own
//! volume. The phone only watches: sharing and the local preview need Windows' capture.

use crate::commands::State;
#[cfg(windows)]
use crate::media::Store;
#[cfg(windows)]
use anyhow::Context as _;
use crossbeam_channel::{Sender, bounded};
#[cfg(windows)]
use sealscreen_cloud::StreamInfo;
#[cfg(windows)]
use sealscreen_engine::{audio::AudioApplication, capture};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter,
    ipc::{Channel, InvokeResponseBody},
};

/// Hidden this long, a stream's video is paused (its audio keeps playing).
const HIDDEN_PAUSE: Duration = Duration::from_secs(4);

/// Bits of where a watched stream is shown (the GPUI app's `ON_STAGE` / `IN_PIP`).
const ON_STAGE: u8 = 1;
const IN_PIP: u8 = 2;

type Frames = Channel<InvokeResponseBody>;

#[cfg(windows)]
enum ShareControl {
    ReconfigureVideo {
        monitor: isize,
        width: u32,
        height: u32,
        fps: u32,
    },
    ReconfigureAudio(sealscreen_engine::audio::AudioShareTarget),
    SetMuted(bool),
    SetQuality(u8),
}

/// What watching and sharing hold while they run.
#[derive(Default)]
pub struct Streams {
    share_stop: Mutex<Option<Sender<()>>>,
    #[cfg(windows)]
    share_ctrl: Mutex<Option<Sender<ShareControl>>>,
    watches: Mutex<HashMap<String, Watch>>,
    volumes: Mutex<HashMap<String, Arc<AtomicU32>>>,
    /// The main window is minimized (`window_minimized`): a stream shown only on the stage
    /// is not on screen then.
    pub minimized: AtomicBool,
    share_quality: AtomicU8,
    share_viewers: AtomicU32,
}

struct Watch {
    /// Tells this watch from the one that replaced it for the same person.
    id: u64,
    stop: Sender<()>,
    /// The web view decoded a frame of this connection (the GPUI app's `received_frame`,
    /// which starts over with every connection).
    shown: Arc<AtomicBool>,
    /// The room has been told the stream is being watched (`stream_ready`, once).
    announced: AtomicBool,
    /// Where the stream is shown (`ON_STAGE` / `IN_PIP`).
    visible: Arc<AtomicU8>,
    keyframe: Arc<AtomicBool>,
    /// The picture-in-picture window's own channel: it gets the same frames as the main
    /// window (`pip_frames`).
    pip: Arc<Mutex<Option<Frames>>>,
    /// What the frames are: `h264` (a watched stream) or `jpeg` (the local preview).
    kind: &'static str,
}

impl Watch {
    fn new(stop: Sender<()>, kind: &'static str) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            stop,
            shown: Arc::new(AtomicBool::new(kind == "jpeg")),
            announced: AtomicBool::new(false),
            visible: Arc::new(AtomicU8::new(ON_STAGE)),
            keyframe: Arc::new(AtomicBool::new(false)),
            pip: Arc::new(Mutex::new(None)),
            kind,
        }
    }
}

/// Sends one message to the main window's channel and to the picture-in-picture window's,
/// if it has one. False when the main window's is gone.
fn forward(video: &Frames, pip: &Mutex<Option<Frames>>, body: InvokeResponseBody) -> bool {
    let mut pip = pip.lock().unwrap();
    if pip.as_ref().is_some_and(|channel| channel.send(body.clone()).is_err()) {
        *pip = None;
    }
    drop(pip);
    video.send(body).is_ok()
}

impl Streams {
    /// A watch's thread is done: forgets it, unless another watch of the same person took
    /// its place meanwhile (then nothing about it is news). True when `watching` should say it ended.
    fn finished(&self, user: &str, id: u64) -> bool {
        let mut watches = self.watches.lock().unwrap();
        match watches.get(user) {
            Some(watch) if watch.id != id => false,
            Some(_) => {
                watches.remove(user);
                true
            }
            None => true,
        }
    }
}

/// What a reconnect sends ahead of the new connection's video: the decoders start over
/// (a new connection has its own parameter sets and keyframe, and announces itself again).
fn reconnected() -> InvokeResponseBody {
    InvokeResponseBody::Json("\"reconnected\"".into())
}

impl Streams {
    fn volume(&self, user: &str) -> Arc<AtomicU32> {
        self.volumes
            .lock()
            .unwrap()
            .entry(user.to_string())
            .or_insert_with(|| Arc::new(AtomicU32::new(1f32.to_bits())))
            .clone()
    }
}

#[cfg(windows)]
fn bitrate(_width: u32, height: u32, fps: u32, quality: u8) -> u32 {
    let full = match height {
        h if h <= 360 => 800,
        h if h <= 480 => 1_500,
        h if h <= 720 => {
            if fps >= 60 { 3_500 } else { 2_500 }
        }
        h if h <= 1080 => {
            if fps >= 60 { 6_000 } else { 4_500 }
        }
        _ => {
            if fps >= 60 { 9_000 } else { 7_000 }
        }
    };
    let share = match quality {
        1 => 45,
        2 => 100,
        _ => 70,
    };
    (full * share / 100).max(500)
}

fn stream_log(line: &str) {
    use std::io::Write;
    let path = sealscreen_cloud::data_dir().join("stream.log");
    let fresh = std::fs::metadata(&path).is_ok_and(|meta| meta.len() > 512 * 1024);
    let file = std::fs::OpenOptions::new().create(true).write(true).append(!fresh).truncate(fresh).open(path);
    if let Ok(mut file) = file {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(file, "{at} {line}");
    }
}

#[cfg(windows)]
fn bgra_to_rgba(mut data: Vec<u8>) -> Vec<u8> {
    for pixel in data.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    data
}

// ------------------------------------------------------------------ sources

#[cfg(windows)]
#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceEvent {
    Monitors { monitors: Vec<Monitor> },
    MonitorsError { error: String },
    Apps { apps: Vec<App> },
    Preview { handle: isize, image: Option<String>, error: Option<String> },
}

#[cfg(windows)]
#[derive(Serialize, Clone)]
pub struct Monitor {
    handle: isize,
    name: String,
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    primary: bool,
}

#[cfg(windows)]
#[derive(Serialize, Clone)]
pub struct App {
    name: String,
    process_ids: Vec<u32>,
    playing: bool,
}

#[cfg(windows)]
impl From<AudioApplication> for App {
    fn from(app: AudioApplication) -> Self {
        Self { name: app.name, process_ids: app.process_ids, playing: app.playing }
    }
}

/// Lists the screens (with a still of each, 400×225 at most) and the apps playing sound,
/// as `share-sources` events, screens first (`refresh_share_sources`).
#[cfg(windows)]
#[tauri::command]
pub fn share_sources(store: tauri::State<'_, Arc<Store>>, on_event: Channel<SourceEvent>) {
    let store = store.inner().clone();
    thread::spawn(move || {
        let send = |event: SourceEvent| {
            let _ = on_event.send(event);
        };
        match capture::list_monitors() {
            Ok(monitors) => {
                let handles: Vec<isize> = monitors.iter().map(|m| m.handle).collect();
                send(SourceEvent::Monitors {
                    monitors: monitors
                        .into_iter()
                        .map(|m| Monitor {
                            handle: m.handle,
                            name: m.name,
                            width: m.width,
                            height: m.height,
                            x: m.x,
                            y: m.y,
                            primary: m.primary,
                        })
                        .collect(),
                });
                let apps = sealscreen_engine::audio::list_audio_applications().unwrap_or_default();
                send(SourceEvent::Apps { apps: apps.into_iter().map(App::from).collect() });
                // Like the GPUI app's one picture per screen: those of screens that are
                // gone are freed.
                store.retain(|path| {
                    path.strip_prefix("share/preview-")
                        .and_then(|rest| rest.split('-').next())
                        .and_then(|handle| handle.parse::<isize>().ok())
                        .is_none_or(|handle| handles.contains(&handle))
                });
                for handle in handles {
                    let preview = screen_preview(handle).map(|png| {
                        let path = format!("share/preview-{handle}-{}.png", crate::commands::next_id());
                        store.put(path.clone(), "image/png", png);
                        // The new picture replaces the one before (a failed one keeps it).
                        let own = format!("share/preview-{handle}-");
                        store.retain(|other| other == path || !other.starts_with(&own));
                        path
                    });
                    let (path, error) = match preview {
                        Ok(path) => (Some(format!("http://telinha.localhost/{path}")), None),
                        Err(error) => (None, Some(format!("{error:#}"))),
                    };
                    send(SourceEvent::Preview { handle, image: path, error });
                }
            }
            Err(error) => send(SourceEvent::MonitorsError { error: format!("{error:#}") }),
        }
    });
}

#[cfg(windows)]
fn screen_preview(handle: isize) -> anyhow::Result<Vec<u8>> {
    let (tx, rx) = bounded(1);
    let session = capture::start(handle, 1, tx, None)?;
    let frame = rx.recv_timeout(Duration::from_secs(3));
    session.stop()?;
    let frame = frame?;
    let pixels = image::RgbaImage::from_raw(frame.width, frame.height, bgra_to_rgba(frame.data))
        .context("quadro inválido")?;
    let preview = image::imageops::thumbnail(&pixels, 400, 225);
    Ok(crate::backdrop::png(&preview))
}

// ------------------------------------------------------------------ sharing

#[cfg(windows)]
#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum ShareEvent {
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
) -> Result<(), String> {
    let (stop_tx, stop_rx) = bounded(1);
    let (ctrl_tx, ctrl_rx) = crossbeam_channel::unbounded::<ShareControl>();
    *streams.share_stop.lock().unwrap() = Some(stop_tx);
    *streams.share_ctrl.lock().unwrap() = Some(ctrl_tx);
    let api = state.api();
    let shared = streams.inner().clone();
    shared.share_viewers.store(1, Ordering::Relaxed);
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
                    )
                    .context("falha ao conectar ao Cloudflare Realtime")
                })
            };
            let warm = (|| -> anyhow::Result<_> {
                let (capture, frames) = capture::start_pipeline(monitor, fps, (width, height))
                    .context("falha ao iniciar captura do monitor")?;
                let encoder = match frames.recv_timeout(Duration::from_secs(3)) {
                    Ok(frame) => Some(
                        sealscreen_engine::codec::H264Encoder::new_with_device(
                            width,
                            height,
                            fps,
                            bitrate(width, height, fps, quality),
                            frame.d3d_device().as_ref(),
                        )
                        .context("falha ao iniciar encoder H.264")?,
                    ),
                    Err(_) => None,
                };
                Ok((capture, frames, encoder))
            })();
            let connected = connecting.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a conexão foi interrompida")));
            let (publisher, (mut capture, mut frames, mut encoder)) = match (connected, warm) {
                (Ok(publisher), Ok(warm)) => (Arc::new(publisher), warm),
                (Ok(publisher), Err(error)) => {
                    let _ = publisher.stop();
                    return Err(error);
                }
                (Err(error), Ok((capture, _, _))) => {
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
            let run_result = (|| -> anyhow::Result<()> {
                let mut frame_dur = Duration::from_secs_f64(1.0 / fps as f64);
                let mut send_failing: Option<Instant> = None;
                let mut activated = false;
                let mut force_idr = false;
                let mut software = false;
                let mut guard = sealscreen_engine::codec::RateGuard::new(bitrate(width, height, fps, quality));
                let mut windows = 0u32;
                let mut awake = Instant::now();
                let mut last_sent = Instant::now();
                let mut was_idle = false;
                loop {
                    crossbeam_channel::select! {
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
                                        force_idr = true;
                                        guard = sealscreen_engine::codec::RateGuard::new(bitrate(width, height, fps, quality));
                                        stream.width = width;
                                        stream.height = height;
                                        stream.fps = fps;
                                        stream.bitrate_kbps = bitrate(width, height, fps, quality);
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
                        }
                        recv(frames) -> frame => {
                            let frame = match frame {
                                Ok(frame) => frame,
                                Err(_) => {
                                    encoder = None;
                                    force_idr = true;
                                    (capture, frames) = capture::start_pipeline(monitor, fps, (width, height))
                                        .context("captura de tela interrompida")?;
                                    continue;
                                }
                            };
                            if publisher.connection_dead() {
                                anyhow::bail!("a conexão com o Cloudflare Realtime caiu; a transmissão foi interrompida");
                            }
                            let wanted = publisher.wants_keyframe();
                            if wanted {
                                awake = Instant::now();
                            }
                            let idle = activated
                                && shared.share_viewers.load(Ordering::Relaxed) == 0
                                && awake.elapsed() >= Duration::from_secs(8);
                            if idle && last_sent.elapsed() < Duration::from_secs(1) {
                                was_idle = true;
                                continue;
                            }
                            let woke = std::mem::replace(&mut was_idle, idle) && !idle;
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
                            if wanted || woke {
                                encoder.force_keyframe();
                            }
                            let encoded = encoder.encode_frame(&frame)?;
                            last_sent = Instant::now();
                            if let Some(bps) = guard.observe(encoded.len()) {
                                windows += 1;
                                if guard.tripped() && !software {
                                    stream_log(&format!("{} gerou {:.1} Mbps (limite {} kbps): trocando para OpenH264", encoder.describe(), bps / 1e6, bitrate(width, height, fps, quality)));
                                    software = true;
                                    *encoder = sealscreen_engine::codec::H264Encoder::software(fps, bitrate(width, height, fps, quality))
                                        .context("falha ao iniciar encoder H.264")?;
                                    encoder.force_keyframe();
                                    guard = sealscreen_engine::codec::RateGuard::new(bitrate(width, height, fps, quality));
                                    continue;
                                }
                                if windows % 15 == 1 {
                                    stream_log(&format!("enviando {:.2} Mbps ({})", bps / 1e6, encoder.describe()));
                                }
                            }
                            if encoded.is_empty() {
                                continue;
                            }
                            match publisher.send_h264(encoded, frame_dur) {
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

#[tauri::command]
pub fn share_viewers(streams: tauri::State<'_, Arc<Streams>>, count: u32) {
    streams.share_viewers.store(count, Ordering::Relaxed);
}

// ------------------------------------------------------------------ watching

#[derive(Serialize, Clone)]
struct WatchEnded {
    user: String,
    error: Option<String>,
}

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
                    match sealscreen_engine::realtime::Subscriber::connect(api.clone(), &group_id, &user_id) {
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
                        // The web view asks for a keyframe when it cannot decode.
                        if keyframe.swap(false, Ordering::Relaxed)
                            && !subscriber.video_paused()
                            && last_pli.elapsed() >= Duration::from_millis(1500)
                        {
                            subscriber.request_keyframe();
                            last_pli = Instant::now();
                        }
                        let data = crossbeam_channel::select! {
                            recv(stop_rx) -> _ => return Ok(true),
                            recv(subscriber.video) -> data => match data { Ok(data) => data, Err(_) => return Ok(false) },
                            default(Duration::from_millis(250)) => {
                                if !shown.load(Ordering::Relaxed) && started.elapsed() >= Duration::from_secs(6) {
                                    return Ok(false);
                                }
                                continue;
                            }
                        };
                        window_bytes += data.len();
                        if window_start.elapsed() >= Duration::from_secs(30) {
                            window_count += 1;
                            if window_count <= 20 {
                                stream_log(&format!("assistindo {user_id}: {:.2} Mbps", window_bytes as f64 * 8. / 1e6 / window_start.elapsed().as_secs_f64()));
                            }
                            (window_bytes, window_start) = (0, Instant::now());
                        }
                        if !forward(&video, &pip, InvokeResponseBody::Raw(data)) {
                            return Ok(true);
                        }
                        if !shown.load(Ordering::Relaxed) && started.elapsed() >= Duration::from_secs(6) {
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
}

/// Ends the share and every watch (logging out): nothing keeps capturing or playing.
#[tauri::command]
pub fn streams_stop_all(streams: tauri::State<'_, Arc<Streams>>) {
    for (_, watch) in streams.watches.lock().unwrap().drain() {
        let _ = watch.stop.send(());
    }
    if let Some(stop) = streams.share_stop.lock().unwrap().take() {
        let _ = stop.send(());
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
    if let Some(watch) = streams.watches.lock().unwrap().get(&user) {
        watch.shown.store(true, Ordering::Relaxed);
        if !watch.announced.swap(true, Ordering::Relaxed) {
            let api = state.api();
            thread::spawn(move || {
                let _ = api.stream_ready(&room, &user);
            });
        }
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
pub fn pip_release(streams: tauri::State<'_, Arc<Streams>>, user: String) {
    if let Some(watch) = streams.watches.lock().unwrap().get(&user) {
        *watch.pip.lock().unwrap() = None;
    }
}

/// The stream's volume, 0 to 2 (0 when muted).
#[tauri::command]
pub fn watch_volume(streams: tauri::State<'_, Arc<Streams>>, user: String, volume: f32) {
    streams.volume(&user).store(volume.clamp(0., 2.).to_bits(), Ordering::Relaxed);
}

/// Mirrors the monitor being shared from a local capture (`watch_self`): JPEG frames go
/// to `video`, no network, no audio.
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
    let video = on_frame;
    let (stop_tx, stop_rx) = bounded::<()>(1);
    let watch = Watch::new(stop_tx, "jpeg");
    let (id, pip) = (watch.id, watch.pip.clone());
    if let Some(old) = streams.watches.lock().unwrap().insert(user.clone(), watch) {
        let _ = old.stop.send(());
    }
    let streams = streams.inner().clone();
    thread::spawn(move || {
        let result = (|| -> anyhow::Result<()> {
            let (frame_tx, frames) = bounded(1);
            let session = capture::start(monitor, fps.clamp(15, 60), frame_tx, None).context("falha ao iniciar a prévia local")?;
            loop {
                crossbeam_channel::select! {
                    recv(stop_rx) -> _ => break,
                    recv(frames) -> frame => {
                        let Ok(frame) = frame else { break };
                        let Some(image) = image::RgbaImage::from_raw(frame.width, frame.height, bgra_to_rgba(frame.data)) else { continue };
                        // Large monitors are halved to keep it cheap, as the GPUI app does.
                        let image = if frame.width > 1920 {
                            image::imageops::thumbnail(&image, frame.width / 2, frame.height / 2)
                        } else {
                            image
                        };
                        let rgb = image::DynamicImage::ImageRgba8(image).into_rgb8();
                        let mut jpeg = Vec::new();
                        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85);
                        if encoder.encode_image(&rgb).is_ok() && !forward(&video, &pip, InvokeResponseBody::Raw(jpeg)) {
                            break;
                        }
                    }
                }
            }
            session.stop()
        })();
        if streams.finished(&user, id) {
            let _ = app.emit("watch", WatchEnded { user, error: result.err().map(|e| format!("{e:#}")) });
        }
    });
    Ok(())
}

/// The share dialog stopped listening (its channel is dropped with it).
#[tauri::command]
pub fn share_sources_cancel() {}

// ------------------------------------------------------------------ the phone
// No capture here: the same commands exist, and answer that sharing is for the PC.

/// The share dialog's list: just the error, as a failed screen listing reports it.
#[cfg(not(windows))]
#[tauri::command]
pub fn share_sources(on_event: Channel<serde_json::Value>) {
    let _ = on_event.send(serde_json::json!({ "kind": "monitors_error", "error": crate::commands::NOT_ON_PHONE }));
}

#[cfg(not(windows))]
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
) -> Result<(), String> {
    let _ = (group, channel_id, monitor, width, height, fps, audio_processes, user_id, display_name);
    Err(crate::commands::NOT_ON_PHONE.into())
}

#[cfg(not(windows))]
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

#[cfg(not(windows))]
#[tauri::command]
pub fn share_reconfigure_video(monitor: isize, width: u32, height: u32, fps: u32) {
    let _ = (monitor, width, height, fps);
}

#[cfg(not(windows))]
#[tauri::command]
pub fn share_reconfigure_audio(mode: String, pids: Vec<u32>) {
    let _ = (mode, pids);
}

#[cfg(not(windows))]
#[tauri::command]
pub fn share_set_muted(muted: bool) {
    let _ = muted;
}
