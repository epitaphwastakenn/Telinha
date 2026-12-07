#[cfg(windows)]
mod imp {
//! Topmost click-through overlay windows that draw multiple concurrent viewer pings AND
//! live laser pointers (with each viewer's circular avatar photo + display name badge and
//! customizable styles/sizes) directly on the screensharer's physical monitor.

use crossbeam_channel::{Receiver, Sender, unbounded};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    ffi::c_void,
    mem::size_of,
    path::PathBuf,
    ptr::null_mut,
    sync::{Arc, OnceLock},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM},
        Graphics::Gdi::{
            AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
            CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HDC,
            HGDIOBJ, SelectObject,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, HWND_TOPMOST, MSG,
            PM_REMOVE, PeekMessageW, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
            SetWindowDisplayAffinity, SetWindowPos, ShowWindow, TranslateMessage, ULW_ALPHA,
            UpdateLayeredWindow, WDA_EXCLUDEFROMCAPTURE, WNDCLASSW, WS_EX_LAYERED,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    core::w,
};

const PING_SIDE: i32 = 320;
const MAX_ACTIVE_PINGS: usize = 16;

const LASER_SIDE: i32 = 640;
const LASER_TTL: f32 = 0.52;
const LASER_TRAIL_DURATION: f32 = 0.36;
const MAX_ACTIVE_LASERS: usize = 16;

const MAX_ACTIVE_STROKES: usize = 160;
const MAX_STROKE_POINTS: usize = 1500;

const AVATAR_DIAM: u32 = 22;
const DEFAULT_AVATAR_PNG: &[u8] = include_bytes!("../../../web/public/avatar.png");

pub struct PingRequest {
    pub monitor: isize,
    pub user_id: String,
    pub display_name: String,
    pub avatar_version: i64,
    pub avatar_bytes: Option<Arc<Vec<u8>>>,
    pub x: f32,
    pub y: f32,
    pub color: u32,
    pub style: u8,
    pub scale: f32,
    pub duration: f32,
    pub show_label: bool,
}

pub struct LaserRequest {
    pub monitor: isize,
    pub user_id: String,
    pub display_name: String,
    pub avatar_version: i64,
    pub avatar_bytes: Option<Arc<Vec<u8>>>,
    pub pos: Option<(f32, f32)>,
    pub pts: Vec<(f32, f32)>,
    pub color: u32,
    pub style: u8,
    pub scale: f32,
    pub max_trail_px: f32,
    pub trail_duration: f32,
    pub show_label: bool,
}

pub struct DrawRequest {
    pub monitor: isize,
    pub user_id: String,
    pub stroke_id: String,
    pub pts: Vec<(f32, f32)>,
    pub color: u32,
    pub width: u8,
    pub scale: f32,
}

pub struct DrawClearRequest {
    pub user_id: Option<String>,
    pub stroke_id: Option<String>,
    pub clear_all: bool,
}

pub struct ReactionRequest {
    pub monitor: isize,
    pub emoji: String,
    pub sprite_png: Option<Vec<u8>>,
    pub scale: f32,
}

pub struct GifRequest {
    pub monitor: isize,
    pub user_id: String,
    pub display_name: String,
    pub avatar_version: i64,
    pub avatar_bytes: Option<Arc<Vec<u8>>>,
    pub url: String,
    pub cover: f32,
    pub x: f32,
    pub y: f32,
    pub color: u32,
    pub show_label: bool,
    pub cutout: bool,
    pub seconds: f32,
    pub speed: f32,
}

struct GifFrames {
    width: usize,
    height: usize,
    frames: Vec<Vec<u32>>,
    ends: Vec<f32>,
}

impl GifFrames {
    fn index_at(&self, seconds: f32) -> usize {
        self.ends.partition_point(|&end| end <= seconds).min(self.frames.len() - 1)
    }

    fn span(&self, speed: f32, seconds: f32) -> f32 {
        if self.frames.len() <= 1 {
            return seconds.min(3.0);
        }
        (self.ends.last().copied().unwrap_or(0.0) / speed).clamp(0.1, seconds)
    }
}

struct ActiveGif {
    monitor: isize,
    user_id: String,
    display_name: String,
    avatar_version: i64,
    color: u32,
    show_label: bool,
    key: String,
    cover: f32,
    x: f32,
    y: f32,
    seconds: f32,
    speed: f32,
    duration: f32,
    requested: Instant,
    started: Option<Instant>,
    frames: Option<Arc<GifFrames>>,
    canvas: Option<MonitorCanvas>,
    painted: Option<usize>,
    presented: Option<(usize, u8)>,
}

struct GifState {
    active: Vec<ActiveGif>,
    cache: Vec<(String, Arc<GifFrames>)>,
    loading: HashSet<String>,
    tx: Sender<Command>,
}

impl GifState {
    fn playing(&self) -> bool {
        self.active.iter().any(|gif| gif.frames.is_some())
    }
}

const MAX_ACTIVE_REACTIONS: usize = 18;
const REACTION_DURATION: f32 = 2.35;
const REACTION_BOX_W: i32 = 184;
const REACTION_BOX_H: i32 = 340;

enum Command {
    Ping(PingRequest),
    Laser(LaserRequest),
    Draw(DrawRequest),
    DrawClear(DrawClearRequest),
    Reaction(ReactionRequest),
    Gif(GifRequest),
    GifLoaded { key: String, frames: Option<Arc<GifFrames>> },
    AvatarLoaded {
        user_id: String,
        avatar_version: i64,
        bytes: Vec<u8>,
    },
    Clear,
}

#[derive(Clone)]
struct ActiveReaction {
    monitor: isize,
    emoji: String,
    scale: f32,
    lane_x: f32,
    sway_amp: f32,
    sway_freq: f32,
    phase: f32,
    started: Instant,
}

#[derive(Clone)]
struct DrawStroke {
    user_id: String,
    stroke_id: String,
    monitor: isize,
    color: u32,
    width: u8,
    scale: f32,
    points_px: Vec<(f32, f32)>,
    bbox: (i32, i32, i32, i32),
}

#[derive(Clone)]
struct ActivePing {
    user_id: String,
    display_name: String,
    avatar_version: i64,
    screen_x: i32,
    screen_y: i32,
    color: u32,
    style: u8,
    scale: f32,
    duration: f32,
    show_label: bool,
    started: Instant,
}

struct ActiveLaser {
    user_id: String,
    display_name: String,
    avatar_version: i64,
    screen_x: i32,
    screen_y: i32,
    color: u32,
    style: u8,
    scale: f32,
    max_trail_px: f32,
    trail_duration: f32,
    show_label: bool,
    updated: Instant,
    trail: VecDeque<(i32, i32, Instant)>,
}

struct BadgeSprite {
    width: usize,
    height: usize,
    /// Premultiplied BGRA pixels
    pixels: Vec<u32>,
}

pub struct ScreenPingOverlay {
    tx: Sender<Command>,
}

impl ScreenPingOverlay {
    pub fn new() -> Self {
        let (tx, rx) = unbounded();
        let tx_bg = tx.clone();
        thread::Builder::new()
            .name("screen-ping-overlay".into())
            .spawn(move || run_overlay_loop(rx, tx_bg))
            .ok();
        Self { tx }
    }

    /// Shows a ping with customizable style, scale, duration, and user badge on `monitor`.
    pub fn trigger_full(&self, mut req: PingRequest) {
        req.x = req.x.clamp(0.0, 1.0);
        req.y = req.y.clamp(0.0, 1.0);
        req.scale = req.scale.clamp(0.6, 1.6);
        req.duration = req.duration.clamp(0.8, 6.0);
        let _ = self.tx.send(Command::Ping(req));
    }

    /// Backwards-compatible simple trigger.
    #[allow(dead_code)]
    pub fn trigger(&self, monitor: isize, x: f32, y: f32, color: u32) {
        self.trigger_full(PingRequest {
            monitor,
            user_id: String::new(),
            display_name: String::new(),
            avatar_version: 0,
            avatar_bytes: None,
            x,
            y,
            color,
            style: 0,
            scale: 1.0,
            duration: 2.6,
            show_label: false,
        });
    }

    /// Updates or clears a viewer's live laser pointer with full metadata.
    pub fn update_laser_full(&self, mut req: LaserRequest) {
        req.pos = req.pos.map(|(x, y)| (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)));
        for (px, py) in &mut req.pts {
            *px = px.clamp(0.0, 1.0);
            *py = py.clamp(0.0, 1.0);
        }
        req.scale = req.scale.clamp(0.6, 1.6);
        req.max_trail_px = if req.max_trail_px > 10.0 { req.max_trail_px.clamp(80.0, 560.0) } else { 380.0 };
        req.trail_duration = if req.trail_duration > 0.05 { req.trail_duration.clamp(0.12, 1.2) } else { LASER_TRAIL_DURATION };
        let _ = self.tx.send(Command::Laser(req));
    }

    /// Backwards-compatible simple laser update.
    #[allow(dead_code)]
    pub fn update_laser(
        &self,
        monitor: isize,
        user_id: impl Into<String>,
        pos: Option<(f32, f32)>,
        color: u32,
    ) {
        self.update_laser_full(LaserRequest {
            monitor,
            user_id: user_id.into(),
            display_name: String::new(),
            avatar_version: 0,
            avatar_bytes: None,
            pos,
            pts: Vec::new(),
            color,
            style: 0,
            scale: 1.0,
            max_trail_px: 380.0,
            trail_duration: LASER_TRAIL_DURATION,
            show_label: false,
        });
    }

    /// Appends points to a persistent freehand stroke drawn on `monitor`.
    pub fn update_draw(&self, mut req: DrawRequest) {
        if req.stroke_id.is_empty() {
            return;
        }
        for (px, py) in &mut req.pts {
            *px = px.clamp(0.0, 1.0);
            *py = py.clamp(0.0, 1.0);
        }
        req.width = req.width.min(2);
        req.scale = req.scale.clamp(0.6, 1.6);
        let _ = self.tx.send(Command::Draw(req));
    }

    /// Clears persistent strokes (all strokes, all strokes of one user, or one `stroke_id`).
    pub fn clear_drawings(&self, req: DrawClearRequest) {
        let _ = self.tx.send(Command::DrawClear(req));
    }

    /// Spawns a floating emoji reaction in the bottom-right margin of `monitor`.
    pub fn trigger_reaction(&self, mut req: ReactionRequest) {
        if req.emoji.is_empty() {
            return;
        }
        req.scale = req.scale.clamp(0.7, 1.5);
        let _ = self.tx.send(Command::Reaction(req));
    }

    pub fn show_gif(&self, mut req: GifRequest) {
        if !req.url.starts_with("https://") {
            return;
        }
        req.cover = req.cover.clamp(0.1, 1.0);
        req.x = req.x.clamp(0.0, 1.0);
        req.y = req.y.clamp(0.0, 1.0);
        req.seconds = if req.seconds.is_finite() { req.seconds.clamp(0.5, 5.0) } else { 5.0 };
        req.speed = if req.speed.is_finite() { req.speed.clamp(0.25, 3.0) } else { 1.0 };
        let _ = self.tx.send(Command::Gif(req));
    }

    /// Hides any active pings, lasers, and drawings immediately (e.g. when screen sharing stops).
    pub fn clear(&self) {
        let _ = self.tx.send(Command::Clear);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn resolve_screen_point(monitor: isize, x: f32, y: f32) -> Option<(i32, i32)> {
    let (mx, my, mw, mh) = sealscreen_engine::capture::monitor_bounds(monitor).ok()?;
    let sx = mx + (x * mw as f32).round() as i32;
    let sy = my + (y * mh as f32).round() as i32;
    Some((sx, sy))
}

struct LayeredCanvas {
    hwnd: HWND,
    mem_dc: HDC,
    dib: HGDIOBJ,
    old_obj: HGDIOBJ,
    bits: *mut u32,
    side: i32,
    visible: bool,
}

impl LayeredCanvas {
    unsafe fn create(class_name: windows::core::PCWSTR, side: i32) -> Option<Self> {
        unsafe {
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let ex_style = WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(
                ex_style,
                class_name,
                w!(""),
                WS_POPUP,
                0,
                0,
                side,
                side,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?;

            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);

            let mem_dc = CreateCompatibleDC(None);
            if mem_dc.is_invalid() {
                let _ = DestroyWindow(hwnd);
                return None;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: side,
                    biHeight: -side,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = null_mut();
            let Ok(dib) = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                let _ = DeleteDC(mem_dc);
                let _ = DestroyWindow(hwnd);
                return None;
            };
            if bits.is_null() {
                let _ = DeleteObject(dib.into());
                let _ = DeleteDC(mem_dc);
                let _ = DestroyWindow(hwnd);
                return None;
            }
            let old_obj = SelectObject(mem_dc, dib.into());
            Some(Self {
                hwnd,
                mem_dc,
                dib: dib.into(),
                old_obj,
                bits: bits as *mut u32,
                side,
                visible: false,
            })
        }
    }

    unsafe fn pixels_mut(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.side * self.side) as usize) }
    }

    unsafe fn present(&mut self, center_x: i32, center_y: i32) {
        unsafe {
            let dst = POINT {
                x: center_x - self.side / 2,
                y: center_y - self.side / 2,
            };
            let size = SIZE {
                cx: self.side,
                cy: self.side,
            };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&dst),
                Some(&size),
                Some(self.mem_dc),
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            if !self.visible {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    dst.x,
                    dst.y,
                    self.side,
                    self.side,
                    SWP_NOACTIVATE,
                );
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
    }

    unsafe fn hide(&mut self) {
        unsafe {
            if self.visible {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
                self.visible = false;
            }
        }
    }
}

