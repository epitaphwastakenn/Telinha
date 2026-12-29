use crate::gpu::{self, GpuScaler};
use crate::hdr::{self, ToneMapper, WhiteLevel};
use crate::resize::Scaler;
use anyhow::Result;
use crossbeam_channel::{Receiver, Select, Sender, bounded};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows_capture::{
    capture::{Context, GraphicsCaptureApiHandler},
    graphics_capture_api::InternalCaptureControl,
    monitor::Monitor,
    settings::{
        ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
        MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
    },
};

pub struct VideoFrame {
    pub data: Vec<u8>,
    pub texture: Option<Arc<ID3D11Texture2D>>,
    pub width: u32,
    pub height: u32,
    pub native_width: u32,
    pub native_height: u32,
    pub nv12: bool,
    pub gpu: bool,
    pub captured_at: Instant,
}

struct CaptureFlags {
    tx: Sender<VideoFrame>,
    min_interval: Duration,
    dst: Option<(u32, u32)>,
    white: WhiteLevel,
    peak: Option<f32>,
    stop: Arc<AtomicBool>,
}

struct Source {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    texture: ID3D11Texture2D,
    format: DXGI_FORMAT,
    size: (u32, u32),
    native: (u32, u32),
}

struct FrameSink {
    tx: Sender<VideoFrame>,
    scaler: Option<Sender<VideoFrame>>,
    min_interval: Duration,
    next_frame: Instant,
    dst: Option<(u32, u32)>,
    white: WhiteLevel,
    tone: Option<ToneMapper>,
    gpu: Option<GpuScaler>,
    gpu_failed: bool,
    stop: Arc<AtomicBool>,
    bgra_staging: Option<(u32, u32, DXGI_FORMAT, ID3D11Texture2D)>,
    pack_buf: Vec<u8>,
    callbacks: u32,
    accepted: u32,
    dropped: u32,
    convert_us: u64,
    last_log: Instant,
}

impl GraphicsCaptureApiHandler for FrameSink {
    type Flags = CaptureFlags;
    type Error = anyhow::Error;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        crate::priority::raise_thread();
        crate::priority::raise_gpu(&ctx.device);
        let tone = ctx.flags.peak.map(|peak| ToneMapper::new(&ctx.device, &ctx.device_context, peak)).transpose()?;
        Ok(Self {
            tx: ctx.flags.tx,
            scaler: None,
            min_interval: ctx.flags.min_interval,
            next_frame: Instant::now(),
            dst: ctx.flags.dst,
            white: ctx.flags.white,
            tone,
            gpu: None,
            gpu_failed: false,
            stop: ctx.flags.stop,
            bgra_staging: None,
            pack_buf: Vec::new(),
            callbacks: 0,
            accepted: 0,
            dropped: 0,
            convert_us: 0,
            last_log: Instant::now(),
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut windows_capture::frame::Frame<'_>,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        self.callbacks += 1;
        let shown = shown_at(frame);
        let mut now = Instant::now();
        let white = self.white.nits();
        if white.is_some() != self.tone.is_some() {
            eprintln!("[Captura] HDR do monitor mudou, reiniciando a captura");
            self.end(control);
            return Ok(());
        }
        if self.dst.is_some() {
            self.rest();
            self.await_room();
            now = Instant::now();
        }
        if now + self.min_interval / 4 < self.next_frame || self.outlet().is_full() {
            self.dropped += 1;
            self.log_stats(now);
            return Ok(());
        }
        self.next_frame = (self.next_frame + self.min_interval).max(now);
        let t0 = Instant::now();
        let source = match self.source(frame, white) {
            Ok(source) => source,
            Err(e) => {
                eprintln!("[Captura] conversão de HDR falhou ({e:#}), voltando para a captura comum");
                if !self.tone.as_ref().is_some_and(ToneMapper::device_lost) {
                    hdr::set_enabled(false);
                }
                self.end(control);
                return Ok(());
            }
        };
        let vf = match self.dst {
            Some(dst) if !self.gpu_failed => match self.try_gpu(&source, dst) {
                Ok(vf) => vf,
                Err(e) => {
                    eprintln!("[Captura] GPU preprocess indisponível ({e:#}), usando CPU");
                    self.gpu_failed = true;
                    self.gpu = None;
                    self.cpu_bgra(&source)?
                }
            },
            _ => self.cpu_bgra(&source)?,
        };
        self.convert_us += t0.elapsed().as_micros() as u64;
        self.accepted += 1;
        if let Some(dst) = self.dst.filter(|_| vf.texture.is_none() && self.scaler.is_none()) {
            self.scaler = Some(scale_apart(dst, self.tx.clone()));
        }
        let _ = self.outlet().try_send(VideoFrame { captured_at: shown, ..vf });
        self.log_stats(now);
        if self.dst.is_some() {
            self.rest();
        }
        Ok(())
    }
}

fn shown_at(frame: &windows_capture::frame::Frame<'_>) -> Instant {
    let now = Instant::now();
    let (mut ticks, mut rate) = (0i64, 0i64);
    let read = unsafe { QueryPerformanceCounter(&mut ticks).and_then(|()| QueryPerformanceFrequency(&mut rate)) };
    let (Ok(()), Ok(shown), true) = (read, frame.timestamp(), rate > 0) else { return now };
    let age = (ticks as i128 * 10_000_000 / rate as i128) as i64 - shown.Duration;
    now.checked_sub(Duration::from_micros(age.clamp(0, 2_000_000) as u64 / 10)).unwrap_or(now)
}

impl FrameSink {
    fn rest(&self) {
        let due = self.next_frame.checked_sub(self.min_interval / 4).unwrap_or(self.next_frame);
        while !self.stop.load(Ordering::Relaxed)
            && let Some(left) = due.checked_duration_since(Instant::now()).filter(|left| !left.is_zero())
        {
            std::thread::sleep(left.min(Duration::from_millis(16)));
        }
    }

