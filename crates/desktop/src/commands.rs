//! What the Svelte side asks of Rust. The account and its rooms go through
//! `sealscreen_cloud::Api`, the same code (and the same saved session and settings)
//! the GPUI app uses.

use sealscreen_cloud::{Api, FriendList, GroupList, LiveRoomHandle, Usage, User, media::Flights, server};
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
    /// Per watched room, its live connection (dropping it closes the socket).
    rooms: Mutex<std::collections::HashMap<String, LiveRoomHandle>>,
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

    pub fn release_rooms(&self) {
        let rooms: Vec<_> = self.rooms.lock().unwrap().drain().collect();
        drop(rooms);
    }

    fn disconnect(&self) {
        self.release_rooms();
        self.screen_ping.clear();
    }

    /// A room joined again gets a new connection; one still open from before is let go.
    pub fn watch(&self, room: &str, live: LiveRoomHandle) {
        let old = self.rooms.lock().unwrap().insert(room.to_string(), live);
        drop(old);
    }

    pub fn unwatch(&self, room: &str) {
        let old = self.rooms.lock().unwrap().remove(room);
        drop(old);
    }

    pub fn signal(&self, room: &str, payload: String) {
        if let Some(live) = self.rooms.lock().unwrap().get(room) {
            live.send(payload);
        }
    }

    pub fn set_fast_poll(&self, _room: &str, _fast: bool) {}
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
    browser_args: Option<&'static str>,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    let (server, servers) = server::listing();
    #[cfg(windows)]
    let browser_args = Some(crate::window::browser_args());
    #[cfg(not(windows))]
    let browser_args = None;
    AppInfo { version: env!("TELINHA_VERSION"), configured: Api::configured(), mobile: crate::window::mobile(), server, servers, browser_args }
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
pub async fn settings_save(settings: serde_json::Value) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = settings_path();
        let _ = fs::create_dir_all(path.parent().unwrap());
        // Written beside it and swapped in, so the file is never left half written.
        let partial = path.with_extension("json.partial");
        fs::write(&partial, serde_json::to_vec(&settings).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        fs::rename(&partial, &path).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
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
    usage: Option<Usage>,
    /// Optional so an older Worker without friends still signs in.
    friends: Option<FriendList>,
    features: Option<server::Features>,
}

fn joined<T>(handle: std::thread::ScopedJoinHandle<'_, T>) -> anyhow::Result<T> {
    handle.join().map_err(|_| anyhow::anyhow!("a consulta da conta falhou"))
}

