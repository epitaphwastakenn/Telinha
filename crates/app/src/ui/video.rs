//! Videos played inside link previews: the picture shown when it is due and the sound
//! on the default output, paused, sought and muted from the player's controls.
//!
//! Decoding (`sealscreen_engine::media`) runs ahead on its own thread; a second thread
//! keeps the clock, feeds the sound and hands each due picture to the window. That
//! thread sleeps until there is something to do (a picture or sound arrives, a control
//! changes, a picture falls due), so a paused or finished video costs nothing, and the
//! sound output stays closed while nothing plays.

use crate::{Message, MessageTx};
use crossbeam_channel::{Receiver, Sender, select};
use gpui::RenderImage;
use sealscreen_engine::media::{MediaControl, MediaEvent, decode};
use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub enum VideoEvent {
    Opened { width: u32, height: u32, duration: Option<Duration> },
    /// The picture to show now, and where in the video it is.
    Frame(Arc<RenderImage>, Duration),
    Ended,
    Failed(String),
}

struct Control {
    paused: AtomicBool,
    muted: AtomicBool,
    media: Arc<MediaControl>,
    /// Wakes the playing thread after a change above, so that it looks at the flags.
    wake: Sender<()>,
}

impl Control {
    fn nudge(&self) {
        // Full means a wake-up is pending already.
        let _ = self.wake.try_send(());
    }
}

/// The largest a preview shows a video, in points (`MEDIA_W` × `MEDIA_H` in embeds.rs).
const SHOWN: (f32, f32) = (400., 300.);
/// Pixels per point assumed when the window's scale factor is not known.
const SCALE: f32 = 2.;

/// A video playing (or paused) in a preview. Dropping it stops it.
pub struct VideoPlayer {
    pub frame: Option<Arc<RenderImage>>,
    pub size: Option<(u32, u32)>,
    pub position: Duration,
    pub duration: Option<Duration>,
    pub ended: bool,
    pub failed: Option<String>,
    /// Where its progress bar is, to seek where it is clicked.
    pub bar: crate::ui::motion::Probe,
    control: Arc<Control>,
}

impl VideoPlayer {
    /// Starts playing `url`, reporting to the window as `Message::Video(url, …)`.
    pub fn start(url: String, tx: MessageTx) -> Self {
        Self::start_scaled(url, tx, SCALE)
    }

    /// Like `start`, for a window that draws `scale` pixels per point: the decoder hands
    /// over pictures no larger than the preview can show (not the video's own size,
    /// which can be several times that).
    pub fn start_scaled(url: String, tx: MessageTx, scale: f32) -> Self {
        let (wake, woken) = crossbeam_channel::bounded(1);
        let control = Arc::new(Control {
            paused: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            media: MediaControl::new(),
            wake,
        });
        let scale = scale.max(1.);
        let max_size = ((SHOWN.0 * scale).ceil() as u32, (SHOWN.1 * scale).ceil() as u32);
        let player = control.clone();
        thread::spawn(move || run(url, tx, player, woken, max_size));
        Self {
            frame: None,
            size: None,
            position: Duration::ZERO,
            duration: None,
            ended: false,
            failed: None,
            bar: Default::default(),
            control,
        }
    }

    pub fn paused(&self) -> bool {
        self.control.paused.load(Ordering::Relaxed) || self.ended
    }

    /// Pauses, resumes, or plays again from the start once it ended.
    pub fn toggle(&mut self) {
        if self.ended {
            self.ended = false;
            self.control.paused.store(false, Ordering::Relaxed);
            self.control.media.seek(Duration::ZERO);
        } else {
            self.control.paused.fetch_xor(true, Ordering::Relaxed);
        }
        self.control.nudge();
    }

    pub fn muted(&self) -> bool {
        self.control.muted.load(Ordering::Relaxed)
    }

    pub fn toggle_mute(&self) {
        self.control.muted.fetch_xor(true, Ordering::Relaxed);
        self.control.nudge();
    }

    /// Jumps to `fraction` (0 to 1) of the video.
    pub fn seek(&mut self, fraction: f32) {
        let Some(duration) = self.duration else { return };
        let to = duration.mul_f32(fraction.clamp(0., 0.999));
        self.ended = false;
        self.position = to;
        self.control.media.seek(to);
    }

