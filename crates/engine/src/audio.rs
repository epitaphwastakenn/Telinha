use anyhow::Result;
use crossbeam_channel::TrySendError;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::time::{Duration, Instant};
use wasapi::{
    AudioCaptureClient, AudioClient, DeviceEnumerator, Direction, Handle, SampleType, SessionState, StreamMode, WaveFormat,
};

const AUDIO_FRAME_BYTES: usize = 960 * 2 * 4;

/// Keeps real-time audio threads ahead of the video capture/encode work.
pub fn boost_thread_priority() {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
    };
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
    }
}

#[derive(Clone, Debug)]
pub struct AudioApplication {
    pub name: String,
    pub process_ids: Vec<u32>,
    pub playing: bool,
}

struct Activated(AudioClient);

unsafe impl Send for Activated {}

struct Loopback {
    client: AudioClient,
    capture: AudioCaptureClient,
    _event: Handle,
    bytes: Vec<u8>,
}

unsafe impl Send for Loopback {}

impl Loopback {
    fn open(process_id: u32) -> Result<Self> {
        let (tx, rx) = crossbeam_channel::bounded(1);
        std::thread::spawn(move || {
            let _ = wasapi::initialize_mta();
            let _ = tx.send(AudioClient::new_application_loopback_client(process_id, true).map(Activated).map_err(|e| e.to_string()));
        });
        let Activated(mut client) = rx.recv_timeout(Duration::from_secs(3)).map_err(|_| anyhow::anyhow!("áudio por processo não respondeu"))?.map_err(anyhow::Error::msg)?;
        let format = WaveFormat::new(32, 32, &SampleType::Float, 48000, 2, None);
        client.initialize_client(&format, &Direction::Capture, &StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 5_000_000 })?;
        let event = client.set_get_eventhandle()?;
        let capture = client.get_audiocaptureclient()?;
        client.start_stream()?;
        Ok(Self { client, capture, _event: event, bytes: Vec::new() })
    }

    fn drain(&mut self, queue: &mut VecDeque<f32>) -> Result<()> {
        loop {
            let waiting = self.capture.get_next_packet_size()?.unwrap_or(0) as usize * 8;
            if waiting == 0 {
                return Ok(());
            }
            if self.bytes.len() < waiting {
                self.bytes.resize(waiting, 0);
            }
            let (frames, info) = self.capture.read_from_device(&mut self.bytes)?;
            if frames == 0 {
                return Ok(());
            }
            if info.flags.silent {
                queue.extend(std::iter::repeat_n(0f32, frames as usize * 2));
            } else {
                queue.extend(self.bytes[..frames as usize * 8].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
            }
        }
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        let _ = self.client.stop_stream();
    }
}

pub fn list_audio_applications() -> Result<Vec<AudioApplication>> {
    // Names and parents only: a full refresh (CPU, memory, disks) takes seconds.
    let system = sysinfo::System::new_with_specifics(
        sysinfo::RefreshKind::nothing().with_processes(sysinfo::ProcessRefreshKind::nothing()),
    );
    let mut apps: BTreeMap<String, AudioApplication> = BTreeMap::new();
    let self_pid = std::process::id();

    let mut add = |pid: u32, playing: bool, audio_session: bool| {
        if pid == 0 || pid == self_pid || is_own_web_view(&system, pid) {
            return;
        }
        let Some((root_pid, process)) = application_root(&system, pid) else {
            return;
        };
        let name = std::path::Path::new(process.name())
            .file_stem()
            .unwrap_or(process.name())
            .to_string_lossy()
            .into_owned();
        let app = apps.entry(name.clone()).or_insert(AudioApplication {
            name,
            process_ids: Vec::new(),
            playing: false,
        });
        let capture_pid = if audio_session { pid } else { root_pid };
        if audio_session && capture_pid != root_pid {
            app.process_ids.retain(|candidate| *candidate != root_pid);
        }
        if !app.process_ids.contains(&capture_pid) {
            app.process_ids.push(capture_pid);
        }
        app.playing |= playing;
    };

    if let Ok(windows) = windows_capture::window::Window::enumerate() {
        for window in windows {
            if window.title().map(|t| t.trim().is_empty()).unwrap_or(true) {
                continue;
            }
            if let Ok(pid) = window.process_id() {
                add(pid, false, false);
            }
        }
    }

    let _ = wasapi::initialize_mta();
    if let Ok(sessions) = DeviceEnumerator::new()
        .and_then(|e| e.get_default_device(&Direction::Render))
        .and_then(|d| d.get_iaudiosessionmanager())
        .and_then(|m| m.get_audiosessionenumerator())
    {
        if let Ok(count) = sessions.get_count() {
            for index in 0..count {
                let Ok(session) = sessions.get_session(index) else {
                    continue;
                };
                let playing = session.get_state().ok() == Some(SessionState::Active);
                if let Ok(pid) = session.get_process_id() {
                    add(pid, playing, true);
                }
            }
        }
    }

    Ok(apps.into_values().collect())
}

