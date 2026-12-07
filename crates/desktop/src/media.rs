//! Pictures served to the web view under `telinha://` (on Windows,
//! `http://telinha.localhost/`): ones Rust made (the styled backdrop, its fade and
//! vignette) and ones fetched from the Worker with the session (avatars, banners, group
//! icons), kept in memory once fetched.

use sealscreen_cloud::Api;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tauri::http::{Response, StatusCode};

#[derive(Default)]
pub struct Store {
    files: Mutex<HashMap<String, (&'static str, Arc<Vec<u8>>)>>,
}

impl Store {
    pub fn put(&self, path: String, mime: &'static str, bytes: Vec<u8>) {
        self.files.lock().unwrap().insert(path, (mime, Arc::new(bytes)));
    }

    pub fn remove_prefix(&self, prefix: &str) {
        self.files.lock().unwrap().retain(|path, _| !path.starts_with(prefix));
    }

    /// Keeps the pictures `keep` says yes to.
    pub fn retain(&self, keep: impl Fn(&str) -> bool) {
        self.files.lock().unwrap().retain(|path, _| keep(path));
    }

    pub fn get(&self, path: &str) -> Option<(&'static str, Arc<Vec<u8>>)> {
        self.files.lock().unwrap().get(path).cloned()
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
    Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .header("Access-Control-Allow-Origin", "*")
        .header("Cache-Control", "max-age=31536000, immutable")
        .body(body)
        .unwrap()
}

/// Answers a request for `path` ("avatar/<user>/<version>", "banner/…", "icon/…", or
/// something put in the store).
pub fn serve(store: &Store, api: Api, path: &str) -> Response<Vec<u8>> {
    let path = path.trim_start_matches('/');
    if let Some((mime, bytes)) = store.get(path) {
        return respond(StatusCode::OK, mime, bytes.to_vec());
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
    match fetched {
        Some(Ok(bytes)) => {
            let mime = sniff(&bytes);
            store.put(path.to_string(), mime, bytes.clone());
            respond(StatusCode::OK, mime, bytes)
        }
        Some(Err(error)) => respond(StatusCode::BAD_GATEWAY, "text/plain", error.to_string().into_bytes()),
        None => respond(StatusCode::NOT_FOUND, "text/plain", Vec::new()),
    }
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
