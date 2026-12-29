#![allow(non_upper_case_globals)]
use anyhow::{Context as _, Result};
use sealscreen_engine::{capture, codec::{EncoderSpec, H264Encoder, Tier}};
use std::sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering}};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCSTR, s, w};

const heavyShader: &str = "
cbuffer Info : register(b0) { uint rounds; float time; float2 pad; };
float4 vs(uint id : SV_VertexID) : SV_Position { return float4(id == 2 ? 3 : -1, id == 1 ? 3 : -1, 0, 1); }
float4 ps(float4 at : SV_Position) : SV_Target {
    float v = at.x * 0.001 + time;
    for (uint i = 0; i < rounds; i++) v = sin(v * 1.7 + at.y * 0.001) + cos(v);
    return float4(v, v * 0.5, 1 - v, 1);
}";

unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let (mut device, mut context) = (None, None);
    unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) }?;
    Ok((device.context("device")?, context.context("context")?))
}

fn compile(entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
    let mut blob = None;
    unsafe { D3DCompile(heavyShader.as_ptr().cast(), heavyShader.len(), None, None, None, entry, target, 0, 0, &mut blob, None) }?;
    let blob = blob.context("shader")?;
    Ok(unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()) }.to_vec())
}

fn game(origin: (i32, i32), size: (i32, i32), rate: f64, rounds: u32, running: Arc<AtomicBool>, presented: Arc<AtomicU32>) -> Result<()> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW { lpfnWndProc: Some(window_proc), hInstance: instance.into(), lpszClassName: w!("TelinhaPace"), ..Default::default() };
        RegisterClassW(&class);
        let window = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT, w!("TelinhaPace"), w!("ritmo"), WS_POPUP, origin.0, origin.1, size.0, size.1, None, None, Some(instance.into()), None)?;
        let (device, context) = device()?;
        let factory: IDXGIFactory2 = device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 { Width: size.0 as u32, Height: size.1 as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 3, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, ..Default::default() };
        let chain: IDXGISwapChain3 = factory.CreateSwapChainForHwnd(&device, window, &desc, None, None)?.cast()?;
        let heavy = {
            let (vs, ps) = (compile(s!("vs"), s!("vs_5_0"))?, compile(s!("ps"), s!("ps_5_0"))?);
            let (mut vertex, mut pixel, mut buffer) = (None, None, None);
            device.CreateVertexShader(&vs, None, Some(&mut vertex))?;
            device.CreatePixelShader(&ps, None, Some(&mut pixel))?;
            device.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut buffer))?;
            let mut target = None;
            let texture = D3D11_TEXTURE2D_DESC { Width: 2560, Height: 1440, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R8G8B8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
            device.CreateTexture2D(&texture, None, Some(&mut target))?;
            let mut view = None;
            device.CreateRenderTargetView(&target.context("alvo")?, None, Some(&mut view))?;
            (vertex, pixel, buffer.context("buffer")?, view)
        };
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let started = Instant::now();
        let mut next = Instant::now();
        while running.load(Ordering::Relaxed) {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
            if rounds > 0 {
                let info = [rounds, started.elapsed().as_secs_f32().to_bits(), 0, 0];
                context.UpdateSubresource(&heavy.2, 0, None, info.as_ptr().cast(), 16, 0);
                context.PSSetConstantBuffers(0, Some(&[Some(heavy.2.clone())]));
                context.VSSetShader(heavy.0.as_ref(), None);
                context.PSSetShader(heavy.1.as_ref(), None);
                context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                context.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: 2560., Height: 1440., MaxDepth: 1., ..Default::default() }]));
                context.OMSetRenderTargets(Some(&[heavy.3.clone()]), None);
                context.Draw(3, 0);
            }
            let buffer: ID3D11Texture2D = chain.GetBuffer(chain.GetCurrentBackBufferIndex())?;
            let mut view = None;
            device.CreateRenderTargetView(&buffer, None, Some(&mut view))?;
            let view = view.context("view")?;
            let context1: ID3D11DeviceContext1 = context.cast()?;
            context1.ClearView(&view, &[0.1, 0.1, 0.12, 1.0], None);
            let left = (started.elapsed().as_secs_f64() * 400.) as i32 % size.0;
            context1.ClearView(&view, &[0.4, 0.8, 1.0, 1.0], Some(&[RECT { left, top: 0, right: left + 24, bottom: size.1 }]));
            chain.Present(if rate <= 0. { 1 } else { 0 }, DXGI_PRESENT(0)).ok()?;
            presented.fetch_add(1, Ordering::Relaxed);
            if rate > 0. {
                next += Duration::from_secs_f64(1. / rate);
                if let Some(left) = next.checked_duration_since(Instant::now()) {
                    std::thread::sleep(left);
                } else {
                    next = Instant::now();
                }
            }
        }
        DestroyWindow(window)?;
    }
    Ok(())
}

