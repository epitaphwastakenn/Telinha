use super::*;
use sealscreen_engine::{
    audio::ScreenShareAudio,
    capture::{CaptureSession, VideoFrame},
    codec::{Encoded, EncoderSpec, H264Encoder, RateGuard, Tier},
    layers::LowEncoder,
    priority,
    realtime::{LowSpec, Publisher},
};
use rejoin::{Line, Rejoin};
use share::ShareEvent;

const quietRefreshes: u32 = 5;
const failureWindow: Duration = Duration::from_secs(30);
const slowestSoftwareGap: Duration = Duration::from_micros(31_000);
const stillEvery: Duration = Duration::from_secs(5);
const sendPatience: Duration = Duration::from_secs(4);
const activateEvery: Duration = Duration::from_millis(1_500);
const leavePatience: Duration = Duration::from_secs(60);

type Shots = crossbeam_channel::Receiver<VideoFrame>;
type Shot = Arc<VideoFrame>;

struct LowLane {
    tx: Sender<Shot>,
    thread: thread::JoinHandle<()>,
}

impl LowLane {
    fn start(publisher: Arc<Publisher>, spec: LowSpec, source_fps: u32, from: Tier) -> Self {
        let (tx, rx) = bounded::<Shot>(1);
        let thread = thread::spawn(move || {
            priority::raise_thread();
            if let Err(error) = Self::run(&publisher, spec, source_fps, from, rx) {
                stream_log(&format!("camada leve desligada: {error:#}"));
            }
        });
        Self { tx, thread }
    }

    fn run(publisher: &Publisher, spec: LowSpec, source_fps: u32, from: Tier, rx: crossbeam_channel::Receiver<Shot>) -> anyhow::Result<()> {
        let mut encoder: Option<LowEncoder> = None;
        let mut last: Option<Shot> = None;
        let mut calm = 0u32;
        let mut encoded_at = Instant::now();
        loop {
            let fresh = match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(frame) => Some(frame),
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => None,
                Err(_) => return Ok(()),
            };
            let quiet = fresh.is_none();
            if let (Some(new), Some(old)) = (&fresh, &last)
                && new.d3d_device() != old.d3d_device()
            {
                encoder = None;
            }
            last = fresh.or(last);
            let Some(frame) = &last else { continue };
            let wanted = publisher.wants_low_keyframe();
            calm = if quiet && !wanted { calm.saturating_add(1) } else { 0 };
            if quiet && !wanted && encoded_at.elapsed() < stillEvery && encoder.as_ref().is_some_and(|encoder| calm > quietRefreshes || encoder.settled()) {
                continue;
            }
            encoded_at = Instant::now();
            if encoder.is_none() {
                let opened = LowEncoder::new(spec, source_fps, frame, from)?;
                stream_log(&format!("camada leve {}x{}@{}: {}", spec.width, spec.height, spec.fps, opened.describe()));
                encoder = Some(opened);
            }
            let Some(encoder) = encoder.as_mut() else { continue };
            if wanted {
                encoder.force_keyframe();
            }
            for unit in if quiet { encoder.refresh(frame, Instant::now())? } else { encoder.encode(frame, frame.captured_at)? } {
                if !publisher.send_low_h264(unit.data, unit.at) {
                    encoder.force_keyframe();
                }
            }
        }
    }
}

pub(super) struct Live {
    app: AppHandle,
    api: sealscreen_cloud::Api,
    group: String,
    shared: Arc<Streams>,
    publisher: Arc<Publisher>,
    current: Arc<Mutex<Arc<Publisher>>>,
    rejoin: Option<Rejoin>,
    stream: StreamInfo,
    monitor: isize,
    quality: u8,
    capture: Option<CaptureSession>,
    frames: Shots,
    last: Option<Shot>,
    encoder: Option<H264Encoder>,
    tier: Tier,
    kbps: u32,
    guard: RateGuard,
    mute: u32,
    failed_at: Option<Instant>,
    low: Option<LowLane>,
    stage_gate: Gate,
    pip_gate: Gate,
    activated: bool,
    was_live: bool,
    asked_at: Option<Instant>,
    send_failing: Option<Instant>,
    calm: u32,
    encoded_at: Option<Instant>,
    work: Duration,
    windows: u32,
    counted: u32,
}

