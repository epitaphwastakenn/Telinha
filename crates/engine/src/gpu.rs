use anyhow::{Context, Result};
use std::mem::ManuallyDrop;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

pub struct GpuScaler {
    video: ID3D11VideoDevice,
    video_ctx: ID3D11VideoContext,
    enumerator: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    nv12: [ID3D11Texture2D; 2],
    views: [ID3D11VideoProcessorOutputView; 2],
    inputs: Vec<(usize, ID3D11VideoProcessorInputView)>,
    slot: usize,
    src_w: u32,
    src_h: u32,
    pub dst_w: u32,
    pub dst_h: u32,
    src_format: DXGI_FORMAT,
}

pub(crate) fn tex2d(
    device: &ID3D11Device,
    w: u32,
    h: u32,
    format: DXGI_FORMAT,
    usage: D3D11_USAGE,
    bind: u32,
    cpu: u32,
) -> Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: usage,
        BindFlags: bind,
        CPUAccessFlags: cpu,
        MiscFlags: 0,
    };
    let mut tex = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex)) }?;
    tex.context("CreateTexture2D")
}

impl GpuScaler {
    pub fn new(
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        src_w: u32,
        src_h: u32,
        src_format: DXGI_FORMAT,
        dst_w: u32,
        dst_h: u32,
    ) -> Result<Self> {
        let dst_w = dst_w & !1;
        let dst_h = dst_h & !1;
        if let Ok(mt) = device.cast::<ID3D11Multithread>() {
            unsafe {
                let _ = mt.SetMultithreadProtected(true);
            }
        }
        let video: ID3D11VideoDevice = device.cast()?;
        let video_ctx: ID3D11VideoContext = context.cast()?;
        let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: DXGI_RATIONAL {
                Numerator: 60,
                Denominator: 1,
            },
            InputWidth: src_w,
            InputHeight: src_h,
            OutputFrameRate: DXGI_RATIONAL {
                Numerator: 60,
                Denominator: 1,
            },
            OutputWidth: dst_w,
            OutputHeight: dst_h,
            Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
        };
        let enumerator = unsafe { video.CreateVideoProcessorEnumerator(&content) }?;
        let in_ok = unsafe { enumerator.CheckVideoProcessorFormat(src_format) }?;
        let out_ok = unsafe { enumerator.CheckVideoProcessorFormat(DXGI_FORMAT_NV12) }?;
        if in_ok & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT.0 as u32 == 0
            || out_ok & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT.0 as u32 == 0
        {
            anyhow::bail!("video processor rejected {src_format:?} → NV12");
        }
        let processor = unsafe { video.CreateVideoProcessor(&enumerator, 0) }?;
        let bind = (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32;
        let nv12 = [
            tex2d(
                device,
                dst_w,
                dst_h,
                DXGI_FORMAT_NV12,
                D3D11_USAGE_DEFAULT,
                bind,
                0,
            )
            .or_else(|_| {
                tex2d(
                    device,
                    dst_w,
                    dst_h,
                    DXGI_FORMAT_NV12,
                    D3D11_USAGE_DEFAULT,
                    0,
                    0,
                )
            })?,
            tex2d(
                device,
                dst_w,
                dst_h,
                DXGI_FORMAT_NV12,
                D3D11_USAGE_DEFAULT,
                bind,
                0,
            )
            .or_else(|_| {
                tex2d(
                    device,
                    dst_w,
                    dst_h,
                    DXGI_FORMAT_NV12,
                    D3D11_USAGE_DEFAULT,
                    0,
                    0,
                )
            })?,
        ];
        let view_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
            ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 },
            },
        };
        let view = |tex: &ID3D11Texture2D| -> Result<ID3D11VideoProcessorOutputView> {
            let mut v = None;
            unsafe {
                video.CreateVideoProcessorOutputView(tex, &enumerator, &view_desc, Some(&mut v))?;
            }
            v.context("output view")
        };
        let views = [view(&nv12[0])?, view(&nv12[1])?];
        let rgb_full = D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 0 };
        let yuv_709 = D3D11_VIDEO_PROCESSOR_COLOR_SPACE {
            _bitfield: 1 << 2 | 1 << 4,
        };
        unsafe {
            video_ctx.VideoProcessorSetStreamColorSpace(&processor, 0, if src_format == DXGI_FORMAT_NV12 { &yuv_709 } else { &rgb_full });
            video_ctx.VideoProcessorSetOutputColorSpace(&processor, &yuv_709);
            video_ctx.VideoProcessorSetStreamFrameFormat(
                &processor,
                0,
                D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            );
            let src = RECT {
                left: 0,
                top: 0,
                right: src_w as i32,
                bottom: src_h as i32,
            };
            let dst = RECT {
                left: 0,
                top: 0,
                right: dst_w as i32,
                bottom: dst_h as i32,
            };
            video_ctx.VideoProcessorSetStreamSourceRect(
                &processor,
                0,
                true,
                Some(&src as *const RECT),
            );
            video_ctx.VideoProcessorSetStreamDestRect(
                &processor,
                0,
                true,
                Some(&dst as *const RECT),
            );
        }
        eprintln!("[Captura] GPU Video Processor {src_w}x{src_h} → {dst_w}x{dst_h} NV12");
        Ok(Self {
            video,
            video_ctx,
            enumerator,
            processor,
            nv12,
            views,
            inputs: Vec::new(),
            slot: 0,
            src_w,
            src_h,
            dst_w,
            dst_h,
            src_format,
        })
    }

    pub fn matches(&self, w: u32, h: u32, format: DXGI_FORMAT, dst: (u32, u32)) -> bool {
        self.src_w == w
            && self.src_h == h
            && self.src_format == format
            && self.dst_w == (dst.0 & !1)
            && self.dst_h == (dst.1 & !1)
    }

    fn input_view(&mut self, src: &ID3D11Texture2D) -> Result<ID3D11VideoProcessorInputView> {
        let ptr = Interface::as_raw(src) as usize;
        if let Some((_, v)) = self.inputs.iter().find(|(p, _)| *p == ptr) {
            return Ok(v.clone());
        }
        let desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            FourCC: 0,
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_VPIV {
                    MipSlice: 0,
                    ArraySlice: 0,
                },
            },
        };
        let mut input = None;
        unsafe {
            self.video.CreateVideoProcessorInputView(
                src,
                &self.enumerator,
                &desc,
                Some(&mut input),
            )?;
        }
        let v = input.context("input view")?;
        if self.inputs.len() >= 4 {
            self.inputs.remove(0);
        }
        self.inputs.push((ptr, v.clone()));
        Ok(v)
    }

    pub fn blit(&mut self, src: &ID3D11Texture2D) -> Result<ID3D11Texture2D> {
        let input = Some(self.input_view(src)?);
        let stream = D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: true.into(),
            OutputIndex: 0,
            InputFrameOrField: 0,
            PastFrames: 0,
            FutureFrames: 0,
            ppPastSurfaces: std::ptr::null_mut(),
            pInputSurface: ManuallyDrop::new(input),
            ppFutureSurfaces: std::ptr::null_mut(),
            ppPastSurfacesRight: std::ptr::null_mut(),
            pInputSurfaceRight: ManuallyDrop::new(None),
            ppFutureSurfacesRight: std::ptr::null_mut(),
        };
        let r = unsafe {
            self.video_ctx.VideoProcessorBlt(
                &self.processor,
                &self.views[self.slot],
                0,
                std::slice::from_ref(&stream),
            )
        };
        drop(ManuallyDrop::into_inner(stream.pInputSurface));
        drop(ManuallyDrop::into_inner(stream.pInputSurfaceRight));
        r?;
        let out = self.nv12[self.slot].clone();
        self.slot ^= 1;
        Ok(out)
    }
}