impl Drop for LayeredCanvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mem_dc, self.old_obj);
            let _ = DeleteObject(self.dib);
            let _ = DeleteDC(self.mem_dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Full-monitor topmost click-through canvas for persistent freehand drawings (`WDA_EXCLUDEFROMCAPTURE`).
/// Only updates when a stroke chunk arrives or drawings are cleared (0% CPU while static).
struct MonitorCanvas {
    hwnd: HWND,
    mem_dc: HDC,
    dib: HGDIOBJ,
    old_obj: HGDIOBJ,
    bits: *mut u32,
    mx: i32,
    my: i32,
    width: i32,
    height: i32,
    visible: bool,
}

impl MonitorCanvas {
    unsafe fn create(
        class_name: windows::core::PCWSTR,
        mx: i32,
        my: i32,
        width: i32,
        height: i32,
    ) -> Option<Self> {
        if width <= 0 || height <= 0 || width > 16384 || height > 16384 {
            return None;
        }
        unsafe {
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let ex_style = WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(
                ex_style,
                class_name,
                w!(""),
                WS_POPUP,
                mx,
                my,
                width,
                height,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?;

            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);

            let mem_dc = CreateCompatibleDC(None);
            if mem_dc.is_invalid() {
                let _ = DestroyWindow(hwnd);
                return None;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = null_mut();
            let Ok(dib) = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                let _ = DeleteDC(mem_dc);
                let _ = DestroyWindow(hwnd);
                return None;
            };
            if bits.is_null() {
                let _ = DeleteObject(dib.into());
                let _ = DeleteDC(mem_dc);
                let _ = DestroyWindow(hwnd);
                return None;
            }
            let old_obj = SelectObject(mem_dc, dib.into());
            Some(Self {
                hwnd,
                mem_dc,
                dib: dib.into(),
                old_obj,
                bits: bits as *mut u32,
                mx,
                my,
                width,
                height,
                visible: false,
            })
        }
    }

    fn matches(&self, mx: i32, my: i32, width: i32, height: i32) -> bool {
        self.mx == mx && self.my == my && self.width == width && self.height == height
    }

    unsafe fn pixels_mut(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.width as usize) * (self.height as usize)) }
    }

    unsafe fn present(&mut self) {
        unsafe { self.present_alpha(255) }
    }

    unsafe fn present_alpha(&mut self, alpha: u8) {
        unsafe {
            let dst = POINT { x: self.mx, y: self.my };
            let size = SIZE {
                cx: self.width,
                cy: self.height,
            };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: alpha,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&dst),
                Some(&size),
                Some(self.mem_dc),
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                self.mx,
                self.my,
                self.width,
                self.height,
                SWP_NOACTIVATE,
            );
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
    }

    unsafe fn hide(&mut self) {
        unsafe {
            if self.visible {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
                self.visible = false;
            }
        }
    }
}

impl Drop for MonitorCanvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mem_dc, self.old_obj);
            let _ = DeleteObject(self.dib);
            let _ = DeleteDC(self.mem_dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Decodes raw image bytes into a center-cropped circular `diam x diam` premultiplied BGRA sprite.
fn decode_avatar_circle(bytes: &[u8], diam: u32) -> Option<Vec<u32>> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let side = w.min(h);
    let ox = (w - side) / 2;
    let oy = (h - side) / 2;
    let cropped = image::imageops::crop_imm(&img, ox, oy, side, side).to_image();
    let resized =
        image::imageops::resize(&cropped, diam, diam, image::imageops::FilterType::Triangle);

    let center = diam as f32 * 0.5;
    let radius = center - 0.5;
    let mut out = vec![0u32; (diam * diam) as usize];
    for py in 0..diam {
        let dy = py as f32 + 0.5 - center;
        for px in 0..diam {
            let dx = px as f32 + 0.5 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = (radius + 0.6 - dist).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let p = resized.get_pixel(px, py).0;
            let a = (p[3] as f32 / 255.0) * cov;
            let pr = (p[0] as f32 * a).round().clamp(0.0, 255.0) as u32;
            let pg = (p[1] as f32 * a).round().clamp(0.0, 255.0) as u32;
            let pb = (p[2] as f32 * a).round().clamp(0.0, 255.0) as u32;
            let pa = (a * 255.0).round().clamp(0.0, 255.0) as u32;
            out[(py * diam + px) as usize] = (pa << 24) | (pr << 16) | (pg << 8) | pb;
        }
    }
    Some(out)
}

fn default_avatar_circle() -> &'static Vec<u32> {
    static DEFAULT: OnceLock<Vec<u32>> = OnceLock::new();
    DEFAULT.get_or_init(|| {
        decode_avatar_circle(DEFAULT_AVATAR_PNG, AVATAR_DIAM)
            .unwrap_or_else(|| vec![0u32; (AVATAR_DIAM * AVATAR_DIAM) as usize])
    })
}

fn xml_escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            '\'' => "&apos;".into(),
            c if c.is_control() => " ".into(),
            c => c.to_string(),
        })
        .collect()
}

/// Renders the user's circular avatar + bold display name inside a dark glass pill with a
/// colored glowing border into a cached `BadgeSprite`.
fn build_badge_sprite(display_name: &str, color: u32, avatar_circle: &[u32]) -> Option<BadgeSprite> {
    use resvg::{tiny_skia, usvg};
    let clean_name = display_name.trim();
    if clean_name.is_empty() {
        return None;
    }
    let short_name: String = if clean_name.chars().count() > 22 {
        let mut s: String = clean_name.chars().take(21).collect();
        s.push('…');
        s
    } else {
        clean_name.to_string()
    };

    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        let windows = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let fonts_dir = PathBuf::from(windows).join("Fonts");
        let _ = db.load_font_file(fonts_dir.join("segoeuib.ttf"));
        let _ = db.load_font_file(fonts_dir.join("segoeui.ttf"));
        if db.is_empty() {
            db.load_system_fonts();
        }
        Arc::new(db)
    });

    // Brighten the text color slightly toward white so it is always crisp on dark glass
    let r_col = ((color >> 16) & 0xFF) as f32;
    let g_col = ((color >> 8) & 0xFF) as f32;
    let b_col = (color & 0xFF) as f32;
    let tr = (r_col + (255.0 - r_col) * 0.22).round().clamp(0.0, 255.0) as u8;
    let tg = (g_col + (255.0 - g_col) * 0.22).round().clamp(0.0, 255.0) as u8;
    let tb = (b_col + (255.0 - b_col) * 0.22).round().clamp(0.0, 255.0) as u8;

    let max_text_w = 200u32;
    let pill_h = 28usize;
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{max_text_w}" height="{pill_h}" viewBox="0 0 {max_text_w} {pill_h}"><text x="1" y="18.5" font-family="Segoe UI" font-weight="700" font-size="12.5" fill="#{tr:02X}{tg:02X}{tb:02X}">{}</text></svg>"##,
        xml_escape(&short_name)
    );
    let options = usvg::Options {
        fontdb: fonts.clone(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(&svg, &options).ok()?;
    let mut text_pixmap = tiny_skia::Pixmap::new(max_text_w, pill_h as u32)?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut text_pixmap.as_mut());

    // Measure actual rightmost painted pixel of text
    let mut text_w = 0usize;
    let tp = text_pixmap.pixels();
    for py in 0..pill_h {
        for px in 0..(max_text_w as usize) {
            if tp[py * (max_text_w as usize) + px].alpha() > 8 && px + 1 > text_w {
                text_w = px + 1;
            }
        }
    }
    if text_w == 0 {
        text_w = (short_name.chars().count() * 7).clamp(24, 160);
    }

    let avatar_d = AVATAR_DIAM as usize;
    let pad_left = 4usize;
    let gap = 6usize;
    let pad_right = 10usize;
    let text_x = pad_left + avatar_d + gap;
    let width = (text_x + text_w + pad_right).clamp(48, 250);
    let height = pill_h;
    let mut pixels = vec![0u32; width * height];

    let r_rad = height as f32 * 0.5;
    for py in 0..height {
        let fy = py as f32 + 0.5;
        let cy = r_rad;
        for px in 0..width {
            let fx = px as f32 + 0.5;
            let cx = fx.clamp(r_rad, width as f32 - r_rad);
            let dist = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();

            let cov = (r_rad + 0.5 - dist).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }

            // Border around the pill (1.3px thick)
            let border_d = (dist - (r_rad - 1.2)).abs();
            let border_cov = (1.15 - border_d).clamp(0.0, 1.0) * cov;

            let bg_a = 0.88 * cov;
            let brd_a = 0.82 * border_cov;

            let out_a = (brd_a + bg_a * (1.0 - brd_a)).clamp(0.0, 1.0);
            let out_r = r_col * brd_a + 12.0 * bg_a * (1.0 - brd_a);
            let out_g = g_col * brd_a + 14.0 * bg_a * (1.0 - brd_a);
            let out_b = b_col * brd_a + 20.0 * bg_a * (1.0 - brd_a);

            let pr = out_r.round().clamp(0.0, 255.0) as u32;
            let pg = out_g.round().clamp(0.0, 255.0) as u32;
            let pb = out_b.round().clamp(0.0, 255.0) as u32;
            let pa = (out_a * 255.0).round().clamp(0.0, 255.0) as u32;
            pixels[py * width + px] = (pa << 24) | (pr << 16) | (pg << 8) | pb;
        }
    }

    // Blit circular avatar at (pad_left, (height - avatar_d) / 2)
    let av_y0 = (height - avatar_d) / 2;
    if avatar_circle.len() == avatar_d * avatar_d {
        for ay in 0..avatar_d {
            for ax in 0..avatar_d {
                let src = avatar_circle[ay * avatar_d + ax];
                let sa = (src >> 24) & 0xFF;
                if sa == 0 {
                    continue;
                }
                let dst_idx = (av_y0 + ay) * width + (pad_left + ax);
                pixels[dst_idx] = blend_premul(pixels[dst_idx], src, 1.0);
            }
        }
    }

    // Blit rendered text at (text_x, 0)
    for ty in 0..height {
        for tx in 0..text_w {
            if text_x + tx >= width {
                break;
            }
            let p = tp[ty * (max_text_w as usize) + tx];
            if p.alpha() == 0 {
                continue;
            }
            let src = ((p.alpha() as u32) << 24)
                | ((p.red() as u32) << 16)
                | ((p.green() as u32) << 8)
                | (p.blue() as u32);
            let dst_idx = ty * width + (text_x + tx);
            pixels[dst_idx] = blend_premul(pixels[dst_idx], src, 1.0);
        }
    }

    Some(BadgeSprite {
        width,
        height,
        pixels,
    })
}