    /// Takes in what the playing thread reports. Returns the picture it replaces.
    pub fn update(&mut self, event: VideoEvent) -> Option<Arc<RenderImage>> {
        match event {
            VideoEvent::Opened { width, height, duration } => {
                self.size = Some((width, height));
                self.duration = duration;
                None
            }
            VideoEvent::Frame(frame, at) => {
                self.position = at;
                self.frame.replace(frame)
            }
            VideoEvent::Ended => {
                self.ended = true;
                if let Some(duration) = self.duration {
                    self.position = duration;
                }
                None
            }
            VideoEvent::Failed(error) => {
                self.failed = Some(error);
                None
            }
        }
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        self.control.media.stop();
        self.control.nudge();
    }
}

/// Media time that runs while playing and holds still while paused.
#[derive(Default)]
struct Clock {
    /// When it started counting and from where.
    origin: Option<(Instant, Duration)>,
    frozen: Option<Duration>,
}

impl Clock {
    fn started(&self) -> bool {
        self.origin.is_some() || self.frozen.is_some()
    }
    fn start(&mut self, at: Duration) {
        self.origin = Some((Instant::now(), at));
        self.frozen = None;
    }
    fn now(&self) -> Duration {
        match (self.frozen, self.origin) {
            (Some(frozen), _) => frozen,
            (None, Some((since, at))) => at + since.elapsed(),
            (None, None) => Duration::ZERO,
        }
    }
    fn run(&mut self, running: bool) {
        match (running, self.frozen) {
            (false, None) if self.origin.is_some() => self.frozen = Some(self.now()),
            (true, Some(frozen)) => self.start(frozen),
            _ => {}
        }
    }
    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Pictures and sound kept ahead of the clock.
const AHEAD: usize = 6;
/// How often a full sound queue is looked at while it plays out (to top it up before it
/// runs dry, and to see it end): a packet lasts about 20 ms.
const SOUND_POLL: Duration = Duration::from_millis(20);
/// How long the output stays open after the last sound ended: the device may still be
/// playing the end of it, and closing cuts that off.
const SOUND_TAIL: Duration = Duration::from_millis(300);

/// The sound output. Opening one starts a system audio thread that wakes up every few
/// milliseconds for as long as it lives, even to play silence.
struct Speaker {
    // The sink first: it plays on the stream.
    sink: rodio::Sink,
    _stream: rodio::OutputStream,
}

impl Speaker {
    fn open() -> Option<Self> {
        let (stream, handle) = rodio::OutputStream::try_default().ok()?;
        let sink = rodio::Sink::try_new(&handle).ok()?;
        Some(Self { sink, _stream: stream })
    }
}

/// The sound of a video: what waits to be played and the output playing it, which is
/// open only while there is something to play.
#[derive(Default)]
struct Sound {
    /// Sample rate and channels; `None` for a video without sound.
    format: Option<(u32, u16)>,
    speaker: Option<Speaker>,
    /// What was given to the speaker and has not finished playing (the first packet may
    /// be half played), kept to feed an output opened again after a pause.
    queued: VecDeque<(Duration, Vec<f32>)>,
    /// When the speaker ran out of sound, if it did.
    idle_since: Option<Instant>,
    /// No output could be opened: the video plays without sound.
    failed: bool,
}

impl Sound {
    /// Forgets the packets the speaker has played (it knows how many are left).
    fn trim(&mut self) {
        if let Some(speaker) = &self.speaker {
            while self.queued.len() > speaker.sink.len() {
                self.queued.pop_front();
            }
        }
    }

    /// Packets waiting to be played; `usize::MAX` when there is no sound to wait for, so
    /// that the pictures alone decide how much is decoded ahead.
    fn ahead(&mut self) -> usize {
        self.trim();
        if self.format.is_none() || self.failed { usize::MAX } else { self.queued.len() }
    }

    /// The speaker has something to play.
    fn playing(&self) -> bool {
        self.speaker.as_ref().is_some_and(|speaker| !speaker.sink.empty())
    }

    /// Nothing is left to play.
    fn done(&mut self) -> bool {
        self.trim();
        self.queued.is_empty()
    }

