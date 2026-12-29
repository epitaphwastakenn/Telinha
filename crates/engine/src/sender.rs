use anyhow::Result;
use crossbeam_channel::{Receiver, Sender, TrySendError, bounded};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering}};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use webrtc::{
    rtcp::{packet::Packet as RtcpPacket, receiver_report::ReceiverReport, transport_feedbacks::transport_layer_nack::TransportLayerNack},
    rtp::{codecs::h264::H264Payloader, packetizer::{Packetizer, new_packetizer}, sequence::new_random_sequencer},
    rtp_transceiver::rtp_codec::RTCRtpCodecCapability,
    track::track_local::{TrackLocalWriter, track_local_static_rtp::TrackLocalStaticRTP},
};

const packetBytes: usize = 1200;
const videoClock: u32 = 90_000;
const paceShare: u32 = 3;
const slowestPaceKbps: u32 = 6_000;
const paceSlack: Duration = Duration::from_millis(1);
const firstKbps: f32 = 3_500.;
const reportPatience: Duration = Duration::from_secs(5);
const probeAfter: f32 = 45.;

pub fn h264_track(id: &str) -> Arc<TrackLocalStaticRTP> {
    Arc::new(TrackLocalStaticRTP::new(RTCRtpCodecCapability { mime_type: "video/H264".into(), clock_rate: videoClock, ..Default::default() }, id.into(), "sealscreen".into()))
}

pub struct RtpClock {
    epoch: Option<Instant>,
    ticks: u64,
}

impl RtpClock {
    fn new() -> Self {
        Self { epoch: None, ticks: 0 }
    }

    fn step(&mut self, at: Instant) -> u32 {
        let Some(epoch) = self.epoch else {
            self.epoch = Some(at);
            return 0;
        };
        let ticks = (at.saturating_duration_since(epoch).as_nanos() * videoClock as u128 / 1_000_000_000) as u64;
        let ticks = ticks.max(self.ticks + videoClock as u64 / 1000);
        let step = ticks - self.ticks;
        self.ticks = ticks;
        step as u32
    }
}

struct Picture {
    data: Vec<u8>,
    at: Instant,
}

pub struct VideoSender {
    tx: Option<Sender<Picture>>,
    thread: Option<std::thread::JoinHandle<()>>,
    closing: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
    kbps: Arc<AtomicU32>,
    traffic: Arc<Traffic>,
}

#[derive(Default)]
pub struct Traffic {
    bytes: AtomicU64,
    packets: AtomicU64,
}

impl Drop for VideoSender {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::Relaxed);
        self.tx = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl VideoSender {
    pub fn start(runtime: tokio::runtime::Handle, track: Arc<TrackLocalStaticRTP>, capacity: usize, kbps: u32) -> Self {
        let (tx, rx) = bounded(capacity);
        let mut sender = Self { tx: Some(tx), thread: None, closing: Arc::default(), error: Arc::default(), kbps: Arc::new(AtomicU32::new(kbps)), traffic: Arc::default() };
        let line = Line { error: sender.error.clone(), kbps: sender.kbps.clone(), traffic: sender.traffic.clone(), closing: sender.closing.clone() };
        sender.thread = std::thread::Builder::new().name("sealscreen-pacer".into()).spawn(move || line.pace(runtime, track, rx)).ok();
        sender
    }

    pub fn traffic(&self) -> Arc<Traffic> {
        self.traffic.clone()
    }

    pub fn set_kbps(&self, kbps: u32) {
        self.kbps.store(kbps, Ordering::Relaxed);
    }

    pub fn try_send(&self, data: Vec<u8>, at: Instant) -> bool {
        self.tx.as_ref().is_some_and(|tx| tx.try_send(Picture { data, at }).is_ok())
    }

    pub fn send(&self, data: Vec<u8>, at: Instant) -> Result<()> {
        let Some(tx) = &self.tx else { anyhow::bail!("trilha de vídeo encerrada") };
        if let Some(error) = self.error.lock().unwrap().clone() {
            let _ = tx.try_send(Picture { data, at });
            return Err(anyhow::anyhow!(error));
        }
        match tx.try_send(Picture { data, at }) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(picture)) => tx.send(picture).map_err(|_| anyhow::anyhow!("trilha de vídeo encerrada")),
            Err(TrySendError::Disconnected(_)) => anyhow::bail!("trilha de vídeo encerrada"),
        }
    }
}

