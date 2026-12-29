use anyhow::{Context as _, Result};
use sealscreen_engine::{capture, gpu::GpuScaler, hdr::{self, ToneMapper}};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::{GetStockObject, HBRUSH, WHITE_BRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::*;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::System::WindowsProgramming::QueryProcessCycleTime;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, w};
use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::settings::{ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings, MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings};

fn bars() -> Vec<[f32; 3]> {
    let gray = [0.0, 20.0, 80.0, 160.0, 240.0, 360.0, 480.0, 600.0, 800.0, 1000.0, 1500.0, 4000.0].map(|nits: f32| [nits; 3]);
    let color = [[480.0, 0.0, 0.0], [1500.0, 0.0, 0.0], [0.0, 480.0, 0.0], [0.0, 1500.0, 0.0], [0.0, 0.0, 1500.0], [1500.0, 750.0, 150.0]];
    gray.into_iter().chain(color).collect()
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let (mut device, mut context) = (None, None);
    unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) }?;
    Ok((device.context("device")?, context.context("context")?))
}

fn pattern_window(origin: (i32, i32), size: (i32, i32), running: Arc<AtomicBool>) -> Result<()> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW { lpfnWndProc: Some(window_proc), hInstance: instance.into(), lpszClassName: w!("TelinhaHdrProbe"), ..Default::default() };
        RegisterClassW(&class);
        let window = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("TelinhaHdrProbe"), w!("HDR"), WS_POPUP, origin.0, origin.1, size.0, size.1, None, None, Some(instance.into()), None)?;
        let (device, context) = device()?;
        let factory: IDXGIFactory2 = device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 { Width: size.0 as u32, Height: size.1 as u32, Format: DXGI_FORMAT_R16G16B16A16_FLOAT, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, ..Default::default() };
        let chain: IDXGISwapChain3 = factory.CreateSwapChainForHwnd(&device, window, &desc, None, None)?.cast()?;
        chain.SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709)?;
        let context: ID3D11DeviceContext1 = context.cast()?;
        let plain = WNDCLASSW { lpfnWndProc: Some(window_proc), hInstance: instance.into(), lpszClassName: w!("TelinhaSdrProbe"), hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0), ..Default::default() };
        RegisterClassW(&plain);
        let white = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("TelinhaSdrProbe"), w!("SDR"), WS_POPUP, origin.0 - 120, origin.1, 100, size.1, None, None, Some(instance.into()), None)?;
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let _ = ShowWindow(white, SW_SHOWNOACTIVATE);
        let bars = bars();
        let step = size.0 / bars.len() as i32;
        let started = Instant::now();
        while running.load(Ordering::Relaxed) {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
            let buffer: ID3D11Texture2D = chain.GetBuffer(chain.GetCurrentBackBufferIndex())?;
            let mut view = None;
            device.CreateRenderTargetView(&buffer, None, Some(&mut view))?;
            let view = view.context("view")?;
            for (index, nits) in bars.iter().enumerate() {
                let left = index as i32 * step;
                let color = [nits[0] / 80.0, nits[1] / 80.0, nits[2] / 80.0, 1.0];
                context.ClearView(&view, &color, Some(&[RECT { left, top: 0, right: left + step, bottom: size.1 }]));
            }
            let left = (Instant::now() - started).as_millis() as i32 / 4 % size.0;
            context.ClearView(&view, &[0.5, 0.5, 0.5, 1.0], Some(&[RECT { left, top: 0, right: left + 40, bottom: 8 }]));
            chain.Present(1, DXGI_PRESENT(0)).ok()?;
        }
        DestroyWindow(white)?;
        DestroyWindow(window)?;
        Ok(())
    }
}

struct RawFrame {
    data: Vec<u8>,
    width: usize,
    float: bool,
}

struct RawSink {
    out: crossbeam_channel::Sender<RawFrame>,
    seen: u32,
}

impl GraphicsCaptureApiHandler for RawSink {
    type Flags = crossbeam_channel::Sender<RawFrame>;
    type Error = anyhow::Error;

    fn new(ctx: Context<Self::Flags>) -> Result<Self> {
        Ok(Self { out: ctx.flags, seen: 0 })
    }