pub fn copy_nv12(
    device: &ID3D11Device,
    ctx: &ID3D11DeviceContext,
    src: &ID3D11Texture2D,
    w: u32,
    h: u32,
    staging: &mut Option<ID3D11Texture2D>,
    out: &mut Vec<u8>,
) -> Result<()> {
    let need = staging.as_ref().is_none_or(|s| {
        let mut d = D3D11_TEXTURE2D_DESC::default();
        unsafe { s.GetDesc(&mut d) };
        d.Width != w || d.Height != h
    });
    if need {
        *staging = Some(tex2d(
            device,
            w,
            h,
            DXGI_FORMAT_NV12,
            D3D11_USAGE_STAGING,
            0,
            D3D11_CPU_ACCESS_READ.0 as u32,
        )?);
    }
    let staging = staging.as_ref().unwrap();
    unsafe { ctx.CopyResource(staging, src) };
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    unsafe { ctx.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }?;
    let pitch = mapped.RowPitch as usize;
    let w = w as usize;
    let h = h as usize;
    out.resize(w * h * 3 / 2, 0);
    let srcp = mapped.pData as *const u8;
    for y in 0..h {
        out[y * w..(y + 1) * w]
            .copy_from_slice(unsafe { std::slice::from_raw_parts(srcp.add(y * pitch), w) });
    }
    let uv_dst = &mut out[w * h..];
    let uv_src = unsafe { srcp.add(h * pitch) };
    for y in 0..h / 2 {
        uv_dst[y * w..(y + 1) * w]
            .copy_from_slice(unsafe { std::slice::from_raw_parts(uv_src.add(y * pitch), w) });
    }
    unsafe { ctx.Unmap(staging, 0) };
    Ok(())
}

