//! Screen sharing and watching, with `sealscreen_engine` exactly as the GPUI app runs it
//! (crates/app/src/main.rs `start_share`, `watch_stream`, `watch_self`). The only change
//! is where watched video goes: instead of decoding H.264 on the CPU, its access units go
//! to the web view (an IPC channel), which decodes them on the GPU with WebCodecs.
//! Audio still plays here, through WASAPI (AAudio on Android), at each stream's own
//! volume. The phone shares its screen through Android's own capture (`phone.rs`); the
//! local preview needs Windows' capture.

use crate::commands::State;
#[cfg(windows)]
use crate::media::Store;
#[cfg(any(windows, target_os = "android"))]
use anyhow::Context as _;
use crossbeam_channel::{Sender, bounded};
#[cfg(any(windows, target_os = "android"))]
use sealscreen_cloud::StreamInfo;
#[cfg(windows)]
use sealscreen_engine::{audio::AudioApplication, capture};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter,
    ipc::{Channel, InvokeResponseBody},
};

#[cfg(windows)]
#[allow(non_upper_case_globals)]
mod live;
#[cfg(any(windows, target_os = "android"))]
#[allow(non_upper_case_globals)]
mod rejoin;
mod rtc;
mod share;
mod watch;
#[cfg(not(windows))]
mod phone;
#[cfg(windows)]
mod sources;

#[cfg(not(windows))]
pub use phone::*;
pub use rtc::*;
pub use share::*;
#[cfg(windows)]
pub use sources::*;
pub use watch::*;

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
    /// The main window is minimized (`window_minimized`): a stream shown only on the stage
    /// is not on screen then.
    pub minimized: AtomicBool,
    share_quality: AtomicU8,
    web_sessions: Mutex<HashMap<String, WebSession>>,
    web_announced: Mutex<HashSet<(String, String)>>,
    camera: Mutex<Option<CameraSession>>,
    #[cfg(windows)]
    self_preview: Mutex<Option<SelfPreview>>,
    #[cfg(target_os = "android")]
    phone: phone::Feed,
}

struct CameraSession {
    room: String,
    session_id: String,
    mid: String,
}

struct WebSession {
    room: String,
    publisher_id: String,
    subscription_id: String,
    mids: Vec<String>,
    owner: String,
}

#[cfg(windows)]
struct SelfPreview {
    user: String,
    id: u64,
    video: Frames,
    pip: Arc<Mutex<Option<Frames>>>,
    visible: Arc<AtomicU8>,
    keyframe: Arc<AtomicBool>,
}

struct Watch {
    /// Tells this watch from the one that replaced it for the same person.
    id: u64,
    /// The room has been told the stream is being watched (`stream_ready`, once).
    announced: AtomicBool,
    /// Where the stream is shown (`ON_STAGE` / `IN_PIP`).
    visible: Arc<AtomicU8>,
    keyframe: Arc<AtomicBool>,
    /// The picture-in-picture window's own channel: it gets the same frames as the main
    /// window (`pip_frames`).
    pip: Arc<Mutex<Option<Frames>>>,
}

impl Watch {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            announced: AtomicBool::new(false),
            visible: Arc::new(AtomicU8::new(ON_STAGE)),
            keyframe: Arc::new(AtomicBool::new(false)),
            pip: Arc::new(Mutex::new(None)),
        }
    }
}

struct Gate {
    on: bool,
    waiting: bool,
}

impl Gate {
    fn new(on: bool) -> Self {
        Self { on, waiting: false }
    }

    fn set(&mut self, on: bool) -> bool {
        let rising = on && !self.on;
        if rising {
            self.waiting = true;
        }
        self.on = on;
        rising
    }

    fn pass(&mut self, key: bool) -> bool {
        if !self.on {
            return false;
        }
        if self.waiting && key {
            self.waiting = false;
        }
        !self.waiting
    }
}

fn stage_on(place: u8, minimized: bool) -> bool {
    place & ON_STAGE != 0 && !minimized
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

#[cfg(windows)]
impl Streams {
    fn preview_outputs(&self) -> Option<(bool, bool, bool)> {
        let preview = self.self_preview.lock().unwrap();
        let preview = preview.as_ref()?;
        let place = preview.visible.load(Ordering::Relaxed);
        let stage = stage_on(place, self.minimized.load(Ordering::Relaxed));
        let pip = place & IN_PIP != 0 && preview.pip.lock().unwrap().is_some();
        let key = (stage || pip) && preview.keyframe.swap(false, Ordering::Relaxed);
        Some((stage, pip, key))
    }

    fn preview_send(&self, encoded: &[u8], stage: bool, pip: bool) -> Option<(String, u64)> {
        let mut preview = self.self_preview.lock().unwrap();
        let current = preview.as_ref()?;
        if pip {
            let mut channel = current.pip.lock().unwrap();
            if channel.as_ref().is_some_and(|c| c.send(InvokeResponseBody::Raw(encoded.to_vec())).is_err()) {
                *channel = None;
            }
        }
        if stage && current.video.send(InvokeResponseBody::Raw(encoded.to_vec())).is_err() {
            return preview.take().map(|dead| (dead.user, dead.id));
        }
        None
    }
}

#[cfg(windows)]
fn bitrate(_width: u32, height: u32, fps: u32, quality: u8) -> u32 {
    let smooth = fps >= 60;
    let full = match height {
        h if h <= 360 => if smooth { 2_000 } else { 1_200 },
        h if h <= 480 => if smooth { 3_500 } else { 2_200 },
        h if h <= 720 => if smooth { 7_000 } else { 4_500 },
        h if h <= 1080 => if smooth { 12_000 } else { 8_000 },
        _ => if smooth { 18_000 } else { 12_000 },
    };
    let share = match quality {
        1 => 35,
        2 => 100,
        _ => 65,
    };
    (full * share / 100).clamp(500, 12_000)
}

#[cfg(all(test, windows))]
mod tests {
    use super::bitrate;

    #[test]
    fn every_choice_is_accepted_by_the_server() {
        for height in [360, 480, 720, 1080, 1440, 2160] {
            for fps in [15, 30, 60] {
                let [normal, low, high] = [0, 1, 2].map(|quality| bitrate(0, height, fps, quality));
                assert!(500 <= low && low <= normal && normal <= high && high <= 12_000, "{height}p{fps}: {low} {normal} {high}");
            }
        }
    }
}

#[cfg(target_os = "android")]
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

#[derive(Serialize, Clone)]
struct WatchEnded {
    user: String,
    error: Option<String>,
}