fn application_root(system: &sysinfo::System, process_id: u32) -> Option<(u32, &sysinfo::Process)> {
    let mut pid = sysinfo::Pid::from_u32(process_id);
    let mut process = system.process(pid)?;
    while let Some(parent_pid) = process.parent() {
        let Some(parent) = system.process(parent_pid) else {
            break;
        };
        if parent.name() != process.name() {
            break;
        }
        pid = parent_pid;
        process = parent;
    }
    Some((pid.as_u32(), process))
}

/// Applications never included in "computer audio" mode (SealScreen itself is always excluded).
pub const BLOCKED_APPS: &[&str] = &["SealScreen", "Telinha", "Discord"];

/// Dynamic audio capture mode for an active screen-share session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioShareTarget {
    /// Shared audio disabled (mixer keeps a steady silent 20 ms clock).
    Muted,
    /// Every playing desktop app except `BLOCKED_APPS` and Telinha's own WebView2 tree.
    Desktop,
    /// Specific process trees.
    Processes(Vec<u32>),
}

/// Live-reconfigurable screen-share audio capture handle.
pub struct ScreenShareAudio {
    target_tx: crossbeam_channel::Sender<AudioShareTarget>,
    muted: std::sync::Arc<std::sync::atomic::AtomicBool>,
    handle: std::thread::JoinHandle<()>,
}

impl ScreenShareAudio {
    pub fn start(
        initial: AudioShareTarget,
        initially_muted: bool,
        tx: crossbeam_channel::Sender<Vec<u8>>,
    ) -> Result<Self> {
        let (target_tx, target_rx) = crossbeam_channel::unbounded();
        let muted = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(initially_muted));
        let handle = start_live_mix(initial, target_rx, muted.clone(), tx)?;
        Ok(Self {
            target_tx,
            muted,
            handle,
        })
    }

    pub fn set_target(&self, target: AudioShareTarget) {
        let _ = self.target_tx.send(target);
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn join(self) {
        drop(self.target_tx);
        let _ = self.handle.join();
    }
}

/// Refreshes names and parents only, which the process snapshot carries anyway: the
/// plain `refresh_processes` also reads memory, CPU, disk usage, executable and tasks
/// of every process, none of which is looked at here.
fn refresh_process_names(system: &mut sysinfo::System) {
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing(),
    );
}

fn audio_session_pids() -> Vec<u32> {
    let _ = wasapi::initialize_mta();
    let Ok(sessions) = DeviceEnumerator::new()
        .and_then(|e| e.get_default_device(&Direction::Render))
        .and_then(|d| d.get_iaudiosessionmanager())
        .and_then(|m| m.get_audiosessionenumerator())
    else {
        return Vec::new();
    };
    let mut pids = Vec::new();
    for index in 0..sessions.get_count().unwrap_or(0) {
        if let Some(pid) = sessions.get_session(index).ok().and_then(|s| s.get_process_id().ok())
            && !pids.contains(&pid)
        {
            pids.push(pid);
        }
    }
    pids
}