#[tauri::command]
pub async fn account_load(state: tauri::State<'_, State>) -> Result<Account, String> {
    let api = state.api();
    tauri::async_runtime::spawn_blocking(move || {
        std::thread::scope(|scope| {
            let features = scope.spawn(|| server::features(api.server()));
            let groups = scope.spawn(|| api.groups());
            let friends = scope.spawn(|| api.friends().ok());
            let user = api.me();
            (|| {
                let features = joined(features)??;
                let user = user?;
                let groups = joined(groups)??;
                let friends = joined(friends)?;
                Ok(Account { user, groups, usage: None, friends, features })
            })()
        })
        .map_err(|e: anyhow::Error| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn api_usage(state: tauri::State<'_, State>) -> Result<Usage, String> {
    let api = state.api();
    tauri::async_runtime::spawn_blocking(move || api.usage().map_err(|e| e.to_string())).await.map_err(|e| e.to_string())?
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

struct Look {
    key: String,
    asked: u64,
    bytes: usize,
    picture: Picture,
}

/// The last photos styled, by (file, look): the app's backdrop and Settings → Fundo's
/// preview ask for the same one, which is then made (and held in memory) once. A few more
/// than two stay for a moment, while a slider is dragged.
static PHOTOS: Mutex<Vec<Look>> = Mutex::new(Vec::new());
#[allow(non_upper_case_globals)]
static styling: Flights<Result<Picture, String>> = Flights::new();

fn photo_made(key: &str, asked: u64) -> Option<Picture> {
    let mut kept = PHOTOS.lock().unwrap();
    let look = kept.iter_mut().find(|look| look.key == key)?;
    look.asked = look.asked.max(asked);
    Some(look.picture.clone())
}

pub fn forget_photo(store: &crate::media::Store, file: &str) {
    PHOTOS.lock().unwrap().retain(|look| {
        let gone = look.key.split_once('|').is_some_and(|(name, _)| name == file);
        if gone {
            store.remove_prefix(&look.picture.path);
        }
        !gone
    });
}

fn excess(looks: &mut Vec<Look>, most: usize, budget: usize) -> Vec<Look> {
    looks.sort_by_key(|look| look.asked);
    let mut held: usize = looks.iter().map(|look| look.bytes).sum();
    let mut gone = 0;
    while looks.len() - gone > 1 && (looks.len() - gone > most || held > budget) {
        held -= looks[gone].bytes;
        gone += 1;
    }
    looks.drain(..gone).collect()
}

fn trim_photos(store: &crate::media::Store, most: usize, budget: usize) {
    for look in excess(&mut PHOTOS.lock().unwrap(), most, budget) {
        store.remove_prefix(&look.picture.path);
    }
}

fn keep_photo(store: &Arc<crate::media::Store>, look: Look) {
    #[allow(non_upper_case_globals)]
    static settling: AtomicBool = AtomicBool::new(false);
    PHOTOS.lock().unwrap().push(look);
    trim_photos(store, 6, 256 << 20);
    if !settling.swap(true, Ordering::Relaxed) {
        let store = store.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(10));
            settling.store(false, Ordering::Relaxed);
            trim_photos(&store, 2, 64 << 20);
        });
    }
}

/// The backdrop photo (or animated GIF) `file` styled with `look`, served at a fresh path.
#[tauri::command]
pub async fn backdrop_photo(
    store: tauri::State<'_, std::sync::Arc<crate::media::Store>>,
    file: String,
    look: crate::backdrop::PhotoLook,
) -> Result<Picture, String> {
    let store = store.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (key, asked) = (format!("{file}|{look:?}"), next_id());
        styling.run(&key, || {
            if let Some(picture) = photo_made(&key, asked) {
                return Ok(picture);
            }
            let styled = crate::backdrop::load_photo(&file, look)?;
            let (path, bytes) = (format!("backdrop/{}/photo", next_id()), styled.bytes.len());
            store.put(path.clone(), styled.mime, styled.bytes);
            let picture = Picture {
                path,
                width: styled.size.0,
                height: styled.size.1,
                edges: styled.edges,
                animated: styled.animated,
            };
            keep_photo(&store, Look { key: key.clone(), asked, bytes, picture: picture.clone() });
            Ok(picture)
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[allow(non_upper_case_globals)]
static fades: Mutex<Vec<String>> = Mutex::new(Vec::new());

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
    store.put(path.clone(), "image/png", crate::backdrop::png(&image));
    let mut kept = fades.lock().unwrap();
    kept.push(path.clone());
    while kept.len() > 8 {
        store.remove_prefix(&kept.remove(0));
    }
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
#[tauri::command(async)]
pub fn log(line: String) {
    write_log(&line);
}

pub fn write_log(line: &str) {
    use std::io::Write;
    let path = settings_path().with_file_name("port.log");
    let full = fs::metadata(&path).is_ok_and(|meta| meta.len() > 1024 * 1024);
    if let Ok(mut file) = fs::OpenOptions::new().create(true).write(true).append(!full).truncate(full).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

/// Where a crash leaves its message.
pub fn crash_path() -> PathBuf {
    sealscreen_cloud::data_dir().join("crash.txt")
}

/// `TELINHA_DUMP` (for comparing layouts): what to dump, if anything.
#[tauri::command]
pub fn debug_dump() -> Option<String> {
    std::env::var("TELINHA_DUMP").ok()
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let text = text.split_once("base64,").map_or(text, |(_, data)| data).trim_end_matches('=');
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let input: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    if input.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(input.len() / 4 * 3 + 2);
    for chunk in input.chunks(4) {
        let mut word = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            word |= value(c)? << (18 - 6 * i);
        }
        let bytes = word.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    Some(out)
}

/// The bytes a command was sent as its body: raw where the IPC carries them so (Windows);
/// Android's carries JSON only, where the page sends them as base64 (`{ b64 }` or a bare
/// string), or older pages as an array (or an object keyed by index).
pub fn body_bytes(request: &tauri::ipc::Request<'_>) -> Option<Vec<u8>> {
    use tauri::ipc::InvokeBody;
    let byte = |value: &serde_json::Value| value.as_u64().and_then(|n| u8::try_from(n).ok());
    match request.body() {
        InvokeBody::Raw(bytes) => Some(bytes.clone()),
        InvokeBody::Json(serde_json::Value::String(b64)) => decode_base64(b64),
        InvokeBody::Json(serde_json::Value::Object(map)) if map.contains_key("b64") => {
            map.get("b64").and_then(serde_json::Value::as_str).and_then(decode_base64)
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_looks_asked_for_last_stay_within_the_budget() {
        let left = |sizes: &[(u64, usize)], most: usize, budget: usize| {
            let picture = Picture { path: String::new(), width: 1, height: 1, edges: [0; 4], animated: false };
            let look = |&(asked, bytes): &(u64, usize)| Look { key: String::new(), asked, bytes, picture: picture.clone() };
            let mut looks: Vec<_> = sizes.iter().map(look).collect();
            let gone = excess(&mut looks, most, budget).len();
            assert_eq!(gone + looks.len(), sizes.len());
            looks.iter().map(|look| look.asked).collect::<Vec<_>>()
        };
        assert_eq!(left(&[(5, 1), (1, 1), (4, 1), (2, 1)], 2, 100), [4, 5]);
        assert_eq!(left(&[(1, 60), (2, 50)], 2, 100), [2]);
        assert_eq!(left(&[(1, 10), (2, 500)], 2, 100), [2]);
        assert_eq!(left(&[(1, 10), (2, 20)], 2, 100), [1, 2]);
        assert_eq!(left(&[], 2, 100), [0u64; 0]);
    }

    #[test]
    fn decodes_base64() {
        assert_eq!(decode_base64("").unwrap(), b"");
        assert_eq!(decode_base64("Zg==").unwrap(), b"f");
        assert_eq!(decode_base64("Zm8=").unwrap(), b"fo");
        assert_eq!(decode_base64("Zm9v").unwrap(), b"foo");
        assert_eq!(decode_base64("Zm9vYmFy").unwrap(), b"foobar");
        assert_eq!(decode_base64("data:image/png;base64,/+8A").unwrap(), [0xFF, 0xEF, 0x00]);
        assert!(decode_base64("Zm9v!").is_none());
        assert!(decode_base64("Z").is_none());
    }
}