impl Live {
    #[allow(clippy::too_many_arguments)]
    pub fn new(app: AppHandle, api: sealscreen_cloud::Api, group: String, shared: Arc<Streams>, current: Arc<Mutex<Arc<Publisher>>>, stream: StreamInfo, (monitor, quality): (isize, u8), (capture, frames, last): (CaptureSession, Shots, Option<Shot>)) -> Self {
        let publisher = current.lock().unwrap().clone();
        let kbps = publisher.allowed_kbps();
        Self {
            app,
            api,
            group,
            shared,
            publisher,
            current,
            rejoin: None,
            stream,
            monitor,
            quality,
            capture: Some(capture),
            frames,
            last,
            encoder: None,
            tier: Tier::Gpu,
            kbps,
            guard: RateGuard::new(kbps),
            mute: 0,
            failed_at: None,
            low: None,
            stage_gate: Gate::new(false),
            pip_gate: Gate::new(false),
            activated: false,
            was_live: false,
            asked_at: None,
            send_failing: None,
            calm: 0,
            encoded_at: None,
            work: Duration::ZERO,
            windows: 0,
            counted: 0,
        }
    }

    pub fn went_live(&self) -> bool {
        self.was_live
    }

    pub fn leave(&self) {
        if self.rejoin.is_none() {
            let Err(error) = self.publisher.stop() else { return };
            stream_log(&format!("não avisou o fim da transmissão, insistindo: {error:#}"));
        }
        let (publisher, shared, since) = (self.publisher.clone(), self.shared.clone(), Instant::now());
        let ours = shared.share_stop.lock().unwrap().clone();
        thread::spawn(move || {
            while since.elapsed() < leavePatience {
                let sharing_again = shared.share_stop.lock().unwrap().as_ref().is_some_and(|stop| ours.as_ref().is_none_or(|ours| !ours.same_channel(stop)));
                if sharing_again || publisher.stop().is_ok() {
                    return;
                }
                thread::sleep(Duration::from_secs(3));
            }
        });
    }

    pub fn close(&mut self) -> anyhow::Result<()> {
        self.encoder = None;
        self.last = None;
        if let Some(LowLane { tx, thread }) = self.low.take() {
            drop(tx);
            let _ = thread.join();
        }
        self.capture.take().map_or(Ok(()), CaptureSession::stop)
    }

    pub fn run(&mut self, stop: &crossbeam_channel::Receiver<()>, ctrl: &crossbeam_channel::Receiver<ShareControl>, audio: &ScreenShareAudio) -> anyhow::Result<()> {
        priority::raise_thread();
        let mut warm = self.last.is_some();
        loop {
            if self.frames.is_empty() && ctrl.is_empty() && stop.is_empty() && self.collect()? {
                continue;
            }
            let fresh = if std::mem::take(&mut warm) {
                self.last.clone()
            } else {
                crossbeam_channel::select! {
                    recv(stop) -> _ => return Ok(()),
                    recv(ctrl) -> command => {
                        if let Ok(command) = command {
                            self.obey(command, ctrl, audio);
                        }
                        continue;
                    }
                    recv(self.frames) -> frame => match frame {
                        Ok(frame) => Some(Arc::new(frame)),
                        Err(_) => {
                            self.restart_capture()?;
                            continue;
                        }
                    },
                    default(Duration::from_millis(100)) => None,
                }
            };
            self.mend()?;
            self.follow_network();
            self.show(fresh)?;
        }
    }