    fn on_frame_arrived(&mut self, frame: &mut windows_capture::frame::Frame<'_>, control: InternalCaptureControl) -> Result<()> {
        self.seen += 1;
        if self.seen < 20 {
            return Ok(());
        }
        let (mut staging, mut data) = (None, Vec::new());
        sealscreen_engine::gpu::copy_bgra(frame.device(), frame.device_context(), frame.as_raw_texture(), frame.width(), frame.height(), frame.desc().Format, &mut staging, &mut data)?;
        let _ = self.out.try_send(RawFrame { data, width: frame.width() as usize, float: frame.desc().Format == DXGI_FORMAT_R16G16B16A16_FLOAT });
        control.stop();
        Ok(())
    }
}

fn raw_capture(handle: isize, format: ColorFormat) -> Result<RawFrame> {
    let (out, frames) = crossbeam_channel::bounded(1);
    let monitor = windows_capture::monitor::Monitor::from_raw_hmonitor(handle as *mut std::ffi::c_void);
    let settings = Settings::new(monitor, CursorCaptureSettings::WithoutCursor, DrawBorderSettings::WithoutBorder, SecondaryWindowSettings::Default, MinimumUpdateIntervalSettings::Default, DirtyRegionSettings::Default, format, out);
    let session = RawSink::start_free_threaded(settings).map_err(|error| anyhow::anyhow!("{error}"))?;
    let frame = frames.recv_timeout(Duration::from_secs(5))?;
    let _ = session.stop();
    Ok(frame)
}

fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let (exponent, fraction) = ((bits >> 10 & 31) as i32, (bits & 1023) as f32);
    sign * if exponent == 0 { fraction * 2f32.powi(-24) } else { (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15) }
}

fn pixel(frame: &RawFrame, x: usize, y: usize) -> [f32; 3] {
    if frame.float {
        let at = (y * frame.width + x) * 8;
        [0, 2, 4].map(|c| half(u16::from_le_bytes([frame.data[at + c], frame.data[at + c + 1]])))
    } else {
        let at = (y * frame.width + x) * 4;
        [2, 1, 0].map(|c| frame.data[at + c] as f32)
    }
}

struct Pattern {
    running: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<Result<()>>,
}

impl Pattern {
    fn show(origin: (i32, i32), size: (i32, i32)) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let thread = std::thread::spawn({
            let running = running.clone();
            move || pattern_window(origin, size, running)
        });
        std::thread::sleep(Duration::from_millis(500));
        Self { running, thread }
    }

    fn close(self) -> Result<()> {
        self.running.store(false, Ordering::Relaxed);
        self.thread.join().unwrap()
    }
}

fn engine_capture(handle: isize) -> Result<RawFrame> {
    let (tx, frames) = crossbeam_channel::bounded(1);
    let session = capture::start(handle, 60, tx, None)?;
    for _ in 0..10 {
        frames.recv_timeout(Duration::from_secs(5))?;
    }
    let frame = frames.recv_timeout(Duration::from_secs(5))?;
    session.stop()?;
    Ok(RawFrame { width: frame.width as usize, data: frame.data, float: false })
}

