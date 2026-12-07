//! What the Svelte side asks of Rust. The account and its rooms go through
//! `sealscreen_cloud::Api`, the same code (and the same saved session and settings)
//! the GPUI app uses.

use sealscreen_cloud::{Api, FriendList, GroupList, Usage, User, server};
use serde::Serialize;
use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Default)]
pub struct State {
    api: Mutex<Option<Api>>,
    /// Per watched room, whether its live connection is still wanted.
    rooms: Mutex<std::collections::HashMap<String, Arc<AtomicBool>>>,
    /// Per watched room, its outbound WebSocket sender and fast-poll flag.
    room_senders: Mutex<std::collections::HashMap<String, (crossbeam_channel::Sender<String>, Arc<AtomicBool>)>>,
    /// Topmost click-through monitor overlay for stage pings on the shared screen.
    pub screen_ping: crate::screen_ping::ScreenPingOverlay,
}

impl State {
    pub fn api(&self) -> Api {
        self.api.lock().unwrap().get_or_insert_with(Api::load).clone()
    }

    pub fn adopt(&self, session: &sealscreen_cloud::Session) {
        self.api.lock().unwrap().get_or_insert_with(Api::load).adopt_session(session);
    }

    /// Signed out: the saved session goes, and every live connection with it.
    pub fn forget(&self) {
        if let Some(api) = self.api.lock().unwrap().as_mut() {
            api.clear_session();
        }
        self.disconnect();
    }

    pub fn reset(&self) {
        *self.api.lock().unwrap() = None;
        self.disconnect();
    }

    fn disconnect(&self) {
        for (_, live) in self.rooms.lock().unwrap().drain() {
            live.store(false, Ordering::Relaxed);
        }
        self.room_senders.lock().unwrap().clear();
        self.screen_ping.clear();
    }

    /// A room joined again gets a new connection; one still open from before is let go.
    pub fn watch(
        &self,
        room: &str,
        outbound: crossbeam_channel::Sender<String>,
        fast_poll: Arc<AtomicBool>,
    ) -> Arc<AtomicBool> {
        let live = Arc::new(AtomicBool::new(true));
        if let Some(old) = self.rooms.lock().unwrap().insert(room.to_string(), live.clone()) {
            old.store(false, Ordering::Relaxed);
        }
        self.room_senders
            .lock()
            .unwrap()
            .insert(room.to_string(), (outbound, fast_poll));
        live
    }

    pub fn unwatch(&self, room: &str) {
        if let Some(live) = self.rooms.lock().unwrap().remove(room) {
            live.store(false, Ordering::Relaxed);
        }
        self.room_senders.lock().unwrap().remove(room);
    }

    pub fn signal(&self, room: &str, payload: String) {
        if let Some((tx, fast_poll)) = self.room_senders.lock().unwrap().get(room) {
            fast_poll.store(true, Ordering::Relaxed);
            let _ = tx.send(payload);
        }
    }

    pub fn set_fast_poll(&self, room: &str, fast: bool) {
        if let Some((_, fast_poll)) = self.room_senders.lock().unwrap().get(room) {
            fast_poll.store(fast, Ordering::Relaxed);
        }
    }
}

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    configured: bool,
    /// The phone layout: on Android and iOS, or on the PC with TELINHA_MOBILE set (to
    /// preview it in a phone-sized window).
    mobile: bool,
    server: Option<String>,
    servers: Vec<String>,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo { version: env!("TELINHA_VERSION"), configured: Api::configured(), mobile: crate::window::mobile(), server: server::current(), servers: server::known() }
}

#[tauri::command]
pub async fn server_connect(state: tauri::State<'_, State>, target: String) -> Result<server::Joined, String> {
    let joined = tauri::async_runtime::spawn_blocking(move || server::connect(&target).map_err(|e| e.to_string())).await.map_err(|e| e.to_string())??;
    state.reset();
    Ok(joined)
}

#[tauri::command]
pub fn server_select(state: tauri::State<'_, State>, server: String) -> Result<(), String> {
    server::select(&server).map_err(|e| e.to_string())?;
    state.reset();
    Ok(())
}

/// The settings file, shared with the GPUI app; TELINHA_SETTINGS points a test run at a
/// copy instead, so it never changes the user's own.
fn settings_path() -> PathBuf {
    if let Some(path) = std::env::var_os("TELINHA_SETTINGS") {
        return PathBuf::from(path);
    }
    sealscreen_cloud::data_dir().join("settings.json")
}

/// The GPUI app's settings file, as it is (`null` when there is none): the Svelte side
/// fills in the defaults, as serde does there. A file that is there but unreadable (cut
/// short by a write that never finished) is kept aside as `settings.broken.json` before
/// the defaults are saved over it.
#[tauri::command]
pub fn settings_load() -> serde_json::Value {
    let path = settings_path();
    let Ok(bytes) = fs::read(&path) else { return serde_json::Value::Null };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let _ = fs::copy(&path, path.with_file_name("settings.broken.json"));
        serde_json::Value::Null
    })
}

