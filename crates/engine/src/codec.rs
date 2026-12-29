use crate::capture::VideoFrame;
use crate::mf::MfEncoder;
use anyhow::Result;
use openh264::{
    OpenH264API,
    decoder::{Decoder, DecoderConfig, Flush},
    encoder::{
        BitRate, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, RateControlMode, UsageType,
    },
    formats::{BgraSliceU8, YUVBuffer, YUVSource},
};
use std::time::Instant;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D};
use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_FULL, MFStartup};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

/// Seconds between scheduled keyframes. Viewers joining or losing packets ask for one
/// right away (PLI), so the periodic ones only need to be rare: every full picture of
/// a screen costs as much as dozens of normal frames.
pub const keyframeSeconds: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EncoderSpec {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub kbps: u32,
}

pub struct Encoded {
    pub data: Vec<u8>,
    pub at: Instant,
    pub key: bool,
}

fn bgra_to_nv12(bgra: &[u8], width: usize, height: usize, nv12: &mut [u8]) {
    let (y_plane, uv_plane) = nv12.split_at_mut(width * height);
    for y in (0..height).step_by(2) {
        for x in 0..width {
            let i0 = (y * width + x) * 4;
            let (b0, g0, r0) = (bgra[i0] as u32, bgra[i0 + 1] as u32, bgra[i0 + 2] as u32);
            y_plane[y * width + x] =
                ((66 * r0 + 129 * g0 + 25 * b0 + 128) >> 8).min(219) as u8 + 16;
            let i1 = i0 + width * 4;
            let (b1, g1, r1) = (bgra[i1] as u32, bgra[i1 + 1] as u32, bgra[i1 + 2] as u32);
            y_plane[(y + 1) * width + x] =
                ((66 * r1 + 129 * g1 + 25 * b1 + 128) >> 8).min(219) as u8 + 16;
            if x % 2 == 0 {
                let uv = (y / 2) * width + x;
                uv_plane[uv] = ((-38 * r0 as i32 - 74 * g0 as i32 + 112 * b0 as i32 + 128) >> 8)
                    .saturating_add(128)
                    .clamp(16, 240) as u8;
                uv_plane[uv + 1] = ((112 * r0 as i32 - 94 * g0 as i32 - 18 * b0 as i32 + 128) >> 8)
                    .saturating_add(128)
                    .clamp(16, 240) as u8;
            }
        }
    }
}

fn nv12_to_i420(nv12: &[u8], width: usize, height: usize) -> YUVBuffer {
    let mut yuv = vec![0u8; width * height * 3 / 2];
    let y_size = width * height;
    yuv[..y_size].copy_from_slice(&nv12[..y_size]);
    let (u, v) = yuv[y_size..].split_at_mut(y_size / 4);
    for (i, uv) in nv12[y_size..].chunks_exact(2).enumerate() {
        u[i] = uv[0];
        v[i] = uv[1];
    }
    YUVBuffer::from_vec(yuv, width, height)
}

pub struct SoftwareH264Encoder {
    inner: Encoder,
    spec: EncoderSpec,
    built_kbps: u32,
    staging: Option<ID3D11Texture2D>,
    staging_device: Option<ID3D11Device>,
    nv12_buf: Vec<u8>,
    key_wanted: bool,
    skipped: bool,
}

impl SoftwareH264Encoder {
    pub fn new(spec: EncoderSpec) -> Result<Self> {
        Ok(Self { inner: Self::build(spec)?, spec, built_kbps: spec.kbps, staging: None, staging_device: None, nv12_buf: Vec::new(), key_wanted: false, skipped: false })
    }

    fn build(spec: EncoderSpec) -> Result<Encoder> {
        let config = EncoderConfig::new()
            .bitrate(BitRate::from_bps(spec.kbps * 1000))
            .max_frame_rate(FrameRate::from_hz(spec.fps as f32))
            .rate_control_mode(RateControlMode::Bitrate)
            .usage_type(UsageType::ScreenContentRealTime)
            .intra_frame_period(IntraFramePeriod::from_num_frames(spec.fps * keyframeSeconds))
            .skip_frames(true);
        Ok(Encoder::with_api_config(OpenH264API::from_source(), config)?)
    }

    fn set_bitrate(&mut self, kbps: u32) {
        self.spec.kbps = kbps;
        if kbps.abs_diff(self.built_kbps) * 4 > self.built_kbps
            && let Ok(inner) = Self::build(self.spec)
        {
            self.inner = inner;
            self.built_kbps = kbps;
        }
    }