fn desktop_candidates(system: &sysinfo::System, sessions: &[u32]) -> Vec<u32> {
    let mut pids = Vec::new();
    for &pid in sessions {
        let Some((_, root)) = application_root(system, pid) else {
            continue;
        };
        let name = root.name().to_string_lossy();
        let name = name.strip_suffix(".exe").unwrap_or(&name);
        let blocked = pid == 0
            || pid == std::process::id()
            || is_own_web_view(system, pid)
            || BLOCKED_APPS
                .iter()
                .any(|app| app.eq_ignore_ascii_case(name));
        if !blocked && !pids.contains(&pid) {
            pids.push(pid);
        }
    }
    pids
}

/// Hosts whose process tree contains nearly every app (and Telinha itself); capturing
/// one would duplicate everything and echo the viewers' audio back to the group.
const SHELL_PROCESSES: &[&str] = &[
    "explorer",
    "svchost",
    "sihost",
    "RuntimeBroker",
    "ShellExperienceHost",
    "StartMenuExperienceHost",
    "SearchHost",
    "ApplicationFrameHost",
];

fn process_name(system: &sysinfo::System, pid: u32) -> String {
    system
        .process(sysinfo::Pid::from_u32(pid))
        .map(|p| {
            let name = p.name().to_string_lossy();
            name.strip_suffix(".exe").unwrap_or(&name).to_string()
        })
        .unwrap_or_default()
}

/// True when `ancestor` appears anywhere in `pid`'s parent chain.
fn descends_from(system: &sysinfo::System, pid: u32, ancestor: u32) -> bool {
    let mut current = system
        .process(sysinfo::Pid::from_u32(pid))
        .and_then(|p| p.parent());
    for _ in 0..64 {
        let Some(parent) = current else { return false };
        if parent.as_u32() == ancestor {
            return true;
        }
        current = system.process(parent).and_then(|p| p.parent());
    }
    false
}

/// The app's own sounds (the Telinha port plays its interface sounds inside the WebView2
/// child processes, `msedgewebview2.exe`, which are its descendants): they belong to the
/// app like `std::process::id()` does, never to the sources the stream can take. Other
/// programs' WebView2 processes are not descendants, and neither is anything else the app
/// started (a browser opened from a link).
fn is_own_web_view(system: &sysinfo::System, pid: u32) -> bool {
    let own = std::process::id();
    pid == own
        || (process_name(system, pid).eq_ignore_ascii_case("msedgewebview2") && descends_from(system, pid, own))
}

/// Process-loopback capture always includes the whole process tree, so two selected
/// processes where one descends from the other would be heard twice (a Steam game
/// under steam.exe, a browser helper under the browser). Keeps the innermost
/// processes only, and never a tree that contains Telinha or a blocked app.
fn select_sources(system: &sysinfo::System, candidates: Vec<u32>) -> Vec<u32> {
    let protected: Vec<u32> = system
        .processes()
        .keys()
        .map(|pid| pid.as_u32())
        .filter(|&pid| {
            is_own_web_view(system, pid)
                || BLOCKED_APPS
                    .iter()
                    .any(|app| app.eq_ignore_ascii_case(&process_name(system, pid)))
        })
        .collect();
    let mut selected: Vec<u32> = Vec::new();
    for &pid in &candidates {
        let shell = SHELL_PROCESSES
            .iter()
            .any(|host| host.eq_ignore_ascii_case(&process_name(system, pid)));
        let has_selected_child = candidates
            .iter()
            .any(|&other| other != pid && descends_from(system, other, pid));
        let contains_protected = protected
            .iter()
            .any(|&other| other != pid && descends_from(system, other, pid));
        if !shell
            && !has_selected_child
            && !contains_protected
            && !protected.contains(&pid)
            && !selected.contains(&pid)
        {
            selected.push(pid);
        }
    }
    selected
}

enum SourceChange {
    Add(Source),
    Remove(u32),
}