#[inline]
fn blend_premul(dst: u32, src: u32, opacity: f32) -> u32 {
    let sa = (((src >> 24) & 0xFF) as f32 * opacity).clamp(0.0, 255.0);
    if sa <= 0.5 {
        return dst;
    }
    let sr = ((src >> 16) & 0xFF) as f32 * opacity;
    let sg = ((src >> 8) & 0xFF) as f32 * opacity;
    let sb = (src & 0xFF) as f32 * opacity;

    let inv = 1.0 - (sa / 255.0);
    let da = ((dst >> 24) & 0xFF) as f32;
    let dr = ((dst >> 16) & 0xFF) as f32;
    let dg = ((dst >> 8) & 0xFF) as f32;
    let db = (dst & 0xFF) as f32;

    let oa = (sa + da * inv).round().clamp(0.0, 255.0) as u32;
    let or = (sr + dr * inv).round().clamp(0.0, 255.0) as u32;
    let og = (sg + dg * inv).round().clamp(0.0, 255.0) as u32;
    let ob = (sb + db * inv).round().clamp(0.0, 255.0) as u32;
    (oa << 24) | (or << 16) | (og << 8) | ob
}

fn blit_badge(
    canvas: &mut [u32],
    side: usize,
    badge: &BadgeSprite,
    dst_x: isize,
    dst_y: isize,
    opacity: f32,
) {
    if opacity <= 0.01 {
        return;
    }
    for by in 0..badge.height {
        let py = dst_y + by as isize;
        if py < 0 || py >= side as isize {
            continue;
        }
        let row = (py as usize) * side;
        for bx in 0..badge.width {
            let px = dst_x + bx as isize;
            if px < 0 || px >= side as isize {
                continue;
            }
            let src = badge.pixels[by * badge.width + bx];
            if (src >> 24) == 0 {
                continue;
            }
            let idx = row + px as usize;
            canvas[idx] = blend_premul(canvas[idx], src, opacity);
        }
    }
}

struct BadgeCache {
    avatars: HashMap<(String, i64), Arc<Vec<u32>>>,
    fetching: HashSet<(String, i64)>,
    badges: HashMap<(String, i64, String, u32), Arc<BadgeSprite>>,
    tx: Sender<Command>,
}

impl BadgeCache {
    fn new(tx: Sender<Command>) -> Self {
        Self {
            avatars: HashMap::new(),
            fetching: HashSet::new(),
            badges: HashMap::new(),
            tx,
        }
    }

    fn ingest_avatar(
        &mut self,
        user_id: &str,
        avatar_version: i64,
        avatar_bytes: Option<&Arc<Vec<u8>>>,
    ) {
        if user_id.is_empty() || avatar_version <= 0 {
            return;
        }
        let key = (user_id.to_string(), avatar_version);
        if self.avatars.contains_key(&key) {
            return;
        }
        if let Some(bytes) = avatar_bytes {
            if let Some(circle) = decode_avatar_circle(bytes, AVATAR_DIAM) {
                self.avatars.insert(key.clone(), Arc::new(circle));
                self.badges
                    .retain(|(u, v, _, _), _| !(u == user_id && *v == avatar_version));
                return;
            }
        }
        if self.fetching.insert(key.clone()) {
            let tx = self.tx.clone();
            let uid = user_id.to_string();
            thread::spawn(move || {
                if let Ok(bytes) = sealscreen_cloud::Api::load().avatar(&uid, avatar_version) {
                    let _ = tx.send(Command::AvatarLoaded {
                        user_id: uid,
                        avatar_version,
                        bytes,
                    });
                }
            });
        }
    }

    fn on_avatar_loaded(&mut self, user_id: String, avatar_version: i64, bytes: &[u8]) {
        self.fetching.remove(&(user_id.clone(), avatar_version));
        if let Some(circle) = decode_avatar_circle(bytes, AVATAR_DIAM) {
            self.avatars
                .insert((user_id.clone(), avatar_version), Arc::new(circle));
            self.badges
                .retain(|(u, v, _, _), _| !(u == &user_id && *v == avatar_version));
        }
    }

    fn get_badge(
        &mut self,
        user_id: &str,
        avatar_version: i64,
        display_name: &str,
        color: u32,
    ) -> Option<Arc<BadgeSprite>> {
        if display_name.trim().is_empty() {
            return None;
        }
        let has_custom = avatar_version > 0
            && self
                .avatars
                .contains_key(&(user_id.to_string(), avatar_version));
        let eff_version = if has_custom { avatar_version } else { 0 };
        let key = (
            user_id.to_string(),
            eff_version,
            display_name.to_string(),
            color,
        );
        if let Some(b) = self.badges.get(&key) {
            return Some(b.clone());
        }
        let avatar_pixels: &[u32] = if has_custom {
            self.avatars
                .get(&(user_id.to_string(), avatar_version))
                .map(|v| v.as_slice())
                .unwrap_or_else(|| default_avatar_circle().as_slice())
        } else {
            default_avatar_circle().as_slice()
        };
        let sprite = Arc::new(build_badge_sprite(display_name, color, avatar_pixels)?);
        if self.badges.len() > 64 {
            self.badges.clear();
        }
        self.badges.insert(key, sprite.clone());
        Some(sprite)
    }
}

fn clamp_screen_trail(trail: &mut VecDeque<(i32, i32, Instant)>, max_px: f32) {
    while trail.len() > 80 {
        trail.pop_front();
    }
    let mut total = 0.0f32;
    let mut cut_before = 0usize;
    for i in (1..trail.len()).rev() {
        let (x1, y1, _) = trail[i];
        let (x0, y0, t0) = trail[i - 1];
        let seg = (((x1 - x0) as f32).powi(2) + ((y1 - y0) as f32).powi(2)).sqrt();
        if total + seg > max_px {
            let remain = (max_px - total).max(0.0);
            if seg > 1e-3 && remain > 0.5 {
                let frac = remain / seg;
                let nx = (x1 as f32 + (x0 - x1) as f32 * frac).round() as i32;
                let ny = (y1 as f32 + (y0 - y1) as f32 * frac).round() as i32;
                trail[i - 1] = (nx, ny, t0);
                cut_before = i - 1;
            } else {
                cut_before = i;
            }
            break;
        }
        total += seg;
    }
    for _ in 0..cut_before {
        trail.pop_front();
    }
}

#[inline]
fn union_rect(slot: &mut Option<(i32, i32, i32, i32)>, r: (i32, i32, i32, i32)) {
    if r.0 > r.2 || r.1 > r.3 {
        return;
    }
    *slot = Some(match *slot {
        Some((x0, y0, x1, y1)) => (x0.min(r.0), y0.min(r.1), x1.max(r.2), y1.max(r.3)),
        None => r,
    });
}

#[inline]
fn stroke_radii(width: u8, scale: f32, res_scale: f32) -> (f32, f32) {
    let base = match width {
        0 => 2.0,
        2 => 6.2,
        _ => 3.6,
    };
    let radius = (base * scale * res_scale).max(1.2);
    let outline_r = radius + (1.6 * res_scale).max(1.0);
    (radius, outline_r)
}