#[tauri::command]
pub fn settings_save(settings: serde_json::Value) -> Result<(), String> {
    let path = settings_path();
    let _ = fs::create_dir_all(path.parent().unwrap());
    // Written beside it and swapped in, so the file is never left half written.
    let partial = path.with_extension("json.partial");
    fs::write(&partial, serde_json::to_vec(&settings).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(&partial, &path).map_err(|e| e.to_string())
}

/// Whether a session was saved, so the splash covers the account load.
#[tauri::command]
pub fn session_load(state: tauri::State<'_, State>) -> bool {
    state.api().has_session()
}

#[derive(Serialize)]
pub struct Account {
    user: User,
    groups: GroupList,
    usage: Usage,
    /// Optional so an older Worker without friends still signs in.
    friends: Option<FriendList>,
    features: Option<server::Features>,
}

#[tauri::command]
pub async fn account_load(state: tauri::State<'_, State>) -> Result<Account, String> {
    let api = state.api();
    tauri::async_runtime::spawn_blocking(move || {
        (|| {
            let features = server::features(api.server())?;
            Ok(Account { user: api.me()?, groups: api.groups()?, usage: api.usage()?, friends: api.friends().ok(), features })
        })()
        .map_err(|e: anyhow::Error| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize, Clone)]
pub struct Picture {
    /// Its path under `telinha://`.
    path: String,
    width: u32,
    height: u32,
    /// For the backdrop: the average color along each edge (bottom, top, left, right).
    edges: [u32; 4],
    /// An animated picture (the web view plays it, and pauses it with the window).
    animated: bool,
}

/// The last two photos styled, by (file, look): the app's backdrop and Settings → Fundo's
/// preview ask for the same one, which is then made (and held in memory) once.
static PHOTOS: Mutex<Vec<(String, Picture)>> = Mutex::new(Vec::new());

/// The backdrop photo (or animated GIF) `file` styled with `look`, served at a fresh path.
#[tauri::command]
pub async fn backdrop_photo(
    store: tauri::State<'_, std::sync::Arc<crate::media::Store>>,
    file: String,
    look: crate::backdrop::PhotoLook,
) -> Result<Picture, String> {
    let store = store.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let key = format!("{file}|{look:?}");
        if let Some((_, picture)) = PHOTOS.lock().unwrap().iter().find(|(k, _)| *k == key) {
            return Ok(picture.clone());
        }
        let styled = crate::backdrop::load_photo(&file, look)?;
        let mut kept = PHOTOS.lock().unwrap();
        if let Some((_, existing)) = kept.iter().find(|(k, _)| *k == key) {
            return Ok(existing.clone());
        }
        let path = format!("backdrop/photo-{}.png", next_id());
        store.put(path.clone(), "image/png", styled.png);
        let picture = Picture {
            path,
            width: styled.size.0,
            height: styled.size.1,
            edges: styled.edges,
            animated: styled.animated,
        };
        kept.push((key, picture.clone()));
        while kept.len() > 6 {
            let (_, old) = kept.remove(0);
            store.remove_prefix(&old.path);
        }
        Ok(picture)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The fade laid over the photo, drawn in the window's shape.
#[tauri::command]
pub fn backdrop_fade(
    store: tauri::State<'_, std::sync::Arc<crate::media::Store>>,
    degrees: u16,
    size: u8,
    color: u32,
    width: f32,
    height: f32,
) -> String {
    let image = crate::backdrop::fade_picture(degrees, f32::from(size) / 100., color, (width, height));
    let path = format!("backdrop/fade-{}.png", next_id());
    store.remove_prefix("backdrop/fade-");
    store.put(path.clone(), "image/png", crate::backdrop::png(&image));
    path
}

#[tauri::command]
pub fn backdrop_vignette(store: tauri::State<'_, std::sync::Arc<crate::media::Store>>) -> String {
    let path = "backdrop/vignette.png".to_string();
    store.put(path.clone(), "image/png", crate::backdrop::png(&crate::backdrop::vignette_picture()));
    path
}

pub(crate) fn next_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Opens `url` in the default browser.
#[tauri::command]
pub fn open_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("Endereço inválido".into());
    }
    #[cfg(windows)]
    {
        let _ = app;
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &url])
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        use tauri_plugin_opener::OpenerExt;
        app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
    }
}

/// What a command that needs the PC answers on the phone.
#[cfg(not(windows))]
pub const NOT_ON_PHONE: &str = "Indisponível no celular";

/// A line in `port.log` beside the settings, for what the Svelte side reports.
#[tauri::command]
pub fn log(line: String) {
    use std::io::Write;
    let path = settings_path().with_file_name("port.log");
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

/// Where a crash leaves its message for the next start to show (see `crash_report`).
pub fn crash_path() -> PathBuf {
    sealscreen_cloud::data_dir().join("crash.txt")
}

/// What made the app crash last time, once: a phone has no console to read it from.
#[tauri::command]
pub fn crash_report() -> Option<String> {
    let path = crash_path();
    let text = fs::read_to_string(&path).ok()?;
    let _ = fs::remove_file(&path);
    Some(text)
}

/// `TELINHA_DUMP` (for comparing layouts): what to dump, if anything.
#[tauri::command]
pub fn debug_dump() -> Option<String> {
    std::env::var("TELINHA_DUMP").ok()
}

/// The bytes a command was sent as its body: raw where the IPC carries them so (Windows);
/// Android's carries JSON only, where the page's bytes arrive as an array (or an object
/// keyed by index).
pub fn body_bytes(request: &tauri::ipc::Request<'_>) -> Option<Vec<u8>> {
    use tauri::ipc::InvokeBody;
    let byte = |value: &serde_json::Value| value.as_u64().and_then(|n| u8::try_from(n).ok());
    match request.body() {
        InvokeBody::Raw(bytes) => Some(bytes.clone()),
        InvokeBody::Json(serde_json::Value::Array(items)) => items.iter().map(byte).collect(),
        InvokeBody::Json(serde_json::Value::Object(map)) => {
            let mut bytes = vec![0u8; map.len()];
            for (index, value) in map {
                *bytes.get_mut(index.parse::<usize>().ok()?)? = byte(value)?;
            }
            Some(bytes)
        }
        _ => None,
    }
}