    /// How long until an idle speaker is closed.
    fn tail(&self) -> Option<Duration> {
        self.idle_since.map(|since| SOUND_TAIL.saturating_sub(since.elapsed()))
    }

    fn close(&mut self) {
        self.trim();
        self.speaker = None;
        self.idle_since = None;
    }

    /// Opens the speaker and gives it what is queued, from `position` on.
    fn open(&mut self, position: Duration) {
        let Some((rate, channels)) = self.format else { return };
        let Some(speaker) = Speaker::open() else {
            self.failed = true;
            return;
        };
        for (at, samples) in &self.queued {
            // What the clock has passed was played before the output closed.
            let skip = (position.saturating_sub(*at).as_secs_f64() * rate as f64) as usize * channels as usize;
            if let Some(rest) = samples.get(skip..).filter(|rest| !rest.is_empty()) {
                speaker.sink.append(rodio::buffer::SamplesBuffer::new(channels, rate, rest));
            }
        }
        self.speaker = Some(speaker);
        self.idle_since = None;
    }

    /// Plays or holds the sound as asked. The output is closed while paused (what was
    /// queued waits) and opened again on resume, and closed once it has been idle a while.
    fn sync(&mut self, paused: bool, muted: bool, position: Duration) {
        if paused {
            self.close();
        } else if self.speaker.is_none() && !self.queued.is_empty() && !self.failed {
            self.open(position);
        }
        self.trim();
        let Some(speaker) = &self.speaker else { return };
        // Clearing the sink (on a seek) pauses it.
        speaker.sink.play();
        speaker.sink.set_volume(if muted { 0. } else { 1. });
        if !speaker.sink.empty() {
            self.idle_since = None;
        } else if self.idle_since.get_or_insert_with(Instant::now).elapsed() >= SOUND_TAIL {
            self.close();
        }
    }

    /// Queues a packet, opening the output if it is needed to play it. Returns whether it
    /// will be heard (not for a video without sound, or when no output opens).
    fn push(&mut self, at: Duration, samples: Vec<f32>, paused: bool, position: Duration) -> bool {
        let Some((rate, channels)) = self.format else { return false };
        if !paused && self.speaker.is_none() && !self.failed {
            self.open(position);
        }
        if self.failed {
            return false;
        }
        if let Some(speaker) = &self.speaker {
            speaker.sink.append(rodio::buffer::SamplesBuffer::new(channels, rate, samples.clone()));
        }
        self.queued.push_back((at, samples));
        true
    }