pub fn copy_bgra(
    device: &ID3D11Device,
    ctx: &ID3D11DeviceContext,
    src: &ID3D11Texture2D,
    w: u32,
    h: u32,
    format: DXGI_FORMAT,
    staging: &mut Option<(u32, u32, DXGI_FORMAT, ID3D11Texture2D)>,
    out: &mut Vec<u8>,
) -> Result<()> {
    let bpp = if format == DXGI_FORMAT_R16G16B16A16_FLOAT {
        8
    } else {
        4
    };
    let reuse = staging
        .as_ref()
        .is_some_and(|(sw, sh, sf, _)| *sw == w && *sh == h && *sf == format);
    if !reuse {
        *staging = Some((
            w,
            h,
            format,
            tex2d(
                device,
                w,
                h,
                format,
                D3D11_USAGE_STAGING,
                0,
                D3D11_CPU_ACCESS_READ.0 as u32,
            )?,
        ));
    }
    let staging = &staging.as_ref().unwrap().3;
    unsafe { ctx.CopyResource(staging, src) };
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    unsafe { ctx.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }?;
    let pitch = mapped.RowPitch as usize;
    let w = w as usize;
    let h = h as usize;
    let row = w * bpp;
    out.clear();
    out.reserve(row * h);
    let srcp = mapped.pData as *const u8;
    for y in 0..h {
        out.extend_from_slice(unsafe { std::slice::from_raw_parts(srcp.add(y * pitch), row) });
    }
    unsafe { ctx.Unmap(staging, 0) };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;

    #[test]
    fn the_light_layer_keeps_the_colors() {
        let (mut device, mut context) = (None, None);
        let made = unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) };
        let (true, Some(device), Some(context)) = (made.is_ok(), device, context) else { return };
        for color in [[0u8, 0, 255, 255], [0, 255, 0, 255], [255, 0, 0, 255], [40, 160, 220, 255], [255, 255, 255, 255]] {
            let source = tex2d(&device, 640, 360, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, 0).unwrap();
            unsafe { context.UpdateSubresource(&source, 0, None, color.repeat(640 * 360).as_ptr().cast(), 640 * 4, 0) };
            let Ok(mut main) = GpuScaler::new(&device, &context, 640, 360, DXGI_FORMAT_B8G8R8A8_UNORM, 640, 360) else { return };
            let main = main.blit(&source).unwrap();
            let low = GpuScaler::new(&device, &context, 640, 360, DXGI_FORMAT_NV12, 320, 180).unwrap().blit(&main).unwrap();
            let sample = |texture: &ID3D11Texture2D, w: u32, h: u32| {
                let (mut staging, mut bytes) = (None, Vec::new());
                copy_nv12(&device, &context, texture, w, h, &mut staging, &mut bytes).unwrap();
                let (luma, chroma) = ((w * h / 2 + w / 2) as usize, (w * h + w * h / 4 + w / 2) as usize & !1);
                [bytes[luma], bytes[chroma], bytes[chroma + 1]]
            };
            let (before, after) = (sample(&main, 640, 360), sample(&low, 320, 180));
            assert!(before.iter().zip(after).all(|(a, b)| a.abs_diff(b) <= 2), "{color:?}: {before:?} virou {after:?}");
        }
    }
}