    fn encode(&mut self, yuv: &YUVBuffer, at: Instant) -> Result<Vec<Encoded>> {
        if self.key_wanted {
            self.inner.force_intra_frame();
        }
        let data = self.inner.encode(yuv)?.to_vec();
        self.skipped = data.is_empty();
        let key = contains_nalu_type(&data, 5);
        self.key_wanted &= !key;
        Ok(if self.skipped { Vec::new() } else { vec![Encoded { data, at, key }] })
    }

    fn encode_frame(&mut self, frame: &VideoFrame, at: Instant) -> Result<Vec<Encoded>> {
        let (width, height) = (frame.width as usize, frame.height as usize);
        if let Some(texture) = &frame.texture {
            let device = frame.d3d_device().ok_or_else(|| anyhow::anyhow!("textura sem dispositivo"))?;
            let context = unsafe { device.GetImmediateContext()? };
            if self.staging_device.as_ref() != Some(&device) {
                self.staging = None;
                self.staging_device = Some(device.clone());
            }
            crate::gpu::copy_nv12(&device, &context, texture, frame.width, frame.height, &mut self.staging, &mut self.nv12_buf)?;
            let yuv = nv12_to_i420(&self.nv12_buf, width, height);
            return self.encode(&yuv, at);
        }
        let yuv = if frame.nv12 { nv12_to_i420(&frame.data, width, height) } else { YUVBuffer::from_bgra8_source(BgraSliceU8::new(&frame.data, (width, height))) };
        self.encode(&yuv, at)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Tier {
    Gpu,
    GpuCopy,
    System,
    Cpu,
}

impl Tier {
    pub fn after(self) -> Self {
        match self {
            Self::Gpu => Self::GpuCopy,
            Self::GpuCopy => Self::System,
            Self::System | Self::Cpu => Self::Cpu,
        }
    }

    fn chosen() -> Option<Self> {
        match std::env::var("SEALSCREEN_ENCODER").ok()?.as_str() {
            "openh264" => Some(Self::Cpu),
            "msmft" => Some(Self::System),
            "gpucopy" => Some(Self::GpuCopy),
            _ => None,
        }
    }
}

enum Kind {
    Mf(MfEncoder),
    Software(SoftwareH264Encoder),
}

pub struct H264Encoder {
    kind: Kind,
    tier: Tier,
    nv12: Vec<u8>,
    pub skipped: Vec<String>,
}

impl H264Encoder {
    pub fn open(spec: EncoderSpec, device: Option<&ID3D11Device>, from: Tier) -> Result<Self> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut skipped = Vec::new();
        let mut tier = Tier::chosen().unwrap_or(from);
        if let Err(error) = unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) } {
            skipped.push(format!("Media Foundation indisponível: {error}"));
            tier = Tier::Cpu;
        }
        loop {
            let opened = match tier {
                Tier::Gpu if device.is_none() => Err(anyhow::anyhow!("a captura não está na placa de vídeo")),
                Tier::Gpu => MfEncoder::hardware(spec, device, true).map(Kind::Mf),
                Tier::GpuCopy => MfEncoder::hardware(spec, device, false).map(Kind::Mf),
                Tier::System => MfEncoder::system(spec, device).map(Kind::Mf),
                Tier::Cpu => SoftwareH264Encoder::new(spec).map(Kind::Software),
            };
            match opened {
                Ok(kind) => return Ok(Self { kind, tier, nv12: Vec::new(), skipped }),
                Err(error) if tier == Tier::Cpu => return Err(error),
                Err(error) => skipped.push(format!("{tier:?}: {error:#}")),
            }
            tier = tier.after();
        }
    }

    pub fn tier(&self) -> Tier {
        self.tier
    }

    pub fn is_hardware(&self) -> bool {
        matches!(&self.kind, Kind::Mf(encoder) if encoder.is_hardware())
    }

    pub fn describe(&self) -> String {
        match &self.kind {
            Kind::Mf(encoder) => encoder.describe(),
            Kind::Software(_) => "OpenH264".into(),
        }
    }

    pub fn force_keyframe(&mut self) {
        match &mut self.kind {
            Kind::Mf(encoder) => encoder.force_keyframe(),
            Kind::Software(encoder) => encoder.key_wanted = true,
        }
    }

    pub fn set_bitrate(&mut self, kbps: u32) {
        match &mut self.kind {
            Kind::Mf(encoder) => encoder.set_bitrate(kbps),
            Kind::Software(encoder) => encoder.set_bitrate(kbps),
        }
    }

    pub fn settled(&self) -> bool {
        match &self.kind {
            Kind::Mf(encoder) => encoder.settled(),
            Kind::Software(encoder) => !encoder.key_wanted && !encoder.skipped,
        }
    }

    pub fn pending(&self) -> bool {
        matches!(&self.kind, Kind::Mf(encoder) if encoder.pending())
    }

    pub fn poll(&mut self) -> Result<Vec<Encoded>> {
        match &mut self.kind {
            Kind::Mf(encoder) => encoder.poll(),
            Kind::Software(_) => Ok(Vec::new()),
        }
    }

    pub fn encode_frame(&mut self, frame: &VideoFrame, at: Instant) -> Result<Vec<Encoded>> {
        match &mut self.kind {
            Kind::Software(encoder) => encoder.encode_frame(frame, at),
            Kind::Mf(encoder) => {
                if let Some(texture) = &frame.texture {
                    return encoder.encode_texture(texture, at);
                }
                if frame.nv12 {
                    return encoder.encode_bytes(&frame.data, at);
                }
                let (width, height) = (frame.width as usize, frame.height as usize);
                self.nv12.resize(width * height * 3 / 2, 0);
                bgra_to_nv12(&frame.data, width, height, &mut self.nv12);
                encoder.encode_bytes(&self.nv12, at)
            }
        }
    }
}