/// Interleaved stereo samples in one 20 ms Opus frame.
const FRAME_SAMPLES: usize = 960 * 2;
/// Samples buffered per source before it joins the mix (40 ms of jitter headroom).
const PRIME_SAMPLES: usize = FRAME_SAMPLES * 2;
/// Above this a source is running ahead of the mixer clock and gets trimmed.
const MAX_QUEUED_SAMPLES: usize = FRAME_SAMPLES * 6;
/// Stereo frames used to crossfade over any discontinuity (3 ms).
const DECLICK_FRAMES: usize = 144;

/// One process loopback feeding the mixer.
struct Source {
    pid: u32,
    retiring: bool,
    feed: Box<dyn FnMut(&mut VecDeque<f32>) -> bool + Send>,
    queue: VecDeque<f32>,
    primed: bool,
    /// Last sample pair this source contributed; gaps fade from here instead of stepping.
    last: [f32; 2],
    declick: bool,
}

impl Source {
    fn new(pid: u32, feed: impl FnMut(&mut VecDeque<f32>) -> bool + Send + 'static) -> Self {
        Self { pid, retiring: false, feed: Box::new(feed), queue: VecDeque::new(), primed: false, last: [0., 0.], declick: false }
    }

    /// Drains what the capture has. Returns false once the capture is gone.
    fn pull(&mut self) -> bool {
        (self.feed)(&mut self.queue)
    }

    fn advance(&mut self, mix: &mut [f32]) -> bool {
        if self.retiring {
            self.fade_out(mix, 0);
            return false;
        }
        let alive = self.pull();
        self.mix_into(mix);
        alive || !self.queue.is_empty() || self.last != [0., 0.]
    }

    /// Adds this source's next 20 ms to `mix`, smoothing every discontinuity.
    fn mix_into(&mut self, mix: &mut [f32]) {
        if self.queue.len() > MAX_QUEUED_SAMPLES {
            // Clock drift or a burst: drop the oldest audio and crossfade over the cut.
            let excess = self.queue.len() - PRIME_SAMPLES;
            self.queue.drain(..excess - excess % 2);
            self.declick = true;
        }
        if !self.primed {
            if self.queue.len() < PRIME_SAMPLES {
                self.fade_out(mix, 0);
                return;
            }
            self.primed = true;
            self.declick = true;
        }
        let available = self.queue.len().min(FRAME_SAMPLES) & !1;
        let start = self.last;
        for (i, slot) in mix.iter_mut().take(available).enumerate() {
            let sample = self.queue.pop_front().unwrap_or(0.);
            let frame = i / 2;
            let value = if self.declick && frame < DECLICK_FRAMES {
                let w = frame as f32 / DECLICK_FRAMES as f32;
                start[i % 2] * (1. - w) + sample * w
            } else {
                sample
            };
            *slot += value;
            self.last[i % 2] = value;
        }
        self.declick = false;
        if available < FRAME_SAMPLES {
            // Underrun: decay to silence, then wait to re-prime.
            self.fade_out(mix, available);
            self.primed = false;
        }
    }

    fn fade_out(&mut self, mix: &mut [f32], from: usize) {
        if self.last == [0., 0.] {
            return;
        }
        for (i, slot) in mix.iter_mut().skip(from).enumerate() {
            let w = 1. - ((i / 2) as f32 / DECLICK_FRAMES as f32).min(1.);
            *slot += self.last[(from + i) % 2] * w;
        }
        self.last = [0., 0.];
    }
}

fn open_source(pid: u32) -> Result<Source> {
    let mut capture = Loopback::open(pid)?;
    Ok(Source::new(pid, move |queue| capture.drain(queue).is_ok()))
}

/// Gentle limiter: transparent below 0.9, then rounds peaks off instead of
/// hard-clipping when several apps play loudly at once.
pub(crate) fn soft_clip(x: f32) -> f32 {
    const KNEE: f32 = 0.9;
    let magnitude = x.abs();
    if magnitude <= KNEE {
        x
    } else {
        x.signum() * (KNEE + (1. - KNEE) * ((magnitude - KNEE) / (1. - KNEE)).tanh())
    }
}