fn colors(monitor: &capture::MonitorInfo) -> Result<()> {
    let size = (720, 160);
    let offset = (monitor.width as i32 - size.0 - 20, monitor.height as i32 - size.1 - 70);
    let pattern = Pattern::show((monitor.x + offset.0, monitor.y + offset.1), size);
    let shots = (raw_capture(monitor.handle, ColorFormat::Rgba16F), raw_capture(monitor.handle, ColorFormat::Bgra8), engine_capture(monitor.handle));
    pattern.close()?;
    let (float, before, after) = (shots.0?, shots.1?, shots.2?);
    let bars = bars();
    let step = size.0 as usize / bars.len();
    let middle = offset.1 as usize + size.1 as usize / 2;
    let differences: Vec<u8> = before.data.chunks_exact(4).zip(after.data.chunks_exact(4)).enumerate().filter(|(at, _)| at / before.width < offset.1 as usize - 20).map(|(_, (a, b))| (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)).collect();
    let within = |limit: u8| differences.iter().filter(|d| **d <= limit).count() as f64 * 100.0 / differences.len() as f64;
    println!("resto da tela, antes x agora: iguais {:.2}%, ate 1 nivel {:.2}%, ate 3 niveis {:.2}% ({} cores na tela)", within(0), within(1), within(3), before.data.chunks_exact(4).collect::<std::collections::HashSet<_>>().len());
    let summary = |frame: &RawFrame| {
        let peaks: Vec<u8> = frame.data.chunks_exact(4).take(frame.width * (offset.1 as usize - 20)).map(|p| p[0].max(p[1]).max(p[2])).collect();
        format!("brilho medio {:.0}, estourados {:.1}%", peaks.iter().map(|v| *v as f64).sum::<f64>() / peaks.len() as f64, peaks.iter().filter(|v| **v == 255).count() as f64 * 100.0 / peaks.len() as f64)
    };
    println!("resto da tela: antes {} | agora {}", summary(&before), summary(&after));
    println!("{:<24} {:<24} {:<16} {:<16}", "nits", "Rgba16F", "antes", "agora");
    let line = |label: String, x: usize| {
        let bytes = |frame: &RawFrame| format!("{:?}", pixel(frame, x, middle).map(|v| v as u8));
        println!("{label:<24} {:<24} {:<16} {:<16}", format!("{:.2?}", pixel(&float, x, middle)), bytes(&before), bytes(&after));
    };
    line("janela SDR branca".into(), offset.0 as usize - 70);
    for (index, nits) in bars.iter().enumerate() {
        line(format!("{nits:?}"), offset.0 as usize + index * step + step / 2);
    }
    Ok(())
}

struct GpuClock {
    context: ID3D11DeviceContext,
    disjoint: ID3D11Query,
    start: ID3D11Query,
    end: ID3D11Query,
}

impl GpuClock {
    fn new(device: &ID3D11Device, context: &ID3D11DeviceContext) -> Result<Self> {
        let query = |kind| -> Result<ID3D11Query> {
            let mut query = None;
            unsafe { device.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut query)) }?;
            query.context("query")
        };
        Ok(Self { context: context.clone(), disjoint: query(D3D11_QUERY_TIMESTAMP_DISJOINT)?, start: query(D3D11_QUERY_TIMESTAMP)?, end: query(D3D11_QUERY_TIMESTAMP)? })
    }

    fn read<T: Default>(&self, query: &ID3D11Query) -> Result<T> {
        while !self.ready(query) {
            std::thread::yield_now();
        }
        let mut value = T::default();
        unsafe { self.context.GetData(query, Some(&mut value as *mut T as *mut _), size_of::<T>() as u32, 0) }?;
        Ok(value)
    }

    fn ready(&self, query: &ID3D11Query) -> bool {
        let code = unsafe { (Interface::vtable(&self.context).GetData)(Interface::as_raw(&self.context), Interface::as_raw(query), std::ptr::null_mut(), 0, 0) };
        code.0 == 0
    }

    fn time(&self, work: &mut dyn FnMut() -> Result<()>) -> Result<Option<f64>> {
        unsafe {
            self.context.Begin(&self.disjoint);
            self.context.End(&self.start);
        }
        work()?;
        unsafe {
            self.context.End(&self.end);
            self.context.End(&self.disjoint);
            self.context.Flush();
        }
        let info: D3D11_QUERY_DATA_TIMESTAMP_DISJOINT = self.read(&self.disjoint)?;
        let (start, end): (u64, u64) = (self.read(&self.start)?, self.read(&self.end)?);
        Ok((!info.Disjoint.as_bool()).then(|| (end - start) as f64 * 1000.0 / info.Frequency as f64))
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(f64::NAN)
}