fn spread(values: &mut [f64]) -> String {
    if values.is_empty() {
        return "sem dados".into();
    }
    values.sort_by(f64::total_cmp);
    let at = |share: f64| values[((values.len() - 1) as f64 * share) as usize];
    format!("mediana {:.1}, p95 {:.1}, p99 {:.1}, pior {:.1} ms", at(0.5), at(0.95), at(0.99), at(1.))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let number = |at: usize, fallback: f64| args.get(at).and_then(|v| v.parse::<f64>().ok()).unwrap_or(fallback);
    let (fps, rate, rounds, seconds, height) = (number(1, 60.) as u32, number(2, 0.), number(3, 0.) as u32, number(4, 6.), number(5, 1080.) as u32);
    let width = height * 16 / 9;
    let monitor = capture::list_monitors()?.into_iter().find(|m| m.primary).context("monitor")?;
    let (running, presented) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicU32::new(0)));
    let size = (320, 60);
    let origin = (monitor.x + monitor.width as i32 - size.0 - 12, monitor.y + monitor.height as i32 - size.1 - 60);
    let window = std::thread::spawn({
        let (running, presented) = (running.clone(), presented.clone());
        move || game(origin, size, rate, rounds, running, presented)
    });
    std::thread::sleep(Duration::from_millis(600));
    let (session, frames) = capture::start_pipeline(monitor.handle, fps, (width, height))?;
    let first = frames.recv_timeout(Duration::from_secs(3))?;
    let mut encoder = H264Encoder::open(EncoderSpec { width, height, fps, kbps: 6_000 }, first.d3d_device().as_ref(), Tier::Gpu)?;
    encoder.force_keyframe();
    let warm = Instant::now();
    while warm.elapsed() < Duration::from_millis(800) {
        if let Ok(frame) = frames.recv_timeout(Duration::from_millis(100)) {
            let _ = encoder.encode_frame(&frame, frame.captured_at)?;
        }
    }
    let begun = presented.load(Ordering::Relaxed);
    let start = Instant::now();
    let (mut gaps, mut encode, mut last) = (Vec::new(), Vec::new(), None::<Instant>);
    let (mut captured, mut units, mut empty) = (0u32, 0usize, 0u32);
    while start.elapsed().as_secs_f64() < seconds {
        let Ok(frame) = frames.recv_timeout(Duration::from_millis(100)) else { continue };
        captured += 1;
        if let Some(last) = last.replace(frame.captured_at) {
            gaps.push(frame.captured_at.saturating_duration_since(last).as_secs_f64() * 1000.);
        }
        let begin = Instant::now();
        let out = encoder.encode_frame(&frame, frame.captured_at)?;
        encode.push(begin.elapsed().as_secs_f64() * 1000.);
        units += out.len();
        empty += out.is_empty() as u32;
    }
    let shown = (presented.load(Ordering::Relaxed) - begun) as f64 / start.elapsed().as_secs_f64();
    running.store(false, Ordering::Relaxed);
    let _ = window.join();
    session.stop()?;
    println!("alvo {fps}, jogo {shown:.0} fps, carga {rounds}: captura {:.1}/s, enviados {:.1}/s, sem saida na hora {empty}", captured as f64 / seconds, units as f64 / seconds);
    println!("    intervalo: {}", spread(&mut gaps));
    println!("    encode:    {}", spread(&mut encode));
    Ok(())
}
