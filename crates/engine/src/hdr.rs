use anyhow::{Context, Result};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;
use windows::Win32::Devices::Display::*;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput6};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO, MONITORINFOEXW};
use windows::core::{Interface, PCSTR, s};

static enabled: AtomicBool = AtomicBool::new(true);

pub fn set_enabled(on: bool) {
    enabled.store(on, Ordering::Relaxed);
}

fn device_name(handle: isize) -> Result<[u16; 32]> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if !unsafe { GetMonitorInfoW(HMONITOR(handle as *mut _), &mut info as *mut _ as *mut MONITORINFO) }.as_bool() {
        anyhow::bail!("falha ao ler o nome do monitor");
    }
    Ok(info.szDevice)
}

fn header<T>(kind: DISPLAYCONFIG_DEVICE_INFO_TYPE, path: &DISPLAYCONFIG_PATH_INFO, id: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: kind, size: size_of::<T>() as u32, adapterId: path.targetInfo.adapterId, id }
}

pub fn sdr_white(handle: isize) -> Result<Option<f32>> {
    if !enabled.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let name = device_name(handle)?;
    let (mut path_count, mut mode_count) = (0, 0);
    unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count) }.ok()?;
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
    unsafe { QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut path_count, paths.as_mut_ptr(), &mut mode_count, modes.as_mut_ptr(), None) }.ok()?;
    paths.truncate(path_count as usize);
    for path in &paths {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
        source.header = header::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, path, path.sourceInfo.id);
        source.header.adapterId = path.sourceInfo.adapterId;
        if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0 || source.viewGdiDeviceName != name {
            continue;
        }
        let mut color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default();
        color.header = header::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, path, path.targetInfo.id);
        if unsafe { DisplayConfigGetDeviceInfo(&mut color.header) } != 0 || unsafe { color.Anonymous.value } & 0b110 != 0b010 {
            continue;
        }
        let mut level = DISPLAYCONFIG_SDR_WHITE_LEVEL::default();
        level.header = header::<DISPLAYCONFIG_SDR_WHITE_LEVEL>(DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, path, path.targetInfo.id);
        let read = unsafe { DisplayConfigGetDeviceInfo(&mut level.header) } == 0 && level.SDRWhiteLevel > 0;
        return Ok(Some(if read { level.SDRWhiteLevel as f32 * 80.0 / 1000.0 } else { 200.0 }));
    }
    Ok(None)
}

pub fn peak_luminance(handle: isize) -> f32 {
    let read = || -> Result<f32> {
        let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }?;
        for adapter in (0..).map_while(|index| unsafe { factory.EnumAdapters1(index) }.ok()) {
            for output in (0..).map_while(|index| unsafe { adapter.EnumOutputs(index) }.ok()) {
                let desc = unsafe { output.cast::<IDXGIOutput6>()?.GetDesc1() }?;
                if desc.Monitor.0 as isize == handle {
                    return Ok(desc.MaxLuminance);
                }
            }
        }
        anyhow::bail!("monitor sem saída DXGI")
    };
    read().ok().filter(|nits| *nits > 0.0).unwrap_or(1000.0)
}

pub struct WhiteLevel(Arc<AtomicU32>);

impl WhiteLevel {
    pub fn follow(handle: isize) -> Self {
        let level = Arc::new(AtomicU32::new(sdr_white(handle).ok().flatten().unwrap_or(0.0).to_bits()));
        let weak = Arc::downgrade(&level);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let Some(level) = weak.upgrade() else { break };
                if let Ok(white) = sdr_white(handle) {
                    level.store(white.unwrap_or(0.0).to_bits(), Ordering::Relaxed);
                }
            }
        });
        Self(level)
    }

    pub fn nits(&self) -> Option<f32> {
        Some(f32::from_bits(self.0.load(Ordering::Relaxed))).filter(|nits| *nits > 0.0)
    }
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
struct Params {
    spread: [f32; 2],
    scale: f32,
    headroom: f32,
}

struct Target {
    size: (u32, u32),
    texture: ID3D11Texture2D,
    view: ID3D11RenderTargetView,
}

pub struct ToneMapper {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    buffer: ID3D11Buffer,
    params: Option<Params>,
    inputs: Vec<(usize, ID3D11ShaderResourceView)>,
    target: Option<Target>,
    peak: f32,
}