    fn await_room(&self) {
        let mut room = Select::new();
        room.send(self.outlet());
        while !self.stop.load(Ordering::Relaxed) && room.ready_timeout(Duration::from_millis(10)).is_err() {}
    }

    fn end(&mut self, control: InternalCaptureControl) {
        self.tx = bounded(1).0;
        self.scaler = None;
        control.stop();
    }

    fn outlet(&self) -> &Sender<VideoFrame> {
        self.scaler.as_ref().unwrap_or(&self.tx)
    }

    fn source(&mut self, frame: &windows_capture::frame::Frame<'_>, white: Option<f32>) -> Result<Source> {
        let native = (frame.width(), frame.height());
        let (device, context) = (frame.device().clone(), frame.device_context().clone());
        if let (Some(tone), Some(white)) = (self.tone.as_mut(), white) {
            let size = self.dst.map_or(native, |(w, h)| (w & !1, h & !1));
            let texture = tone.render(frame.as_raw_texture(), native, size, white)?;
            return Ok(Source { device, context, texture, format: DXGI_FORMAT_B8G8R8A8_UNORM, size, native });
        }
        Ok(Source { device, context, texture: frame.as_raw_texture().clone(), format: frame.desc().Format, size: native, native })
    }

    fn log_stats(&mut self, now: Instant) {
        if !crate::debug_capture() || now.duration_since(self.last_log) < Duration::from_secs(2) {
            return;
        }
        let dt = now.duration_since(self.last_log).as_secs_f64().max(0.001);
        let avg = if self.accepted > 0 {
            self.convert_us as f64 / self.accepted as f64 / 1000.0
        } else {
            0.0
        };
        eprintln!(
            "[Captura] callbacks={:.0}/s accept={:.0}/s drop={:.0}/s convert={:.2}ms gpu={} hdr={}",
            self.callbacks as f64 / dt,
            self.accepted as f64 / dt,
            self.dropped as f64 / dt,
            avg,
            self.gpu.is_some(),
            self.tone.is_some()
        );
        self.callbacks = 0;
        self.accepted = 0;
        self.dropped = 0;
        self.convert_us = 0;
        self.last_log = now;
    }

