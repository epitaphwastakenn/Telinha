#[cfg(desktop)]
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(any(desktop, windows))]
use std::sync::Mutex;
#[cfg(desktop)]
use std::time::Instant;
use tauri::AppHandle;
#[cfg(desktop)]
use tauri::Manager;

#[cfg(desktop)]
#[derive(Default, Clone, Copy, Serialize, Deserialize)]
struct Placement {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

#[derive(Default)]
pub struct Shell {
    close_to_tray: AtomicBool,
    #[cfg(desktop)]
    placement: Mutex<Option<Placement>>,
    #[cfg(desktop)]
    saved: Mutex<Option<Instant>>,
    #[cfg(windows)]
    dnd_item: Mutex<Option<tauri::menu::MenuItem<tauri::Wry>>>,
}

#[cfg(desktop)]
fn placement_path() -> std::path::PathBuf {
    sealscreen_cloud::data_dir().join("window.json")
}

#[cfg(desktop)]
fn write_placement(shell: &Shell) {
    let Some(placement) = *shell.placement.lock().unwrap() else { return };
    if let Ok(bytes) = serde_json::to_vec(&placement) {
        let path = placement_path();
        let partial = path.with_extension("json.partial");
        if std::fs::write(&partial, bytes).is_ok() {
            let _ = std::fs::rename(&partial, &path);
        }
    }
}

#[cfg(desktop)]
pub fn note_placement(window: &tauri::Window) {
    let shell = window.state::<Shell>();
    let maximized = window.is_maximized().unwrap_or(false);
    let minimized = window.is_minimized().unwrap_or(false);
    if minimized || window.is_fullscreen().unwrap_or(false) {
        return;
    }
    {
        let mut placement = shell.placement.lock().unwrap();
        let mut current = placement.unwrap_or_default();
        current.maximized = maximized;
        if !maximized {
            if let (Ok(position), Ok(size)) = (window.outer_position(), window.inner_size()) {
                if size.width == 0 || size.height == 0 {
                    return;
                }
                current.x = position.x;
                current.y = position.y;
                current.width = size.width;
                current.height = size.height;
            }
        }
        *placement = Some(current);
    }
    let mut saved = shell.saved.lock().unwrap();
    if saved.is_none_or(|at| at.elapsed().as_secs() >= 2) {
        *saved = Some(Instant::now());
        write_placement(&shell);
    }
}

#[cfg(desktop)]
pub struct Restored {
    pub position: tauri::LogicalPosition<f64>,
    pub size: tauri::LogicalSize<f64>,
    pub maximized: bool,
}

#[cfg(desktop)]
pub fn saved_placement(app: &AppHandle) -> Option<Restored> {
    let placement = serde_json::from_slice::<Placement>(&std::fs::read(placement_path()).ok()?).ok()?;
    if placement.width < 200 || placement.height < 200 {
        return None;
    }
    let center = (placement.x + placement.width as i32 / 2, placement.y + placement.height as i32 / 2);
    let monitors = app.available_monitors().unwrap_or_default();
    let monitor = monitors.iter().find(|monitor| {
        let (at, size) = (monitor.position(), monitor.size());
        center.0 >= at.x && center.1 >= at.y && center.0 < at.x + size.width as i32 && center.1 < at.y + size.height as i32
    })?;
    let scale = monitor.scale_factor();
    *app.state::<Shell>().placement.lock().unwrap() = Some(placement);
    Some(Restored {
        position: tauri::PhysicalPosition::new(placement.x, placement.y).to_logical(scale),
        size: tauri::PhysicalSize::new(placement.width, placement.height).to_logical(scale),
        maximized: placement.maximized,
    })
}

#[cfg(desktop)]
pub fn should_hide(window: &tauri::Window) -> bool {
    let shell = window.state::<Shell>();
    write_placement(&shell);
    shell.close_to_tray.load(Ordering::Relaxed)
}

#[cfg(desktop)]
pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        crate::window::set_minimized(app, false);
        let _ = window.set_focus();
    }
}

#[tauri::command]
pub fn show_window(app: AppHandle) {
    #[cfg(desktop)]
    show_main(&app);
    #[cfg(mobile)]
    let _ = app;
}

#[tauri::command]
pub fn shell_prefs(shell: tauri::State<'_, Shell>, close_to_tray: bool) {
    shell.close_to_tray.store(close_to_tray, Ordering::Relaxed);
}

#[cfg(windows)]
mod tray {
    use super::{Shell, show_main};
    use tauri::image::Image;
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::{AppHandle, Emitter, Manager};

    const ID: &str = "main";