fn compile(entry: PCSTR, profile: PCSTR) -> Result<Vec<u8>> {
    let source = include_str!("hdr.hlsl");
    let (mut code, mut errors): (Option<ID3DBlob>, Option<ID3DBlob>) = (None, None);
    let bytes = |blob: &ID3DBlob| unsafe { std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()) }.to_vec();
    let result = unsafe { D3DCompile(source.as_ptr() as *const _, source.len(), s!("hdr.hlsl"), None, None, entry, profile, 0, 0, &mut code, Some(&mut errors)) };
    result.with_context(|| errors.as_ref().map(|blob| String::from_utf8_lossy(&bytes(blob)).into_owned()).unwrap_or_default())?;
    Ok(bytes(&code.context("shader vazio")?))
}

impl ToneMapper {
    pub fn new(device: &ID3D11Device, context: &ID3D11DeviceContext, peak: f32) -> Result<Self> {
        let (vertex_code, pixel_code) = (compile(s!("vertex"), s!("vs_5_0"))?, compile(s!("pixel"), s!("ps_5_0"))?);
        let (mut vertex, mut pixel, mut sampler, mut buffer) = (None, None, None, None);
        let sampler_desc = D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, ..Default::default() };
        let buffer_desc = D3D11_BUFFER_DESC { ByteWidth: size_of::<Params>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
        unsafe {
            device.CreateVertexShader(&vertex_code, None, Some(&mut vertex))?;
            device.CreatePixelShader(&pixel_code, None, Some(&mut pixel))?;
            device.CreateSamplerState(&sampler_desc, Some(&mut sampler))?;
            device.CreateBuffer(&buffer_desc, None, Some(&mut buffer))?;
        }
        Ok(Self {
            device: device.clone(),
            context: context.clone(),
            vertex: vertex.context("vertex shader")?,
            pixel: pixel.context("pixel shader")?,
            sampler: sampler.context("sampler")?,
            buffer: buffer.context("constant buffer")?,
            params: None,
            inputs: Vec::new(),
            target: None,
            peak,
        })
    }

    fn input(&mut self, source: &ID3D11Texture2D) -> Result<ID3D11ShaderResourceView> {
        let key = Interface::as_raw(source) as usize;
        if let Some((_, view)) = self.inputs.iter().find(|(known, _)| *known == key) {
            return Ok(view.clone());
        }
        let mut view = None;
        unsafe { self.device.CreateShaderResourceView(source, None, Some(&mut view)) }?;
        let view = view.context("shader resource view")?;
        if self.inputs.len() >= 4 {
            self.inputs.remove(0);
        }
        self.inputs.push((key, view.clone()));
        Ok(view)
    }

    fn resize_target(&mut self, size: (u32, u32)) -> Result<()> {
        if self.target.as_ref().is_some_and(|target| target.size == size) {
            return Ok(());
        }
        let bind = (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32;
        let texture = crate::gpu::tex2d(&self.device, size.0, size.1, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, bind, 0)?;
        let mut view = None;
        unsafe { self.device.CreateRenderTargetView(&texture, None, Some(&mut view)) }?;
        self.target = Some(Target { size, texture, view: view.context("render target view")? });
        Ok(())
    }

    pub fn render(&mut self, source: &ID3D11Texture2D, from: (u32, u32), to: (u32, u32), white: f32) -> Result<ID3D11Texture2D> {
        let input = self.input(source)?;
        self.resize_target(to)?;
        let target = self.target.as_ref().context("render target")?;
        let spread = |from: u32, to: u32| (from as f32 / to as f32 - 1.0).max(0.0) * 0.25 / from as f32;
        let params = Params { spread: [spread(from.0, to.0), spread(from.1, to.1)], scale: 80.0 / white, headroom: (self.peak / white).max(1.0) };
        let viewport = D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: to.0 as f32, Height: to.1 as f32, MinDepth: 0.0, MaxDepth: 1.0 };
        unsafe {
            if self.params != Some(params) {
                self.context.UpdateSubresource(&self.buffer, 0, None, &params as *const _ as *const _, 0, 0);
                self.params = Some(params);
            }
            self.context.IASetInputLayout(None);
            self.context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.VSSetShader(&self.vertex, None);
            self.context.PSSetShader(&self.pixel, None);
            self.context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            self.context.PSSetConstantBuffers(0, Some(&[Some(self.buffer.clone())]));
            self.context.PSSetShaderResources(0, Some(&[Some(input)]));
            self.context.RSSetViewports(Some(&[viewport]));
            self.context.OMSetRenderTargets(Some(&[Some(target.view.clone())]), None);
            self.context.Draw(3, 0);
            self.context.PSSetShaderResources(0, Some(&[None]));
            self.context.OMSetRenderTargets(None, None);
        }
        Ok(target.texture.clone())
    }