    fn try_gpu(&mut self, source: &Source, dst: (u32, u32)) -> Result<VideoFrame> {
        let (w, h) = source.size;
        if !self.gpu.as_ref().is_some_and(|g| g.matches(w, h, source.format, dst)) {
            self.gpu = Some(GpuScaler::new(&source.device, &source.context, w, h, source.format, dst.0, dst.1)?);
        }
        let gpu = self.gpu.as_mut().unwrap();
        let tex = gpu.blit(&source.texture)?;
        Ok(VideoFrame {
            data: Vec::new(),
            texture: Some(tex),
            width: gpu.dst_w,
            height: gpu.dst_h,
            native_width: source.native.0,
            native_height: source.native.1,
            nv12: true,
            gpu: true,
            captured_at: Instant::now(),
        })
    }

    fn cpu_bgra(&mut self, source: &Source) -> Result<VideoFrame> {
        let (w, h) = source.size;
        gpu::copy_bgra(&source.device, &source.context, &source.texture, w, h, source.format, &mut self.bgra_staging, &mut self.pack_buf)?;
        Ok(VideoFrame {
            data: std::mem::take(&mut self.pack_buf),
            texture: None,
            width: w,
            height: h,
            native_width: source.native.0,
            native_height: source.native.1,
            nv12: false,
            gpu: false,
            captured_at: Instant::now(),
        })
    }
}

impl VideoFrame {
    pub fn d3d_device(&self) -> Option<windows::Win32::Graphics::Direct3D11::ID3D11Device> {
        unsafe { self.texture.as_ref()?.GetDevice().ok() }
    }
}

#[derive(Clone, Debug)]
pub struct MonitorInfo {
    pub handle: isize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub primary: bool,
}

fn monitor_rect(handle: *mut std::ffi::c_void) -> Result<(i32, i32, u32, u32, bool)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: RECT::default(),
        rcWork: RECT::default(),
        dwFlags: 0,
    };
    if !unsafe { GetMonitorInfoW(HMONITOR(handle), &mut info).as_bool() } {
        anyhow::bail!("falha ao ler o retângulo do monitor");
    }
    let r = info.rcMonitor;
    Ok((
        r.left,
        r.top,
        (r.right - r.left) as u32,
        (r.bottom - r.top) as u32,
        info.dwFlags & 1 != 0,
    ))
}

pub fn monitor_bounds(handle: isize) -> Result<(i32, i32, u32, u32)> {
    let (x, y, width, height, _) = monitor_rect(handle as *mut std::ffi::c_void)?;
    Ok((x, y, width, height))
}

pub fn list_monitors() -> Result<Vec<MonitorInfo>> {
    let mut monitors = Vec::new();
    let mut unnamed = 0;
    for m in Monitor::enumerate()? {
        let handle = m.as_raw_hmonitor();
        let (x, y, width, height, primary) = monitor_rect(handle)?;
        let name = m
            .name()
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                unnamed += 1;
                format!("Tela {unnamed}")
            });
        monitors.push(MonitorInfo {
            handle: handle as isize,
            name,
            width,
            height,
            x,
            y,
            primary,
        });
    }
    monitors.sort_by_key(|m| (m.x, m.y));
    Ok(monitors)
}

pub struct CaptureSession {
    stop: Arc<AtomicBool>,
    control: windows_capture::capture::CaptureControl<FrameSink, anyhow::Error>,
}

impl CaptureSession {
    pub fn stop(self) -> Result<()> {
        self.stop.store(true, Ordering::Relaxed);
        self.control.stop()?;
        Ok(())
    }
}

fn min_interval(fps: u32) -> MinimumUpdateIntervalSettings {
    if windows_capture::graphics_capture_api::GraphicsCaptureApi::is_minimum_update_interval_supported()
        .unwrap_or(false)
    {
        MinimumUpdateIntervalSettings::Custom(Duration::from_secs_f64(1.0 / f64::from(fps)))
    } else {
        MinimumUpdateIntervalSettings::Default
    }
}

