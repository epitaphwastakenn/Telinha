//! The Windows side of message alerts, like Discord's: toasts in the corner of the
//! screen (and in the notification center), the taskbar button flashing orange, and a
//! red badge with the count of unread messages over the taskbar icon.

use anyhow::Result;
use crossbeam_channel::{Sender, unbounded};
use sealscreen_cloud::Api;
use std::{
    collections::VecDeque,
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    sync::Arc,
    thread,
};
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::TypedEventHandler,
    UI::Notifications::{ToastNotification, ToastNotificationManager},
    Win32::{
        Foundation::HWND,
        System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
            Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW},
        },
        UI::{
            Shell::{ITaskbarList3, TaskbarList},
            WindowsAndMessaging::{
                CreateIcon, DestroyIcon, FLASHW_TIMERNOFG, FLASHW_TRAY, FLASHWINFO, FlashWindowEx, GetSystemMetrics,
                SM_CXSMICON,
            },
        },
    },
    core::{HSTRING, PCWSTR},
};

/// The id Windows files Telinha's toasts under.
const APP_ID: &str = "Telinha.Mensagens";
/// Toasts kept alive so a click on them still reaches the app.
const KEPT: usize = 30;

/// Where the toast pictures live: the app icon and the avatars of who wrote.
fn picture_dir() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("SealScreen\\notificacoes")
}

/// Gives the app id a name and an icon. A portable app has no Start menu shortcut to
/// carry them, so they go where Windows looks for unpackaged apps.
fn register() -> Result<()> {
    let dir = picture_dir();
    std::fs::create_dir_all(&dir)?;
    let icon = dir.join("telinha.png");
    if !icon.exists() {
        let brand: &[u8] = include_bytes!("../../../web/public/brand.png");
        image::load_from_memory(brand)?
            .resize(256, 256, image::imageops::FilterType::Lanczos3)
            .save(&icon)?;
    }
    let key = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{APP_ID}"));
    for (name, value) in [("DisplayName", "Telinha".to_string()), ("IconUri", icon.display().to_string())] {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let error = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &key,
                &HSTRING::from(name),
                REG_SZ.0,
                Some(wide.as_ptr().cast()),
                (wide.len() * 2) as u32,
            )
        };
        error.ok()?;
    }
    Ok(())
}

/// A toast about a message.
pub struct Alert {
    /// The chat it came from, handed back when the toast is clicked.
    pub room: String,
    pub title: String,
    pub body: String,
    /// The avatar of who wrote it: (user, avatar version).
    pub avatar: Option<(String, i64)>,
}

enum Job {
    /// With the API of the session, to download the avatar.
    Show(Alert, Api),
    /// Takes the toasts of a chat out of the notification center (it was read).
    Clear(String),
}

/// Shows toasts from a thread of its own, so files and Windows calls never hold up
/// the window.
pub struct Notifier {
    jobs: Sender<Job>,
}

/// Toasts of one chat share a group, so they leave together once it is read.
fn group_of(room: &str) -> HSTRING {
    let mut hasher = DefaultHasher::new();
    room.hash(&mut hasher);
    HSTRING::from(format!("{:016x}", hasher.finish()))
}

fn escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            '\'' => "&apos;".into(),
            c if c.is_control() && c != '\n' => " ".into(),
            c => c.to_string(),
        })
        .collect()
}

/// The avatar as a PNG Windows can read, downloaded the first time.
fn avatar_file(api: &Api, user: &str, version: i64) -> Result<PathBuf> {
    let path = picture_dir().join(format!("{user}-{version}.png"));
    if !path.exists() {
        let bytes = api.avatar(user, version)?;
        image::load_from_memory(&bytes)?
            .resize(128, 128, image::imageops::FilterType::Lanczos3)
            .save(&path)?;
    }
    Ok(path)
}