fn apply_command(
    cmd: Command,
    active_pings: &mut Vec<ActivePing>,
    active_lasers: &mut HashMap<String, ActiveLaser>,
    active_strokes: &mut Vec<DrawStroke>,
    active_reactions: &mut Vec<ActiveReaction>,
    emoji_sprites: &mut HashMap<String, Arc<BadgeSprite>>,
    reaction_seq: &mut u32,
    draw_dirty_rect: &mut Option<(i32, i32, i32, i32)>,
    draw_cleared_all: &mut bool,
    cache: &mut BadgeCache,
    gifs: &mut GifState,
) {
    match cmd {
        Command::Ping(req) => {
            cache.ingest_avatar(&req.user_id, req.avatar_version, req.avatar_bytes.as_ref());
            if let Some((screen_x, screen_y)) = resolve_screen_point(req.monitor, req.x, req.y) {
                if active_pings.len() >= MAX_ACTIVE_PINGS {
                    active_pings.remove(0);
                }
                active_pings.push(ActivePing {
                    user_id: req.user_id,
                    display_name: req.display_name,
                    avatar_version: req.avatar_version,
                    screen_x,
                    screen_y,
                    color: req.color,
                    style: req.style,
                    scale: req.scale,
                    duration: req.duration,
                    show_label: req.show_label,
                    started: Instant::now(),
                });
            }
        }
        Command::Laser(req) => {
            cache.ingest_avatar(&req.user_id, req.avatar_version, req.avatar_bytes.as_ref());
            if let Some((x, y)) = req.pos {
                if let Some((screen_x, screen_y)) = resolve_screen_point(req.monitor, x, y) {
                    let now = Instant::now();
                    let key = if req.user_id.is_empty() {
                        format!("color:{:06x}", req.color)
                    } else {
                        req.user_id.clone()
                    };
                    let mut screen_pts: Vec<(i32, i32)> = req
                        .pts
                        .iter()
                        .filter_map(|&(px, py)| resolve_screen_point(req.monitor, px, py))
                        .collect();
                    if screen_pts.is_empty() {
                        screen_pts.push((screen_x, screen_y));
                    }
                    if let Some(laser) = active_lasers.get_mut(&key) {
                        laser.screen_x = screen_x;
                        laser.screen_y = screen_y;
                        laser.color = req.color;
                        laser.style = req.style;
                        laser.scale = req.scale;
                        laser.max_trail_px = req.max_trail_px;
                        laser.trail_duration = req.trail_duration;
                        laser.show_label = req.show_label;
                        if !req.display_name.is_empty() {
                            laser.display_name = req.display_name;
                            laser.avatar_version = req.avatar_version;
                        }
                        laser.updated = now;
                        for (sx, sy) in screen_pts {
                            let should_push = laser.trail.back().is_none_or(|&(lx, ly, _)| {
                                (sx - lx).pow(2) + (sy - ly).pow(2) >= 4
                            });
                            if should_push {
                                laser.trail.push_back((sx, sy, now));
                            }
                        }
                        clamp_screen_trail(&mut laser.trail, laser.max_trail_px);
                    } else {
                        if active_lasers.len() >= MAX_ACTIVE_LASERS
                            && let Some(oldest_key) = active_lasers
                                .iter()
                                .min_by_key(|(_, l)| l.updated)
                                .map(|(k, _)| k.clone())
                        {
                            active_lasers.remove(&oldest_key);
                        }
                        let mut trail: VecDeque<(i32, i32, Instant)> = VecDeque::with_capacity(64);
                        for (sx, sy) in screen_pts {
                            let should_push = trail.back().is_none_or(|&(lx, ly, _)| {
                                (sx - lx).pow(2) + (sy - ly).pow(2) >= 4
                            });
                            if should_push {
                                trail.push_back((sx, sy, now));
                            }
                        }
                        clamp_screen_trail(&mut trail, req.max_trail_px);
                        active_lasers.insert(
                            key,
                            ActiveLaser {
                                user_id: req.user_id,
                                display_name: req.display_name,
                                avatar_version: req.avatar_version,
                                screen_x,
                                screen_y,
                                color: req.color,
                                style: req.style,
                                scale: req.scale,
                                max_trail_px: req.max_trail_px,
                                trail_duration: req.trail_duration,
                                show_label: req.show_label,
                                updated: now,
                                trail,
                            },
                        );
                    }
                }
            } else if req.user_id.is_empty() {
                active_lasers.clear();
            } else {
                active_lasers.remove(&req.user_id);
            }
        }
        Command::Draw(req) => {
            let Ok((_mx, _my, mw_u, mh_u)) = sealscreen_engine::capture::monitor_bounds(req.monitor)
            else {
                return;
            };
            let (mw, mh) = (mw_u as i32, mh_u as i32);
            if mw <= 0 || mh <= 0 {
                return;
            }
            if active_strokes.first().is_some_and(|s| s.monitor != req.monitor) {
                active_strokes.clear();
                *draw_cleared_all = true;
                *draw_dirty_rect = None;
            }
            let res_scale = (mh.min(mw) as f32 / 1080.0).clamp(0.75, 2.5);
            let (_, outline_r) = stroke_radii(req.width, req.scale, res_scale);
            let pad = (outline_r + 2.5).ceil() as i32;

            let idx = if let Some(pos) = active_strokes
                .iter()
                .position(|s| s.stroke_id == req.stroke_id && s.user_id == req.user_id)
            {
                pos
            } else {
                if req.pts.is_empty() {
                    return;
                }
                if active_strokes.len() >= MAX_ACTIVE_STROKES {
                    let evicted = active_strokes.remove(0);
                    union_rect(draw_dirty_rect, evicted.bbox);
                }
                active_strokes.push(DrawStroke {
                    user_id: req.user_id,
                    stroke_id: req.stroke_id,
                    monitor: req.monitor,
                    color: req.color,
                    width: req.width,
                    scale: req.scale,
                    points_px: Vec::with_capacity(req.pts.len().max(16)),
                    bbox: (mw, mh, -1, -1),
                });
                active_strokes.len() - 1
            };

            let stroke = &mut active_strokes[idx];
            stroke.color = req.color;
            stroke.width = req.width;
            stroke.scale = req.scale;

            let anchor = stroke.points_px.last().copied();
            let mut added: Vec<(f32, f32)> = Vec::with_capacity(req.pts.len());
            for &(nx, ny) in &req.pts {
                if stroke.points_px.len() >= MAX_STROKE_POINTS {
                    break;
                }
                let px = nx.clamp(0.0, 1.0) * mw as f32;
                let py = ny.clamp(0.0, 1.0) * mh as f32;
                let keep = stroke
                    .points_px
                    .last()
                    .is_none_or(|&(lx, ly)| (px - lx).powi(2) + (py - ly).powi(2) >= 0.45);
                if keep {
                    stroke.points_px.push((px, py));
                    added.push((px, py));
                }
            }

            if !added.is_empty() {
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for (px, py) in anchor.into_iter().chain(added.into_iter()) {
                    min_x = min_x.min(px);
                    min_y = min_y.min(py);
                    max_x = max_x.max(px);
                    max_y = max_y.max(py);
                }
                let chunk_rect = (
                    (min_x.floor() as i32 - pad).clamp(0, mw - 1),
                    (min_y.floor() as i32 - pad).clamp(0, mh - 1),
                    (max_x.ceil() as i32 + pad).clamp(0, mw - 1),
                    (max_y.ceil() as i32 + pad).clamp(0, mh - 1),
                );
                if stroke.bbox.0 > stroke.bbox.2 {
                    stroke.bbox = chunk_rect;
                } else {
                    stroke.bbox = (
                        stroke.bbox.0.min(chunk_rect.0),
                        stroke.bbox.1.min(chunk_rect.1),
                        stroke.bbox.2.max(chunk_rect.2),
                        stroke.bbox.3.max(chunk_rect.3),
                    );
                }
                union_rect(draw_dirty_rect, chunk_rect);
            }
        }
        Command::DrawClear(req) => {
            if req.clear_all {
                if !active_strokes.is_empty() {
                    active_strokes.clear();
                    *draw_cleared_all = true;
                    *draw_dirty_rect = None;
                }
            } else {
                let mut removed_any = false;
                active_strokes.retain(|s| {
                    let remove = match (&req.user_id, &req.stroke_id) {
                        (Some(uid), Some(sid)) => &s.user_id == uid && &s.stroke_id == sid,
                        (Some(uid), None) => &s.user_id == uid,
                        (None, Some(sid)) => &s.stroke_id == sid,
                        (None, None) => false,
                    };
                    if remove {
                        removed_any = true;
                        union_rect(draw_dirty_rect, s.bbox);
                    }
                    !remove
                });
                if removed_any && active_strokes.is_empty() {
                    *draw_cleared_all = true;
                    *draw_dirty_rect = None;
                }
            }
        }
        Command::AvatarLoaded {
            user_id,
            avatar_version,
            bytes,
        } => {
            cache.on_avatar_loaded(user_id, avatar_version, &bytes);
        }
        Command::Reaction(req) => {
            if let Some(bytes) = req.sprite_png.as_deref()
                && !emoji_sprites.contains_key(&req.emoji)
                && let Some(sprite) = decode_rgba_sprite(bytes, 56)
            {
                if emoji_sprites.len() >= 64 {
                    emoji_sprites.clear();
                }
                emoji_sprites.insert(req.emoji.clone(), Arc::new(sprite));
            }
            if !emoji_sprites.contains_key(&req.emoji) {
                return;
            }
            if active_reactions.first().is_some_and(|r| r.monitor != req.monitor) {
                active_reactions.clear();
            }
            if active_reactions.len() >= MAX_ACTIVE_REACTIONS {
                active_reactions.remove(0);
            }
            *reaction_seq = reaction_seq.wrapping_add(1);
            let s = *reaction_seq;
            // Golden-ratio quasi-random spread so rapid clicks fan out gracefully without clumping.
            let u1 = ((s as f32 * 0.618_034) % 1.0).abs();
            let u2 = ((s as f32 * 0.381_966) % 1.0).abs();
            active_reactions.push(ActiveReaction {
                monitor: req.monitor,
                emoji: req.emoji,
                scale: req.scale * (0.9 + 0.24 * u2),
                lane_x: 38.0 + u1 * (REACTION_BOX_W as f32 - 76.0),
                sway_amp: 8.0 + u2 * 14.0,
                sway_freq: 3.4 + u1 * 2.2,
                phase: u2 * std::f32::consts::TAU,
                started: Instant::now(),
            });
        }
        Command::Gif(req) => {
            cache.ingest_avatar(&req.user_id, req.avatar_version, req.avatar_bytes.as_ref());
            gifs.active.retain(|gif| gif.user_id != req.user_id);
            if gifs.active.len() >= 4 {
                gifs.active.remove(0);
            }
            let limit = ((req.seconds * req.speed).ceil() as u32).clamp(1, 15) * 1000;
            let key = format!("{}|{limit}|{}", req.cutout, req.url);
            let frames = gifs.cache.iter().find(|(held, _)| *held == key).map(|(_, frames)| frames.clone());
            if frames.is_none() && gifs.loading.insert(key.clone()) {
                let (tx, key, url, cutout) = (gifs.tx.clone(), key.clone(), req.url.clone(), req.cutout);
                thread::spawn(move || {
                    let frames = load_gif_frames(&url, cutout, limit).map(Arc::new);
                    let _ = tx.send(Command::GifLoaded { key, frames });
                });
            }
            let now = Instant::now();
            gifs.active.push(ActiveGif {
                monitor: req.monitor,
                user_id: req.user_id,
                display_name: req.display_name,
                avatar_version: req.avatar_version,
                color: req.color,
                show_label: req.show_label,
                key,
                cover: req.cover,
                x: req.x,
                y: req.y,
                seconds: req.seconds,
                speed: req.speed,
                duration: frames.as_ref().map_or(0.0, |frames| frames.span(req.speed, req.seconds)),
                requested: now,
                started: frames.is_some().then_some(now),
                frames,
                canvas: None,
                painted: None,
                presented: None,
            });
        }
        Command::GifLoaded { key, frames } => {
            gifs.loading.remove(&key);
            let Some(frames) = frames else {
                gifs.active.retain(|gif| gif.key != key || gif.frames.is_some());
                return;
            };
            if gifs.cache.len() >= 2 {
                gifs.cache.remove(0);
            }
            gifs.cache.push((key.clone(), frames.clone()));
            let now = Instant::now();
            for gif in gifs.active.iter_mut().filter(|gif| gif.key == key && gif.frames.is_none()) {
                gif.duration = frames.span(gif.speed, gif.seconds);
                gif.frames = Some(frames.clone());
                gif.started = Some(now);
            }
        }
        Command::Clear => {
            gifs.active.clear();
            gifs.cache.clear();
            active_pings.clear();
            active_lasers.clear();
            active_strokes.clear();
            active_reactions.clear();
            *draw_cleared_all = true;
            *draw_dirty_rect = None;
        }
    }
}