    fn mend(&mut self) -> anyhow::Result<()> {
        let broken = self.send_failing.is_some_and(|since| since.elapsed() > sendPatience);
        if self.rejoin.is_none() && !broken && !self.publisher.lost() {
            return Ok(());
        }
        let (api, group, low) = (self.api.clone(), self.group.clone(), self.stream.low.is_some());
        let EncoderSpec { width, height, fps, .. } = self.spec();
        let (kbps, spec) = (self.stream.bitrate_kbps, low.then(|| LowSpec::of(width, height, fps)));
        let connect = move || Publisher::connect(api, &group, width, height, fps, kbps, true, spec);
        match Rejoin::step(&mut self.rejoin, &self.publisher, broken, connect)? {
            Line::Dropped if self.was_live => {
                let _ = self.app.emit("share", ShareEvent::Reconnecting);
            }
            Line::Recovered => {
                self.send_failing = None;
                if let Some(encoder) = self.encoder.as_mut() {
                    encoder.force_keyframe();
                }
                if self.activated {
                    let _ = self.app.emit("share", ShareEvent::Started { stream: self.stream.clone() });
                }
            }
            Line::Fresh(fresh) => self.adopt(*fresh),
            Line::Steady | Line::Dropped | Line::Down => {}
        }
        Ok(())
    }

    fn adopt(&mut self, fresh: Publisher) {
        let old = std::mem::replace(&mut self.publisher, Arc::new(fresh));
        *self.current.lock().unwrap() = self.publisher.clone();
        thread::spawn(move || old.retire());
        self.stream.session_id = self.publisher.session_id.clone();
        self.stream.video_track = self.publisher.video_track.clone();
        self.stream.audio_track = self.publisher.audio_track.clone();
        self.stream.low = self.publisher.low.clone();
        self.publisher.set_bitrate(self.stream.bitrate_kbps);
        (self.low, self.activated, self.asked_at, self.send_failing) = (None, false, None, None);
        if let Some(encoder) = self.encoder.as_mut() {
            encoder.force_keyframe();
        }
    }