fn show(alert: &Alert, api: &Api, clicked: &Arc<dyn Fn(String) + Send + Sync>) -> Result<ToastNotification> {
    let picture = alert
        .avatar
        .as_ref()
        .and_then(|(user, version)| avatar_file(api, user, *version).ok())
        .map(|path| {
            format!(
                r#"<image placement="appLogoOverride" hint-crop="circle" src="{}"/>"#,
                escape(&path.display().to_string())
            )
        })
        .unwrap_or_default();
    // Silent: the app plays its own message sound, at the volume picked in Settings.
    let xml = format!(
        r#"<toast launch="telinha"><visual><binding template="ToastGeneric"><text hint-maxLines="1">{}</text><text>{}</text>{picture}</binding></visual><audio silent="true"/></toast>"#,
        escape(&alert.title),
        escape(&alert.body),
    );
    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(xml))?;
    let toast = ToastNotification::CreateToastNotification(&document)?;
    toast.SetGroup(&group_of(&alert.room))?;
    let (room, clicked) = (alert.room.clone(), clicked.clone());
    toast.Activated(&TypedEventHandler::new(move |_, _| {
        clicked(room.clone());
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)?;
    Ok(toast)
}

impl Notifier {
    /// Starts the toast thread; `clicked` gets the chat of a toast that was clicked.
    pub fn start(clicked: impl Fn(String) + Send + Sync + 'static) -> Self {
        let (jobs, rx) = unbounded::<Job>();
        let clicked: Arc<dyn Fn(String) + Send + Sync> = Arc::new(clicked);
        thread::spawn(move || {
            // Windows Runtime calls need COM on this thread.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if let Err(error) = register() {
                eprintln!("[Notificações] Não foi possível registrar o app: {error:#}");
            }
            let mut kept: VecDeque<ToastNotification> = VecDeque::new();
            while let Ok(job) = rx.recv() {
                match job {
                    Job::Show(alert, api) => match show(&alert, &api, &clicked) {
                        Ok(toast) => {
                            kept.push_back(toast);
                            if kept.len() > KEPT {
                                kept.pop_front();
                            }
                        }
                        Err(error) => eprintln!("[Notificações] Toast não exibido: {error:#}"),
                    },
                    Job::Clear(room) => {
                        let _ = ToastNotificationManager::History()
                            .and_then(|history| history.RemoveGroupWithId(&group_of(&room), &HSTRING::from(APP_ID)));
                    }
                }
            }
        });
        Self { jobs }
    }

    pub fn show(&self, alert: Alert, api: Api) {
        let _ = self.jobs.send(Job::Show(alert, api));
    }

    pub fn clear(&self, room: &str) {
        let _ = self.jobs.send(Job::Clear(room.to_string()));
    }
}

/// Flashes the taskbar button orange until the window comes to the front.
pub fn flash(hwnd: isize) {
    let info = FLASHWINFO {
        cbSize: size_of::<FLASHWINFO>() as u32,
        hwnd: HWND(hwnd as *mut _),
        dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
        uCount: 0,
        dwTimeout: 0,
    };
    let _ = unsafe { FlashWindowEx(&info) };
}

/// What the taskbar badge shows: a count, or a dot for unread messages that do not
/// count (group chatter while only mentions alert).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Badge {
    pub count: u32,
    pub dot: bool,
}

/// The red circle over the taskbar icon.
#[derive(Default)]
pub struct Taskbar {
    list: Option<ITaskbarList3>,
    shown: Badge,
}

/// The badge drawn at `size` pixels, straight-alpha BGRA, or None when empty.
fn badge_pixels(badge: Badge, size: u32) -> Option<Vec<u8>> {
    use resvg::{tiny_skia, usvg};
    let inner = match badge.count {
        0 if badge.dot => r##"<circle cx="16" cy="16" r="10" fill="#F23F43"/>"##.to_string(),
        0 => return None,
        count => {
            let label = if count > 9 { "9+".to_string() } else { count.to_string() };
            let font = if count > 9 { 19 } else { 23 };
            format!(
                r##"<circle cx="16" cy="16" r="15.5" fill="#F23F43"/><text x="16" y="{}" font-family="Segoe UI" font-weight="700" font-size="{font}" fill="#FFFFFF" text-anchor="middle">{label}</text>"##,
                16. + font as f32 * 0.36
            )
        }
    };
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">{inner}</svg>"#);
    static FONTS: std::sync::OnceLock<Arc<usvg::fontdb::Database>> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        let windows = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        if db.load_font_file(PathBuf::from(windows).join("Fonts\\segoeuib.ttf")).is_err() {
            db.load_system_fonts();
        }
        Arc::new(db)
    });
    let options = usvg::Options { fontdb: fonts.clone(), ..Default::default() };
    let tree = usvg::Tree::from_str(&svg, &options).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size)?;
    let scale = size as f32 / 32.;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Some(
        pixmap
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let c = pixel.demultiply();
                [c.blue(), c.green(), c.red(), c.alpha()]
            })
            .collect(),
    )
}

