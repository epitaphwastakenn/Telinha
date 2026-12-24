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

pub(super) unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

unsafe fn update_layered(hwnd: HWND, mem_dc: HDC, position: (i32, i32), size: (i32, i32), alpha: u8, dirty: Option<(i32, i32, i32, i32)>) {
    let dst = POINT { x: position.0, y: position.1 };
    let size = SIZE { cx: size.0, cy: size.1 };
    let src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
    let dirty = dirty.map(|(x0, y0, x1, y1)| RECT { left: x0, top: y0, right: x1 + 1, bottom: y1 + 1 });
    let mut info = UPDATELAYEREDWINDOWINFO {
        cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
        hdcDst: HDC::default(),
        pptDst: &dst,
        psize: &size,
        hdcSrc: mem_dc,
        pptSrc: &src,
        crKey: COLORREF(0),
        pblend: &blend,
        dwFlags: ULW_ALPHA,
        prcDirty: dirty.as_ref().map_or(null(), |rect| rect as *const RECT),
    };
    unsafe {
        if !UpdateLayeredWindowIndirect(hwnd, &info).as_bool() && dirty.is_some() {
            info.prcDirty = null();
            let _ = UpdateLayeredWindowIndirect(hwnd, &info);
        }
    }
}

pub(super) struct LayeredCanvas {
    hwnd: HWND,
    mem_dc: HDC,
    dib: HGDIOBJ,
    old_obj: HGDIOBJ,
    bits: *mut u32,
    side: i32,
    visible: bool,
}

impl LayeredCanvas {
    pub(super) unsafe fn create(class_name: windows::core::PCWSTR, side: i32) -> Option<Self> {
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

    pub(super) unsafe fn pixels_mut(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.side * self.side) as usize) }
    }

    pub(super) unsafe fn present(&mut self, center_x: i32, center_y: i32) {
        unsafe {
            let (x, y) = (center_x - self.side / 2, center_y - self.side / 2);
            update_layered(self.hwnd, self.mem_dc, (x, y), (self.side, self.side), 255, None);
            if !self.visible {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    x,
                    y,
                    self.side,
                    self.side,
                    SWP_NOACTIVATE,
                );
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
    visible: bool,
    raised: Option<Instant>,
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
                raised: None,
            })
        }
    }

    pub(super) fn matches(&self, mx: i32, my: i32, width: i32, height: i32) -> bool {
        self.mx == mx && self.my == my && self.width == width && self.height == height
    }

    pub(super) unsafe fn pixels_mut(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.width as usize) * (self.height as usize)) }
    }

    pub(super) unsafe fn present(&mut self) {
        unsafe { self.present_part(255, None) }
    }

    pub(super) unsafe fn present_alpha(&mut self, alpha: u8) {
        unsafe { self.present_part(alpha, None) }
    }

    pub(super) unsafe fn present_part(&mut self, alpha: u8, dirty: Option<(i32, i32, i32, i32)>) {
        unsafe {
            let dirty = dirty.filter(|_| self.visible);
            update_layered(self.hwnd, self.mem_dc, (self.mx, self.my), (self.width, self.height), alpha, dirty);
            if !self.visible || self.raised.is_none_or(|raised| raised.elapsed() >= Duration::from_millis(500)) {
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
