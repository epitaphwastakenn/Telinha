use crate::capture::VideoFrame;
use anyhow::Result;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer, images::{Image, ImageRef}};

pub struct Scaler {
    resizer: Resizer,
    options: ResizeOptions,
    dst_size: (u32, u32),
}

impl Scaler {
    pub fn new(dst_size: (u32, u32)) -> Self {
        Self {
            resizer: Resizer::new(),
            options: ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear)),
            dst_size,
        }
    }

    pub fn scale(&mut self, frame: VideoFrame) -> Result<VideoFrame> {
        if frame.nv12 || frame.texture.is_some() {
            return Ok(frame);
        }
        if (frame.width, frame.height) == self.dst_size {
            return Ok(frame);
        }
        self.scale_bgra(&frame)
    }

    pub fn scale_bgra(&mut self, frame: &VideoFrame) -> Result<VideoFrame> {
        let (width, height) = self.dst_size;
        let src = ImageRef::new(frame.width, frame.height, &frame.data, PixelType::U8x4)?;
        let mut dst = Image::new(width, height, PixelType::U8x4);
        self.resizer.resize(&src, &mut dst, Some(&self.options))?;
        Ok(VideoFrame {
            data: dst.into_vec(),
            texture: None,
            width,
            height,
            native_width: frame.native_width,
            native_height: frame.native_height,
            nv12: false,
            gpu: false,
            captured_at: frame.captured_at,
        })
    }
}