    fn activate(&mut self) -> anyhow::Result<()> {
        if self.asked_at.is_some_and(|at| at.elapsed() < activateEvery) {
            return Ok(());
        }
        self.asked_at = Some(Instant::now());
        match self.api.activate_publisher(&self.group, &self.stream) {
            Ok(()) => {
                let _ = self.app.emit("share", ShareEvent::Started { stream: self.stream.clone() });
                (self.activated, self.was_live) = (true, true);
                Ok(())
            }
            Err(error) if self.was_live && !rejoin::refused(&error) => {
                stream_log(&format!("o servidor não respondeu, tentando de novo: {error:#}"));
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    fn collect(&mut self) -> anyhow::Result<bool> {
        let Some(encoder) = self.encoder.as_mut().filter(|encoder| encoder.pending()) else { return Ok(false) };
        match encoder.poll() {
            Ok(units) if units.is_empty() => thread::sleep(Duration::from_millis(1)),
            Ok(units) => self.deliver(units)?,
            Err(error) => self.encoder_failed(&error)?,
        }
        Ok(true)
    }

    fn spec(&self) -> EncoderSpec {
        EncoderSpec { width: self.stream.width, height: self.stream.height, fps: self.stream.fps, kbps: self.kbps }
    }

    fn follow_network(&mut self) {
        let allowed = self.publisher.allowed_kbps();
        if allowed.abs_diff(self.kbps) * 33 > self.kbps || allowed != self.kbps && allowed == self.stream.bitrate_kbps {
            self.kbps = allowed;
            self.guard.set_limit(allowed);
            if let Some(encoder) = self.encoder.as_mut() {
                encoder.set_bitrate(allowed);
            }
        }
    }

    fn show(&mut self, fresh: Option<Shot>) -> anyhow::Result<()> {
        let quiet = fresh.is_none();
        self.last = fresh.or(self.last.take());
        let Some(frame) = self.last.clone() else { return Ok(()) };
        self.feed_low(&frame, quiet);
        let (stage, pip, key) = self.shared.preview_outputs().unwrap_or_default();
        let rising = self.stage_gate.set(stage) | self.pip_gate.set(pip);
        let wanted = self.publisher.wants_keyframe() || key || rising;
        self.calm = if quiet && !wanted { self.calm.saturating_add(1) } else { 0 };
        let activating = !self.activated && self.publisher.ready_to_activate();
        let unsettled = self.encoder.as_ref().is_none_or(|encoder| self.calm <= quietRefreshes && !encoder.settled());
        let recent = self.encoded_at.is_none_or(|at| at.elapsed() < stillEvery);
        if quiet && !wanted && !activating && !unsettled && recent || !quiet && !wanted && self.too_soon(frame.captured_at) {
            return Ok(());
        }
        if self.encoder.is_none() {
            self.open_encoder(&frame)?;
        }
        let Some(encoder) = self.encoder.as_mut() else { return Ok(()) };
        if wanted {
            encoder.force_keyframe();
        }
        let at = if quiet { Instant::now() } else { frame.captured_at };
        let begin = Instant::now();
        let encoded = encoder.encode_frame(&frame, at);
        self.work = (self.work * 15 + begin.elapsed()) / 16;
        self.encoded_at = Some(at);
        self.counted += 1;
        match encoded {
            Ok(units) => {
                self.watch_rate(&units)?;
                self.deliver(units)
            }
            Err(error) => {
                if quiet {
                    self.last = None;
                }
                self.encoder_failed(&error)
            }
        }
    }

    fn too_soon(&self, at: Instant) -> bool {
        let Some(encoder) = self.encoder.as_ref().filter(|encoder| encoder.tier() >= Tier::System) else { return false };
        let gap = Duration::from_secs_f64(1. / self.stream.fps.max(1) as f64);
        let heavy = encoder.tier() == Tier::Cpu || self.work > gap.mul_f32(0.6);
        heavy && self.encoded_at.is_some_and(|last| at.saturating_duration_since(last) < slowestSoftwareGap)
    }

    fn feed_low(&mut self, frame: &Shot, quiet: bool) {
        let Some(low) = self.stream.low.as_ref().filter(|_| !quiet) else { return };
        let spec = LowSpec { width: low.width, height: low.height, fps: low.fps, bitrate_kbps: low.bitrate_kbps };
        let (publisher, fps, tier) = (&self.publisher, self.stream.fps, self.tier);
        if self.encoder.is_none() && self.low.is_none() {
            return;
        }
        let lane = self.low.get_or_insert_with(|| LowLane::start(publisher.clone(), spec, fps, tier));
        let _ = lane.tx.try_send(frame.clone());
    }

    fn open_encoder(&mut self, frame: &VideoFrame) -> anyhow::Result<()> {
        let spec = self.spec();
        let mut encoder = H264Encoder::open(spec, frame.d3d_device().as_ref(), self.tier).context("falha ao iniciar encoder H.264")?;
        for reason in &encoder.skipped {
            stream_log(&format!("encoder pulado, {reason}"));
        }
        stream_log(&format!("encoder {}x{}@{}, {} de {} kbps: {}", spec.width, spec.height, spec.fps, spec.kbps, self.stream.bitrate_kbps, encoder.describe()));
        self.tier = encoder.tier();
        if self.tier >= Tier::System { priority::restore_thread() } else { priority::raise_thread() }
        encoder.force_keyframe();
        self.encoder = Some(encoder);
        self.guard = RateGuard::new(self.kbps);
        self.work = Duration::ZERO;
        self.mute = 0;
        Ok(())
    }

    fn encoder_failed(&mut self, error: &anyhow::Error) -> anyhow::Result<()> {
        let again = self.failed_at.replace(Instant::now()).is_some_and(|at| at.elapsed() < failureWindow);
        let name = self.encoder.take().map(|encoder| encoder.describe()).unwrap_or_default();
        stream_log(&format!("{name} falhou{}: {error:#}", if again { " de novo" } else { "" }));
        if again {
            anyhow::ensure!(self.tier != Tier::Cpu, "falha ao iniciar encoder H.264: {error:#}");
            self.tier = self.tier.after();
        }
        Ok(())
    }

    fn watch_rate(&mut self, units: &[Encoded]) -> anyhow::Result<()> {
        let rate = self.guard.observe(units.iter().map(|unit| unit.data.len()).sum());
        self.mute = if units.is_empty() { self.mute + 1 } else { 0 };
        let Some(encoder) = &self.encoder else { return Ok(()) };
        if encoder.is_hardware() && self.mute > self.stream.fps * 2 {
            return self.encoder_failed(&anyhow::anyhow!("{} quadros sem imagem", self.mute));
        }
        let Some(bps) = rate else { return Ok(()) };
        if self.guard.tripped() && encoder.tier() != Tier::Cpu {
            return self.encoder_failed(&anyhow::anyhow!("gerou {:.1} Mbps com limite de {} kbps", bps / 1e6, self.kbps));
        }
        self.windows += 1;
        if self.windows % 15 == 1 {
            stream_log(&format!("enviando {:.2} Mbps de {:.2}, {} quadros em 2 s, encode {:.1} ms ({})", bps / 1e6, self.kbps as f64 / 1e3, self.counted, self.work.as_secs_f64() * 1e3, encoder.describe()));
        }
        self.counted = 0;
        Ok(())
    }

    fn deliver(&mut self, units: Vec<Encoded>) -> anyhow::Result<()> {
        for unit in units {
            let (stage, pip) = (self.stage_gate.pass(unit.key), self.pip_gate.pass(unit.key));
            if (stage || pip)
                && let Some((user, id)) = self.shared.preview_send(&unit.data, stage, pip)
                && self.shared.finished(&user, id)
            {
                let _ = self.app.emit("watch", WatchEnded { user, error: None });
            }
            match self.publisher.send_h264(unit.data, unit.at) {
                Ok(()) => {
                    self.send_failing = None;
                    if !self.activated && self.publisher.ready_to_activate() {
                        self.activate()?;
                    }
                }
                Err(_) => {
                    self.send_failing.get_or_insert_with(Instant::now);
                }
            }
        }
        Ok(())
    }

    fn restart_capture(&mut self) -> anyhow::Result<()> {
        self.encoder = None;
        self.last = None;
        let size = (self.stream.width, self.stream.height);
        let mut restarted = capture::start_pipeline(self.monitor, self.stream.fps, size);
        for _ in 0..4 {
            if restarted.is_ok() {
                break;
            }
            thread::sleep(Duration::from_millis(500));
            restarted = capture::start_pipeline(self.monitor, self.stream.fps, size);
        }
        let (capture, frames) = restarted.context("captura de tela interrompida")?;
        (self.capture, self.frames) = (Some(capture), frames);
        Ok(())
    }

    fn announce(&mut self) {
        self.stream.bitrate_kbps = bitrate(self.stream.width, self.stream.height, self.stream.fps, self.quality);
        self.publisher.set_bitrate(self.stream.bitrate_kbps);
        self.kbps = self.publisher.allowed_kbps();
        self.encoder = None;
        if self.activated {
            let _ = self.app.emit("share", ShareEvent::Started { stream: self.stream.clone() });
            let (api, group, stream) = (self.api.clone(), self.group.clone(), self.stream.clone());
            thread::spawn(move || {
                let _ = api.activate_publisher(&group, &stream);
            });
        }
    }

    fn obey(&mut self, command: ShareControl, ctrl: &crossbeam_channel::Receiver<ShareControl>, audio: &ScreenShareAudio) {
        let (mut quality, mut video) = (self.quality, None);
        for command in std::iter::once(command).chain(ctrl.try_iter()) {
            match command {
                ShareControl::SetMuted(muted) => audio.set_muted(muted),
                ShareControl::ReconfigureAudio(target) => audio.set_target(target),
                ShareControl::SetQuality(level) => quality = level,
                ShareControl::ReconfigureVideo { monitor, width, height, fps } => video = Some((monitor, width, height, fps)),
            }
        }
        let mut changed = quality != self.quality;
        self.quality = quality;
        if let Some((monitor, width, height, fps)) = video
            && (monitor, width, height, fps) != (self.monitor, self.stream.width, self.stream.height, self.stream.fps)
            && let Ok((capture, frames)) = capture::start_pipeline(monitor, fps, (width, height))
        {
            if let Some(old) = self.capture.replace(capture) {
                let _ = old.stop();
            }
            (self.frames, self.monitor, self.last) = (frames, monitor, None);
            (self.stream.width, self.stream.height, self.stream.fps) = (width, height, fps);
            (self.low, self.tier) = (None, Tier::Gpu);
            if let Some(low) = self.stream.low.as_mut() {
                let spec = LowSpec::of(width, height, fps);
                (low.width, low.height, low.fps, low.bitrate_kbps) = (spec.width, spec.height, spec.fps, spec.bitrate_kbps);
            }
            changed = true;
        }
        if changed {
            self.announce();
        }
    }
}