    pub fn start(app: &AppHandle) -> tauri::Result<()> {
        let open = MenuItem::with_id(app, "open", "Abrir o Telinha", true, None::<&str>)?;
        let clear_drawings = MenuItem::with_id(app, "clear-drawings", "Limpar desenhos e GIFs da tela", true, None::<&str>)?;
        let dnd = MenuItem::with_id(app, "dnd", "Não perturbe por 1 hora", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", "Sair do Telinha", true, None::<&str>)?;
        let line = PredefinedMenuItem::separator(app)?;
        let menu = Menu::with_items(app, &[&open, &clear_drawings, &dnd, &line, &quit])?;
        let mut builder = TrayIconBuilder::with_id(ID)
            .tooltip("Telinha")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| match event.id.as_ref() {
                "open" => show_main(app),
                "clear-drawings" => {
                    let _ = app.emit("tray-clear-drawings", ());
                }
                "dnd" => {
                    let _ = app.emit("tray-dnd", ());
                }
                "quit" => {
                    super::write_placement(&app.state::<Shell>());
                    app.exit(0);
                }
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                    show_main(tray.app_handle());
                }
            });
        if let Some(icon) = app.default_window_icon() {
            builder = builder.icon(icon.clone());
        }
        builder.build(app)?;
        *app.state::<Shell>().dnd_item.lock().unwrap() = Some(dnd);
        Ok(())
    }

    fn with_dot(icon: &Image<'_>) -> Image<'static> {
        let (width, height) = (icon.width(), icon.height());
        let mut pixels = icon.rgba().to_vec();
        let radius = width as f32 * 0.27;
        let center = (width as f32 - radius, height as f32 - radius);
        for y in 0..height {
            for x in 0..width {
                let distance = ((x as f32 + 0.5 - center.0).powi(2) + (y as f32 + 0.5 - center.1).powi(2)).sqrt();
                if distance <= radius {
                    let at = ((y * width + x) * 4) as usize;
                    pixels[at..at + 4].copy_from_slice(&[0xed, 0x42, 0x45, 0xff]);
                }
            }
        }
        Image::new_owned(pixels, width, height)
    }

    pub fn update(app: &AppHandle, count: u32, dot: bool, dnd: bool) {
        let Some(tray) = app.tray_by_id(ID) else { return };
        let tooltip = match (count, dnd) {
            (0, false) => "Telinha".to_string(),
            (0, true) => "Telinha · Não perturbe".to_string(),
            (n, false) => format!("Telinha · {n} não lidas"),
            (n, true) => format!("Telinha · {n} não lidas · Não perturbe"),
        };
        let _ = tray.set_tooltip(Some(tooltip));
        if let Some(icon) = app.default_window_icon() {
            let image = if count > 0 || dot { with_dot(icon) } else { icon.clone().to_owned() };
            let _ = tray.set_icon(Some(image));
        }
        if let Some(item) = app.state::<Shell>().dnd_item.lock().unwrap().as_ref() {
            let _ = item.set_text(if dnd { "Desligar o Não perturbe" } else { "Não perturbe por 1 hora" });
        }
    }
}

#[cfg(windows)]
pub fn start_tray(app: &AppHandle) {
    if let Err(error) = tray::start(app) {
        eprintln!("bandeja: {error}");
    }
}

#[tauri::command]
pub fn tray_state(app: AppHandle, count: u32, dot: bool, dnd: bool) {
    #[cfg(windows)]
    tray::update(&app, count, dot, dnd);
    #[cfg(not(windows))]
    let _ = (app, count, dot, dnd);
}

#[cfg(windows)]
mod instance {
    use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
    use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, INFINITE, SetEvent, WaitForSingleObject};
    use windows::core::w;

    fn event() -> Option<HANDLE> {
        unsafe { CreateEventW(None, false, false, w!("Local\\TelinhaShow")) }.ok()
    }

    pub fn claim(updating: bool) -> bool {
        let tries = if updating { 100 } else { 1 };
        for attempt in 0..tries {
            let Ok(mutex) = (unsafe { CreateMutexW(None, false, w!("Local\\TelinhaApp")) }) else { return true };
            if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
                return true;
            }
            let _ = unsafe { CloseHandle(mutex) };
            if attempt + 1 < tries {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        if let Some(event) = event() {
            let _ = unsafe { SetEvent(event) };
        }
        false
    }

    pub fn listen(app: tauri::AppHandle) {
        let Some(event) = event() else { return };
        let raw = event.0 as isize;
        std::thread::spawn(move || {
            loop {
                let _ = unsafe { WaitForSingleObject(HANDLE(raw as *mut _), INFINITE) };
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || super::show_main(&handle));
            }
        });
    }
}

#[cfg(windows)]
fn instance_off() -> bool {
    std::env::var_os("TELINHA_TEST_SESSION").is_some() && std::env::var_os("TELINHA_TEST_INSTANCE").is_none()
}

#[cfg(windows)]
pub fn claim_instance(updating: bool) -> bool {
    instance_off() || instance::claim(updating)
}

#[cfg(windows)]
pub fn listen_for_second_start(app: &AppHandle) {
    if !instance_off() {
        instance::listen(app.clone());
    }
}

#[cfg(windows)]
mod autostart {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW};
    use windows::core::{HSTRING, w};

    pub fn enabled() -> bool {
        let status = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), w!("Telinha"), RRF_RT_REG_SZ, None, None, None)
        };
        status == ERROR_SUCCESS
    }

    pub fn set(on: bool) -> Result<(), String> {
        let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let status = if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let value = HSTRING::from(format!("\"{}\" --tray", exe.display()));
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, w!("Telinha"), REG_SZ.0, Some(value.as_ptr().cast()), (value.len() as u32 + 1) * 2) }
        } else {
            unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, w!("Telinha")) }
        };
        if status == ERROR_SUCCESS || !on { Ok(()) } else { Err(format!("registro: {}", status.0)) }
    }
}

#[tauri::command]
pub fn autostart_get() -> bool {
    #[cfg(windows)]
    return autostart::enabled();
    #[cfg(not(windows))]
    false
}

#[tauri::command]
pub fn autostart_set(on: bool) -> Result<(), String> {
    #[cfg(windows)]
    return autostart::set(on);
    #[cfg(not(windows))]
    {
        let _ = on;
        Ok(())
    }
}