fn run_overlay_loop(rx: Receiver<Command>, tx_bg: Sender<Command>) {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("TelinhaScreenPingOverlay");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let mut ping_canvases: Vec<LayeredCanvas> = Vec::new();
        let mut laser_canvases: Vec<LayeredCanvas> = Vec::new();
        let mut draw_canvas: Option<MonitorCanvas> = None;
        let mut reaction_canvas: Option<MonitorCanvas> = None;

        let mut active_pings: Vec<ActivePing> = Vec::new();
        let mut active_lasers: HashMap<String, ActiveLaser> = HashMap::new();
        let mut active_strokes: Vec<DrawStroke> = Vec::new();
        let mut active_reactions: Vec<ActiveReaction> = Vec::new();
        let mut emoji_sprites: HashMap<String, Arc<BadgeSprite>> = HashMap::new();
        let mut reaction_seq: u32 = 0;
        let mut draw_dirty_rect: Option<(i32, i32, i32, i32)> = None;
        let mut draw_cleared_all = false;
        let mut gifs = GifState { active: Vec::new(), cache: Vec::new(), loading: HashSet::new(), tx: tx_bg.clone() };
        let mut cache = BadgeCache::new(tx_bg);

        loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).into() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if active_pings.is_empty()
                && active_lasers.is_empty()
                && active_reactions.is_empty()
                && !gifs.playing()
                && draw_dirty_rect.is_none()
                && !draw_cleared_all
            {
                for c in &mut ping_canvases {
                    c.hide();
                }
                for c in &mut laser_canvases {
                    c.hide();
                }
                if let Some(rc) = &mut reaction_canvas {
                    rc.hide();
                }
                if active_strokes.is_empty() {
                    if let Some(dc) = &mut draw_canvas {
                        dc.hide();
                    }
                    match rx.recv() {
                        Ok(cmd) => apply_command(
                            cmd,
                            &mut active_pings,
                            &mut active_lasers,
                            &mut active_strokes,
                            &mut active_reactions,
                            &mut emoji_sprites,
                            &mut reaction_seq,
                            &mut draw_dirty_rect,
                            &mut draw_cleared_all,
                            &mut cache,
                            &mut gifs,
                        ),
                        Err(_) => break,
                    }
                } else {
                    match rx.recv_timeout(Duration::from_millis(200)) {
                        Ok(cmd) => apply_command(
                            cmd,
                            &mut active_pings,
                            &mut active_lasers,
                            &mut active_strokes,
                            &mut active_reactions,
                            &mut emoji_sprites,
                            &mut reaction_seq,
                            &mut draw_dirty_rect,
                            &mut draw_cleared_all,
                            &mut cache,
                            &mut gifs,
                        ),
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }
                }
            }

            while let Ok(cmd) = rx.try_recv() {
                apply_command(
                    cmd,
                    &mut active_pings,
                    &mut active_lasers,
                    &mut active_strokes,
                    &mut active_reactions,
                    &mut emoji_sprites,
                    &mut reaction_seq,
                    &mut draw_dirty_rect,
                    &mut draw_cleared_all,
                    &mut cache,
                    &mut gifs,
                );
            }

            // 0. Update persistent full-monitor drawing surface (only when strokes changed)
            if draw_cleared_all {
                draw_cleared_all = false;
                if let Some(dc) = &mut draw_canvas {
                    dc.pixels_mut().fill(0);
                    if active_strokes.is_empty() {
                        dc.hide();
                    }
                }
            }
            if !active_strokes.is_empty()
                && let Some(dirty) = draw_dirty_rect.take()
                && let Ok((mx, my, mw_u, mh_u)) =
                    sealscreen_engine::capture::monitor_bounds(active_strokes[0].monitor)
            {
                let (mw, mh) = (mw_u as i32, mh_u as i32);
                let mut full_repaint = false;
                if draw_canvas.as_ref().is_none_or(|dc| !dc.matches(mx, my, mw, mh)) {
                    draw_canvas = MonitorCanvas::create(class_name, mx, my, mw, mh);
                    full_repaint = true;
                }
                if let Some(dc) = &mut draw_canvas {
                    let rect = if full_repaint {
                        (0, 0, mw - 1, mh - 1)
                    } else {
                        dirty
                    };
                    paint_draw_rect(
                        dc.pixels_mut(),
                        mw as usize,
                        mh as usize,
                        rect,
                        &active_strokes,
                    );
                    dc.present();
                }
            } else if active_strokes.is_empty() {
                draw_dirty_rect = None;
                if let Some(dc) = &mut draw_canvas {
                    dc.hide();
                }
            }

            let now = Instant::now();

            // 1. Update Ping windows
            active_pings.retain(|p| now.duration_since(p.started).as_secs_f32() < p.duration);
            while ping_canvases.len() < active_pings.len() {
                let Some(c) = LayeredCanvas::create(class_name, PING_SIDE) else {
                    break;
                };
                ping_canvases.push(c);
            }
            for (idx, ping) in active_pings.iter().enumerate() {
                if let Some(canvas) = ping_canvases.get_mut(idx) {
                    let elapsed = now.duration_since(ping.started).as_secs_f32();
                    let t = (elapsed / ping.duration).clamp(0.0, 1.0);
                    let badge = if ping.show_label {
                        cache.get_badge(
                            &ping.user_id,
                            ping.avatar_version,
                            &ping.display_name,
                            ping.color,
                        )
                    } else {
                        None
                    };
                    paint_ping_frame(
                        canvas.pixels_mut(),
                        PING_SIDE as usize,
                        t,
                        ping,
                        badge.as_deref(),
                    );
                    canvas.present(ping.screen_x, ping.screen_y);
                }
            }
            for canvas in ping_canvases.iter_mut().skip(active_pings.len()) {
                canvas.hide();
            }

            // 2. Update Laser windows
            active_lasers.retain(|_, l| now.duration_since(l.updated).as_secs_f32() < LASER_TTL);
            while laser_canvases.len() < active_lasers.len() {
                let Some(c) = LayeredCanvas::create(class_name, LASER_SIDE) else {
                    break;
                };
                laser_canvases.push(c);
            }
            for (idx, laser) in active_lasers.values_mut().enumerate() {
                if let Some(canvas) = laser_canvases.get_mut(idx) {
                    let age = now.duration_since(laser.updated).as_secs_f32();
                    let trail_dur = laser.trail_duration;
                    laser.trail.retain(|&(_, _, t)| {
                        now.duration_since(t).as_secs_f32() < trail_dur
                    });
                    clamp_screen_trail(&mut laser.trail, laser.max_trail_px);
                    let badge = if laser.show_label {
                        cache.get_badge(
                            &laser.user_id,
                            laser.avatar_version,
                            &laser.display_name,
                            laser.color,
                        )
                    } else {
                        None
                    };
                    paint_laser_frame(
                        canvas.pixels_mut(),
                        LASER_SIDE as usize,
                        laser,
                        now,
                        age,
                        badge.as_deref(),
                    );
                    canvas.present(laser.screen_x, laser.screen_y);
                }
            }
            for canvas in laser_canvases.iter_mut().skip(active_lasers.len()) {
                canvas.hide();
            }

            // 3. Update compact floating reactions window in bottom-right margin of monitor
            active_reactions.retain(|r| now.duration_since(r.started).as_secs_f32() < REACTION_DURATION);
            if let Some(first) = active_reactions.first()
                && let Ok((mx, my, mw_u, mh_u)) =
                    sealscreen_engine::capture::monitor_bounds(first.monitor)
            {
                let (mw, mh) = (mw_u as i32, mh_u as i32);
                let rx_win = mx + (mw - REACTION_BOX_W - 24).max(0);
                let ry_win = my + (mh - REACTION_BOX_H - 68).max(0);
                if reaction_canvas
                    .as_ref()
                    .is_none_or(|rc| !rc.matches(rx_win, ry_win, REACTION_BOX_W, REACTION_BOX_H))
                {
                    reaction_canvas =
                        MonitorCanvas::create(class_name, rx_win, ry_win, REACTION_BOX_W, REACTION_BOX_H);
                }
                if let Some(rc) = &mut reaction_canvas {
                    paint_reactions_frame(
                        rc.pixels_mut(),
                        REACTION_BOX_W as usize,
                        REACTION_BOX_H as usize,
                        now,
                        &active_reactions,
                        &emoji_sprites,
                    );
                    rc.present();
                }
            } else if let Some(rc) = &mut reaction_canvas {
                rc.hide();
            }

            gifs.active.retain(|gif| match gif.started {
                Some(started) => now.duration_since(started).as_secs_f32() < gif.duration,
                None => now.duration_since(gif.requested).as_secs_f32() < 40.0,
            });
            for gif in &mut gifs.active {
                let (Some(frames), Some(started)) = (gif.frames.clone(), gif.started) else {
                    continue;
                };
                let Ok((mx, my, mw, mh)) = sealscreen_engine::capture::monitor_bounds(gif.monitor) else {
                    continue;
                };
                let (x, y, w, h, crop) = gif_placement(mw as i32, mh as i32, frames.width, frames.height, gif.cover, (gif.x, gif.y));
                if gif.canvas.as_ref().is_none_or(|canvas| !canvas.matches(mx + x, my + y, w, h)) {
                    gif.canvas = MonitorCanvas::create(class_name, mx + x, my + y, w, h);
                    gif.painted = None;
                    gif.presented = None;
                }
                let Some(canvas) = &mut gif.canvas else {
                    continue;
                };
                let elapsed = now.duration_since(started).as_secs_f32();
                let index = frames.index_at(elapsed * gif.speed);
                let fade = (elapsed / 0.12).min((gif.duration - elapsed) / 0.2).clamp(0.0, 1.0);
                let alpha = (fade * 255.0).round() as u8;
                if gif.painted != Some(index) {
                    paint_gif_frame(canvas.pixels_mut(), w as usize, h as usize, &frames.frames[index], frames.width, frames.height, crop);
                    let badge = if gif.show_label {
                        cache.get_badge(&gif.user_id, gif.avatar_version, &gif.display_name, gif.color)
                    } else {
                        None
                    };
                    if let Some(badge) = badge {
                        blit_sprite(canvas.pixels_mut(), w as usize, h as usize, &badge, 12, 12);
                    }
                    gif.painted = Some(index);
                }
                if gif.presented != Some((index, alpha)) {
                    canvas.present_alpha(alpha);
                    gif.presented = Some((index, alpha));
                }
            }

            if !active_pings.is_empty()
                || !active_lasers.is_empty()
                || !active_reactions.is_empty()
                || gifs.playing()
            {
                thread::sleep(Duration::from_millis(14));
            }
        }
    }
}

fn load_gif_frames(url: &str, cutout: bool, limit: u32) -> Option<GifFrames> {
    let bytes = sealscreen_cloud::media::fetch_media(url, 16_000_000).ok()?;
    crate::images::limited(|| decode_gif_frames(&bytes, cutout, limit))
}

fn premultiplied(image: &image::RgbaImage) -> Vec<u32> {
    image
        .pixels()
        .map(|p| {
            let a = p[3] as u32;
            let r = (p[0] as u32 * a + 127) / 255;
            let g = (p[1] as u32 * a + 127) / 255;
            let b = (p[2] as u32 * a + 127) / 255;
            (a << 24) | (r << 16) | (g << 8) | b
        })
        .collect()
}

fn decode_gif_frames(bytes: &[u8], cutout: bool, limit: u32) -> Option<GifFrames> {
    use crate::gif_cutout::{cut_backdrop, solid_backdrop};
    use crate::images::{Animation, browser_ms, shrink, shrunk};
    let side = 512;
    let animation = match Animation::webp(bytes) {
        Some(animation) => Some(animation),
        None if bytes.starts_with(b"GIF8") => Some(Animation::gif(bytes).ok()?),
        None => None,
    };
    let Some(animation) = animation else {
        let mut still = shrink(image::load_from_memory(bytes).ok()?.to_rgba8(), side);
        if let Some(color) = solid_backdrop(std::slice::from_ref(&still)).filter(|_| cutout) {
            cut_backdrop(&mut still, color);
        }
        let (width, height) = (still.width() as usize, still.height() as usize);
        return (width > 0 && height > 0).then(|| GifFrames { width, height, frames: vec![premultiplied(&still)], ends: vec![3.0] });
    };
    let (width, height) = shrunk(animation.size.0, animation.size.1, side);
    let (width, height) = (width as usize, height as usize);
    if width == 0 || height == 0 {
        return None;
    }
    let read = animation.read_start(limit, 8_000_000 / (width * height), browser_ms, |frame| shrink(frame, side)).ok()?;
    let (mut images, times): (Vec<_>, Vec<_>) = read.into_iter().unzip();
    if let Some(color) = solid_backdrop(&images).filter(|_| cutout) {
        images.iter_mut().for_each(|image| cut_backdrop(image, color));
    }
    let mut frames = Vec::with_capacity(images.len());
    let mut ends = Vec::with_capacity(images.len());
    let mut total = 0.0f32;
    for (image, ms) in images.into_iter().zip(times) {
        let pixels = premultiplied(&image);
        if pixels.len() != width * height {
            return None;
        }
        total += ms as f32 / 1000.0;
        frames.push(pixels);
        ends.push(total);
    }
    Some(GifFrames { width, height, frames, ends })
}

fn gif_placement(mw: i32, mh: i32, fw: usize, fh: usize, cover: f32, center: (f32, f32)) -> (i32, i32, i32, i32, (f32, f32, f32, f32)) {
    let (fw, fh) = (fw as f32, fh as f32);
    if cover >= 0.995 {
        let scale = (mw as f32 / fw).max(mh as f32 / fh);
        let (cw, ch) = (mw as f32 / scale, mh as f32 / scale);
        return (0, 0, mw, mh, ((fw - cw) * 0.5, (fh - ch) * 0.5, cw, ch));
    }
    let scale = (mw as f32 * cover / fw).min(mh as f32 * cover / fh);
    let w = ((fw * scale).round() as i32).clamp(1, mw.max(1));
    let h = ((fh * scale).round() as i32).clamp(1, mh.max(1));
    let x = ((mw as f32 * center.0).round() as i32 - w / 2).clamp(0, (mw - w).max(0));
    let y = ((mh as f32 * center.1).round() as i32 - h / 2).clamp(0, (mh - h).max(0));
    (x, y, w, h, (0.0, 0.0, fw, fh))
}

#[inline]
fn lerp_pixel(a: u32, b: u32, weight: u32) -> u32 {
    let rest = 256 - weight;
    let rb = (((a & 0x00FF_00FF) * rest + (b & 0x00FF_00FF) * weight) >> 8) & 0x00FF_00FF;
    let ag = ((((a >> 8) & 0x00FF_00FF) * rest + ((b >> 8) & 0x00FF_00FF) * weight) >> 8) & 0x00FF_00FF;
    rb | (ag << 8)
}

fn sample_axis(len: usize, origin: f32, span: f32, count: usize) -> Vec<(usize, usize, u32)> {
    let step = span / count as f32;
    (0..count)
        .map(|i| {
            let at = (origin + (i as f32 + 0.5) * step - 0.5).clamp(0.0, (len - 1) as f32);
            let low = at.floor() as usize;
            (low, (low + 1).min(len - 1), ((at - low as f32) * 256.0) as u32)
        })
        .collect()
}

