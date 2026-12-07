//! The main window, made like the GPUI app's: frameless, rounded by DWM, with the
//! acrylic blur behind its glass (`WindowBackgroundAppearance::Blurred`).

#[cfg(desktop)]
use tauri::LogicalSize;
use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder};

/// What the windows report. The main window being minimized is told to the watches (a
/// stream shown only on the stage is paused then, as in the GPUI app's `window_minimized`),
/// and when it closes the picture-in-picture window goes with it.
pub fn on_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    use tauri::Manager;
    if window.label() != "main" {
        return;
    }
    match event {
        // Windows reports a minimized window as zero-sized.
        tauri::WindowEvent::Resized(size) => {
            let streams = window.state::<std::sync::Arc<crate::stream::Streams>>();
            streams
                .minimized
                .store(size.width == 0 || size.height == 0, std::sync::atomic::Ordering::Relaxed);
            #[cfg(desktop)]
            crate::shell::note_placement(window);
        }
        #[cfg(desktop)]
        tauri::WindowEvent::Moved(_) => crate::shell::note_placement(window),
        tauri::WindowEvent::Focused(true) => {
            let streams = window.state::<std::sync::Arc<crate::stream::Streams>>();
            streams.minimized.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        #[cfg(desktop)]
        tauri::WindowEvent::CloseRequested { api, .. } => {
            if crate::shell::should_hide(window) {
                api.prevent_close();
                let streams = window.state::<std::sync::Arc<crate::stream::Streams>>();
                streams.minimized.store(true, std::sync::atomic::Ordering::Relaxed);
                let _ = window.hide();
                use tauri::Emitter;
                let _ = window.emit("hidden-to-tray", ());
            }
        }
        tauri::WindowEvent::Destroyed => {
            for (label, pip) in window.app_handle().webview_windows() {
                if label.starts_with("pip-") {
                    let _ = pip.destroy();
                }
            }
        }
        _ => {}
    }
}

/// Whether the phone layout is shown (see `AppInfo::mobile`).
pub fn mobile() -> bool {
    cfg!(mobile) || std::env::var_os("TELINHA_MOBILE").is_some()
}

/// On the phone the system makes the window: just the web view, full screen.
#[cfg(mobile)]
pub fn open_main(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, "main", WebviewUrl::default()).build()?;
    Ok(())
}

#[cfg(desktop)]
pub fn open_main(app: &AppHandle) -> tauri::Result<()> {
    // Start at a comfortable size, but never bigger than the screen: on small or
    // low-resolution displays a fixed 1180×720 window hid its own bottom edge.
    let screen = app
        .primary_monitor()?
        .map(|m| m.size().to_logical::<f64>(m.scale_factor()))
        .unwrap_or(LogicalSize::new(1280., 800.));
    // The phone preview: a 412×892 window, the size of a common Android phone.
    let (width, height, min) = if mobile() {
        (412f64, 892f64.min(screen.height * 0.9), (320f64, 480f64))
    } else {
        (1180f64.min(screen.width * 0.94), 720f64.min(screen.height * 0.88), (700f64, 480f64))
    };
    let saved = if mobile() { None } else { crate::shell::saved_placement(app) };
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("Telinha")
        .min_inner_size(min.0.min(width), min.1.min(height))
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .visible(false);
    builder = match saved {
        Some(saved) => builder
            .inner_size(saved.size.width, saved.size.height)
            .position(saved.position.x, saved.position.y)
            .maximized(saved.maximized),
        None => builder.inner_size(width, height).center(),
    };
    let window = builder.build()?;
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        decorate(hwnd.0 as isize);
    }
    if !std::env::args().any(|arg| arg == "--tray") {
        window.show()?;
        let _ = window.set_focus();
    }
    Ok(())
}

/// DWM clips the acrylic backdrop and content together. Windows 10 ignores these
/// Windows 11 attributes.
#[cfg(windows)]
fn decorate(hwnd: isize) {
    use windows::Win32::{Foundation::HWND, Graphics::Dwm::*};
    let hwnd = HWND(hwnd as *mut _);
    for (attribute, value) in [
        (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32),
        (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
    ] {
        let _ = unsafe { DwmSetWindowAttribute(hwnd, attribute, (&value as *const u32).cast(), 4) };
    }
    acrylic(hwnd);
}

#[cfg(windows)]
fn round_corners(hwnd: isize, round: bool) {
    use windows::Win32::{Foundation::HWND, Graphics::Dwm::*};
    let value = if round { DWMWCP_ROUND.0 as u32 } else { DWMWCP_DONOTROUND.0 as u32 };
    let _ = unsafe { DwmSetWindowAttribute(HWND(hwnd as *mut _), DWMWA_WINDOW_CORNER_PREFERENCE, (&value as *const u32).cast(), 4) };
}

#[cfg(desktop)]
#[tauri::command]
pub fn window_fullscreen(window: tauri::WebviewWindow, on: bool, maximize: bool) -> Result<bool, String> {
    let was_maximized = window.is_maximized().unwrap_or(false);
    if on && was_maximized {
        window.unmaximize().map_err(|e| e.to_string())?;
    }
    window.set_fullscreen(on).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        round_corners(hwnd.0 as isize, !on);
    }
    if !on && maximize {
        window.maximize().map_err(|e| e.to_string())?;
    }
    Ok(was_maximized)
}

#[cfg(mobile)]
#[tauri::command]
pub fn window_fullscreen(on: bool, maximize: bool) -> Result<bool, String> {
    let _ = (on, maximize);
    Ok(false)
}

/// ACCENT_ENABLE_ACRYLICBLURBEHIND with a clear tint, exactly as GPUI's `Blurred`.
#[cfg(windows)]
fn acrylic(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::{
        Foundation::HWND,
        System::LibraryLoader::{GetModuleHandleA, GetProcAddress},
    };
    use windows::core::PCSTR;
    #[repr(C)]
    struct AccentPolicy {
        accent_state: u32,
        accent_flags: u32,
        gradient_color: u32,
        animation_id: u32,
    }
    #[repr(C)]
    struct Data {
        attrib: u32,
        pv_data: *mut std::ffi::c_void,
        cb_data: usize,
    }
    type Set = unsafe extern "system" fn(HWND, *mut Data) -> i32;
    unsafe {
        let Ok(user32) = GetModuleHandleA(PCSTR(c"user32.dll".as_ptr().cast())) else { return };
        let Some(proc) = GetProcAddress(user32, PCSTR(c"SetWindowCompositionAttribute".as_ptr().cast())) else {
            return;
        };
        let set: Set = std::mem::transmute(proc);
        // GPUI raises a fully clear acrylic tint to alpha 1.
        let accent = AccentPolicy { accent_state: 4, accent_flags: 0, gradient_color: 1 << 24, animation_id: 0 };
        let mut data = Data {
            attrib: 0x13,
            pv_data: &accent as *const _ as *mut _,
            cb_data: std::mem::size_of::<AccentPolicy>(),
        };
        let _ = set(hwnd, &mut data);
    }
}