// Windows 10 lacks IsBorderRequired (Windows 11+) and older builds lack IsCursorCaptureEnabled;
// asking for either there makes the whole capture fail, so fall back to the system default.
fn border() -> DrawBorderSettings {
    if windows_capture::graphics_capture_api::GraphicsCaptureApi::is_border_settings_supported()
        .unwrap_or(false)
    {
        DrawBorderSettings::WithoutBorder
    } else {
        DrawBorderSettings::Default
    }
}

fn cursor_or_default(cursor: CursorCaptureSettings) -> CursorCaptureSettings {
    if windows_capture::graphics_capture_api::GraphicsCaptureApi::is_cursor_settings_supported()
        .unwrap_or(false)
    {
        cursor
    } else {
        CursorCaptureSettings::Default
    }
}

fn begin_capture<
    T: TryInto<windows_capture::settings::GraphicsCaptureItemType> + Send + 'static,
>(
    item: T,
    cursor: CursorCaptureSettings,
    format: ColorFormat,
    flags: CaptureFlags,
) -> Result<CaptureSession> {
    let fps_cap = min_interval((1.0 / flags.min_interval.as_secs_f64()).round().max(1.0) as u32);
    let stop = flags.stop.clone();
    let settings = Settings::new(
        item,
        cursor_or_default(cursor),
        border(),
        SecondaryWindowSettings::Default,
        fps_cap,
        DirtyRegionSettings::Default,
        format,
        flags,
    );
    Ok(CaptureSession {
        stop,
        control: FrameSink::start_free_threaded(settings)?,
    })
}

fn open(handle: isize, fps: u32, tx: Sender<VideoFrame>, dst: Option<(u32, u32)>) -> Result<CaptureSession> {
    let monitor = Monitor::from_raw_hmonitor(handle as *mut std::ffi::c_void);
    let white = WhiteLevel::follow(handle);
    let peak = white.nits().map(|_| hdr::peak_luminance(handle));
    let format = if peak.is_some() { ColorFormat::Rgba16F } else { ColorFormat::Bgra8 };
    let min_interval = Duration::from_secs_f64(1.0 / f64::from(fps));
    begin_capture(monitor, CursorCaptureSettings::WithCursor, format, CaptureFlags { tx, min_interval, dst, white, peak, stop: Arc::default() })
}

pub fn start(
    handle: isize,
    fps: u32,
    tx: Sender<VideoFrame>,
    dst: Option<(u32, u32)>,
) -> Result<CaptureSession> {
    if handle == 0 {
        anyhow::bail!("nenhum monitor selecionado");
    }
    let hdr = hdr::sdr_white(handle).is_ok_and(|white| white.is_some());
    match open(handle, fps, tx.clone(), dst) {
        Err(e) if hdr => {
            eprintln!("[Captura] captura em HDR indisponível ({e:#}), usando a comum");
            hdr::set_enabled(false);
            open(handle, fps, tx, dst).inspect_err(|_| hdr::set_enabled(true))
        }
        opened => opened,
    }
}

fn scale_apart(dst: (u32, u32), tx: Sender<VideoFrame>) -> Sender<VideoFrame> {
    let (raw_tx, raw_rx) = bounded(1);
    std::thread::spawn(move || {
        let mut scaler = Scaler::new(dst);
        while let Ok(frame) = raw_rx.recv() {
            if let Ok(scaled) = scaler.scale(frame)
                && tx.send(scaled).is_err()
            {
                break;
            }
        }
    });
    raw_tx
}

/// Starts capture and returns the receiver of scaled frames at the target resolution.
pub fn start_pipeline(handle: isize, cfg_fps: u32, dst: (u32, u32)) -> Result<(CaptureSession, Receiver<VideoFrame>)> {
    let (tx, rx) = bounded(1);
    let session = start(handle, cfg_fps, tx, Some(dst))?;
    Ok((session, rx))
}
