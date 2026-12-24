use super::draw::union_rect;
use super::raster::{Rect, clear_rect};
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HDC, HGDIOBJ,
    SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SetWindowDisplayAffinity, SetWindowPos, ShowWindow, ULW_ALPHA,
    UPDATELAYEREDWINDOWINFO, UpdateLayeredWindowIndirect, WDA_EXCLUDEFROMCAPTURE, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

pub(super) fn idle_keep() -> Duration {
    Duration::from_secs(25)
}

pub(super) unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

unsafe fn update_layered(hwnd: HWND, mem_dc: Option<HDC>, position: (i32, i32), size: (i32, i32), alpha: u8, dirty: Option<Rect>) -> bool {
    let dst = POINT { x: position.0, y: position.1 };
    let size = SIZE { cx: size.0, cy: size.1 };
    let src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
    let dirty = dirty.map(|(x0, y0, x1, y1)| RECT { left: x0, top: y0, right: x1 + 1, bottom: y1 + 1 });
    let mut info = UPDATELAYEREDWINDOWINFO {
        cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
        hdcDst: HDC::default(),
        pptDst: &dst,
        psize: if mem_dc.is_some() { &size } else { null() },
        hdcSrc: mem_dc.unwrap_or_default(),
        pptSrc: if mem_dc.is_some() { &src } else { null() },
        crKey: COLORREF(0),
        pblend: &blend,
        dwFlags: ULW_ALPHA,
        prcDirty: dirty.as_ref().map_or(null(), |rect| rect as *const RECT),
    };
    unsafe {
        if UpdateLayeredWindowIndirect(hwnd, &info).as_bool() {
            return true;
        }
        info.prcDirty = null();
        dirty.is_some() && UpdateLayeredWindowIndirect(hwnd, &info).as_bool()
    }
}

unsafe fn create_dib(mem_dc: HDC, width: i32, height: i32) -> Option<(HGDIOBJ, *mut u32)> {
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
    unsafe {
        let dib = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() {
            let _ = DeleteObject(dib.into());
            return None;
        }
        Some((dib.into(), bits as *mut u32))
    }
}

/// Full-monitor topmost click-through canvas for persistent freehand drawings (`WDA_EXCLUDEFROMCAPTURE`).
/// Only updates when a stroke chunk arrives or drawings are cleared (0% CPU while static).
pub(super) struct MonitorCanvas {
    hwnd: HWND,
    mem_dc: HDC,
    dib: HGDIOBJ,
    old_obj: HGDIOBJ,
    bits: *mut u32,
    mx: i32,
    my: i32,
    width: i32,
    height: i32,
    painted: Option<Rect>,
    dirty: Option<Rect>,
    sent: Option<(i32, i32, u8)>,
    missed: bool,
    moving: bool,
    visible: bool,
    raised: Option<Instant>,
    used: Instant,
}

impl MonitorCanvas {
    pub(super) unsafe fn create(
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
            let Some((dib, bits)) = create_dib(mem_dc, width, height) else {
                let _ = DeleteDC(mem_dc);
                let _ = DestroyWindow(hwnd);
                return None;
            };
            let old_obj = SelectObject(mem_dc, dib);
            Some(Self {
                hwnd,
                mem_dc,
                dib,
                old_obj,
                bits,
                mx,
                my,
                width,
                height,
                painted: None,
                dirty: None,
                sent: None,
                missed: false,
                moving: false,
                visible: false,
                raised: None,
                used: Instant::now(),
            })
        }
    }

    pub(super) fn matches(&self, mx: i32, my: i32, width: i32, height: i32) -> bool {
        self.mx == mx && self.my == my && self.width == width && self.height == height
    }

    pub(super) fn shown(&self) -> bool {
        self.visible
    }

    pub(super) unsafe fn reshape(&mut self, mx: i32, my: i32, width: i32, height: i32) -> bool {
        unsafe {
            let Some((dib, bits)) = create_dib(self.mem_dc, width, height) else {
                return false;
            };
            let target = std::slice::from_raw_parts_mut(bits, (width as usize) * (height as usize));
            let (old_x, old_y, old_width, old_height) = (self.mx, self.my, self.width, self.height);
            let source = self.pixels_mut();
            let left = old_x.max(mx);
            let shared = ((old_x + old_width).min(mx + width) - left).max(0) as usize;
            for y in old_y.max(my)..(old_y + old_height).min(my + height) {
                let from = ((y - old_y) * old_width + left.min(old_x + old_width) - old_x) as usize;
                let to = ((y - my) * width + left.min(mx + width) - mx) as usize;
                target[to..to + shared].copy_from_slice(&source[from..from + shared]);
            }
            SelectObject(self.mem_dc, dib);
            let _ = DeleteObject(self.dib);
            (self.dib, self.bits) = (dib, bits);
            (self.mx, self.my, self.width, self.height) = (mx, my, width, height);
            true
        }
    }

    pub(super) unsafe fn pixels_mut(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.width as usize) * (self.height as usize)) }
    }

    pub(super) fn center_at(&mut self, x: i32, y: i32) {
        self.mx = x - self.width / 2;
        self.my = y - self.height / 2;
        self.moving = true;
    }

    pub(super) unsafe fn repaint(&mut self, paint: impl FnOnce(&mut [u32]) -> Option<Rect>) {
        unsafe {
            let (width, stale) = (self.width as usize, self.painted.take());
            let pixels = self.pixels_mut();
            if let Some(rect) = stale {
                clear_rect(pixels, width, rect);
            }
            self.painted = paint(pixels);
            for rect in [stale, self.painted].into_iter().flatten() {
                union_rect(&mut self.dirty, rect);
            }
        }
    }

    pub(super) unsafe fn present(&mut self) {
        unsafe {
            match self.dirty.take() {
                None if self.visible => self.present_unchanged(255),
                dirty => self.present_part(255, dirty),
            }
        }
    }

    pub(super) unsafe fn present_unchanged(&mut self, alpha: u8) {
        if self.sent != Some((self.mx, self.my, alpha)) {
            self.sent = Some((self.mx, self.my, alpha));
            unsafe { update_layered(self.hwnd, None, (self.mx, self.my), (self.width, self.height), alpha, None) };
        }
    }

    pub(super) unsafe fn present_part(&mut self, alpha: u8, dirty: Option<Rect>) {
        unsafe {
            let dirty = dirty.filter(|_| self.visible && !self.missed);
            self.sent = Some((self.mx, self.my, alpha));
            self.missed = !update_layered(self.hwnd, Some(self.mem_dc), (self.mx, self.my), (self.width, self.height), alpha, dirty);
            if !self.visible || !self.moving && self.raised.is_none_or(|raised| raised.elapsed() >= Duration::from_millis(500)) {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    self.mx,
                    self.my,
                    self.width,
                    self.height,
                    SWP_NOACTIVATE,
                );
                self.raised = Some(Instant::now());
            }
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
    }

    pub(super) unsafe fn hide(&mut self) {
        unsafe {
            if self.visible {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
                self.visible = false;
                self.used = Instant::now();
            }
        }
    }

    pub(super) fn wanted(&self) -> bool {
        self.visible || self.used.elapsed() < idle_keep()
    }

    pub(super) fn expires_in(&self) -> Option<Duration> {
        (!self.visible).then(|| idle_keep().saturating_sub(self.used.elapsed()))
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