pub struct RateGuard {
    peak_bps: f64,
    since: Instant,
    bytes: usize,
    strikes: u32,
}

impl RateGuard {
    pub fn new(bitrate_kbps: u32) -> Self {
        Self { peak_bps: bitrate_kbps as f64 * 1000., since: Instant::now(), bytes: 0, strikes: 0 }
    }

    pub fn set_limit(&mut self, bitrate_kbps: u32) {
        self.peak_bps = bitrate_kbps as f64 * 1000.;
    }

    pub fn observe(&mut self, len: usize) -> Option<f64> {
        self.bytes += len;
        let elapsed = self.since.elapsed().as_secs_f64();
        if elapsed < 2. {
            return None;
        }
        let bps = self.bytes as f64 * 8. / elapsed;
        self.strikes = if bps > self.peak_bps * 2. { self.strikes + 1 } else { 0 };
        self.bytes = 0;
        self.since = Instant::now();
        Some(bps)
    }

    pub fn tripped(&self) -> bool {
        self.strikes >= 2
    }
}

pub(crate) fn contains_nalu_type(data: &[u8], nalu_type: u8) -> bool {
    let mut kinds = data.windows(4).filter(|window| window[..3] == [0, 0, 1]).map(|window| window[3] & 0x1f);
    kinds.find(|kind| *kind == nalu_type || (1..=5).contains(kind)) == Some(nalu_type)
}

pub struct DecodedFrame {
    pub bgra: Vec<u8>,
    pub width: u32,
    pub height: u32,
}
pub struct SoftwareH264Decoder {
    inner: Decoder,
    ready: bool,
    has_sps: bool,
    has_pps: bool,
}

impl SoftwareH264Decoder {
    fn create() -> Result<Decoder> {
        Ok(Decoder::with_api_config(
            OpenH264API::from_source(),
            DecoderConfig::new().flush_after_decode(Flush::NoFlush),
        )?)
    }

    pub fn new() -> Result<Self> {
        Ok(Self {
            inner: Self::create()?,
            ready: false,
            has_sps: false,
            has_pps: false,
        })
    }

    pub fn reset(&mut self) -> Result<()> {
        self.inner = Self::create()?;
        self.ready = false;
        self.has_sps = false;
        self.has_pps = false;
        Ok(())
    }

    pub fn decode(&mut self, access_unit: &[u8]) -> Result<Option<DecodedFrame>> {
        if !self.ready {
            if contains_nalu_type(access_unit, 7) {
                self.has_sps = true;
            }
            if contains_nalu_type(access_unit, 8) {
                self.has_pps = true;
            }
            if self.has_sps && self.has_pps {
                self.ready = true;
            } else {
                return Ok(None);
            }
        }
        let Some(yuv) = self.inner.decode(access_unit)? else {
            return Ok(None);
        };
        let (width, height) = yuv.dimensions();
        let mut bgra = vec![0; width * height * 4];
        yuv.write_rgba8(&mut bgra);
        for pixel in bgra.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        Ok(Some(DecodedFrame {
            bgra,
            width: width as u32,
            height: height as u32,
        }))
    }
}