struct Line {
    error: Arc<Mutex<Option<String>>>,
    kbps: Arc<AtomicU32>,
    traffic: Arc<Traffic>,
    closing: Arc<AtomicBool>,
}

impl Line {
    fn pace(self, runtime: tokio::runtime::Handle, track: Arc<TrackLocalStaticRTP>, rx: Receiver<Picture>) {
        #[cfg(windows)]
        crate::priority::raise_thread();
        let mut packetizer = new_packetizer(packetBytes, 0, 0, Box::new(H264Payloader::default()), Box::new(new_random_sequencer()), videoClock);
        let mut clock = RtpClock::new();
        let mut due = Instant::now();
        while let Ok(picture) = rx.recv() {
            packetizer.skip_samples(clock.step(picture.at));
            let mut failed = None;
            let packets = packetizer.packetize(&picture.data.into(), 0).unwrap_or_else(|error| {
                failed = Some(error.to_string());
                Vec::new()
            });
            for packet in packets {
                if self.closing.load(Ordering::Relaxed) {
                    return;
                }
                let rate = (self.kbps.load(Ordering::Relaxed) * paceShare).max(slowestPaceKbps) as u64 * (1 + rx.len() as u64);
                let now = Instant::now();
                if due > now + paceSlack {
                    std::thread::sleep(due - now);
                }
                let size = packet.payload.len() as u64 + 40;
                due = due.max(now.checked_sub(paceSlack).unwrap_or(now)) + Duration::from_nanos(size * 8 * 1_000_000 / rate);
                self.traffic.bytes.fetch_add(size, Ordering::Relaxed);
                self.traffic.packets.fetch_add(1, Ordering::Relaxed);
                if let Err(refused) = runtime.block_on(track.write_rtp(&packet)) {
                    failed = Some(refused.to_string());
                }
            }
            *self.error.lock().unwrap() = failed;
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Window {
    lost: f32,
    rtt: Option<f32>,
    sent_kbps: f32,
}

#[derive(Default)]
struct Heard {
    lost: f32,
    reported: Option<Instant>,
    rtt: Option<f32>,
    missing: HashSet<u16>,
}

struct Judge {
    ceiling: f32,
    allowed: f32,
    calm_rtt: Option<f32>,
    knee: Option<f32>,
    blind: f32,
    quiet: f32,
    noise: f32,
    blamed: Option<f32>,
}

impl Judge {
    fn new(ceiling: u32) -> Self {
        Self { ceiling: ceiling as f32, allowed: (ceiling as f32 * 0.6).min(firstKbps), calm_rtt: None, knee: None, blind: 0., quiet: 0., noise: 0., blamed: None }
    }

    fn set_ceiling(&mut self, ceiling: u32) {
        self.ceiling = ceiling as f32;
        self.allowed = self.allowed.min(self.ceiling);
    }

    fn queue(&mut self, rtt: Option<f32>, seconds: f32) -> f32 {
        let Some(rtt) = rtt else { return 0. };
        let calm = self.calm_rtt.unwrap_or(rtt);
        self.calm_rtt = Some(if rtt < calm { rtt } else { calm + (rtt - calm) * 0.01 * seconds });
        (rtt - calm).max(0.)
    }

    fn own_loss(&mut self, lost: f32) -> f32 {
        self.noise = if lost < self.noise * 1.3 { self.noise * 0.9 + lost * 0.1 } else { self.noise };
        if self.blind == 0.
            && let Some(before) = self.blamed.take()
            && lost > before * 0.6
        {
            (self.noise, self.knee) = (self.noise.max(lost), None);
        }
        (lost - self.noise).max(0.)
    }

    fn lower(&mut self, to: f32, knee: f32, blind: f32) {
        let floor = (self.ceiling * 0.1).max(400.).min(self.ceiling);
        self.allowed = to.max(floor).min(self.allowed);
        (self.knee, self.blind, self.quiet) = (Some(knee), blind, 0.);
    }

    fn climb(&self) -> f32 {
        match self.knee {
            None if self.noise > 0.02 => 1.1,
            None => 1.5,
            Some(knee) if self.allowed < knee * 0.85 => 1.2,
            Some(knee) if self.allowed < knee * 0.95 => 1.01,
            Some(_) if self.quiet < probeAfter => 1.,
            Some(knee) if self.allowed < knee * 1.4 => 1.04,
            Some(_) => 1.15,
        }
    }

    fn step(&mut self, window: Window, seconds: f32) -> u32 {
        self.blind = (self.blind - seconds).max(0.);
        self.quiet += seconds;
        let queue = self.queue(window.rtt, seconds);
        let lost = self.own_loss(window.lost);
        let busy = window.sent_kbps > self.allowed * 0.3;
        let arrived = window.sent_kbps * (1. - window.lost);
        if self.blind == 0. && busy && (lost > 0.15 || queue > 0.3) {
            self.blamed = (queue < 0.05).then_some(window.lost);
            self.lower(arrived * 0.85, arrived, 3.);
        } else if self.blind == 0. && busy && (lost > 0.04 || queue > 0.12) {
            self.blamed = (queue < 0.05).then_some(window.lost);
            self.lower(if queue > 0.12 { self.allowed * 0.9 } else { arrived.min(self.allowed * 0.95) }, arrived.min(self.allowed), 2.);
        } else if self.blind == 0. && lost < 0.03 {
            self.allowed *= self.climb().powf(seconds);
        }
        self.allowed = self.allowed.min(self.ceiling);
        self.allowed as u32
    }
}

pub struct Uplink {
    heard: Mutex<Heard>,
    judge: Mutex<(Judge, Instant, u64, u64)>,
    traffic: Arc<Traffic>,
}

impl Uplink {
    pub fn new(ceiling: u32, traffic: Arc<Traffic>) -> Arc<Self> {
        Arc::new(Self { heard: Mutex::default(), judge: Mutex::new((Judge::new(ceiling), Instant::now(), 0, 0)), traffic })
    }

    pub fn hear(&self, packet: &(dyn RtcpPacket + Send + Sync)) {
        let any = packet.as_any();
        if let Some(report) = any.downcast_ref::<ReceiverReport>() {
            let mut heard = self.heard.lock().unwrap();
            heard.reported = Some(Instant::now());
            for block in &report.reports {
                heard.lost = heard.lost.max(block.fraction_lost as f32 / 256.);
                if block.last_sender_report != 0 {
                    heard.rtt = round_trip(ntp_now(), block.last_sender_report, block.delay).or(heard.rtt);
                }
            }
        } else if let Some(nack) = any.downcast_ref::<TransportLayerNack>() {
            let missing: Vec<u16> = nack.nacks.iter().flat_map(|pair| pair.into_iter()).collect();
            self.heard.lock().unwrap().missing.extend(missing);
        }
    }

    pub fn set_ceiling(&self, kbps: u32) {
        self.judge.lock().unwrap().0.set_ceiling(kbps);
    }

    pub fn allowed(&self) -> u32 {
        let mut judge = self.judge.lock().unwrap();
        let seconds = judge.1.elapsed().as_secs_f32();
        if seconds < 1. {
            return judge.0.allowed as u32;
        }
        let (bytes, packets) = (self.traffic.bytes.load(Ordering::Relaxed), self.traffic.packets.load(Ordering::Relaxed));
        let (sent_bytes, sent_packets) = (bytes - judge.2, packets - judge.3);
        let heard = {
            let mut heard = self.heard.lock().unwrap();
            let reported = heard.reported;
            std::mem::replace(&mut *heard, Heard { reported, ..Default::default() })
        };
        let silent = heard.reported.is_none_or(|at| at.elapsed() > reportPatience);
        let missing = if silent && sent_packets > 20 { (heard.missing.len() as f32 / sent_packets as f32).min(0.4) } else { 0. };
        let window = Window { lost: heard.lost.max(missing), rtt: heard.rtt, sent_kbps: sent_bytes as f32 * 8. / 1000. / seconds };
        (judge.1, judge.2, judge.3) = (Instant::now(), bytes, packets);
        judge.0.step(window, seconds.min(3.))
    }
}

fn ntp_now() -> u32 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let seconds = now.as_secs().wrapping_add(2_208_988_800);
    let fraction = ((now.subsec_nanos() as u64) << 32) / 1_000_000_000;
    (((seconds << 32) | fraction) >> 16) as u32
}

fn round_trip(now: u32, sent: u32, held: u32) -> Option<f32> {
    let units = now.wrapping_sub(sent).wrapping_sub(held);
    (units < 10 << 16).then(|| units as f32 / 65_536.)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(lost: f32, rtt: f32, sent_kbps: f32) -> Window {
        Window { lost, rtt: Some(rtt), sent_kbps }
    }

    #[test]
    fn the_clock_follows_real_time_even_when_pictures_are_late() {
        let mut clock = RtpClock::new();
        let start = Instant::now();
        clock.step(start);
        let total: u64 = [16u64, 50, 66, 70, 1070].iter().map(|ms| clock.step(start + Duration::from_millis(*ms)) as u64).sum();
        assert_eq!(total, 1070 * 90);
    }

    #[test]
    fn the_clock_never_goes_back() {
        let mut clock = RtpClock::new();
        let start = Instant::now();
        clock.step(start + Duration::from_millis(100));
        assert_eq!(clock.step(start), 90);
        assert_eq!(clock.step(start + Duration::from_millis(100)), 90);
        assert_eq!(clock.step(start + Duration::from_millis(110)), 720);
    }

    #[test]
    fn a_clean_line_reaches_the_ceiling_in_a_few_seconds() {
        let mut judge = Judge::new(8_000);
        let seconds = (1..).find(|_| judge.step(window(0., 0.02, 5_000.), 1.) == 8_000).unwrap();
        assert!(seconds <= 4, "{seconds}");
    }

    fn on_a_line_of(line: f32, buffer: f32) -> Vec<f32> {
        let mut judge = Judge::new(8_000);
        let (mut waiting, mut seen) = (0f32, window(0., 0.03, 4_000.));
        (0..120)
            .map(|_| {
                let sent = judge.allowed;
                waiting = (waiting + (sent - line) / line).max(0.);
                let lost = ((waiting - buffer).max(0.) * line / sent).clamp(0., 1.);
                waiting = waiting.min(buffer);
                judge.step(std::mem::replace(&mut seen, window(lost, 0.03 + waiting, sent)), 1.);
                judge.allowed
            })
            .collect()
    }

    #[test]
    fn a_tight_line_is_used_well_without_being_flooded() {
        for buffer in [0.04, 0.2, 0.6] {
            let rates = on_a_line_of(3_000., buffer);
            let settled = &rates[15..];
            let mean = settled.iter().sum::<f32>() / settled.len() as f32;
            assert!((2_400. ..3_150.).contains(&mean), "fila de {buffer} s: média {mean}, {rates:?}");
            assert!(settled.iter().all(|rate| (1_500. ..3_700.).contains(rate)), "fila de {buffer} s: {rates:?}");
        }
    }

    #[test]
    fn loss_that_is_not_ours_does_not_sink_the_rate() {
        let mut judge = Judge::new(8_000);
        for _ in 0..60 {
            let sent = judge.allowed;
            judge.step(window(0.1, 0.03, sent), 1.);
        }
        assert!(judge.allowed >= 7_000., "{}", judge.allowed);
    }

    #[test]
    fn loss_on_a_still_screen_does_not_lower_the_rate() {
        let mut judge = Judge::new(8_000);
        for _ in 0..6 {
            judge.step(window(0., 0.03, 5_000.), 1.);
        }
        for _ in 0..30 {
            judge.step(window(0.2, 0.03, 60.), 1.);
        }
        assert_eq!(judge.allowed as u32, 8_000);
    }

    #[test]
    fn a_new_ceiling_is_respected_and_reached() {
        let mut judge = Judge::new(4_000);
        for _ in 0..5 {
            judge.step(window(0., 0.03, 3_000.), 1.);
        }
        judge.set_ceiling(12_000);
        for _ in 0..4 {
            judge.step(window(0., 0.03, 3_000.), 1.);
        }
        assert_eq!(judge.allowed as u32, 12_000);
        judge.set_ceiling(2_000);
        assert_eq!(judge.step(window(0., 0.03, 2_000.), 1.), 2_000);
    }

    #[test]
    fn round_trips_are_measured_from_the_reports() {
        assert_eq!(round_trip(10 << 16, 9 << 16, 1 << 15), Some(0.5));
        assert_eq!(round_trip(5, u32::MAX - 65_530, 0), Some(65_536. / 65_536.));
        assert_eq!(round_trip(0, 1 << 16, 0), None);
    }
}