fn cost() -> Result<()> {
    let (device, context) = device()?;
    let clock = GpuClock::new(&device, &context)?;
    println!("{:<26} {:>12} {:>12} {:>12}", "tela -> envio", "antes", "agora", "so o shader");
    for (from, to) in [((1920, 1080), (1280, 720)), ((2560, 1440), (1920, 1080)), ((2560, 1440), (2560, 1440)), ((3840, 2160), (1920, 1080))] {
        let texture = |format, size: (u32, u32)| -> Result<ID3D11Texture2D> {
            let desc = D3D11_TEXTURE2D_DESC { Width: size.0, Height: size.1, MipLevels: 1, ArraySize: 1, Format: format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, ..Default::default() };
            let (mut texture, mut view) = (None, None);
            unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture)) }?;
            let texture = texture.context("texture")?;
            unsafe { device.CreateRenderTargetView(&texture, None, Some(&mut view)) }?;
            unsafe { context.ClearRenderTargetView(&view.context("view")?, &[3.0, 6.0, 9.0, 1.0]) };
            Ok(texture)
        };
        let (bytes, float) = (texture(DXGI_FORMAT_B8G8R8A8_UNORM, from)?, texture(DXGI_FORMAT_R16G16B16A16_FLOAT, from)?);
        let mut direct = GpuScaler::new(&device, &context, from.0, from.1, DXGI_FORMAT_B8G8R8A8_UNORM, to.0, to.1)?;
        let mut convert = GpuScaler::new(&device, &context, to.0, to.1, DXGI_FORMAT_B8G8R8A8_UNORM, to.0, to.1)?;
        let mut tone = ToneMapper::new(&device, &context, 1000.0)?;
        let sustained = |work: &mut dyn FnMut() -> Result<ID3D11Texture2D>| -> Result<f64> {
            let (mut staging, mut data) = (None, Vec::new());
            let mut spans = Vec::new();
            for _ in 0..7 {
                sealscreen_engine::gpu::copy_nv12(&device, &context, &work()?, to.0, to.1, &mut staging, &mut data)?;
                let start = Instant::now();
                for _ in 0..200 {
                    work()?;
                }
                sealscreen_engine::gpu::copy_nv12(&device, &context, &work()?, to.0, to.1, &mut staging, &mut data)?;
                spans.push(start.elapsed().as_secs_f64() * 1000.0 / 201.0);
            }
            Ok(median(spans))
        };
        let whole = (sustained(&mut || Ok((*direct.blit(&bytes)?).clone()))?, sustained(&mut || Ok((*convert.blit(&tone.render(&float, from, to, 200.0)?)?).clone()))?);
        let mut shader = Vec::<f64>::new();
        for round in 0..400 {
            let sample = clock.time(&mut || tone.render(&float, from, to, 200.0).map(drop))?;
            if let (true, Some(sample)) = (round >= 50, sample) {
                shader.push(sample);
            }
        }
        println!("{:<26} {:>9.3} ms {:>9.3} ms {:>9.3} ms", format!("{}x{} -> {}x{}", from.0, from.1, to.0, to.1), whole.0, whole.1, median(shader));
    }
    Ok(())
}

struct GpuUsage {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl GpuUsage {
    fn new() -> Result<Self> {
        let (mut query, mut counter) = (PDH_HQUERY::default(), PDH_HCOUNTER::default());
        unsafe {
            anyhow::ensure!(PdhOpenQueryW(None, 0, &mut query) == 0, "PdhOpenQuery");
            anyhow::ensure!(PdhAddEnglishCounterW(query, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut counter) == 0, "PdhAddEnglishCounter");
            PdhCollectQueryData(query);
        }
        Ok(Self { query, counter })
    }

    fn read(&self) -> Vec<(String, f64)> {
        unsafe {
            PdhCollectQueryData(self.query);
            let (mut size, mut count) = (0, 0);
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
            let mut buffer = vec![0u64; size as usize / 8 + 1];
            let items = buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items)) != 0 {
                return Vec::new();
            }
            std::slice::from_raw_parts(items, count as usize).iter().map(|item| (item.szName.to_string().unwrap_or_default(), item.FmtValue.Anonymous.doubleValue)).collect()
        }
    }
}

fn cpu_cycles() -> (u64, u64) {
    let mut cycles = 0;
    let _ = unsafe { QueryProcessCycleTime(GetCurrentProcess(), &mut cycles) };
    (cycles, unsafe { std::arch::x86_64::_rdtsc() })
}