/// libopus, not a pure-Rust port: rusty-opus 0.9's CELT pitch pre-filter turned
/// ordinary music into bursts dozens of times louder, often on one channel only.
pub struct OpusEncoder {
    inner: opus::Encoder,
    pcm: Vec<f32>,
    head: usize,
    silent: u32,
    silence: Vec<u8>,
}
impl OpusEncoder {
    pub fn new() -> Result<Self> {
        let mut inner =
            opus::Encoder::new(48_000, opus::Channels::Stereo, opus::Application::Audio)?;
        inner.set_bitrate(opus::Bitrate::Bits(128_000))?;
        Ok(Self { inner, pcm: Vec::new(), head: 0, silent: 0, silence: Vec::new() })
    }
    pub fn push_f32le(&mut self, bytes: &[u8]) -> Result<Vec<Vec<u8>>> {
        self.pcm.extend(
            bytes
                .chunks_exact(4)
                .map(|v| f32::from_le_bytes(v.try_into().unwrap())),
        );
        let mut packets = Vec::new();
        while self.pcm.len() - self.head >= 1_920 {
            let frame = &self.pcm[self.head..self.head + 1_920];
            self.silent = if frame.iter().all(|sample| *sample == 0.) { (self.silent + 1).min(26) } else { 0 };
            if self.silent > 25 {
                packets.push(self.silence.clone());
            } else {
                packets.push(self.inner.encode_vec_float(frame, 1_500)?);
            }
            if self.silent == 25 {
                self.silence.clone_from(&packets[packets.len() - 1]);
            }
            self.head += 1_920;
        }
        if self.head == self.pcm.len() {
            self.pcm.clear();
            self.head = 0;
        } else if self.head >= 1_920 * 8 {
            self.pcm.drain(..self.head);
            self.head = 0;
        }
        Ok(packets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saw(phase: f32) -> f32 {
        2. * (phase - phase.floor()) - 1.
    }

    /// 30 s of plucked sawtooth notes with the same pitch on both channels, like most
    /// music. rusty-opus 0.9 turned it into bursts up to 33x louder than the input.
    fn melody() -> Vec<f32> {
        let seconds = 30;
        let mut seed = 2654435762u32;
        let mut rnd = move || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1u32 << 24) as f32
        };
        let notes: Vec<f32> = (0..seconds * 8)
            .map(|_| {
                let pitch = 55. * 2f32.powf((rnd() * 36.).floor() / 12.);
                rnd();
                pitch
            })
            .collect();
        let mut phase = 0f32;
        let mut out = Vec::with_capacity(48_000 * seconds * 2);
        for i in 0..48_000 * seconds {
            let t = i as f32 / 48_000.;
            phase += notes[(t * 8.) as usize] / 48_000.;
            let env = (-(t * 8.).fract() * 3.).exp();
            out.push(saw(phase) * 0.3 * env + (rnd() - 0.5) * 0.02);
            out.push(saw(phase) * 0.3 * env * 0.7 + (rnd() - 0.5) * 0.02);
        }
        out
    }

    #[test]
    fn nal_scan_stops_at_the_first_slice() {
        let unit = |kinds: &[u8]| kinds.iter().flat_map(|kind| [0, 0, 0, 1, 0x60 | kind, 9, 9]).collect::<Vec<u8>>();
        assert!(contains_nalu_type(&unit(&[9, 7, 8, 6, 5, 5]), 5));
        assert!(contains_nalu_type(&unit(&[7, 8, 5]), 8));
        assert!(!contains_nalu_type(&unit(&[9, 1, 1]), 5));
        assert!(!contains_nalu_type(&unit(&[5]), 7));
        assert!(contains_nalu_type(&[0, 0, 1, 0x65], 5));
        assert!(!contains_nalu_type(&[0, 0, 1], 5));
    }

