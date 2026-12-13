use crate::{capture::VideoFrame, codec::H264Encoder, gpu::GpuScaler, realtime::LowSpec, resize::Scaler};
use anyhow::Result;
use windows::Win32::Graphics::{Direct3D11::ID3D11DeviceChild, Dxgi::Common::DXGI_FORMAT_NV12};
use windows::core::Interface;

pub struct LowEncoder {
    size: LowSpec,
    encoder: H264Encoder,
    gpu: Option<GpuScaler>,
    cpu: Scaler,
    every: u32,
    count: u32,
}

impl LowEncoder {
    pub fn new(size: LowSpec, source_fps: u32) -> Result<Self> {
        let mut encoder = H264Encoder::software(size.fps, size.bitrate_kbps)?;
        encoder.force_keyframe();
        Ok(Self { size, encoder, gpu: None, cpu: Scaler::new((size.width, size.height)), every: (source_fps / size.fps).max(1), count: 0 })
    }

    pub fn size(&self) -> LowSpec {
        self.size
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

    pub fn encode(&mut self, frame: &VideoFrame) -> Result<Option<Vec<u8>>> {
        self.count += 1;
        if self.count % self.every != 0 {
            return Ok(None);
        }
        let Some(small) = self.scaled(frame)? else { return Ok(None) };
        let encoded = self.encoder.encode_frame(&small)?;
        Ok((!encoded.is_empty()).then_some(encoded))
    }
}
