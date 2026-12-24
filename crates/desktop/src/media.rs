//! Pictures served to the web view under `telinha://` (on Windows,
//! `http://telinha.localhost/`): ones Rust made (the styled backdrop, its fade and
//! vignette) and ones fetched from the Worker with the session (avatars, banners, group
//! icons), kept in memory (up to a budget) and on disk once fetched.

use sealscreen_cloud::{Api, media::Flights};
use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};
use tauri::http::{Response, StatusCode};

const MAX_RAM_BYTES: usize = 32 * 1024 * 1024;
#[cfg(mobile)]
const MAX_DISK_BYTES: u64 = 64 * 1024 * 1024;
#[cfg(not(mobile))]
const MAX_DISK_BYTES: u64 = 256 * 1024 * 1024;

type Picture = (&'static str, Arc<Vec<u8>>);

struct Entry {
    mime: &'static str,
    bytes: Arc<Vec<u8>>,
    stamp: u64,
}

#[derive(Default)]
struct Files {
    entries: HashMap<String, Entry>,
    remote: usize,
    clock: u64,
}

impl Files {
    fn remove_where(&mut self, doomed: impl Fn(&str) -> bool) {
        let mut freed = 0;
        self.entries.retain(|path, entry| {
            let gone = doomed(path);
            if gone && is_remote(path) {
                freed += entry.bytes.len();
            }
            !gone
        });
        self.remote -= freed;
    }

    fn evict(&mut self, keep: &str) {
        while self.remote > MAX_RAM_BYTES {
            let oldest = self
                .entries
                .iter()
                .filter(|(path, _)| path.as_str() != keep && is_remote(path))
                .min_by_key(|(_, entry)| entry.stamp)
                .map(|(path, _)| path.clone());
            let Some(oldest) = oldest else { break };
            if let Some(entry) = self.entries.remove(&oldest) {
                self.remote -= entry.bytes.len();
            }
        }
    }
}

/// Pictures by path. Those fetched from the Worker take up to `MAX_RAM_BYTES`: past it the
/// least recently served go (they come back from the disk cache); the ones Rust made
/// stay until replaced.
#[derive(Default)]
pub struct Store {
    files: Mutex<Files>,
    fetching: Flights<Result<Option<Picture>, String>>,
}

impl Store {
    pub fn put(&self, path: String, mime: &'static str, bytes: Vec<u8>) {
        self.put_shared(path, mime, Arc::new(bytes));
    }

    fn put_shared(&self, path: String, mime: &'static str, bytes: Arc<Vec<u8>>) {
        let mut files = self.files.lock().unwrap();
        files.clock += 1;
        let stamp = files.clock;
        let size = if is_remote(&path) { bytes.len() } else { 0 };
        files.remote += size;
        if let Some(old) = files.entries.insert(path.clone(), Entry { mime, bytes, stamp }).filter(|_| size > 0) {
            files.remote -= old.bytes.len();
        }
        files.evict(&path);
    }

    pub fn remove_prefix(&self, prefix: &str) {
        self.files.lock().unwrap().remove_where(|path| path.starts_with(prefix));
    }

    /// Keeps the pictures `keep` says yes to.
    pub fn retain(&self, keep: impl Fn(&str) -> bool) {
        self.files.lock().unwrap().remove_where(|path| !keep(path));
    }

    pub fn get(&self, path: &str) -> Option<Picture> {
        let mut files = self.files.lock().unwrap();
        files.clock += 1;
        let stamp = files.clock;
        let entry = files.entries.get_mut(path)?;
        entry.stamp = stamp;
        Some((entry.mime, entry.bytes.clone()))
    }
}

/// Paths fetched from the Worker: immutable (the version or id is in the path), so they
/// can be dropped from memory and kept on disk.
fn is_remote(path: &str) -> bool {
    ["avatar/", "banner/", "icon/", "chat/"].iter().any(|prefix| path.starts_with(prefix))
}

fn disk_dir() -> PathBuf {
    sealscreen_cloud::data_dir().join("media_cache")
}

/// The cache file of `path`: letters, digits and `-` as they are, any other byte as
/// `_` and its hex, so two paths never share a file.
fn disk_file(path: &str) -> PathBuf {
    let mut name = String::with_capacity(path.len() * 2);
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || byte == b'-' {
            name.push(byte as char);
        } else {
            name.push_str(&format!("_{byte:02x}"));
        }
    }
    disk_dir().join(name)
}