    pub fn device_lost(&self) -> bool {
        unsafe { self.device.GetDeviceRemovedReason() }.is_err()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;

    fn render(pixels: &[[f32; 3]], from: (u32, u32), to: (u32, u32), white: f32, peak: f32) -> Vec<[u8; 3]> {
        let (mut device, mut context) = (None, None);
        unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, Default::default(), Default::default(), None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) }.unwrap();
        let (device, context) = (device.unwrap(), context.unwrap());
        let texels: Vec<[f32; 4]> = pixels.iter().map(|nits| [nits[0] / 80.0, nits[1] / 80.0, nits[2] / 80.0, 1.0]).collect();
        let desc = D3D11_TEXTURE2D_DESC { Width: from.0, Height: from.1, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R32G32B32A32_FLOAT, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, ..Default::default() };
        let data = D3D11_SUBRESOURCE_DATA { pSysMem: texels.as_ptr() as *const _, SysMemPitch: from.0 * 16, SysMemSlicePitch: 0 };
        let mut source = None;
        unsafe { device.CreateTexture2D(&desc, Some(&data), Some(&mut source)) }.unwrap();
        let output = ToneMapper::new(&device, &context, peak).unwrap().render(&source.unwrap(), from, to, white).unwrap();
        let (mut staging, mut bytes) = (None, Vec::new());
        crate::gpu::copy_bgra(&device, &context, &output, to.0, to.1, DXGI_FORMAT_B8G8R8A8_UNORM, &mut staging, &mut bytes).unwrap();
        bytes.chunks_exact(4).map(|p| [p[2], p[1], p[0]]).collect()
    }

    fn row(nits: &[f32], white: f32, peak: f32) -> Vec<u8> {
        let pixels: Vec<[f32; 3]> = nits.iter().map(|n| [*n; 3]).collect();
        render(&pixels, (nits.len() as u32, 1), (nits.len() as u32, 1), white, peak).iter().map(|p| p[0]).collect()
    }

    #[test]
    fn desktop_colors_survive() {
        let srgb = |value: u8| if value <= 10 { value as f32 / 255.0 / 12.92 } else { ((value as f32 / 255.0 + 0.055) / 1.055).powf(2.4) };
        let levels = [0u8, 5, 10, 40, 90, 128, 180, 200, 230];
        for white in [80.0, 200.0, 480.0] {
            let nits: Vec<f32> = levels.iter().map(|level| srgb(*level) * white).collect();
            for (seen, level) in row(&nits, white, 1000.0).iter().zip(levels) {
                assert!(seen.abs_diff(level) <= 1, "{level} virou {seen} com branco em {white}");
            }
        }
    }

    #[test]
    fn highlights_keep_detail_up_to_the_peak() {
        let seen = row(&[100.0, 160.0, 200.0, 300.0, 500.0, 1000.0, 4000.0], 200.0, 1000.0);
        assert!(seen[..6].windows(2).all(|pair| pair[0] < pair[1]), "{seen:?}");
        assert_eq!(seen[5..], [255, 255]);
        assert!(seen[2] >= 240, "{seen:?}");
    }

    #[test]
    fn display_without_headroom_keeps_pure_white() {
        assert_eq!(row(&[480.0, 1000.0], 480.0, 400.0), [255, 255]);
    }

    #[test]
    fn bright_colors_keep_their_hue() {
        let seen = render(&[[1500.0, 750.0, 150.0]], (1, 1), (1, 1), 200.0, 1000.0)[0];
        assert!(seen[0] > seen[1] && seen[1] > seen[2] && seen[2] < 110, "{seen:?}");
    }

    #[test]
    fn shrinking_averages_the_whole_area() {
        let checker: Vec<[f32; 3]> = (0..36).map(|i| [if (i % 6 + i / 6) % 2 == 0 { 100.0 } else { 0.0 }; 3]).collect();
        let seen = render(&checker, (6, 6), (3, 3), 200.0, 1000.0);
        assert!(seen.iter().all(|p| p[0].abs_diff(137) <= 1), "{seen:?}");
    }
}