/// 20 ms mixer clock on a high-resolution waitable timer. The default Windows
/// sleep granularity (~15.6 ms) made ticks bunch up and starve the sources.
struct Ticker {
    timer: Option<windows::Win32::Foundation::HANDLE>,
    next: Instant,
}

impl Ticker {
    fn new() -> Self {
        use windows::Win32::System::Threading::{
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, TIMER_ALL_ACCESS,
        };
        let timer = unsafe {
            CreateWaitableTimerExW(
                None,
                windows::core::PCWSTR::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
        }
        .ok();
        Self {
            timer,
            next: Instant::now(),
        }
    }

    fn wait(&mut self, step: Duration) {
        use windows::Win32::System::Threading::{SetWaitableTimer, WaitForSingleObject};
        self.next += step;
        let now = Instant::now();
        if self.next + Duration::from_millis(100) < now {
            // Fell far behind (system stall): resynchronize instead of bursting.
            self.next = now;
            return;
        }
        let remaining = self.next.saturating_duration_since(now);
        if remaining.is_zero() {
            return;
        }
        match self.timer {
            Some(timer) => unsafe {
                let due = -((remaining.as_nanos() / 100) as i64);
                if SetWaitableTimer(timer, &due, 0, None, None, false).is_ok() {
                    WaitForSingleObject(timer, 1_000);
                } else {
                    std::thread::sleep(remaining);
                }
            },
            None => std::thread::sleep(remaining),
        }
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        if let Some(timer) = self.timer {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(timer);
            }
        }
    }
}

fn start_live_mix(
    initial: AudioShareTarget,
    target_rx: crossbeam_channel::Receiver<AudioShareTarget>,
    muted: std::sync::Arc<std::sync::atomic::AtomicBool>,
    tx: crossbeam_channel::Sender<Vec<u8>>,
) -> Result<std::thread::JoinHandle<()>> {
    let (source_tx, source_rx) = crossbeam_channel::unbounded::<SourceChange>();
    let (retired_tx, retired_rx) = crossbeam_channel::unbounded::<Source>();
    std::thread::spawn(move || {
        let _ = wasapi::initialize_mta();
        let mut system = sysinfo::System::new();
        let mut target = initial;
        let mut open: Vec<u32> = Vec::new();
        let mut last_target: Option<AudioShareTarget> = None;
        let mut known_pids: HashSet<u32> = HashSet::new();
        let mut last_sessions: Vec<u32> = Vec::new();
        let mut selected: Vec<u32> = Vec::new();
        loop {
            while let Ok(next) = target_rx.try_recv() {
                target = next;
            }
            let changed = last_target.as_ref() != Some(&target);
            if changed {
                last_target = Some(target.clone());
            }
            let desired = match &target {
                AudioShareTarget::Muted => Vec::new(),
                AudioShareTarget::Desktop => {
                    let sessions = audio_session_pids();
                    known_pids.retain(|pid| sessions.contains(pid));
                    let fresh = sessions.iter().any(|pid| !known_pids.contains(pid));
                    if changed || fresh {
                        refresh_process_names(&mut system);
                        known_pids.extend(sessions.iter().copied());
                    }
                    if changed || fresh || sessions != last_sessions {
                        selected = select_sources(&system, desktop_candidates(&system, &sessions));
                        last_sessions = sessions;
                    }
                    selected.clone()
                }
                AudioShareTarget::Processes(pids) => {
                    if changed || !selected.iter().all(|pid| open.contains(pid)) {
                        refresh_process_names(&mut system);
                        selected = select_sources(&system, pids.clone());
                    }
                    selected.clone()
                }
            };
            if !matches!(target, AudioShareTarget::Desktop) {
                last_sessions.clear();
                known_pids.clear();
            }
            for pid in open.iter().filter(|pid| !desired.contains(pid)) {
                let _ = source_tx.send(SourceChange::Remove(*pid));
            }
            open.retain(|pid| desired.contains(pid));
            for pid in desired {
                if !open.contains(&pid)
                    && let Ok(source) = open_source(pid)
                {
                    open.push(pid);
                    let _ = source_tx.send(SourceChange::Add(source));
                }
            }
            let refresh = Instant::now() + Duration::from_secs(2);
            loop {
                crossbeam_channel::select! {
                    recv(retired_rx) -> source => match source {
                        Ok(source) => drop(source),
                        Err(_) => return,
                    },
                    recv(target_rx) -> msg => {
                        match msg {
                            Ok(next) => target = next,
                            Err(_) => {
                                drop(source_tx);
                                retired_rx.iter().for_each(drop);
                                return;
                            }
                        }
                        break;
                    },
                    default(refresh.saturating_duration_since(Instant::now())) => break,
                }
            }
        }
    });

    Ok(std::thread::spawn(move || {
        boost_thread_priority();
        let _ = wasapi::initialize_mta();
        let mut sources: Vec<Source> = Vec::new();
        let mut ticker = Ticker::new();
        let mut mix = vec![0.0f32; FRAME_SAMPLES];
        let mut gain = if muted.load(std::sync::atomic::Ordering::Relaxed) { 0.0f32 } else { 1.0f32 };
        loop {
            mix.fill(0.);
            for change in source_rx.try_iter() {
                match change {
                    SourceChange::Add(source) => sources.push(source),
                    SourceChange::Remove(pid) => {
                        for source in sources.iter_mut().filter(|s| s.pid == pid) {
                            source.retiring = true;
                        }
                    }
                }
            }
            for gone in sources.extract_if(.., |source| !source.advance(&mut mix)) {
                let _ = retired_tx.send(gone);
            }
            let target_gain = if muted.load(std::sync::atomic::Ordering::Relaxed) { 0.0f32 } else { 1.0f32 };
            let mut chunk = Vec::with_capacity(AUDIO_FRAME_BYTES);
            for (i, sample) in mix.iter().enumerate() {
                let step = ((i / 2) as f32 / DECLICK_FRAMES as f32).min(1.0);
                let g = gain + (target_gain - gain) * step;
                chunk.extend_from_slice(&soft_clip(*sample * g).to_le_bytes());
            }
            gain = target_gain;
            if !push(&tx, chunk) {
                break;
            }
            ticker.wait(Duration::from_millis(10));
            for source in &mut sources {
                source.pull();
            }
            ticker.wait(Duration::from_millis(10));
        }
        for source in sources {
            let _ = retired_tx.send(source);
        }
    }))
}