fn disk_read(path: &str) -> Option<Vec<u8>> {
    let file = disk_file(path);
    let mut handle = fs::File::open(&file).ok()?;
    let meta = handle.metadata().ok()?;
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    handle.read_to_end(&mut bytes).ok().filter(|&length| length > 0)?;
    let day = Duration::from_secs(24 * 60 * 60);
    let stale = meta.modified().ok().and_then(|at| at.elapsed().ok()).is_some_and(|age| age > day);
    if stale && let Ok(handle) = fs::OpenOptions::new().write(true).open(&file) {
        let _ = handle.set_modified(SystemTime::now());
    }
    Some(bytes)
}

fn disk_write(path: &str, bytes: &[u8]) {
    let file = disk_file(path);
    let _ = fs::create_dir_all(disk_dir());
    let partial = file.with_extension("partial");
    if fs::write(&partial, bytes).is_ok() && fs::rename(&partial, &file).is_err() {
        let _ = fs::remove_file(&partial);
    }
}

/// Trims the disk cache to `MAX_DISK_BYTES`, the least recently served (to the day) first.
pub fn trim_disk_cache() {
    let Ok(entries) = fs::read_dir(disk_dir()) else { return };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok().filter(|meta| meta.is_file())?;
            Some((meta.modified().ok()?, meta.len(), entry.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    files.sort();
    for (_, size, path) in files {
        if total <= MAX_DISK_BYTES {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
}

/// The type of a picture, from its first bytes.
pub fn sniff(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if bytes.len() > 12 && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "application/octet-stream"
    }
}

fn respond(status: StatusCode, mime: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    let cache = if status == StatusCode::OK { "max-age=31536000, immutable" } else { "no-store" };
    Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .header("Access-Control-Allow-Origin", "*")
        .header("Access-Control-Allow-Headers", "range")
        .header("Accept-Ranges", "bytes")
        .header("Cache-Control", cache)
        .body(body)
        .unwrap()
}

fn requested(range: &str, length: usize) -> Option<(usize, usize)> {
    let (first, last) = range.trim().strip_prefix("bytes=")?.split_once('-')?;
    let first = first.trim().parse().ok().filter(|&first: &usize| first < length)?;
    let last = if last.trim().is_empty() { length - 1 } else { last.trim().parse().ok()? };
    (last >= first).then_some((first, last.min(length - 1)))
}

fn deliver(mime: &str, bytes: &[u8], range: Option<&str>) -> Response<Vec<u8>> {
    let Some((first, last)) = range.and_then(|range| requested(range, bytes.len())) else {
        return respond(StatusCode::OK, mime, bytes.to_vec());
    };
    let mut response = respond(StatusCode::PARTIAL_CONTENT, mime, bytes[first..=last].to_vec());
    let span = format!("bytes {first}-{last}/{}", bytes.len());
    response.headers_mut().insert("Content-Range", span.parse().unwrap());
    response
}

/// Answers a request for `path` ("avatar/<user>/<version>", "banner/…", "icon/…", or
/// something put in the store), whole or the one `range` of bytes asked for.
pub fn serve(store: &Store, api: Api, path: &str, range: Option<&str>) -> Response<Vec<u8>> {
    let path = path.trim_start_matches('/');
    if let Some((mime, bytes)) = store.get(path) {
        return deliver(mime, &bytes, range);
    }
    if !is_remote(path) {
        return respond(StatusCode::NOT_FOUND, "text/plain", Vec::new());
    }
    match store.fetching.run(path, || store.get(path).map_or_else(|| fetch(store, &api, path), |found| Ok(Some(found)))) {
        Ok(Some((mime, bytes))) => deliver(mime, &bytes, range),
        Ok(None) => respond(StatusCode::NOT_FOUND, "text/plain", Vec::new()),
        Err(error) => respond(StatusCode::BAD_GATEWAY, "text/plain", error.into_bytes()),
    }
}

fn fetch(store: &Store, api: &Api, path: &str) -> Result<Option<Picture>, String> {
    let keep = |bytes: Vec<u8>| {
        let (mime, bytes) = (sniff(&bytes), Arc::new(bytes));
        store.put_shared(path.to_string(), mime, bytes.clone());
        Some((mime, bytes))
    };
    if let Some(bytes) = disk_read(path) {
        return Ok(keep(bytes));
    }
    let parts: Vec<&str> = path.split('/').collect();
    let fetched = match parts.as_slice() {
        ["chat", room, id, size] => {
            // A chat picture: the room is percent-encoded (it holds a `/`).
            let (room, id) = (decode(room), decode(id));
            (id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))
                .then(|| api.chat_image(&room, &id, *size == "p", 40_000_000))
        }
        ["avatar", user, version] => version.parse().ok().map(|v| api.avatar(user, v)),
        ["banner", user, version] => version.parse().ok().map(|v| api.banner(user, v)),
        ["icon", group, version] => version.parse().ok().map(|v| api.group_icon(group, v)),
        _ => None,
    };
    let Some(fetched) = fetched else { return Ok(None) };
    let bytes = fetched.map_err(|error| error.to_string())?;
    disk_write(path, &bytes);
    Ok(keep(bytes))
}

/// `text` with its `%XX` escapes decoded (what `encodeURIComponent` made of it).
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |i: usize| bytes.get(i).and_then(|b| (*b as char).to_digit(16));
        match (bytes[at], hex(at + 1), hex(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                at += 3;
            }
            (byte, ..) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_of_a_picture_is_served_alone() {
        let bytes: Vec<u8> = (0..100).collect();
        let served = |range: Option<&str>| {
            let answer = deliver("image/gif", &bytes, range);
            let span = answer.headers().get("Content-Range").map(|span| span.to_str().unwrap().to_string());
            (answer.status().as_u16(), span, answer.into_body())
        };
        assert_eq!(served(Some("bytes=0-9")), (206, Some("bytes 0-9/100".into()), bytes[..10].to_vec()));
        assert_eq!(served(Some("bytes=90-4095")), (206, Some("bytes 90-99/100".into()), bytes[90..].to_vec()));
        assert_eq!(served(Some("bytes=40-")), (206, Some("bytes 40-99/100".into()), bytes[40..].to_vec()));
        for whole in [None, Some("bytes=-5"), Some("bytes=100-"), Some("bytes=9-3"), Some("bytes=0-1,4-5"), Some("x")] {
            assert_eq!(served(whole), (200, None, bytes.clone()), "{whole:?}");
        }
    }

    #[test]
    fn pictures_made_here_do_not_push_fetched_ones_out() {
        let store = Store::default();
        store.put("avatar/ana/1".into(), "image/png", vec![1; 1000]);
        store.put("backdrop/1/photo".into(), "image/png", vec![2; MAX_RAM_BYTES + 1]);
        assert!(store.get("avatar/ana/1").is_some() && store.get("backdrop/1/photo").is_some());
        store.put("avatar/bia/1".into(), "image/png", vec![3; MAX_RAM_BYTES - 1500]);
        assert!(store.get("avatar/ana/1").is_some());
        store.put("banner/bia/1".into(), "image/gif", vec![4; 1000]);
        assert!(store.get("avatar/bia/1").is_none());
        assert!(store.get("avatar/ana/1").is_some() && store.get("banner/bia/1").is_some());
        assert!(store.get("backdrop/1/photo").is_some());
        store.put("avatar/ana/1".into(), "image/png", vec![5; 10]);
        assert_eq!(store.files.lock().unwrap().remote, 1010);
        store.remove_prefix("avatar/");
        store.remove_prefix("backdrop/");
        assert_eq!(store.files.lock().unwrap().remote, 1000);
    }
}
