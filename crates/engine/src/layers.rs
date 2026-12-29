use crate::{capture::VideoFrame, codec::{Encoded, EncoderSpec, H264Encoder, RateGuard, Tier}, gpu::GpuScaler, realtime::LowSpec, resize::Scaler};
use anyhow::Result;
use std::time::Instant;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_NV12;

pub struct LowEncoder {
    size: LowSpec,
    encoder: H264Encoder,
    guard: RateGuard,
    gpu: Option<GpuScaler>,
    cpu: Scaler,
    every: u32,
    count: u32,
    behind: bool,
    mute: u32,
}

impl LowEncoder {
    pub fn new(size: LowSpec, source_fps: u32, frame: &VideoFrame, from: Tier) -> Result<Self> {
        let encoder = Self::open(size, frame, from)?;
        Ok(Self { size, encoder, guard: RateGuard::new(size.bitrate_kbps), gpu: None, cpu: Scaler::new((size.width, size.height)), every: (source_fps / size.fps).max(1), count: 0, behind: false, mute: 0 })
    }

    fn open(size: LowSpec, frame: &VideoFrame, from: Tier) -> Result<H264Encoder> {
        let spec = EncoderSpec { width: size.width, height: size.height, fps: size.fps, kbps: size.bitrate_kbps };
        let mut encoder = H264Encoder::open(spec, frame.d3d_device().as_ref(), from)?;
        encoder.force_keyframe();
        Ok(encoder)
    }

    pub fn size(&self) -> LowSpec {
        self.size
    }

    pub fn describe(&self) -> String {
        self.encoder.describe()
    }

    fn fall_back(&mut self, frame: &VideoFrame) -> Result<()> {
        self.encoder = Self::open(self.size, frame, self.encoder.tier().after())?;
        self.guard = RateGuard::new(self.size.bitrate_kbps);
        self.mute = 0;
        Ok(())
    }

    pub fn force_keyframe(&mut self) {
        self.encoder.force_keyframe();
    }

    fn scaled(&mut self, frame: &VideoFrame) -> Result<Option<VideoFrame>> {
        let (width, height) = (self.size.width, self.size.height);
        if let Some(texture) = &frame.texture {
            if !frame.nv12 {
                return Ok(None);
            }
            if !self.gpu.as_ref().is_some_and(|gpu| gpu.matches(frame.width, frame.height, DXGI_FORMAT_NV12, (width, height))) {
                let device = unsafe { texture.GetDevice()? };
                let context = unsafe { device.GetImmediateContext()? };
                self.gpu = Some(GpuScaler::new(&device, &context, frame.width, frame.height, DXGI_FORMAT_NV12, width, height)?);
            }
            let small = self.gpu.as_mut().unwrap().blit(texture)?;
            return Ok(Some(VideoFrame { data: Vec::new(), texture: Some(small), width, height, native_width: frame.native_width, native_height: frame.native_height, nv12: true, gpu: true, captured_at: frame.captured_at }));
        }
        if frame.nv12 {
            return Ok(None);
        }
        Ok(Some(self.cpu.scale_bgra(frame)?))
    }

    pub fn encode(&mut self, frame: &VideoFrame, at: Instant) -> Result<Vec<Encoded>> {
        self.count += 1;
        self.behind = self.count % self.every != 0;
        if self.behind {
            return self.encoder.poll();
        }
        self.refresh(frame, at)
    }

    pub fn settled(&self) -> bool {
        !self.behind && self.encoder.settled()
    }

    pub fn refresh(&mut self, frame: &VideoFrame, at: Instant) -> Result<Vec<Encoded>> {
        self.behind = false;
        let Some(small) = self.scaled(frame)? else { return Ok(Vec::new()) };
        let encoded = match self.encoder.encode_frame(&small, at) {
            Err(_) if self.encoder.tier() != Tier::Cpu => {
                self.fall_back(&small)?;
                self.encoder.encode_frame(&small, at)?
            }
            encoded => encoded?,
        };
        self.guard.observe(encoded.iter().map(|unit| unit.data.len()).sum());
        self.mute = if encoded.is_empty() { self.mute + 1 } else { 0 };
        if (self.guard.tripped() || self.mute > self.size.fps * 2) && self.encoder.tier() != Tier::Cpu {
            self.fall_back(&small)?;
        }
        Ok(encoded)
    }
}