fn live(monitor: &capture::MonitorInfo, dwm: &str) -> Result<()> {
    let own = format!("pid_{}_", std::process::id());
    let dwm = format!("pid_{dwm}_");
    let modes = ["sem captura", "antes (Bgra8)", "agora (HDR)"];
    let mut results = [const { Vec::<[f64; 7]>::new() }; 3];
    let mut run = || -> Result<()> {
        for round in 0..18 {
            let mode = [0, 1, 2, 2, 1, 0][round % 6];
            hdr::set_enabled(mode == 2);
            let session = if mode == 0 { None } else { Some(capture::start_pipeline(monitor.handle, 60, (1920, 1080))?) };
            let drain = |span: Duration| {
                let (start, mut frames) = (Instant::now(), 0);
                while start.elapsed() < span {
                    match &session {
                        Some((_, incoming)) => frames += incoming.recv_timeout(Duration::from_millis(50)).is_ok() as u32,
                        None => std::thread::sleep(Duration::from_millis(50)),
                    }
                }
                frames as f64 / start.elapsed().as_secs_f64()
            };
            drain(Duration::from_millis(600));
            let (usage, cpu) = (GpuUsage::new()?, cpu_cycles());
            let fps = drain(Duration::from_millis(1900));
            let (used, spent) = (usage.read(), cpu_cycles());
            let sum = |pid: &str, video: bool| used.iter().filter(|(name, _)| name.starts_with(pid) && name.to_lowercase().contains("video") == video).map(|(_, value)| value).sum::<f64>();
            let cpu = (spent.0 - cpu.0) as f64 / (spent.1 - cpu.1) as f64 * 100.0;
            results[mode].push([sum(&own, false), sum(&own, true), sum(&dwm, false), sum(&dwm, true), cpu, fps, sum("pid_", false)]);
            if let Some((session, _)) = session {
                session.stop()?;
            }
        }
        Ok(())
    };
    run()?;
    println!("{:<16} {:>9} {:>10} {:>9} {:>10} {:>12} {:>10} {:>8}", "mediana [min-max]", "app 3D", "app video", "dwm 3D", "dwm video", "CPU 1 nucleo", "quadros/s", "total 3D");
    for (name, rows) in modes.iter().zip(&results) {
        let cells: Vec<String> = (0..7).map(|column| {
            let mut values: Vec<f64> = rows.iter().map(|row| row[column]).collect();
            values.sort_by(f64::total_cmp);
            format!("{:.2} [{:.2}-{:.2}]", median(values.clone()), values[0], values[values.len() - 1])
        }).collect();
        println!("{name:<16} {}", cells.join("  "));
    }
    Ok(())
}

fn switching(monitor: &capture::MonitorInfo) -> Result<()> {
    let size = (320, 120);
    let pattern = Pattern::show((monitor.x + monitor.width as i32 - size.0 - 20, monitor.y + monitor.height as i32 - size.1 - 70), size);
    let run = || -> Result<()> {
        let (mut session, mut frames) = capture::start_pipeline(monitor.handle, 60, (1920, 1080))?;
        for on in [false, true] {
            for _ in 0..30 {
                frames.recv_timeout(Duration::from_secs(3))?;
            }
            hdr::set_enabled(on);
            let start = Instant::now();
            while !matches!(frames.recv_timeout(Duration::from_secs(3)), Err(crossbeam_channel::RecvTimeoutError::Disconnected)) {
                anyhow::ensure!(start.elapsed() < Duration::from_secs(5), "a captura não reiniciou");
            }
            let ended = start.elapsed();
            (session, frames) = capture::start_pipeline(monitor.handle, 60, (1920, 1080))?;
            frames.recv_timeout(Duration::from_secs(3))?;
            println!("HDR {}: captura encerrada em {ended:.0?}, de volta em {:.0?}", if on { "ligado" } else { "desligado" }, start.elapsed() - ended);
        }
        session.stop()
    };
    let outcome = run();
    pattern.close()?;
    outcome
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("colors");
    if mode == "cost" {
        return cost();
    }
    let index: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let monitors = capture::list_monitors()?;
    for (index, monitor) in monitors.iter().enumerate() {
        let start = Instant::now();
        let white = hdr::sdr_white(monitor.handle)?;
        println!("{index}: {} {}x{} branco SDR {white:?} pico {} (consulta em {:.2?})", monitor.name, monitor.width, monitor.height, hdr::peak_luminance(monitor.handle), start.elapsed());
    }
    let monitor = monitors.get(index).context("monitor")?;
    match mode {
        "live" => live(monitor, args.get(3).context("pid do dwm")?),
        "switch" => switching(monitor),
        _ => colors(monitor),
    }
}
