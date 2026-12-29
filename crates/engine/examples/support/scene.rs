use anyhow::{Context as _, Result};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::{PCSTR, s};

const scene: &str = "
cbuffer Info : register(b0) { float time; float width; float height; float still; uint stamp; uint3 unused; };
float hash(float2 p) { p = frac(p * float2(123.34, 456.21)); p += dot(p, p + 45.32); return frac(p.x * p.y); }
float noise(float2 p) { float2 i = floor(p), f = frac(p); f = f * f * (3 - 2 * f); return lerp(lerp(hash(i), hash(i + float2(1, 0)), f.x), lerp(hash(i + float2(0, 1)), hash(i + float2(1, 1)), f.x), f.y); }
float fbm(float2 p) { float v = 0, a = 0.5; for (int i = 0; i < 6; i++) { v += a * noise(p); p = p * 2.07 + 3.1; a *= 0.55; } return v; }
float4 vs(uint id : SV_VertexID) : SV_Position { return float4(id == 2 ? 3 : -1, id == 1 ? 3 : -1, 0, 1); }
float4 ps(float4 at : SV_Position) : SV_Target {
    float2 uv = (at.xy - 0.5 * float2(width, height)) / height;
    float t = still > 0.5 ? 1.0 : time;
    float flick = floor(t / 1.5) * 0.9 + smoothstep(0, 0.18, frac(t / 1.5) * 1.5) * 0.9;
    float yaw = flick + sin(t * 0.7) * 0.25;
    float pitch = sin(t * 0.9) * 0.05;
    float3 ray = normalize(float3(uv.x, -uv.y + pitch, 0.8));
    float3 dir = float3(ray.x * cos(yaw) + ray.z * sin(yaw), ray.y, -ray.x * sin(yaw) + ray.z * cos(yaw));
    float3 color;
    if (dir.y < -0.005) {
        float d = 1.6 / -dir.y;
        float2 ground = dir.xz * d + float2(t * 2.5, t * 6.0);
        float detail = fbm(ground * 3.0), broad = noise(ground * 0.25);
        color = lerp(float3(0.16, 0.24, 0.08), float3(0.42, 0.33, 0.2), broad) * (0.45 + detail * 1.1);
        color *= 0.8 + 0.4 * step(0.72, noise(ground * 9.0));
        color = lerp(color, float3(0.55, 0.65, 0.75), saturate(d / 90.0));
    } else {
        float2 sky = dir.xz / (dir.y + 0.15);
        color = lerp(float3(0.62, 0.72, 0.82), float3(0.2, 0.4, 0.75), saturate(dir.y * 2));
        color = lerp(color, 0.95, smoothstep(0.5, 0.8, fbm(sky * 1.2 + t * 0.03)) * 0.8);
        float hill = fbm(float2(atan2(dir.x, dir.z) * 4.0, 1.0)) * 0.22;
        if (dir.y < hill) color = float3(0.12, 0.2, 0.12) * (0.6 + fbm(float2(atan2(dir.x, dir.z) * 40.0, dir.y * 60.0)));
    }
    for (int i = 0; i < 6; i++) {
        float2 center = float2(sin(t * (0.8 + i * 0.23) + i * 2.0) * 0.8, 0.08 + 0.05 * i + cos(t * (1.1 + i * 0.17) + i) * 0.1);
        float2 offset = (uv - center) * (7.0 - i * 0.6);
        if (abs(offset.x) < 0.35 && abs(offset.y) < 0.8) color = lerp(float3(0.7, 0.2, 0.15), float3(0.2, 0.25, 0.6), frac(i * 0.37)) * (0.4 + fbm(offset * 9.0 + i));
    }
    if (at.y > height - 70 && at.x < 460) { float2 cell = floor(at.xy / 3); color = hash(cell) > 0.55 && frac(at.y / 24) < 0.6 ? 0.95 : 0.08; }
    if (at.x > width - 260 && at.y < 260) { float2 map = at.xy * 0.05 + floor(t * 4.0); color = float3(0.1, 0.15, 0.1) + step(0.6, noise(map)) * 0.5; }
    if (stamp > 0 && at.y > 100 && at.y < 132 && at.x < 32 * 32) color = (stamp >> (uint)(at.x / 32)) & 1;
    return float4(color, 1);
}";

fn compile(entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
    let (mut blob, mut errors) = (None, None);
    let made = unsafe { D3DCompile(scene.as_ptr().cast(), scene.len(), None, None, None, entry, target, 0, 0, &mut blob, Some(&mut errors)) };
    if let (Err(error), Some(text)) = (&made, errors) {
        let text = unsafe { std::slice::from_raw_parts(text.GetBufferPointer().cast::<u8>(), text.GetBufferSize()) };
        anyhow::bail!("{error}: {}", String::from_utf8_lossy(text));
    }
    let blob = blob.context("shader")?;
    Ok(unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()) }.to_vec())
}

pub struct Scene {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    shaders: (Option<ID3D11VertexShader>, Option<ID3D11PixelShader>),
    info: ID3D11Buffer,
    pub target: ID3D11Texture2D,
    view: Option<ID3D11RenderTargetView>,
    size: (u32, u32),
}

impl Scene {
    pub fn new(width: u32, height: u32) -> Result<Self> {
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
            let (device, context) = (device.context("device")?, context.context("context")?);
            let (vs, ps) = (compile(s!("vs"), s!("vs_5_0"))?, compile(s!("ps"), s!("ps_5_0"))?);
            let (mut vertex, mut pixel, mut info, mut target, mut view) = (None, None, None, None, None);
            device.CreateVertexShader(&vs, None, Some(&mut vertex))?;
            device.CreatePixelShader(&ps, None, Some(&mut pixel))?;
            device.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: 32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut info))?;
            let desc = D3D11_TEXTURE2D_DESC { Width: width, Height: height, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, ..Default::default() };
            device.CreateTexture2D(&desc, None, Some(&mut target))?;
            let target = target.context("alvo")?;
            device.CreateRenderTargetView(&target, None, Some(&mut view))?;
            Ok(Self { device, context, shaders: (vertex, pixel), info: info.context("info")?, target, view, size: (width, height) })
        }
    }

    pub fn draw(&self, time: f32, still: bool, stamp: u32) {
        let (width, height) = self.size;
        unsafe {
            let info = [time.to_bits(), (width as f32).to_bits(), (height as f32).to_bits(), (still as u32 as f32).to_bits(), stamp, 0, 0, 0];
            self.context.UpdateSubresource(&self.info, 0, None, info.as_ptr().cast(), 16, 0);
            self.context.PSSetConstantBuffers(0, Some(&[Some(self.info.clone())]));
            self.context.VSSetShader(self.shaders.0.as_ref(), None);
            self.context.PSSetShader(self.shaders.1.as_ref(), None);
            self.context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: width as f32, Height: height as f32, MaxDepth: 1., ..Default::default() }]));
            self.context.OMSetRenderTargets(Some(&[self.view.clone()]), None);
            self.context.Draw(3, 0);
        }
    }
}

