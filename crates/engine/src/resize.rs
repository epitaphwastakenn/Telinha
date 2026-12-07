use crate::capture::VideoFrame;
use anyhow::Result;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer, images::Image};

pub struct Scaler {
    resizer: Resizer,
    options: ResizeOptions,
    dst: Image<'static>,
    out: Vec<u8>,
}

impl Scaler {
    pub fn new((dst_w, dst_h): (u32, u32)) -> Self {
        Self {
            resizer: Resizer::new(),
            options: ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear)),
            dst: Image::new(dst_w, dst_h, PixelType::U8x4),
            out: Vec::new(),
        }
    }

    pub fn scale(&mut self, frame: VideoFrame) -> Result<VideoFrame> {
        if frame.nv12 || frame.texture.is_some() {
            return Ok(frame);
        }
        let (dw, dh) = (self.dst.width(), self.dst.height());
        let captured_at = frame.captured_at;
        let native_width = frame.native_width;
        let native_height = frame.native_height;
        if frame.width == dw && frame.height == dh {
            return Ok(frame);
        }
        let src = Image::from_vec_u8(frame.width, frame.height, frame.data, PixelType::U8x4)?;
        self.resizer
            .resize(&src, &mut self.dst, Some(&self.options))?;
        self.out.clear();
        self.out.extend_from_slice(self.dst.buffer());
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
