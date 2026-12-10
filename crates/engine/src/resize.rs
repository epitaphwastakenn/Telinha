use crate::capture::VideoFrame;
use anyhow::Result;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer, images::Image};

pub struct Scaler {
    resizer: Resizer,
    options: ResizeOptions,
    dst_size: (u32, u32),
    dst: Option<Image<'static>>,
    out: Vec<u8>,
}

impl Scaler {
    pub fn new(dst_size: (u32, u32)) -> Self {
        Self {
            resizer: Resizer::new(),
            options: ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear)),
            dst_size,
            dst: None,
            out: Vec::new(),
        }
    }

    pub fn scale(&mut self, frame: VideoFrame) -> Result<VideoFrame> {
        if frame.nv12 || frame.texture.is_some() {
            return Ok(frame);
        }
        let (dw, dh) = self.dst_size;
        let captured_at = frame.captured_at;
        let native_width = frame.native_width;
        let native_height = frame.native_height;
        if frame.width == dw && frame.height == dh {
            return Ok(frame);
        }
        let dst = self.dst.get_or_insert_with(|| Image::new(dw, dh, PixelType::U8x4));
        let src = Image::from_vec_u8(frame.width, frame.height, frame.data, PixelType::U8x4)?;
        self.resizer.resize(&src, dst, Some(&self.options))?;
        self.out.clear();
        self.out.extend_from_slice(dst.buffer());
        Ok(VideoFrame {
            data: std::mem::take(&mut self.out),
            texture: None,
            width: dw,
            height: dh,
            native_width,
            native_height,
            nv12: false,
            gpu: false,
            captured_at,
        })
    }
}