fn push(tx: &crossbeam_channel::Sender<Vec<u8>>, chunk: Vec<u8>) -> bool {
    match tx.try_send(chunk) {
        Ok(()) | Err(TrySendError::Full(_)) => true,
        Err(TrySendError::Disconnected(_)) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds a 440 Hz sine in irregular bursts and returns the mixer output.
    fn run(bursts: &[usize]) -> Vec<f32> {
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut source = Source::new(1, move |queue| {
            rx.try_iter().for_each(|samples: Vec<f32>| queue.extend(samples));
            true
        });
        let mut phase = 0usize;
        let mut output = Vec::new();
        for &frames in bursts {
            let mut chunk = Vec::new();
            for _ in 0..frames * 960 {
                let value = (phase as f32 * 440. * std::f32::consts::TAU / 48_000.).sin() * 0.5;
                phase += 1;
                chunk.extend([value, value]);
            }
            tx.send(chunk).unwrap();
            source.pull();
            let mut mix = vec![0.; FRAME_SAMPLES];
            source.mix_into(&mut mix);
            output.extend(mix);
        }
        output
    }

    /// Largest jump between consecutive left-channel samples.
    fn max_step(samples: &[f32]) -> f32 {
        samples
            .chunks_exact(2)
            .map(|s| s[0])
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0., f32::max)
    }

    // A 0.5-amplitude 440 Hz sine moves at most ~0.029 per sample.
    const SMOOTH: f32 = 0.05;

    #[test]
    fn steady_input_is_continuous() {
        assert!(max_step(&run(&[1; 100])) < SMOOTH);
    }

    #[test]
    fn jittery_delivery_does_not_click() {
        let bursts: Vec<usize> = (0..200).map(|i| [0, 2, 1, 0, 3, 0, 1, 1][i % 8]).collect();
        let output = run(&bursts);
        assert!(max_step(&output) < SMOOTH, "step {}", max_step(&output));
    }

    #[test]
    fn underrun_and_overflow_fade_instead_of_stepping() {
        // Long silence (underrun), then a flood that must be trimmed.
        let mut bursts = vec![1; 20];
        bursts.extend([0; 10]);
        bursts.extend([10, 0, 0, 1, 1, 1]);
        let output = run(&bursts);
        assert!(max_step(&output) < SMOOTH, "step {}", max_step(&output));
    }

    #[test]
    fn draining_twice_per_tick_sounds_the_same() {
        let tone: Vec<f32> = (0..960 * 60).flat_map(|i| [(i as f32 * 440. * std::f32::consts::TAU / 48_000.).sin() * 0.5; 2]).collect();
        let mixed = |pulls: usize| {
            let (tx, rx) = crossbeam_channel::unbounded::<Vec<f32>>();
            let mut source = Source::new(1, move |queue| {
                rx.try_iter().for_each(|samples| queue.extend(samples));
                true
            });
            let mut output = Vec::new();
            for tick in tone.chunks(FRAME_SAMPLES) {
                for half in tick.chunks(FRAME_SAMPLES / 2) {
                    tx.send(half.to_vec()).unwrap();
                    if pulls == 2 {
                        source.pull();
                    }
                }
                let mut mix = vec![0.; FRAME_SAMPLES];
                assert!(source.advance(&mut mix));
                output.extend(mix);
            }
            output
        };
        assert_eq!(mixed(1), mixed(2));
        assert!(max_step(&mixed(2)) < SMOOTH);
    }

    #[test]
    fn an_ended_source_plays_what_is_left_and_leaves_without_a_click() {
        let mut feed = Some((0..960 * 5).flat_map(|i| [(i as f32 * 440. * std::f32::consts::TAU / 48_000.).sin() * 0.5; 2]).collect::<Vec<f32>>());
        let mut source = Source::new(1, move |queue| feed.take().map(|samples| queue.extend(samples)).is_some());
        let mut output = Vec::new();
        for tick in 0..6 {
            let mut mix = vec![0.; FRAME_SAMPLES];
            assert_eq!(source.advance(&mut mix), tick < 5, "tick {tick}");
            output.extend(mix);
        }
        assert!(max_step(&output) < SMOOTH, "step {}", max_step(&output));
        assert!(output[..FRAME_SAMPLES * 4].iter().any(|s| s.abs() > 0.4));
    }

    #[test]
    fn nested_processes_are_captured_once() {
        // cargo (ancestor of this test) and a child we spawn: capturing cargo's tree
        // would include both this process and the child, so only the child is kept.
        let mut child = std::process::Command::new("cmd")
            .args(["/c", "ping", "-n", "3", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let mut system = sysinfo::System::new();
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let me = sysinfo::Pid::from_u32(std::process::id());
        let parent = system.process(me).and_then(|p| p.parent()).unwrap().as_u32();
        let selected = select_sources(&system, vec![parent, child.id(), std::process::id()]);
        let _ = child.kill();
        assert_eq!(selected, vec![child.id()]);
    }

    #[test]
    fn own_web_view_is_not_a_source() {
        // This test is not msedgewebview2, but the name is what tells a web view apart
        // from any other child of the app.
        let mut system = sysinfo::System::new();
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        assert!(is_own_web_view(&system, std::process::id()));
        let parent = system
            .process(sysinfo::Pid::from_u32(std::process::id()))
            .and_then(|p| p.parent())
            .unwrap()
            .as_u32();
        assert!(!is_own_web_view(&system, parent));
    }

    #[test]
    fn soft_clip_is_transparent_then_bounded() {
        assert_eq!(soft_clip(0.5), 0.5);
        assert_eq!(soft_clip(-0.9), -0.9);
        assert!(soft_clip(3.0) <= 1.0 && soft_clip(3.0) > 0.95);
        assert!(soft_clip(-3.0) >= -1.0);
    }
}