    #[test]
    fn uneven_chunks_yield_every_packet() {
        let mut encoder = OpusEncoder::new().unwrap();
        let input = melody();
        let mut packets = 0;
        let mut offset = 0;
        for size in [7usize, 1_000, 1_921, 333, 20_000, 1].iter().cycle() {
            let end = (offset + size).min(input.len());
            let bytes: Vec<u8> = input[offset..end].iter().flat_map(|s| s.to_le_bytes()).collect();
            packets += encoder.push_f32le(&bytes).unwrap().len();
            offset = end;
            if offset == input.len() {
                break;
            }
        }
        assert_eq!(packets, input.len() / 1_920);
        assert_eq!(encoder.pcm.len() - encoder.head, input.len() % 1_920);
    }

    #[test]
    fn sound_returns_from_silence_without_a_click() {
        let tone = |i: usize| (i as f32 * 440. * std::f32::consts::TAU / 48_000.).sin() * 0.4;
        let sound = |from: usize, fade: bool| (0..48_000).flat_map(move |i| [tone(from + i) * if fade { (i as f32 / 144.).min((47_999 - i) as f32 / 144.).min(1.) } else { 1. }; 2]);
        let mut input: Vec<f32> = sound(0, true).collect();
        input.extend(std::iter::repeat_n(0., 48_000 * 2 * 3));
        input.extend(sound(48_000 * 4, true));
        let mut encoder = OpusEncoder::new().unwrap();
        let bytes: Vec<u8> = input.iter().flat_map(|s| s.to_le_bytes()).collect();
        let packets = encoder.push_f32le(&bytes).unwrap();
        assert_eq!(packets.len(), input.len() / 1_920);
        assert!(packets[80..199].windows(2).all(|pair| pair[0] == pair[1]));
        let mut plain = opus::Encoder::new(48_000, opus::Channels::Stereo, opus::Application::Audio).unwrap();
        plain.set_bitrate(opus::Bitrate::Bits(128_000)).unwrap();
        let reference: Vec<Vec<u8>> = input.chunks_exact(1_920).map(|frame| plain.encode_vec_float(frame, 1_500).unwrap()).collect();
        let decode = |packets: &[Vec<u8>]| {
            let mut decoder = opus::Decoder::new(48_000, opus::Channels::Stereo).unwrap();
            let mut pcm = [0f32; 1_920];
            packets.iter().flat_map(|packet| { let frames = decoder.decode_float(packet, &mut pcm, false).unwrap(); pcm[..frames * 2].to_vec() }).collect::<Vec<f32>>()
        };
        let (output, expected) = (decode(&packets), decode(&reference));
        assert!(output[60 * 1_920..199 * 1_920].iter().all(|s| s.abs() < 1e-4));
        let step = |samples: &[f32]| samples.chunks_exact(2).map(|s| s[0]).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0., f32::max);
        assert!(step(&output) < step(&expected).max(0.03), "{} contra {}", step(&output), step(&expected));
        let furthest = output.iter().zip(&expected).map(|(a, b)| (a - b).abs()).fold(0., f32::max);
        assert!(furthest < 0.01, "diferença de {furthest}");
    }

    #[test]
    fn music_round_trip_has_no_loud_bursts() {
        let input = melody();
        let mut encoder = OpusEncoder::new().unwrap();
        let mut decoder = opus::Decoder::new(48_000, opus::Channels::Stereo).unwrap();
        let mut output = Vec::new();
        let mut pcm = [0f32; 1_920];
        for chunk in input.chunks(1_920) {
            let bytes: Vec<u8> = chunk.iter().flat_map(|s| s.to_le_bytes()).collect();
            for packet in encoder.push_f32le(&bytes).unwrap() {
                let frames = decoder.decode_float(&packet, &mut pcm, false).unwrap();
                output.extend_from_slice(&pcm[..frames * 2]);
            }
        }
        let peak = |buf: &[f32], frame: usize, channel: usize| {
            buf[frame * 1_920..(frame + 1) * 1_920]
                .iter()
                .skip(channel)
                .step_by(2)
                .fold(0f32, |m, s| m.max(s.abs()))
        };
        let frames = input.len() / 1_920;
        for frame in 0..frames {
            for channel in 0..2 {
                // Codec delay is 6.5 ms; any input within 40 ms may explain the output.
                let expected = (frame.saturating_sub(2)..(frame + 3).min(frames))
                    .map(|f| peak(&input, f, channel))
                    .fold(0f32, f32::max);
                let got = peak(&output, frame, channel);
                assert!(
                    got <= expected * 1.5 + 0.05,
                    "burst at {:.2}s channel {channel}: {got:.3} from input {expected:.3}",
                    frame as f32 * 0.02
                );
            }
        }
    }
}