fn paint_gif_frame(dst: &mut [u32], dw: usize, dh: usize, src: &[u32], sw: usize, sh: usize, crop: (f32, f32, f32, f32)) {
    if dw == 0 || dh == 0 || sw == 0 || sh == 0 || dst.len() < dw * dh || src.len() < sw * sh {
        return;
    }
    let cols = sample_axis(sw, crop.0, crop.2, dw);
    let rows = sample_axis(sh, crop.1, crop.3, dh);
    let fill = |chunk: &mut [u32], first: usize| {
        for (offset, line) in chunk.chunks_exact_mut(dw).enumerate() {
            let (y0, y1, wy) = rows[first + offset];
            let (top, bottom) = (&src[y0 * sw..(y0 + 1) * sw], &src[y1 * sw..(y1 + 1) * sw]);
            for (out, &(x0, x1, wx)) in line.iter_mut().zip(&cols) {
                *out = lerp_pixel(lerp_pixel(top[x0], top[x1], wx), lerp_pixel(bottom[x0], bottom[x1], wx), wy);
            }
        }
    };
    let workers = if dw * dh > 600_000 { thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8) } else { 1 };
    let band = dh.div_ceil(workers);
    let dst = &mut dst[..dw * dh];
    if workers == 1 {
        fill(dst, 0);
        return;
    }
    thread::scope(|scope| {
        for (index, chunk) in dst.chunks_mut(band * dw).enumerate() {
            let fill = &fill;
            scope.spawn(move || fill(chunk, index * band));
        }
    });
}

fn blit_sprite(canvas: &mut [u32], width: usize, height: usize, sprite: &BadgeSprite, x: usize, y: usize) {
    if x + sprite.width > width || y + sprite.height > height || canvas.len() < width * height {
        return;
    }
    for sy in 0..sprite.height {
        let row = (y + sy) * width + x;
        for sx in 0..sprite.width {
            let src = sprite.pixels[sy * sprite.width + sx];
            if (src >> 24) != 0 {
                canvas[row + sx] = blend_premul(canvas[row + sx], src, 1.0);
            }
        }
    }
}

/// Decodes a PNG sprite into a premultiplied BGRA `BadgeSprite` capped to `max_side`.
fn decode_rgba_sprite(bytes: &[u8], max_side: u32) -> Option<BadgeSprite> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let rgba = if w > max_side || h > max_side {
        let ratio = (max_side as f32 / w.max(h) as f32).min(1.0);
        let nw = ((w as f32 * ratio).round() as u32).max(1);
        let nh = ((h as f32 * ratio).round() as u32).max(1);
        image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let (rw, rh) = rgba.dimensions();
    let mut pixels = vec![0u32; (rw * rh) as usize];
    for (idx, p) in rgba.pixels().enumerate() {
        let a = p[3] as f32 / 255.0;
        let pr = (p[0] as f32 * a).round().clamp(0.0, 255.0) as u32;
        let pg = (p[1] as f32 * a).round().clamp(0.0, 255.0) as u32;
        let pb = (p[2] as f32 * a).round().clamp(0.0, 255.0) as u32;
        let pa = p[3] as u32;
        pixels[idx] = (pa << 24) | (pr << 16) | (pg << 8) | pb;
    }
    Some(BadgeSprite {
        width: rw as usize,
        height: rh as usize,
        pixels,
    })
}

/// Blits active floating emoji reactions into the compact `width x height` bottom-right window.
fn paint_reactions_frame(
    pixels: &mut [u32],
    width: usize,
    height: usize,
    now: Instant,
    reactions: &[ActiveReaction],
    sprites: &HashMap<String, Arc<BadgeSprite>>,
) {
    pixels.fill(0);
    for r in reactions {
        let Some(sprite) = sprites.get(&r.emoji) else {
            continue;
        };
        let t = (now.duration_since(r.started).as_secs_f32() / REACTION_DURATION).clamp(0.0, 1.0);
        // Smooth ease-out rise from bottom to top
        let rise = 1.0 - (1.0 - t).powi(2);
        let cy = (height as f32 - 36.0) - rise * (height as f32 - 74.0);
        let cx = r.lane_x + (t * r.sway_freq + r.phase).sin() * r.sway_amp * (0.35 + 0.65 * rise);
        let pop = if t < 0.14 {
            let u = t / 0.14;
            0.45 + 0.72 * (u * std::f32::consts::FRAC_PI_2).sin()
        } else {
            1.0 - 0.12 * ((t - 0.14) / 0.86)
        };
        let alpha = if t < 0.08 {
            t / 0.08
        } else if t > 0.68 {
            (1.0 - (t - 0.68) / 0.32).powi(2)
        } else {
            1.0
        };
        if alpha <= 0.01 {
            continue;
        }
        let scale = (r.scale * pop).clamp(0.35, 1.6);
        let dst_w = ((sprite.width as f32 * scale).round() as isize).max(4);
        let dst_h = ((sprite.height as f32 * scale).round() as isize).max(4);
        let x0 = (cx.round() as isize) - dst_w / 2;
        let y0 = (cy.round() as isize) - dst_h / 2;
        let inv_x = sprite.width as f32 / dst_w as f32;
        let inv_y = sprite.height as f32 / dst_h as f32;

        for dy in 0..dst_h {
            let py = y0 + dy;
            if py < 0 || py >= height as isize {
                continue;
            }
            let sy = (((dy as f32 + 0.5) * inv_y) as usize).min(sprite.height - 1);
            let row = (py as usize) * width;
            for dx in 0..dst_w {
                let px = x0 + dx;
                if px < 0 || px >= width as isize {
                    continue;
                }
                let sx = (((dx as f32 + 0.5) * inv_x) as usize).min(sprite.width - 1);
                let src = sprite.pixels[sy * sprite.width + sx];
                if (src >> 24) == 0 {
                    continue;
                }
                let idx = row + px as usize;
                pixels[idx] = blend_premul(pixels[idx], src, alpha);
            }
        }
    }
}