impl Taskbar {
    /// Shows `badge` over the taskbar button of `hwnd` (nothing when it is empty).
    pub fn set(&mut self, hwnd: isize, badge: Badge) {
        if badge == self.shown {
            return;
        }
        if self.list.is_none() {
            let list: Option<ITaskbarList3> = unsafe { CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) }.ok();
            self.list = list.filter(|list| unsafe { list.HrInit() }.is_ok());
        }
        let Some(list) = &self.list else { return };
        let hwnd = HWND(hwnd as *mut _);
        let size = (unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as u32) * 2;
        let result = match badge_pixels(badge, size) {
            Some(pixels) => unsafe {
                let mask = vec![0u8; (size * size) as usize];
                let description = match badge.count {
                    0 => "Mensagens não lidas".to_string(),
                    1 => "1 mensagem nova".to_string(),
                    n => format!("{n} mensagens novas"),
                };
                CreateIcon(None, size as i32, size as i32, 1, 32, mask.as_ptr(), pixels.as_ptr()).and_then(|icon| {
                    // The taskbar keeps its own copy.
                    let set = list.SetOverlayIcon(hwnd, icon, &HSTRING::from(description));
                    let _ = DestroyIcon(icon);
                    set
                })
            },
            None => unsafe { list.SetOverlayIcon(hwnd, Default::default(), PCWSTR::null()) },
        };
        // Before the taskbar button exists this fails; the next change tries again.
        if result.is_ok() {
            self.shown = badge;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_the_badge() {
        assert!(badge_pixels(Badge::default(), 32).is_none());
        for (badge, red) in [
            (Badge { count: 3, dot: false }, (16, 3)),
            (Badge { count: 42, dot: true }, (16, 3)),
            (Badge { count: 0, dot: true }, (16, 9)),
        ] {
            let pixels = badge_pixels(badge, 32).unwrap();
            assert_eq!(pixels.len(), 32 * 32 * 4);
            // Red inside the circle, above the number; see-through in the corner.
            let at = |(x, y): (usize, usize)| &pixels[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4];
            assert_eq!(at((0, 0))[3], 0);
            assert_eq!(at(red), [0x43, 0x3F, 0xF2, 0xFF]);
        }
        // The count is written in white.
        let pixels = badge_pixels(Badge { count: 8, dot: false }, 32).unwrap();
        assert!(pixels.chunks(4).any(|p| p[0] > 200 && p[1] > 200 && p[2] > 200 && p[3] > 200));
    }

    /// `cargo test -p sealscreen-app -- --ignored shows_a_toast`
    #[test]
    #[ignore = "shows a real toast"]
    fn shows_a_toast() {
        let notifier = Notifier::start(|_| {});
        let alert = Alert {
            room: "teste".into(),
            title: "Ana (#geral, Filmes)".into(),
            body: "Toast de teste do Telinha <@ & >".into(),
            avatar: None,
        };
        notifier.show(alert, Api::load());
        thread::sleep(std::time::Duration::from_secs(3));
    }

    #[test]
    fn escapes_toast_text() {
        assert_eq!(escape("a<b> & \"c\"'"), "a&lt;b&gt; &amp; &quot;c&quot;&apos;");
    }
}

// ------------------------------------------------------------------ commands

/// The alerts' Windows side for the Svelte app: toasts, the flashing button, the badge.
pub struct Alerts {
    notifier: Notifier,
    /// The badge is set from a thread of its own, which owns the taskbar's COM object.
    badges: Sender<(isize, Badge)>,
}

impl Alerts {
    pub fn start(app: tauri::AppHandle) -> Self {
        use tauri::Emitter;
        let notifier = Notifier::start(move |room| {
            let _ = app.emit("alert-clicked", room);
        });
        let (badges, updates) = unbounded::<(isize, Badge)>();
        thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let mut taskbar = Taskbar::default();
            while let Ok((hwnd, badge)) = updates.recv() {
                taskbar.set(hwnd, badge);
            }
        });
        Self { notifier, badges }
    }
}

fn main_hwnd(app: &tauri::AppHandle) -> Option<isize> {
    use tauri::Manager;
    app.get_webview_window("main")?.hwnd().ok().map(|h| h.0 as isize)
}

#[tauri::command]
pub fn notify_show(
    alerts: tauri::State<'_, Alerts>,
    state: tauri::State<'_, crate::commands::State>,
    room: String,
    title: String,
    body: String,
    avatar: Option<(String, i64)>,
) {
    alerts.notifier.show(Alert { room, title, body, avatar }, state.api());
}

#[tauri::command]
pub fn notify_clear(alerts: tauri::State<'_, Alerts>, room: String) {
    alerts.notifier.clear(&room);
}

#[tauri::command]
pub fn notify_flash(app: tauri::AppHandle) {
    if let Some(hwnd) = main_hwnd(&app) {
        flash(hwnd);
    }
}

#[tauri::command]
pub fn taskbar_badge(app: tauri::AppHandle, alerts: tauri::State<'_, Alerts>, count: u32, dot: bool) {
    if let Some(hwnd) = main_hwnd(&app) {
        let _ = alerts.badges.send((hwnd, Badge { count, dot }));
    }
}
