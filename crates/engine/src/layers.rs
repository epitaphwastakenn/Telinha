use crate::{capture::VideoFrame, codec::{H264Encoder, RateGuard}, gpu::GpuScaler, realtime::LowSpec, resize::Scaler};
use anyhow::Result;
use windows::Win32::Graphics::{Direct3D11::ID3D11DeviceChild, Dxgi::Common::DXGI_FORMAT_NV12};
use windows::core::Interface;

pub struct LowEncoder {
    size: LowSpec,
    encoder: H264Encoder,
    guard: RateGuard,
    gpu: Option<GpuScaler>,
    cpu: Scaler,
    every: u32,
    count: u32,
    behind: bool,
}

impl LowEncoder {
    pub fn new(size: LowSpec, source_fps: u32, frame: &VideoFrame, software: bool) -> Result<Self> {
        let device = frame.d3d_device().filter(|_| !software);
        let hardware = device.and_then(|device| H264Encoder::hardware(size.width, size.height, size.fps, size.bitrate_kbps, &device).ok());
        let mut encoder = hardware.map_or_else(|| H264Encoder::software(size.fps, size.bitrate_kbps), Ok)?;
        encoder.force_keyframe();
        Ok(Self { size, encoder, guard: RateGuard::new(size.bitrate_kbps), gpu: None, cpu: Scaler::new((size.width, size.height)), every: (source_fps / size.fps).max(1), count: 0, behind: false })
    }

    pub fn size(&self) -> LowSpec {
        self.size
    }

    pub fn describe(&self) -> String {
        self.encoder.describe()
    }

    fn fall_back(&mut self) -> Result<()> {
        eprintln!("[H264] camada leve: {} trocado por OpenH264", self.encoder.describe());
        self.encoder = H264Encoder::software(self.size.fps, self.size.bitrate_kbps)?;
        self.encoder.force_keyframe();
        self.guard = RateGuard::new(self.size.bitrate_kbps);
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
                let child: ID3D11DeviceChild = texture.cast()?;
                let device = unsafe { child.GetDevice()? };
                let context = unsafe { device.GetImmediateContext()? };
                self.gpu = Some(GpuScaler::new(&device, &context, frame.width, frame.height, DXGI_FORMAT_NV12, width, height)?);
            }
            let small = self.gpu.as_mut().unwrap().blit(texture)?;
            return Ok(Some(VideoFrame { data: Vec::new(), texture: Some(small), width, height, native_width: frame.native_width, native_height: frame.native_height, nv12: true, gpu: true, captured_at: frame.captured_at }));
        }
        if frame.nv12 {
            return Ok(None);
        }
        let copy = VideoFrame { data: frame.data.clone(), texture: None, width: frame.width, height: frame.height, native_width: frame.native_width, native_height: frame.native_height, nv12: false, gpu: false, captured_at: frame.captured_at };
        Ok(Some(self.cpu.scale(copy)?))
    }

    pub fn encode(&mut self, frame: &VideoFrame) -> Result<Vec<Vec<u8>>> {
        self.count += 1;
        self.behind = self.count % self.every != 0;
        if self.behind {
            return Ok(Vec::new());
        }
        self.refresh(frame)
    }

    pub fn settled(&self) -> bool {
        !self.behind && self.encoder.settled()
    }

    pub fn refresh(&mut self, frame: &VideoFrame) -> Result<Vec<Vec<u8>>> {
        self.behind = false;
        let Some(small) = self.scaled(frame)? else { return Ok(Vec::new()) };
        let encoded = match self.encoder.encode_frame(&small) {
            Err(_) if self.encoder.is_hardware() => {
                self.fall_back()?;
                self.encoder.encode_frame(&small)?
            }
            encoded => encoded?,
        };
        self.guard.observe(encoded.iter().map(Vec::len).sum());
        if self.guard.tripped() && self.encoder.is_hardware() {
            self.fall_back()?;
        }
        Ok(encoded)
    }
}