/// Distance from point `(px, py)` to segment `(ax, ay) -> (bx, by)`, plus normalized projection `t`.
#[inline]
fn dist_and_t_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let len_sq = vx * vx + vy * vy;
    let t = if len_sq > 1e-4 {
        ((wx * vx + wy * vy) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = ax + t * vx;
    let cy = ay + t * vy;
    (((px - cx).powi(2) + (py - cy).powi(2)).sqrt(), t)
}

/// Renders the live laser pointer tip + glowing trail (in style 0=Comet, 1=Neon, 2=Dashed, 3=Dot)
/// + user avatar & display name badge into the layered canvas centered on `(laser.screen_x, laser.screen_y)`.
fn paint_laser_frame(
    pixels: &mut [u32],
    side: usize,
    laser: &ActiveLaser,
    now: Instant,
    age: f32,
    badge: Option<&BadgeSprite>,
) {
    pixels.fill(0);
    let r_col = ((laser.color >> 16) & 0xFF) as f32;
    let g_col = ((laser.color >> 8) & 0xFF) as f32;
    let b_col = (laser.color & 0xFF) as f32;

    let fade = if age < LASER_TTL * 0.65 {
        1.0
    } else {
        (1.0 - (age - LASER_TTL * 0.65) / (LASER_TTL * 0.35)).clamp(0.0, 1.0)
    };
    if fade <= 0.005 {
        return;
    }

    let center = side as f32 * 0.5;
    let scale = laser.scale;
    let style = laser.style;

    // Convert trail points into local canvas coordinates (unless style == 3: Dot only)
    let mut segs: Vec<(f32, f32, f32, f32, f32, f32, f32, f32)> = Vec::with_capacity(laser.trail.len());
    let pad = 32.0 * scale;
    let mut min_x = center - pad;
    let mut max_x = center + pad;
    let mut min_y = center - pad;
    let mut max_y = center + pad;

    if style != 3 && laser.trail.len() >= 2 {
        let trail_dur = laser.trail_duration.max(0.12);
        let n_segs = (laser.trail.len() - 1).max(1) as f32;
        let mut cum_len = 0.0f32;
        for i in (1..laser.trail.len()).rev() {
            let (x0, y0, _) = laser.trail[i - 1];
            let (x1, y1, t1) = laser.trail[i];
            let lx0 = center + (x0 - laser.screen_x) as f32;
            let ly0 = center + (y0 - laser.screen_y) as f32;
            let lx1 = center + (x1 - laser.screen_x) as f32;
            let ly1 = center + (y1 - laser.screen_y) as f32;
            let seg_len = ((lx1 - lx0).powi(2) + (ly1 - ly0).powi(2)).sqrt();
            let s_end = cum_len;
            cum_len += seg_len;
            let seg_age = (now.duration_since(t1).as_secs_f32() / trail_dur).clamp(0.0, 1.0);
            let pos_frac = i as f32 / n_segs;
            let seg_alpha = (1.0 - seg_age).powf(1.35) * (0.22 + 0.78 * pos_frac) * fade;
            if seg_alpha <= 0.02 {
                continue;
            }
            let reach = (if style == 1 { 20.0 } else { 14.0 }) * scale;
            min_x = min_x.min(lx0.min(lx1) - reach);
            max_x = max_x.max(lx0.max(lx1) + reach);
            min_y = min_y.min(ly0.min(ly1) - reach);
            max_y = max_y.max(ly0.max(ly1) + reach);
            segs.push((lx0, ly0, lx1, ly1, seg_alpha, pos_frac, s_end, seg_len));
        }
    }

    let x_start = (min_x.floor() as isize).clamp(0, side as isize - 1) as usize;
    let x_end = (max_x.ceil() as isize).clamp(0, side as isize - 1) as usize;
    let y_start = (min_y.floor() as isize).clamp(0, side as isize - 1) as usize;
    let y_end = (max_y.ceil() as isize).clamp(0, side as isize - 1) as usize;

    let tip_r = (if style == 1 { 8.5 } else { 6.8 }) * scale;
    let halo_r = (if style == 1 { 28.0 } else { 21.0 }) * scale;
    let dash_len = (11.0 * scale).max(4.0);
    let gap_len = (8.5 * scale).max(3.5);
    let period = dash_len + gap_len;

    for py in y_start..=y_end {
        let fy = py as f32 + 0.5;
        let dy = fy - center;
        let row = py * side;
        for px in x_start..=x_end {
            let fx = px as f32 + 0.5;
            let dx = fx - center;
            let dist_tip = (dx * dx + dy * dy).sqrt();

            let mut color_a = 0.0f32;
            let mut white_mix = 0.0f32;
            let mut shadow_a = 0.0f32;

            // Tip halo + bright white core
            if dist_tip < halo_r + 2.0 {
                let halo_strength = if style == 1 { 0.92 } else { 0.72 };
                let halo =
                    (1.0 - (dist_tip / halo_r).clamp(0.0, 1.0)).powi(2) * halo_strength * fade;
                color_a = color_a.max(halo);
                shadow_a = shadow_a.max(
                    (1.0 - (dist_tip / (15.0 * scale)).clamp(0.0, 1.0)).powi(2) * 0.38 * fade,
                );
                if dist_tip <= tip_r + 1.5 {
                    let cov = (tip_r + 1.0 - dist_tip).clamp(0.0, 1.0) * fade;
                    color_a = color_a.max(cov);
                    let inner = (tip_r * 0.64 + 0.8 - dist_tip).clamp(0.0, 1.0) * fade;
                    white_mix = white_mix.max(inner * 0.95);
                }
                // Precision ring for style 3 (Ponto Preciso)
                if style == 3 {
                    let ring_d = (dist_tip - 12.5 * scale).abs();
                    if ring_d < 2.2 {
                        let r_cov = (1.0 - (ring_d / 2.2).clamp(0.0, 1.0)) * 0.88 * fade;
                        color_a = color_a.max(r_cov);
                    }
                }
            }

            // Trail segments
            for &(ax, ay, bx, by, seg_alpha, pos_frac, s_end, seg_len) in &segs {
                let (d, t_proj) = dist_and_t_to_segment(fx, fy, ax, ay, bx, by);
                let max_d = (if style == 1 { 18.0 } else { 11.5 }) * scale;
                if d < max_d {
                    let mut dash_mask = 1.0f32;
                    if style == 2 {
                        let dist_from_tip = s_end + (1.0 - t_proj) * seg_len;
                        let phase = dist_from_tip % period;
                        if phase > dash_len + 1.4 {
                            continue;
                        } else if phase > dash_len - 1.2 {
                            dash_mask = ((dash_len + 1.4 - phase) / 2.6).clamp(0.0, 1.0);
                        } else if phase < 1.2 && dist_from_tip > 1.5 {
                            dash_mask = ((phase + 0.6) / 1.8).clamp(0.0, 1.0);
                        }
                    }
                    let eff_alpha = seg_alpha * dash_mask;
                    let taper = 0.4 + 0.6 * pos_frac;
                    if style == 1 {
                        let wide_w = 13.5 * scale * (0.55 + 0.45 * pos_frac);
                        if d < wide_w {
                            let ambient = (1.0 - (d / wide_w).clamp(0.0, 1.0)).powi(2) * 0.45 * eff_alpha;
                            color_a = color_a.max(ambient);
                        }
                    }
                    let outer_w = (if style == 1 { 8.2 } else { 5.2 }) * scale * taper;
                    if d < outer_w + 3.2 * scale {
                        let glow = (1.0 - (d / (outer_w + 3.2 * scale)).clamp(0.0, 1.0)).powi(2)
                            * (if style == 1 { 0.88 } else { 0.65 })
                            * eff_alpha;
                        color_a = color_a.max(glow);
                    }
                    let core_w = (if style == 1 { 3.2 } else { 2.1 }) * scale * (0.48 + 0.52 * pos_frac);
                    if d < core_w + 1.3 * scale {
                        let core = (1.0 - (d / (core_w + 1.3 * scale)).clamp(0.0, 1.0))
                            * 0.96
                            * eff_alpha;
                        color_a = color_a.max(core);
                        white_mix = white_mix.max(core * (if style == 1 { 0.94 } else { 0.86 }));
                    }
                }
            }

            let total_a = (color_a + shadow_a * (1.0 - color_a)).clamp(0.0, 1.0);
            if total_a <= 0.004 {
                continue;
            }

            let cr = r_col + (255.0 - r_col) * white_mix;
            let cg = g_col + (255.0 - g_col) * white_mix;
            let cb = b_col + (255.0 - b_col) * white_mix;

            let pr = (cr * color_a).round().clamp(0.0, 255.0) as u32;
            let pg = (cg * color_a).round().clamp(0.0, 255.0) as u32;
            let pb = (cb * color_a).round().clamp(0.0, 255.0) as u32;
            let pa = (total_a * 255.0).round().clamp(0.0, 255.0) as u32;

            pixels[row + px] = (pa << 24) | (pr << 16) | (pg << 8) | pb;
        }
    }

    // Blit user avatar + display name badge next to laser tip
    if let Some(badge) = badge {
        let bx = (center as isize + (14.0 * scale) as isize)
            .clamp(4, (side - badge.width - 4).max(4) as isize);
        let by = (center as isize + (10.0 * scale) as isize)
            .clamp(4, (side - badge.height - 4).max(4) as isize);
        blit_badge(pixels, side, badge, bx, by, fade);
    }
}

/// Renders an anti-aliased ping beacon (style 0=Sonar, 1=Crosshair/Alvo, 2=Pulse/Halo, 3=Star/Spark)
/// + user avatar & display name badge into premultiplied BGRA.
fn paint_ping_frame(
    pixels: &mut [u32],
    side: usize,
    t: f32,
    ping: &ActivePing,
    badge: Option<&BadgeSprite>,
) {
    pixels.fill(0);
    let color = ping.color;
    let scale = ping.scale;
    let style = ping.style;
    let r_col = ((color >> 16) & 0xFF) as f32;
    let g_col = ((color >> 8) & 0xFF) as f32;
    let b_col = (color & 0xFF) as f32;

    let center = side as f32 * 0.5;
    let max_radius = (86.0 * scale).min(center - 12.0);

    let master_fade = (1.0 - ((t - 0.72) / 0.28).clamp(0.0, 1.0)).powi(2);
    let pop = if t < 0.12 {
        let u = t / 0.12;
        1.0 + 0.35 * (u * std::f32::consts::PI).sin()
    } else {
        1.0 + 0.08 * (t * 14.0).sin()
    };
    let core_r = 6.5 * scale * pop;

    // Precompute expanding rings: (radius, thickness, alpha)
    let mut rings = [(0.0f32, 0.0f32, 0.0f32); 3];
    let ring_count = if style == 2 { 2 } else { 3 };
    for (idx, slot) in rings.iter_mut().take(ring_count).enumerate() {
        let delay = idx as f32 * (if style == 2 { 0.24 } else { 0.16 });
        let rt = ((t - delay) / (1.0 - delay)).clamp(0.0, 1.0);
        if t > delay && rt < 1.0 {
            let ease = 1.0 - (1.0 - rt).powi(3);
            let radius = 8.0 * scale + ease * (max_radius - 8.0 * scale);
            let alpha = (1.0 - rt).powi(2) * master_fade * 0.92;
            let width = (if style == 2 { 4.2 } else { 3.2 }) * scale * (1.0 - 0.45 * rt);
            *slot = (radius, width, alpha);
        }
    }

    let box_r = (max_radius + 8.0).ceil() as isize;
    let c_isize = center as isize;
    let x_start = (c_isize - box_r).clamp(0, side as isize - 1) as usize;
    let x_end = (c_isize + box_r).clamp(0, side as isize - 1) as usize;
    let y_start = (c_isize - box_r).clamp(0, side as isize - 1) as usize;
    let y_end = (c_isize + box_r).clamp(0, side as isize - 1) as usize;

    for py in y_start..=y_end {
        let dy = py as f32 + 0.5 - center;
        let row = py * side;
        for px in x_start..=x_end {
            let dx = px as f32 + 0.5 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > max_radius + 6.0 {
                continue;
            }

            let mut shadow_a = ((1.0 - (dist / (core_r + 14.0 * scale)).clamp(0.0, 1.0)).powi(2))
                * 0.38
                * master_fade;

            let mut color_a = 0.0f32;
            let mut white_mix = 0.0f32;

            // Style 2 (Pulso): soft radial fill inside the first expanding wave
            if style == 2 && rings[0].2 > 0.0 && dist < rings[0].0 {
                let fill_u = (dist / rings[0].0.max(1.0)).clamp(0.0, 1.0);
                let fill_a = fill_u.powi(2) * 0.28 * rings[0].2;
                color_a = color_a.max(fill_a);
            }

            // Expanding rings
            for &(radius, width, alpha) in &rings {
                if alpha > 0.0 {
                    let d = (dist - radius).abs();
                    if d < width + 2.5 {
                        let ring_cov = (1.0 - (d / (width + 1.2)).clamp(0.0, 1.0)).powi(2);
                        color_a = color_a.max(ring_cov * alpha);
                        if d < width * 0.45 {
                            white_mix = white_mix.max(0.45 * ring_cov * alpha);
                        }
                    }
                    if d < width + 4.5 {
                        let s_cov = (1.0 - (d / (width + 4.5)).clamp(0.0, 1.0)) * 0.25 * alpha;
                        shadow_a = shadow_a.max(s_cov);
                    }
                }
            }

            // Style 1 (Alvo / Crosshair): tactical target ring + 4 crosshair ticks
            if style == 1 {
                let target_r = 24.0 * scale * pop;
                let td = (dist - target_r).abs();
                if td < 2.2 * scale {
                    let tc = (1.0 - (td / (2.2 * scale)).clamp(0.0, 1.0)) * 0.9 * master_fade;
                    color_a = color_a.max(tc);
                }
                let ax = dx.abs();
                let ay = dy.abs();
                let in_tick = (ax < 1.6 * scale && ay >= 11.0 * scale && ay <= 33.0 * scale)
                    || (ay < 1.6 * scale && ax >= 11.0 * scale && ax <= 33.0 * scale);
                if in_tick {
                    let axis_d = ax.min(ay);
                    let tc = (1.0 - (axis_d / (1.6 * scale)).clamp(0.0, 1.0)) * 0.92 * master_fade;
                    color_a = color_a.max(tc);
                    white_mix = white_mix.max(tc * 0.45);
                }
            }

            // Style 3 (Estrela / Spark): 4-point glowing star rays
            if style == 3 {
                let ray_len = 36.0 * scale * (0.75 + 0.25 * pop);
                let ax = dx.abs();
                let ay = dy.abs();
                if ax < ray_len && ay < ray_len {
                    let spike = ((1.0 - (ax / ray_len).clamp(0.0, 1.0))
                        * (1.0 - (ay / (3.2 * scale)).clamp(0.0, 1.0)))
                    .max(
                        (1.0 - (ay / ray_len).clamp(0.0, 1.0))
                            * (1.0 - (ax / (3.2 * scale)).clamp(0.0, 1.0)),
                    );
                    if spike > 0.01 {
                        color_a = color_a.max(spike * 0.95 * master_fade);
                        white_mix = white_mix.max(spike * 0.7 * master_fade);
                    }
                }
            }

            // Outer ambient glow around core
            if dist < core_r + 18.0 * scale {
                let glow = (1.0 - (dist / (core_r + 18.0 * scale)).clamp(0.0, 1.0)).powi(2)
                    * 0.48
                    * master_fade;
                color_a = color_a.max(glow);
            }

            // Crisp bright core + white inner highlight
            if dist <= core_r + 1.5 {
                let cov = (core_r + 1.0 - dist).clamp(0.0, 1.0) * master_fade;
                color_a = color_a.max(cov);
                let inner = (core_r * 0.55 + 0.8 - dist).clamp(0.0, 1.0) * master_fade;
                white_mix = white_mix.max(inner * 0.85);
            }

            let total_a = (color_a + shadow_a * (1.0 - color_a)).clamp(0.0, 1.0);
            if total_a <= 0.003 {
                continue;
            }

            let cr = r_col + (255.0 - r_col) * white_mix;
            let cg = g_col + (255.0 - g_col) * white_mix;
            let cb = b_col + (255.0 - b_col) * white_mix;

            let pr = (cr * color_a).round().clamp(0.0, 255.0) as u32;
            let pg = (cg * color_a).round().clamp(0.0, 255.0) as u32;
            let pb = (cb * color_a).round().clamp(0.0, 255.0) as u32;
            let pa = (total_a * 255.0).round().clamp(0.0, 255.0) as u32;

            pixels[row + px] = (pa << 24) | (pr << 16) | (pg << 8) | pb;
        }
    }

    // Blit user avatar + display name badge centered above the ping beacon
    if let Some(badge) = badge {
        let bx = (center as isize - (badge.width as isize) / 2)
            .clamp(4, (side - badge.width - 4).max(4) as isize);
        let offset_y = (22.0 * scale).round() as isize + badge.height as isize;
        let by = (center as isize - offset_y).clamp(4, (side - badge.height - 4).max(4) as isize);
        blit_badge(pixels, side, badge, bx, by, master_fade);
    }
}

/// Rasterizes all persistent strokes overlapping `rect` (`(x0, y0, x1, y1)` inclusive)
/// with anti-aliased round caps/joins and a crisp dark contrast outline.
fn paint_draw_rect(
    pixels: &mut [u32],
    width: usize,
    height: usize,
    rect: (i32, i32, i32, i32),
    strokes: &[DrawStroke],
) {
    if width == 0 || height == 0 || pixels.len() < width * height {
        return;
    }
    let x0 = rect.0.clamp(0, width as i32 - 1) as usize;
    let y0 = rect.1.clamp(0, height as i32 - 1) as usize;
    let x1 = rect.2.clamp(0, width as i32 - 1) as usize;
    let y1 = rect.3.clamp(0, height as i32 - 1) as usize;
    if x0 > x1 || y0 > y1 {
        return;
    }

    for py in y0..=y1 {
        let row = py * width;
        pixels[row + x0..=row + x1].fill(0);
    }

    let res_scale = (height.min(width) as f32 / 1080.0).clamp(0.75, 2.5);
    let mut segs: Vec<(f32, f32, f32, f32, f32, f32, f32, f32)> = Vec::new();

    for stroke in strokes {
        if stroke.points_px.is_empty() {
            continue;
        }
        if stroke.bbox.2 < x0 as i32
            || stroke.bbox.0 > x1 as i32
            || stroke.bbox.3 < y0 as i32
            || stroke.bbox.1 > y1 as i32
        {
            continue;
        }
        let (radius, outline_r) = stroke_radii(stroke.width, stroke.scale, res_scale);
        let reach = outline_r + 1.6;

        let sx0 = (stroke.bbox.0.max(x0 as i32)) as usize;
        let sy0 = (stroke.bbox.1.max(y0 as i32)) as usize;
        let sx1 = (stroke.bbox.2.min(x1 as i32)) as usize;
        let sy1 = (stroke.bbox.3.min(y1 as i32)) as usize;
        if sx0 > sx1 || sy0 > sy1 {
            continue;
        }

        let rx0_f = sx0 as f32;
        let ry0_f = sy0 as f32;
        let rx1_f = sx1 as f32 + 1.0;
        let ry1_f = sy1 as f32 + 1.0;

        segs.clear();
        if stroke.points_px.len() == 1 {
            let (px, py) = stroke.points_px[0];
            let smin_x = px - reach;
            let smax_x = px + reach;
            let smin_y = py - reach;
            let smax_y = py + reach;
            if smax_x >= rx0_f && smin_x <= rx1_f && smax_y >= ry0_f && smin_y <= ry1_f {
                segs.push((px, py, px, py, smin_x, smin_y, smax_x, smax_y));
            }
        } else {
            for w in stroke.points_px.windows(2) {
                let (ax, ay) = w[0];
                let (bx, by) = w[1];
                let smin_x = ax.min(bx) - reach;
                let smax_x = ax.max(bx) + reach;
                let smin_y = ay.min(by) - reach;
                let smax_y = ay.max(by) + reach;
                if smax_x >= rx0_f && smin_x <= rx1_f && smax_y >= ry0_f && smin_y <= ry1_f {
                    segs.push((ax, ay, bx, by, smin_x, smin_y, smax_x, smax_y));
                }
            }
        }
        if segs.is_empty() {
            continue;
        }

        let r_col = ((stroke.color >> 16) & 0xFF) as f32;
        let g_col = ((stroke.color >> 8) & 0xFF) as f32;
        let b_col = (stroke.color & 0xFF) as f32;

        for py in sy0..=sy1 {
            let fy = py as f32 + 0.5;
            let row = py * width;
            for px in sx0..=sx1 {
                let fx = px as f32 + 0.5;
                let mut min_d = reach;
                for &(ax, ay, bx, by, smin_x, smin_y, smax_x, smax_y) in &segs {
                    if fx < smin_x || fx > smax_x || fy < smin_y || fy > smax_y {
                        continue;
                    }
                    let (d, _) = dist_and_t_to_segment(fx, fy, ax, ay, bx, by);
                    if d < min_d {
                        min_d = d;
                    }
                }
                if min_d >= reach {
                    continue;
                }

                let ink_a = ((radius + 0.55 - min_d) / 1.1).clamp(0.0, 1.0) * 0.96;
                let out_a = ((outline_r + 0.65 - min_d) / 1.3).clamp(0.0, 1.0) * 0.52;
                let total_a = (ink_a + out_a * (1.0 - ink_a)).clamp(0.0, 1.0);
                if total_a <= 0.004 {
                    continue;
                }
                let sheen = ((radius * 0.35 - min_d) / (radius * 0.5).max(0.8)).clamp(0.0, 1.0) * 0.16;
                let cr = r_col + (255.0 - r_col) * sheen;
                let cg = g_col + (255.0 - g_col) * sheen;
                let cb = b_col + (255.0 - b_col) * sheen;

                let rem = out_a * (1.0 - ink_a);
                let pr = (cr * ink_a + 10.0 * rem).round().clamp(0.0, 255.0) as u32;
                let pg = (cg * ink_a + 12.0 * rem).round().clamp(0.0, 255.0) as u32;
                let pb = (cb * ink_a + 18.0 * rem).round().clamp(0.0, 255.0) as u32;
                let pa = (total_a * 255.0).round().clamp(0.0, 255.0) as u32;
                let src_px = (pa << 24) | (pr << 16) | (pg << 8) | pb;
                pixels[row + px] = blend_premul(pixels[row + px], src_px, 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_draw_rect_renders_dots_and_lines_and_clears_cleanly() {
        let (w, h) = (200usize, 120usize);
        let mut buf = vec![0u32; w * h];
        let dot = DrawStroke {
            user_id: "u1".into(),
            stroke_id: "s1".into(),
            monitor: 1,
            color: 0xff4b6e,
            width: 1,
            scale: 1.0,
            points_px: vec![(40.0, 30.0)],
            bbox: (28, 18, 52, 42),
        };
        let line = DrawStroke {
            user_id: "u2".into(),
            stroke_id: "s2".into(),
            monitor: 1,
            color: 0x38bdf8,
            width: 2,
            scale: 1.0,
            points_px: vec![(80.0, 60.0), (140.0, 60.0)],
            bbox: (66, 46, 154, 74),
        };
        paint_draw_rect(&mut buf, w, h, (0, 0, w as i32 - 1, h as i32 - 1), &[dot.clone(), line.clone()]);
        assert!((buf[30 * w + 40] >> 24) > 200, "dot center should be opaque");
        assert!((buf[60 * w + 110] >> 24) > 200, "line midpoint should be opaque");
        assert_eq!(buf[5 * w + 5], 0, "untouched corner remains transparent");

        // Undoing `dot` by repainting only `dot.bbox` with remaining `[line]` clears `dot` while preserving `line`.
        paint_draw_rect(&mut buf, w, h, dot.bbox, &[line]);
        assert_eq!(buf[30 * w + 40], 0, "undone dot is cleared");
        assert!((buf[60 * w + 110] >> 24) > 200, "other stroke stays intact");
    }

    #[test]
    fn gif_placement_fits_inside_or_covers_the_monitor() {
        let (x, y, w, h, crop) = gif_placement(1920, 1080, 400, 400, 0.5, (0.5, 0.5));
        assert_eq!((x, y, w, h), (690, 270, 540, 540));
        assert_eq!(crop, (0.0, 0.0, 400.0, 400.0));

        let (x, y, w, h, _) = gif_placement(1920, 1080, 400, 400, 0.5, (0.0, 1.0));
        assert_eq!((x, y, w, h), (0, 540, 540, 540));

        let (x, y, w, h, crop) = gif_placement(1920, 1080, 400, 400, 1.0, (0.2, 0.9));
        assert_eq!((x, y, w, h), (0, 0, 1920, 1080));
        assert!((crop.0).abs() < 0.01 && (crop.1 - 87.5).abs() < 0.01 && (crop.2 - 400.0).abs() < 0.01 && (crop.3 - 225.0).abs() < 0.01);
    }

    #[test]
    fn gif_frames_scale_and_loop() {
        let src = vec![0xFF10_2030u32, 0xFF10_2030, 0xFFF0_E0D0, 0xFFF0_E0D0];
        let (dw, dh) = (1200usize, 600usize);
        let mut dst = vec![0u32; dw * dh];
        paint_gif_frame(&mut dst, dw, dh, &src, 2, 2, (0.0, 0.0, 2.0, 2.0));
        assert_eq!(dst[0], 0xFF10_2030);
        assert_eq!(dst[dw * dh - 1], 0xFFF0_E0D0);
        assert!(dst.iter().all(|p| p >> 24 == 0xFF));

        let frames = GifFrames { width: 2, height: 2, frames: vec![src.clone(), src], ends: vec![0.1, 0.3] };
        assert_eq!(frames.index_at(0.05), 0);
        assert_eq!(frames.index_at(0.2), 1);
        assert_eq!(frames.index_at(0.35), 1);
        assert!((frames.span(1.0, 5.0) - 0.3).abs() < 0.001);
        assert!((frames.span(0.5, 5.0) - 0.6).abs() < 0.001);
        assert!((frames.span(1.0, 0.2) - 0.2).abs() < 0.001);
        let long = GifFrames { width: 2, height: 2, frames: vec![vec![0; 4], vec![0; 4]], ends: vec![4.0, 40.0] };
        assert!((long.span(1.0, 5.0) - 5.0).abs() < 0.001);
        assert!((long.span(3.0, 5.0) - 5.0).abs() < 0.001);
        let still = GifFrames { width: 2, height: 2, frames: vec![vec![0; 4]], ends: vec![3.0] };
        assert!((still.span(2.0, 1.5) - 1.5).abs() < 0.001);
    }
}

}

#[cfg(not(windows))]
mod imp {
    use std::sync::Arc;

    pub struct PingRequest {
        pub monitor: isize,
        pub user_id: String,
        pub display_name: String,
        pub avatar_version: i64,
        pub avatar_bytes: Option<Arc<Vec<u8>>>,
        pub x: f32,
        pub y: f32,
        pub color: u32,
        pub style: u8,
        pub scale: f32,
        pub duration: f32,
        pub show_label: bool,
    }

    pub struct LaserRequest {
        pub monitor: isize,
        pub user_id: String,
        pub display_name: String,
        pub avatar_version: i64,
        pub avatar_bytes: Option<Arc<Vec<u8>>>,
        pub pos: Option<(f32, f32)>,
        pub pts: Vec<(f32, f32)>,
        pub color: u32,
        pub style: u8,
        pub scale: f32,
        pub max_trail_px: f32,
        pub trail_duration: f32,
        pub show_label: bool,
    }

    pub struct DrawRequest {
        pub monitor: isize,
        pub user_id: String,
        pub stroke_id: String,
        pub pts: Vec<(f32, f32)>,
        pub color: u32,
        pub width: u8,
        pub scale: f32,
    }

    pub struct DrawClearRequest {
        pub user_id: Option<String>,
        pub stroke_id: Option<String>,
        pub clear_all: bool,
    }

    pub struct ReactionRequest {
        pub monitor: isize,
        pub emoji: String,
        pub sprite_png: Option<Vec<u8>>,
        pub scale: f32,
    }

    pub struct GifRequest {
        pub monitor: isize,
        pub user_id: String,
        pub display_name: String,
        pub avatar_version: i64,
        pub avatar_bytes: Option<Arc<Vec<u8>>>,
        pub url: String,
        pub cover: f32,
        pub x: f32,
        pub y: f32,
        pub color: u32,
        pub show_label: bool,
        pub cutout: bool,
        pub seconds: f32,
        pub speed: f32,
    }

    pub struct ScreenPingOverlay;
    impl ScreenPingOverlay {
        pub fn new() -> Self {
            Self
        }
        pub fn trigger_full(&self, _req: PingRequest) {}
        pub fn trigger(&self, _monitor: isize, _x: f32, _y: f32, _color: u32) {}
        pub fn update_laser_full(&self, _req: LaserRequest) {}
        pub fn update_laser(
            &self,
            _monitor: isize,
            _user_id: impl Into<String>,
            _pos: Option<(f32, f32)>,
            _color: u32,
        ) {
        }
        pub fn update_draw(&self, _req: DrawRequest) {}
        pub fn clear_drawings(&self, _req: DrawClearRequest) {}
        pub fn trigger_reaction(&self, _req: ReactionRequest) {}
        pub fn show_gif(&self, _req: GifRequest) {}
        pub fn clear(&self) {}
    }
}

pub use imp::{
    DrawClearRequest, DrawRequest, GifRequest, LaserRequest, PingRequest, ReactionRequest, ScreenPingOverlay,
};

impl Default for ScreenPingOverlay {
    fn default() -> Self {
        Self::new()
    }
}