    /// Drops everything queued (after a seek).
    fn clear(&mut self) {
        self.queued.clear();
        if let Some(speaker) = &self.speaker {
            speaker.sink.clear();
        }
    }
}

fn run(url: String, tx: MessageTx, control: Arc<Control>, woken: Receiver<()>, max_size: (u32, u32)) {
    let (sender, events) = crossbeam_channel::bounded::<MediaEvent>(AHEAD + 2);
    {
        let (url, media, tx) = (url.clone(), control.media.clone(), tx.clone());
        thread::spawn(move || {
            if let Err(error) = decode(&url, sender, media, max_size) {
                let _ = tx.send(Message::Video(url, VideoEvent::Failed(format!("{error:#}"))));
            }
        });
    }
    let report = |event: VideoEvent| tx.send(Message::Video(url.clone(), event)).is_ok();
    let mut sound = Sound::default();
    let mut frames: VecDeque<(Duration, u32, u32, Vec<u8>)> = VecDeque::new();
    let mut clock = Clock::default();
    // After a seek, what comes before the spot asked for (from the keyframe before it).
    let mut floor = Duration::ZERO;
    let (mut decoded_all, mut ended) = (false, false);
    // Waited on instead of `events` while nothing is wanted from it.
    let unwanted = crossbeam_channel::never::<MediaEvent>();
    while !control.media.stopped() {
        let paused = control.paused.load(Ordering::Relaxed);
        // The clock stops before the sound (which takes a moment to close) and starts
        // after it (which takes a moment to open), so that the two stay together.
        if paused {
            clock.run(false);
        }
        sound.sync(paused, control.muted.load(Ordering::Relaxed), clock.now());
        if !paused {
            clock.run(true);
        }
        // Once everything is decoded the decoder has something to say only after a seek.
        let receiving = decoded_all || frames.len() < AHEAD || sound.ahead() < AHEAD;
        // Sleeps until something can change what is shown or played: the decoder has
        // something, a control changed, or the next picture falls due (the clock holds
        // still while paused, so then nothing does).
        let mut wait = Duration::MAX;
        if !paused {
            if let Some((at, ..)) = frames.front() {
                wait = at.saturating_sub(clock.now());
            }
            if !receiving && sound.playing() {
                wait = wait.min(SOUND_POLL);
            }
        }
        if let Some(tail) = sound.tail() {
            wait = wait.min(tail);
        }
        let event = select! {
            recv(if receiving { &events } else { &unwanted }) -> event => match event {
                Ok(event) => Some(event),
                Err(_) => break,
            },
            recv(woken) -> _ => None,
            default(wait) => None,
        };
        match event {
            Some(MediaEvent::Opened { width, height, audio, duration }) => {
                sound.format = audio;
                if !report(VideoEvent::Opened { width, height, duration }) {
                    break;
                }
            }
            Some(MediaEvent::Frame { bgra, width, height, at }) => frames.push_back((at, width, height, bgra)),
            Some(MediaEvent::Audio { samples, at }) => {
                if at >= floor && sound.push(at, samples, paused, clock.now()) && !clock.started() {
                    clock.start(at);
                }
            }
            Some(MediaEvent::Seeked(at)) => {
                frames.clear();
                sound.clear();
                clock.reset();
                floor = at;
                (decoded_all, ended) = (false, false);
            }
            Some(MediaEvent::Ended) => decoded_all = true,
            None => {}
        }
        if !clock.started()
            && let Some((at, ..)) = frames.front()
        {
            clock.start((*at).max(floor));
        }
        let now = clock.now();
        let mut due = None;
        while frames.front().is_some_and(|(at, ..)| *at <= now) {
            due = frames.pop_front();
        }
        if let Some((at, width, height, bgra)) = due
            && let Some(buffer) = image::RgbaImage::from_raw(width, height, bgra)
        {
            // Already BGRA, as GPUI wants it.
            let frame = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
            if !report(VideoEvent::Frame(frame, at.max(floor))) {
                break;
            }
        }
        if decoded_all && frames.is_empty() && sound.done() && !ended {
            ended = true;
            if !report(VideoEvent::Ended) {
                break;
            }
        }
    }
    control.media.stop();
}

/// `0:07`, `1:23:45`.
pub fn clock_text(time: Duration) -> String {
    let seconds = time.as_secs();
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_holds_still_while_paused() {
        let mut clock = Clock::default();
        assert!(!clock.started());
        clock.start(Duration::from_secs(5));
        clock.run(false);
        let frozen = clock.now();
        thread::sleep(Duration::from_millis(20));
        assert_eq!(clock.now(), frozen);
        clock.run(true);
        assert!(clock.now() >= frozen);
        clock.reset();
        assert!(!clock.started());
    }

    #[test]
    fn sound_waits_without_an_output_while_paused() {
        let mut sound = Sound::default();
        // No sound track: the pictures alone set how much is decoded ahead.
        assert_eq!(sound.ahead(), usize::MAX);
        assert!(!sound.push(Duration::ZERO, vec![0.; 4], true, Duration::ZERO));
        sound.format = Some((48_000, 2));
        assert!(sound.push(Duration::ZERO, vec![0.; 4], true, Duration::ZERO));
        assert!(sound.push(Duration::from_millis(20), vec![0.; 4], true, Duration::ZERO));
        sound.sync(true, false, Duration::ZERO);
        assert!(sound.speaker.is_none());
        assert_eq!((sound.ahead(), sound.done()), (2, false));
        sound.clear();
        assert_eq!((sound.ahead(), sound.done()), (0, true));
    }

    #[test]
    fn times_read_like_a_player() {
        assert_eq!(clock_text(Duration::from_secs(7)), "0:07");
        assert_eq!(clock_text(Duration::from_secs(83)), "1:23");
        assert_eq!(clock_text(Duration::from_secs(5025)), "1:23:45");
    }
}
