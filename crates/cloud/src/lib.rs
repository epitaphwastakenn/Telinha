use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
mod customization;
pub mod embed;
pub mod media;
mod net;
pub mod provision;
pub mod server;
pub mod update;
pub use customization::{Appearance, ThemeColors, ThemeDesign, ThemeGradient, ThemeMode};

/// Where the app keeps its files (settings, backdrops, and on Android the session). On
/// Windows it is `%LOCALAPPDATA%\SealScreen`, shared with the GPUI app; elsewhere the
/// app sets it at startup with `set_data_dir` (Android: Tauri's app data directory).
pub fn data_dir() -> PathBuf {
    if let Some(dir) = DATA_DIR.get() {
        return dir.clone();
    }
    #[cfg(windows)]
    return PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("SealScreen");
    #[cfg(not(windows))]
    std::env::temp_dir().join("SealScreen")
}

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Sets `data_dir`, once, before anything reads it.
pub fn set_data_dir(dir: PathBuf) {
    let _ = DATA_DIR.set(dir);
}

/// The session's secret, in the Windows Credential Manager.
#[cfg(windows)]
mod secret {
    use keyring::Entry;

    fn test_file() -> Option<std::path::PathBuf> {
        std::env::var_os("TELINHA_TEST_SESSION").map(Into::into)
    }

    pub fn load() -> Option<String> {
        if let Some(file) = test_file() {
            return std::fs::read_to_string(file).ok().map(|token| token.trim().to_string()).filter(|token| !token.is_empty());
        }
        let account = super::session_account();
        let saved = Entry::new("SealScreen", &account).ok().and_then(|entry| entry.get_password().ok());
        if saved.is_some() || account == "session" || !super::inherits_session() {
            return saved;
        }
        let old = Entry::new("SealScreen", "session").ok()?;
        let token = old.get_password().ok()?;
        save(&token).ok()?;
        let _ = old.delete_credential();
        Some(token)
    }

    pub fn save(token: &str) -> anyhow::Result<()> {
        if let Some(file) = test_file() {
            return Ok(std::fs::write(file, token)?);
        }
        Ok(Entry::new("SealScreen", &super::session_account())?.set_password(token)?)
    }

    pub fn delete() {
        if let Some(file) = test_file() {
            let _ = std::fs::remove_file(file);
            return;
        }
        if let Ok(entry) = Entry::new("SealScreen", &super::session_account()) {
            let _ = entry.delete_credential();
        }
    }

    fn named_file(account: &str) -> Option<std::path::PathBuf> {
        test_file().map(|file| file.with_extension(account.replace([':', '@', '.'], "-")))
    }

    pub fn load_named(account: &str) -> Option<String> {
        if let Some(file) = named_file(account) {
            return std::fs::read_to_string(file).ok().filter(|value| !value.is_empty());
        }
        Entry::new("SealScreen", account).ok().and_then(|entry| entry.get_password().ok())
    }

    pub fn save_named(account: &str, value: &str) -> anyhow::Result<()> {
        if let Some(file) = named_file(account) {
            return Ok(std::fs::write(file, value)?);
        }
        Ok(Entry::new("SealScreen", account)?.set_password(value)?)
    }
}

/// The session's secret, in a file only the app can read (Android keeps each app's
/// files private).
#[cfg(not(windows))]
mod secret {
    use std::path::PathBuf;

    fn path() -> PathBuf {
        super::data_dir().join(super::session_account().replace([':', '@'], "-"))
    }

    fn read(path: &std::path::Path) -> Option<String> {
        std::fs::read_to_string(path).ok().map(|token| token.trim().to_string()).filter(|token| !token.is_empty())
    }

    pub fn load() -> Option<String> {
        let saved = read(&path());
        if saved.is_some() || super::session_account() == "session" || !super::inherits_session() {
            return saved;
        }
        let old = super::data_dir().join("session");
        let token = read(&old)?;
        save(&token).ok()?;
        let _ = std::fs::remove_file(old);
        Some(token)
    }

    pub fn save(token: &str) -> anyhow::Result<()> {
        let path = path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, token)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    pub fn delete() {
        let _ = std::fs::remove_file(path());
    }

    fn named(account: &str) -> PathBuf {
        super::data_dir().join(account.replace([':', '@'], "-"))
    }

    pub fn load_named(account: &str) -> Option<String> {
        read(&named(account))
    }

    pub fn save_named(account: &str, value: &str) -> anyhow::Result<()> {
        let path = named(account);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, value)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}

fn api_url() -> String {
    server::current().unwrap_or_default()
}

fn session_account() -> String {
    match server::current() {
        Some(url) => format!("session@{}", server::host(&url)),
        None => "session".into(),
    }
}

pub fn deploy_token(server: &str) -> Option<String> {
    secret::load_named(&format!("deploy@{}", server::host(server)))
}

pub fn save_deploy_token(server: &str, token: &str) -> Result<()> {
    secret::save_named(&format!("deploy@{}", server::host(server)), token.trim())
}

fn inherits_session() -> bool {
    server::current().is_some_and(|url| server::is_built_in(&url))
}

pub fn adopt_built_in() {
    if inherits_session() {
        let _ = secret::load();
    }
}

/// The agent every call to the API goes through. ureq's free functions (`ureq::get`…)
/// build a new agent per request, and with it an empty connection pool, so each call
/// paid a fresh TCP + TLS handshake. An agent shares its pool between clones; a few
/// idle connections per host cover the avatar/chat loaders that run side by side.
fn agent() -> ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT
        .get_or_init(|| net::builder().max_idle_connections_per_host(4).build())
        .clone()
}

/// TLS settings for the live sockets, built once: tungstenite's own `connect` re-reads
/// and parses the whole system root store for every socket. Kept only on success, so a
/// failed read is retried by the next connection like before.
fn tls_config() -> std::io::Result<Arc<rustls::ClientConfig>> {
    static CONFIG: Mutex<Option<Arc<rustls::ClientConfig>>> = Mutex::new(None);
    // Held while loading, so sockets that start together wait for one load.
    let mut slot = CONFIG.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(config) = &*slot {
        return Ok(config.clone());
    }
    #[cfg(windows)]
    let roots = {
        let certs = rustls_native_certs::load_native_certs().certs;
        if certs.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no native root CA certificates found",
            ));
        }
        let mut roots = rustls::RootCertStore::empty();
        roots.add_parsable_certificates(certs);
        roots
    };
    // Android has no root store a native library can read: the roots come with the app.
    #[cfg(not(windows))]
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let config = Arc::new(
        rustls::ClientConfig::builder().with_root_certificates(roots).with_no_client_auth(),
    );
    *slot = Some(config.clone());
    Ok(config)
}

type LiveSocket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

fn live_runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("telinha-live")
            .enable_io()
            .enable_time()
            .build()
            .expect("live runtime")
    })
}

async fn connect_tcp(host: &str, port: u16) -> Result<tokio::net::TcpStream> {
    let addrs = net::ordered(tokio::net::lookup_host((host, port)).await?);
    let mut failure = anyhow!("endereço sem IP");
    for addr in addrs {
        match tokio::time::timeout(std::time::Duration::from_secs(6), tokio::net::TcpStream::connect(addr)).await {
            Ok(Ok(stream)) => return Ok(stream),
            Ok(Err(error)) => failure = anyhow!(error),
            Err(_) => failure = anyhow!("tempo esgotado ao conectar"),
        }
    }
    Err(failure)
}

async fn open_live_socket(url: &str, token: &str, resume: bool) -> Result<LiveSocket> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut request = url.into_client_request()?;
    request.headers_mut().insert(tungstenite::http::header::AUTHORIZATION, format!("Bearer {token}").parse()?);
    if resume {
        request.headers_mut().insert("x-resume", "1".parse()?);
    }
    let uri = request.uri();
    let tls = uri.scheme_str() == Some("wss");
    let host = uri.host().context("endereço sem host")?.trim_matches(['[', ']']).to_string();
    let port = uri.port_u16().unwrap_or(if tls { 443 } else { 80 });
    let stream = connect_tcp(&host, port).await?;
    stream.set_nodelay(true)?;
    let connector = if tls {
        tokio_tungstenite::Connector::Rustls(tokio::task::spawn_blocking(tls_config).await??)
    } else {
        tokio_tungstenite::Connector::Plain
    };
    let (socket, _) = tokio_tungstenite::client_async_tls_with_config(request, stream, None, Some(connector))
        .await
        .map_err(|error| anyhow!("{error}"))?;
    Ok(socket)
}

async fn stopped(stop: &mut tokio::sync::watch::Receiver<bool>) {
    loop {
        if *stop.borrow_and_update() {
            return;
        }
        if stop.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

async fn close_live_socket(socket: &mut LiveSocket) {
    use futures_util::StreamExt;
    let handshake = async {
        if socket.close(None).await.is_ok() {
            while let Some(Ok(_)) = socket.next().await {}
        }
    };
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), handshake).await;
}

async fn live_task(
    url: String,
    token: String,
    mut outbound: tokio::sync::mpsc::Receiver<String>,
    mut stop: tokio::sync::watch::Receiver<bool>,
    on_event: impl Fn(Result<RoomEvent, String>) -> bool + Send + Sync + 'static,
) {
    use futures_util::{SinkExt, StreamExt};
    use std::time::Duration;
    use tokio_tungstenite::tungstenite::Message;
    let mut resume = false;
    let mut failures: u32 = 0;
    let mut outbound_open = true;
    loop {
        let connected = tokio::select! {
            biased;
            _ = stopped(&mut stop) => return,
            result = tokio::time::timeout(Duration::from_secs(20), open_live_socket(&url, &token, resume)) => {
                result.map_err(|_| anyhow!("tempo esgotado")).and_then(|result| result)
            }
        };
        match connected {
            Ok(mut socket) => {
                while outbound.try_recv().is_ok() {}
                resume = true;
                failures = 0;
                let period = Duration::from_secs(15);
                let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
                ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                loop {
                    tokio::select! {
                        biased;
                        _ = stopped(&mut stop) => {
                            close_live_socket(&mut socket).await;
                            return;
                        }
                        payload = outbound.recv(), if outbound_open => match payload {
                            Some(payload) => {
                                if socket.send(Message::text(payload)).await.is_err() {
                                    break;
                                }
                            }
                            None => outbound_open = false,
                        },
                        message = socket.next() => match message {
                            Some(Ok(Message::Text(text))) => {
                                if text == "pong" {
                                    continue;
                                }
                                if let Ok(event) = serde_json::from_str(&text) {
                                    if !on_event(Ok(event)) {
                                        close_live_socket(&mut socket).await;
                                        return;
                                    }
                                }
                            }
                            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                            Some(Ok(_)) => {}
                        },
                        _ = ping.tick() => {
                            if socket.send(Message::text("ping")).await.is_err() {
                                break;
                            }
                        }
                    }
                }
            }
            Err(_) => failures += 1,
        }
        if !on_event(Ok(RoomEvent { kind: "live.reconnecting".into(), ..Default::default() })) {
            return;
        }
        let delay = Duration::from_secs(3u64.saturating_mul(1 + failures as u64).min(60));
        tokio::select! {
            biased;
            _ = stopped(&mut stop) => return,
            _ = tokio::time::sleep(delay) => {}
        }
    }
}

/// A room's live connection, run as a task on one shared runtime thread. Dropping it
/// (or `stop`) closes the socket at once; `detach` lets it run until its callback
/// returns `false`.
pub struct LiveRoomHandle {
    outbound: tokio::sync::mpsc::Sender<String>,
    stop: Option<tokio::sync::watch::Sender<bool>>,
}

impl LiveRoomHandle {
    pub fn send(&self, payload: String) -> bool {
        self.outbound.try_send(payload).is_ok()
    }

    pub fn stop(&self) {
        if let Some(stop) = &self.stop {
            stop.send_replace(true);
        }
    }

    pub fn detach(mut self) {
        self.stop = None;
    }
}

impl Drop for LiveRoomHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct User {
    pub id: String,
    pub username: String,
    pub display_name: String,
    #[serde(default)]
    pub avatar_version: i64,
    #[serde(default)]
    pub name_color: Option<u32>,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub decoration: Option<String>,
    /// Animated background behind the name in lists and on the user card.
    #[serde(default)]
    pub nameplate: Option<String>,
    /// Profile theme: colors and ambient art of the user card.
    #[serde(default)]
    pub profile_theme: Option<String>,
    #[serde(default)]
    pub name_font: Option<String>,
    #[serde(default)]
    pub avatar_animated: u8,
    #[serde(default)]
    pub banner_version: i64,
    #[serde(default)]
    pub banner_color: Option<u32>,
    #[serde(default)]
    pub banner_animated: u8,
}

/// Body of `PATCH /v1/me`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProfileUpdate {
    pub display_name: String,
    pub name_color: Option<u32>,
    pub bio: String,
    pub decoration: Option<String>,
    pub nameplate: Option<String>,
    pub profile_theme: Option<String>,
    pub name_font: Option<String>,
    pub banner_color: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Session {
    pub token: String,
    pub user: User,
    pub recovery_code: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct RecoveryCode {
    recovery_code: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GroupSummary {
    pub id: String,
    pub name: String,
    pub role: String,
    #[serde(default)]
    pub icon_version: i64,
}

/// A group you share with a friend.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct MutualGroup {
    pub id: String,
    pub name: String,
}

/// Someone on your friends list; `dm_id` is the private two-person room you share.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Friend {
    pub user: User,
    #[serde(default)]
    pub dm_id: Option<String>,
    #[serde(default)]
    pub since: i64,
    #[serde(default)]
    pub mutual_groups: Vec<MutualGroup>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct FriendRequest {
    pub user: User,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct FriendList {
    pub friends: Vec<Friend>,
    pub incoming: Vec<FriendRequest>,
    pub outgoing: Vec<FriendRequest>,
}

/// Answer to a friend request: `pending`, or `accepted` when they had already asked you.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FriendAdded {
    pub status: String,
    #[serde(default)]
    pub user: Option<User>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PendingInvite {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GroupList {
    pub groups: Vec<GroupSummary>,
    pub invites: Vec<PendingInvite>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Member {
    pub id: String,
    pub username: String,
    pub display_name: String,
    #[serde(default)]
    pub avatar_version: i64,
    #[serde(default)]
    pub name_color: Option<u32>,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub decoration: Option<String>,
    /// Animated background behind the name in lists and on the user card.
    #[serde(default)]
    pub nameplate: Option<String>,
    /// Profile theme: colors and ambient art of the user card.
    #[serde(default)]
    pub profile_theme: Option<String>,
    #[serde(default)]
    pub name_font: Option<String>,
    #[serde(default)]
    pub avatar_animated: u8,
    #[serde(default)]
    pub banner_version: i64,
    #[serde(default)]
    pub banner_color: Option<u32>,
    #[serde(default)]
    pub banner_animated: u8,
    pub role: String,
    /// Custom roles (ids from `Group::roles`); the built-in Admin is `role`.
    #[serde(default)]
    pub roles: Vec<String>,
}

/// A group's text channel (its own chat) or stream channel (its own stage).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Channel {
    pub id: String,
    /// `text` or `stream`.
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub position: i64,
    /// Only the owner, admins and `roles` may talk (send messages / share the screen).
    #[serde(default)]
    pub restricted: bool,
    #[serde(default)]
    pub roles: Vec<String>,
}

impl Channel {
    pub fn is_stream(&self) -> bool {
        self.kind == "stream"
    }
}

/// A role created by the group, on top of the built-in Admin.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Role {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color: Option<u32>,
    #[serde(default)]
    pub position: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub owner_id: String,
    #[serde(default)]
    pub icon_version: i64,
    /// `group`, or `dm` for a private conversation between two friends.
    #[serde(default = "group_kind")]
    pub kind: String,
    pub members: Vec<Member>,
    /// Empty in a private conversation (and from Workers before channels existed).
    #[serde(default)]
    pub channels: Vec<Channel>,
    #[serde(default)]
    pub roles: Vec<Role>,
}

fn group_kind() -> String {
    "group".into()
}

impl Group {
    pub fn is_dm(&self) -> bool {
        self.kind == "dm"
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Usage {
    pub month: String,
    pub reserved_bytes: u64,
    /// What the chat pictures keep in storage.
    #[serde(default)]
    pub images_bytes: u64,
    #[serde(default)]
    pub images_count: u64,
    /// Storage the pictures may take before the oldest are deleted.
    #[serde(default)]
    pub images_cap: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct InviteAccepted {
    pub group_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RealtimeSession {
    pub session_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SessionDescription {
    pub sdp: String,
    #[serde(rename = "type")]
    pub kind: String,
}

fn deserialize_opt_string<'de, D>(deserializer: D) -> std::result::Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        Some(serde_json::Value::String(s)) => Ok(Some(s)),
        Some(serde_json::Value::Number(n)) => Ok(Some(n.to_string())),
        Some(serde_json::Value::Bool(b)) => Ok(Some(b.to_string())),
        _ => Ok(None),
    }
}

fn deserialize_tracks_vec<'de, D>(
    deserializer: D,
) -> std::result::Result<Vec<RealtimeTrack>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt = Option::<Vec<RealtimeTrack>>::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct RealtimeTrack {
    #[serde(default, deserialize_with = "deserialize_opt_string")]
    pub mid: Option<String>,
    #[serde(
        default,
        rename = "trackName",
        deserialize_with = "deserialize_opt_string"
    )]
    pub track_name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_opt_string")]
    pub kind: Option<String>,
    #[serde(
        default,
        rename = "errorCode",
        deserialize_with = "deserialize_opt_string"
    )]
    pub error_code: Option<String>,
    #[serde(
        default,
        rename = "errorDescription",
        deserialize_with = "deserialize_opt_string"
    )]
    pub error_description: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RealtimeAnswer {
    #[serde(default)]
    pub session_description: Option<SessionDescription>,
    #[serde(default, deserialize_with = "deserialize_tracks_vec")]
    pub tracks: Vec<RealtimeTrack>,
    #[serde(
        default,
        rename = "subscription_id",
        deserialize_with = "deserialize_opt_string"
    )]
    pub subscription_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct StreamInfo {
    pub user_id: String,
    pub display_name: String,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub video_track: String,
    #[serde(default)]
    pub audio_track: Option<String>,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub fps: u32,
    #[serde(default)]
    pub bitrate_kbps: u32,
    /// Stream channel it is live in (none in a private conversation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
}

/// A GIF attached to a chat message.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ChatGif {
    pub url: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub title: String,
    /// The Worker's signature, so the GIF can be favorited and sent again (missing
    /// from Workers older than GIF favorites).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sig: String,
}

impl ChatGif {
    /// The GIF as a picker entry, for favorites; None without a signature.
    pub fn gif_result(&self) -> Option<GifResult> {
        (!self.sig.is_empty()).then(|| GifResult {
            id: self.url.clone(),
            title: self.title.clone(),
            url: self.url.clone(),
            width: self.width,
            height: self.height,
            preview: self.url.clone(),
            preview_width: self.width,
            preview_height: self.height,
            sig: self.sig.clone(),
        })
    }
}

/// A GIF from the picker (Klipy through the Worker), signed so it can be sent.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct GifResult {
    pub id: String,
    #[serde(default)]
    pub title: String,
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub preview: String,
    pub preview_width: u32,
    pub preview_height: u32,
    pub sig: String,
}

impl GifResult {
    pub fn chat_gif(&self) -> ChatGif {
        ChatGif {
            url: self.url.clone(),
            width: self.width,
            height: self.height,
            title: self.title.clone(),
            sig: self.sig.clone(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GifPage {
    pub gifs: Vec<GifResult>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Reaction {
    pub emoji: String,
    pub users: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChatMessage {
    pub id: String,
    pub author_id: String,
    /// Profile at the time it was read (also for people who left the group).
    #[serde(default)]
    pub author: Option<User>,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub gif: Option<ChatGif>,
    pub created_at: i64,
    #[serde(default)]
    pub edited_at: Option<i64>,
    #[serde(default)]
    pub reactions: Vec<Reaction>,
    /// Echo of the sender's nonce, to replace its pending copy.
    #[serde(default)]
    pub nonce: Option<String>,
    /// The message this one answers, kept even after that one is deleted.
    #[serde(default)]
    pub reply_to: Option<String>,
    /// Whether the reply pings the author of the message it answers.
    #[serde(default = "default_true")]
    pub reply_ping: bool,
    /// The answered message as it was read, for the preview above the reply (None once
    /// it is deleted).
    #[serde(default)]
    pub reply: Option<ReplyPreview>,
    /// A picture sent with it.
    #[serde(default)]
    pub image: Option<ChatImage>,
}

/// A picture sent in chat. The full picture and a small preview of it are fetched with
/// `Api::chat_image`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ChatImage {
    pub id: String,
    pub width: u32,
    pub height: u32,
    /// Bytes the picture and its preview take in storage.
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub animated: bool,
    /// Among the newest pictures of its group (or private conversation): those show by
    /// themselves, older ones wait to be asked for.
    #[serde(default = "default_true")]
    pub recent: bool,
    /// Deleted to keep the pictures of everyone under the storage cap (the oldest go).
    #[serde(default)]
    pub removed: bool,
}

/// A picture ready to send: compressed, with its preview.
pub struct ImageUpload {
    pub image: Vec<u8>,
    pub preview: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

fn default_true() -> bool {
    true
}

/// The start of a message that was replied to.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ReplyPreview {
    pub author_id: String,
    #[serde(default)]
    pub author: Option<User>,
    #[serde(default)]
    pub content: String,
    /// It has a GIF.
    #[serde(default)]
    pub gif: bool,
    /// It has a picture.
    #[serde(default)]
    pub image: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MessagePage {
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub has_more: bool,
    /// Messages stored in this chat, and how many it keeps before the oldest go.
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub limit: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
pub struct RoomEvent {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub online: Vec<String>,
    #[serde(default)]
    pub streams: Vec<StreamInfo>,
    #[serde(default)]
    pub stream: Option<StreamInfo>,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    /// Stage ping or laser pointer coordinates (0.0..=1.0 within the stream's frame).
    #[serde(default)]
    pub x: Option<f32>,
    #[serde(default)]
    pub y: Option<f32>,
    #[serde(default)]
    pub color: Option<u32>,
    #[serde(default)]
    pub style: Option<u8>,
    #[serde(default)]
    pub pts: Vec<(f32, f32)>,
    /// Persistent stage drawing (`stage.draw` / `stage.draw.clear`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_all: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draw_locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed: Vec<String>,
    /// Floating live reaction emoji (`stage.react`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gif: Option<ChatGif>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutout: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f32>,
    #[serde(default)]
    pub viewers: std::collections::HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watching: Option<std::collections::HashMap<String, Vec<String>>>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub avatar_version: i64,
    #[serde(default)]
    pub name_color: Option<u32>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub decoration: Option<String>,
    /// Animated background behind the name in lists and on the user card.
    #[serde(default)]
    pub nameplate: Option<String>,
    /// Profile theme: colors and ambient art of the user card.
    #[serde(default)]
    pub profile_theme: Option<String>,
    #[serde(default)]
    pub name_font: Option<String>,
    #[serde(default)]
    pub avatar_animated: u8,
    #[serde(default)]
    pub banner_version: i64,
    #[serde(default)]
    pub banner_color: Option<u32>,
    #[serde(default)]
    pub banner_animated: u8,
    /// Group rename or icon change (`group.updated`).
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub icon_version: i64,
    /// Chat: `message.created` / `message.updated`.
    #[serde(default)]
    pub message: Option<ChatMessage>,
    /// Chat: `message.deleted` / `reactions.updated`.
    #[serde(default)]
    pub message_id: Option<String>,
    #[serde(default)]
    pub reactions: Option<Vec<Reaction>>,
    /// Chat: oldest messages deleted to stay under the limit.
    #[serde(default)]
    pub trimmed: Vec<String>,
    /// Chat: messages now stored in the room.
    #[serde(default)]
    pub total: Option<u32>,
    /// Chat events of a group: the text channel they belong to.
    #[serde(default)]
    pub channel_id: Option<String>,
    /// `channels.updated` / `roles.updated`: the whole new list.
    #[serde(default)]
    pub channels: Option<Vec<Channel>>,
    #[serde(default)]
    pub roles: Option<Vec<Role>>,
    #[serde(default)]
    pub member_roles: Option<std::collections::HashMap<String, Vec<String>>>,
}

/// API path of a chat: `room` is a private conversation (`group`) or a group's text
/// channel (`group/channel`).
fn chat_path(room: &str) -> String {
    match room.split_once('/') {
        Some((group, channel)) => format!("/v1/groups/{group}/channels/{channel}"),
        None => format!("/v1/groups/{room}"),
    }
}

#[derive(Clone)]
pub struct Api {
    base: String,
    token: Option<String>,
}

impl Api {
    pub fn configured() -> bool {
        !api_url().is_empty()
    }
    pub fn has_session(&self) -> bool {
        self.token.is_some()
    }

    pub fn server(&self) -> &str {
        &self.base
    }

    pub fn load() -> Self {
        let token = secret::load();
        Self {
            base: api_url().trim_end_matches('/').into(),
            token,
        }
    }

    pub fn save_session(&mut self, session: &Session) -> Result<()> {
        secret::save(&session.token)?;
        self.token = Some(session.token.clone());
        Ok(())
    }

    pub fn adopt_session(&mut self, session: &Session) {
        self.token = Some(session.token.clone());
    }

    pub fn clear_session(&mut self) {
        secret::delete();
        self.token = None;
    }

    pub fn login(&mut self, username: &str, password: &str) -> Result<Session> {
        let session = self.post(
            "/v1/auth/login",
            &serde_json::json!({ "username": username, "password": password }),
        )?;
        self.save_session(&session)?;
        Ok(session)
    }

    pub fn recover(&self, username: &str, code: &str, password: &str) -> Result<String> {
        Ok(self
            .post::<_, RecoveryCode>(
                "/v1/auth/recover",
                &serde_json::json!({
                    "username": username, "recovery_code": code, "password": password,
                }),
            )?
            .recovery_code)
    }

    pub fn renew_recovery_code(&self, password: &str) -> Result<String> {
        Ok(self
            .post::<_, RecoveryCode>(
                "/v1/me/recovery-code",
                &serde_json::json!({ "password": password }),
            )?
            .recovery_code)
    }

    pub fn bootstrap(
        &mut self,
        bootstrap_token: &str,
        username: &str,
        display_name: &str,
        password: &str,
    ) -> Result<Session> {
        let session = self.post(
            "/v1/auth/bootstrap",
            &serde_json::json!({
                "bootstrap_token": bootstrap_token, "username": username,
                "display_name": display_name, "password": password
            }),
        )?;
        self.save_session(&session)?;
        Ok(session)
    }

    pub fn register(
        &mut self,
        invite_code: &str,
        username: &str,
        display_name: &str,
        password: &str,
    ) -> Result<Session> {
        let session = self.post(
            "/v1/auth/register",
            &serde_json::json!({
                "invite_code": invite_code, "username": username,
                "display_name": display_name, "password": password
            }),
        )?;
        self.save_session(&session)?;
        Ok(session)
    }

    pub fn me(&self) -> Result<User> {
        #[derive(Deserialize)]
        struct Me {
            user: User,
        }
        Ok(self.get::<Me>("/v1/me")?.user)
    }

    pub fn groups(&self) -> Result<GroupList> {
        self.get("/v1/groups")
    }
    pub fn group(&self, id: &str) -> Result<Group> {
        self.get(&format!("/v1/groups/{id}"))
    }
    pub fn usage(&self) -> Result<Usage> {
        self.get("/v1/usage")
    }

    pub fn friends(&self) -> Result<FriendList> {
        self.get("/v1/friends")
    }

    /// Sends a friend request to `username` (with or without the leading @).
    pub fn add_friend(&self, username: &str) -> Result<FriendAdded> {
        self.post("/v1/friends", &serde_json::json!({ "username": username }))
    }

    pub fn accept_friend(&self, user_id: &str) -> Result<()> {
        let _: serde_json::Value = self.post(
            &format!("/v1/friends/{user_id}/accept"),
            &serde_json::json!({}),
        )?;
        Ok(())
    }

    /// Declines, cancels or ends a friendship (which also closes the private room).
    pub fn remove_friend(&self, user_id: &str) -> Result<()> {
        self.empty(agent().delete(&format!("{}/v1/friends/{user_id}", self.base)))
    }

    /// Newest chat messages of a room (see `chat_path`), or the page before `before` (time, id).
    pub fn messages(&self, room: &str, before: Option<(i64, &str)>) -> Result<MessagePage> {
        let mut request = agent().get(&format!("{}{}/messages", self.base, chat_path(room)));
        if let Some((time, id)) = before {
            request = request
                .query("before", &time.to_string())
                .query("before_id", id);
        }
        self.send(request)
    }

    /// Sends a message; `reply` names the message it answers and whether its author is
    /// pinged.
    pub fn send_message(
        &self,
        room: &str,
        content: &str,
        gif: Option<&GifResult>,
        nonce: &str,
        reply: Option<(&str, bool)>,
    ) -> Result<ChatMessage> {
        #[derive(Deserialize)]
        struct Sent {
            message: ChatMessage,
        }
        let mut body = serde_json::json!({ "content": content, "gif": gif, "nonce": nonce });
        if let Some((id, ping)) = reply {
            body["reply_to"] = id.into();
            body["reply_ping"] = ping.into();
        }
        Ok(self
            .post::<_, Sent>(&format!("{}/messages", chat_path(room)), &body)?
            .message)
    }

    /// Sends a message with a picture, as a form: the fields, the picture and its preview.
    pub fn send_image_message(
        &self,
        room: &str,
        content: &str,
        nonce: &str,
        reply: Option<(&str, bool)>,
        upload: &ImageUpload,
    ) -> Result<ChatMessage> {
        #[derive(Deserialize)]
        struct Sent {
            message: ChatMessage,
        }
        let mut payload = serde_json::json!({
            "content": content, "nonce": nonce, "width": upload.width, "height": upload.height,
        });
        if let Some((id, ping)) = reply {
            payload["reply_to"] = id.into();
            payload["reply_ping"] = ping.into();
        }
        let boundary = format!("telinha-{}-{}", nonce, upload.image.len());
        let mut body = Vec::with_capacity(upload.image.len() + upload.preview.len() + 1024);
        let mut part = |name: &str, file: Option<&str>, bytes: &[u8]| {
            body.extend_from_slice(format!("--{boundary}
Content-Disposition: form-data; name=\"{name}\"").as_bytes());
            if let Some(file) = file {
                body.extend_from_slice(format!("; filename=\"{file}\"
Content-Type: application/octet-stream").as_bytes());
            }
            body.extend_from_slice(b"

");
            body.extend_from_slice(bytes);
            body.extend_from_slice(b"
");
        };
        part("payload", None, payload.to_string().as_bytes());
        part("image", Some("imagem"), &upload.image);
        part("preview", Some("previa"), &upload.preview);
        body.extend_from_slice(format!("--{boundary}--
").as_bytes());
        let mut request = agent().post(&format!("{}{}/messages", self.base, chat_path(room)))
            .set("Content-Type", &format!("multipart/form-data; boundary={boundary}"));
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        Ok(parse::<Sent>(request.send_bytes(&body))?.message)
    }

    /// A picture of a chat (`preview`: its small version), at most `max_bytes`.
    pub fn chat_image(&self, room: &str, id: &str, preview: bool, max_bytes: u64) -> Result<Vec<u8>> {
        let mut request = agent().get(&format!("{}{}/images/{id}", self.base, chat_path(room)));
        if preview {
            request = request.query("preview", "1");
        }
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let response = request.call()?;
        let mut bytes = Vec::new();
        response.into_reader().take(max_bytes + 1).read_to_end(&mut bytes)?;
        anyhow::ensure!(bytes.len() as u64 <= max_bytes, "imagem grande demais");
        Ok(bytes)
    }

    pub fn edit_message(&self, room: &str, id: &str, content: &str) -> Result<()> {
        let _: serde_json::Value = self.patch(
            &format!("{}/messages/{id}", chat_path(room)),
            &serde_json::json!({ "content": content }),
        )?;
        Ok(())
    }

    pub fn delete_message(&self, room: &str, id: &str) -> Result<()> {
        self.empty(agent().delete(&format!("{}{}/messages/{id}", self.base, chat_path(room))))
    }

    pub fn react(&self, room: &str, id: &str, emoji: &str, add: bool) -> Result<()> {
        let _: serde_json::Value = self.post(
            &format!("{}/messages/{id}/reactions", chat_path(room)),
            &serde_json::json!({ "emoji": emoji, "add": add }),
        )?;
        Ok(())
    }

    /// Tells the room you are typing (shown for a few seconds).
    pub fn typing(&self, room: &str) -> Result<()> {
        self.empty(agent().post(&format!("{}{}/typing", self.base, chat_path(room))))
    }

    /// Creates a text or stream channel (owner and admins).
    pub fn create_channel(
        &self,
        group_id: &str,
        kind: &str,
        name: &str,
        restricted: bool,
        roles: &[String],
    ) -> Result<Channel> {
        #[derive(Deserialize)]
        struct Created {
            channel: Channel,
        }
        Ok(self
            .post::<_, Created>(
                &format!("/v1/groups/{group_id}/channels"),
                &serde_json::json!({ "kind": kind, "name": name, "restricted": restricted, "roles": roles }),
            )?
            .channel)
    }

    /// Renames a channel and sets who may talk in it.
    pub fn update_channel(
        &self,
        group_id: &str,
        channel_id: &str,
        name: &str,
        restricted: bool,
        roles: &[String],
    ) -> Result<()> {
        let _: serde_json::Value = self.patch(
            &format!("/v1/groups/{group_id}/channels/{channel_id}"),
            &serde_json::json!({ "name": name, "restricted": restricted, "roles": roles }),
        )?;
        Ok(())
    }

    /// Deletes a channel and, for a text channel, its messages.
    pub fn delete_channel(&self, group_id: &str, channel_id: &str) -> Result<()> {
        self.empty(agent().delete(&format!(
            "{}/v1/groups/{group_id}/channels/{channel_id}",
            self.base
        )))
    }

    pub fn create_role(&self, group_id: &str, name: &str, color: Option<u32>) -> Result<()> {
        let _: serde_json::Value = self.post(
            &format!("/v1/groups/{group_id}/roles"),
            &serde_json::json!({ "name": name, "color": color }),
        )?;
        Ok(())
    }

    pub fn update_role(&self, group_id: &str, role_id: &str, name: &str, color: Option<u32>) -> Result<()> {
        let _: serde_json::Value = self.patch(
            &format!("/v1/groups/{group_id}/roles/{role_id}"),
            &serde_json::json!({ "name": name, "color": color }),
        )?;
        Ok(())
    }

    pub fn delete_role(&self, group_id: &str, role_id: &str) -> Result<()> {
        self.empty(agent().delete(&format!("{}/v1/groups/{group_id}/roles/{role_id}", self.base)))
    }

    /// Replaces the custom roles of a member.
    pub fn set_member_roles(&self, group_id: &str, user_id: &str, roles: &[String]) -> Result<()> {
        let _: serde_json::Value = self.put(
            &format!("/v1/groups/{group_id}/members/{user_id}/roles"),
            &serde_json::json!({ "roles": roles }),
        )?;
        Ok(())
    }

    /// Trending GIFs when `query` is empty, search results otherwise.
    pub fn gifs(&self, query: &str, page: u32) -> Result<GifPage> {
        self.send(
            agent().get(&format!("{}/v1/gifs", self.base))
                .query("q", query)
                .query("page", &page.to_string()),
        )
    }

    pub fn create_group(&self, name: &str) -> Result<GroupSummary> {
        self.post("/v1/groups", &serde_json::json!({ "name": name }))
    }

    pub fn invite_code(&self, group_id: &str, max_uses: u8) -> Result<String> {
        #[derive(Deserialize)]
        struct Invite {
            code: String,
        }
        Ok(self
            .post::<_, Invite>(
                &format!("/v1/groups/{group_id}/invites"),
                &serde_json::json!({ "max_uses": max_uses }),
            )?
            .code)
    }

    pub fn update_member(&self, group_id: &str, user_id: &str, role: &str) -> Result<()> {
        let _: serde_json::Value = self.patch(
            &format!("/v1/groups/{group_id}/members/{user_id}"),
            &serde_json::json!({ "role": role }),
        )?;
        Ok(())
    }

    pub fn accept_invite(&self, code: &str) -> Result<InviteAccepted> {
        self.post(
            &format!("/v1/invites/{code}/accept"),
            &serde_json::json!({}),
        )
    }

    pub fn appearance(&self) -> Result<Option<Appearance>> {
        #[derive(Deserialize)]
        struct Saved {
            appearance: Option<Appearance>,
        }
        Ok(self.get::<Saved>("/v1/me/appearance")?.appearance)
    }

    pub fn save_appearance(&self, appearance: &Appearance) -> Result<()> {
        appearance.validate()?;
        let _: serde_json::Value = self.patch("/v1/me/appearance", appearance)?;
        Ok(())
    }

    pub fn update_profile(&self, profile: &ProfileUpdate) -> Result<User> {
        #[derive(Deserialize)]
        struct Me {
            user: User,
        }
        Ok(self.patch::<_, Me>("/v1/me", profile)?.user)
    }

    /// Uploads the profile banner (PNG or GIF).
    pub fn update_banner(&self, image: &[u8]) -> Result<User> {
        #[derive(Deserialize)]
        struct Me {
            user: User,
        }
        let mut request = agent().put(&format!("{}/v1/me/banner", self.base))
            .set("content-type", "application/octet-stream");
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        Ok(parse::<Me>(request.send_bytes(image))?.user)
    }

    pub fn remove_banner(&self) -> Result<()> {
        self.empty(agent().delete(&format!("{}/v1/me/banner", self.base)))
    }

    pub fn banner(&self, user_id: &str, version: i64) -> Result<Vec<u8>> {
        let mut request = agent().get(&format!("{}/v1/banners/{user_id}/{version}", self.base));
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let mut bytes = Vec::new();
        request.call()?.into_reader().read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    pub fn rename_group(&self, group_id: &str, name: &str) -> Result<()> {
        let _: serde_json::Value = self.patch(
            &format!("/v1/groups/{group_id}"),
            &serde_json::json!({ "name": name }),
        )?;
        Ok(())
    }

    pub fn update_group_icon(&self, group_id: &str, png: &[u8]) -> Result<()> {
        let mut request = agent().put(&format!("{}/v1/groups/{group_id}/icon", self.base))
            .set("content-type", "image/png");
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        parse::<serde_json::Value>(request.send_bytes(png))?;
        Ok(())
    }

    pub fn group_icon(&self, group_id: &str, version: i64) -> Result<Vec<u8>> {
        let mut request = agent().get(&format!("{}/v1/groups/{group_id}/icon/{version}", self.base));
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let mut bytes = Vec::new();
        request.call()?.into_reader().read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// Kicks `user_id` out of the group (owner, or admin removing a member).
    pub fn remove_member(&self, group_id: &str, user_id: &str) -> Result<()> {
        self.empty(agent().delete(&format!(
            "{}/v1/groups/{group_id}/members/{user_id}",
            self.base
        )))
    }

    pub fn delete_group(&self, group_id: &str) -> Result<()> {
        self.empty(agent().delete(&format!("{}/v1/groups/{group_id}", self.base)))
    }

    pub fn update_avatar(&self, png: &[u8]) -> Result<User> {
        #[derive(Deserialize)]
        struct Me {
            user: User,
        }
        let mut request =
            agent().put(&format!("{}/v1/me/avatar", self.base)).set("content-type", "image/png");
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        Ok(parse::<Me>(request.send_bytes(png))?.user)
    }

    pub fn avatar(&self, user_id: &str, version: i64) -> Result<Vec<u8>> {
        let mut request = agent().get(&format!("{}/v1/avatars/{user_id}/{version}", self.base));
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let response = request.call()?;
        let mut bytes = Vec::new();
        response.into_reader().read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    pub fn logout(&mut self) -> Result<()> {
        self.empty(agent().post(&format!("{}/v1/auth/logout", self.base)))?;
        self.clear_session();
        Ok(())
    }

    pub fn realtime_session(&self, group_id: &str) -> Result<RealtimeSession> {
        self.post(
            &format!("/v1/groups/{group_id}/realtime/session"),
            &serde_json::json!({}),
        )
    }

    pub fn publish(
        &self,
        group_id: &str,
        session_id: &str,
        description: SessionDescription,
        tracks: &[serde_json::Value],
        width: u32,
        height: u32,
        fps: u32,
        bitrate_kbps: u32,
    ) -> Result<RealtimeAnswer> {
        self.post(
            &format!("/v1/groups/{group_id}/realtime/publish"),
            &serde_json::json!({
                "session_id": session_id, "session_description": description, "tracks": tracks,
                "width": width, "height": height, "fps": fps, "bitrate_kbps": bitrate_kbps,
                "defer_activation": true
            }),
        )
    }

    pub fn activate_publisher(&self, group_id: &str, stream: &StreamInfo) -> Result<()> {
        let _: serde_json::Value =
            self.post(&format!("/v1/groups/{group_id}/realtime/activate"), stream)?;
        Ok(())
    }

    /// Tells the room that this viewer decoded the first frame of `publisher_id`.
    pub fn stream_ready(&self, group_id: &str, publisher_id: &str) -> Result<()> {
        let mut request = agent().post(&format!(
            "{}/v1/groups/{group_id}/realtime/ready",
            self.base
        ));
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        request.send_json(serde_json::json!({ "publisher_id": publisher_id }))?;
        Ok(())
    }

    pub fn subscribe(
        &self,
        group_id: &str,
        session_id: &str,
        publisher_id: &str,
    ) -> Result<RealtimeAnswer> {
        self.post(
            &format!("/v1/groups/{group_id}/realtime/subscribe"),
            &serde_json::json!({
                "session_id": session_id,
                "publisher_id": publisher_id,
            }),
        )
    }

    pub fn subscribe_audio(
        &self,
        group_id: &str,
        session_id: &str,
        publisher_id: &str,
    ) -> Result<RealtimeAnswer> {
        self.post(
            &format!("/v1/groups/{group_id}/realtime/subscribe/audio"),
            &serde_json::json!({
                "session_id": session_id,
                "publisher_id": publisher_id,
            }),
        )
    }

    pub fn renegotiate(
        &self,
        group_id: &str,
        session_id: &str,
        description: SessionDescription,
    ) -> Result<serde_json::Value> {
        self.put(
            &format!("/v1/groups/{group_id}/realtime/renegotiate"),
            &serde_json::json!({ "session_id": session_id, "session_description": description }),
        )
    }

    pub fn close_publisher(
        &self,
        group_id: &str,
        session_id: &str,
        mids: &[String],
    ) -> Result<serde_json::Value> {
        self.send_json(agent().request("DELETE", &format!("{}/v1/groups/{group_id}/realtime/sessions/{session_id}/tracks", self.base)),
            &serde_json::json!({ "tracks": mids.iter().map(|mid| serde_json::json!({ "mid": mid })).collect::<Vec<_>>(), "publishing": true }))
    }

    pub fn close_subscriber(
        &self,
        group_id: &str,
        session_id: &str,
        mids: &[String],
        subscription_id: &str,
        publisher_id: &str,
    ) -> Result<serde_json::Value> {
        self.send_json(agent().request("DELETE", &format!("{}/v1/groups/{group_id}/realtime/sessions/{session_id}/tracks", self.base)),
            &serde_json::json!({ "tracks": mids.iter().map(|mid| serde_json::json!({ "mid": mid })).collect::<Vec<_>>(), "subscription_id": subscription_id, "publisher_id": publisher_id }))
    }

    /// Like `close_subscriber`, for pausing video nobody is looking at: the room is not
    /// told you stopped watching (your audio keeps playing).
    pub fn pause_subscriber(
        &self,
        group_id: &str,
        session_id: &str,
        mids: &[String],
        subscription_id: &str,
        publisher_id: &str,
    ) -> Result<serde_json::Value> {
        self.send_json(agent().request("DELETE", &format!("{}/v1/groups/{group_id}/realtime/sessions/{session_id}/tracks", self.base)),
            &serde_json::json!({ "tracks": mids.iter().map(|mid| serde_json::json!({ "mid": mid })).collect::<Vec<_>>(), "subscription_id": subscription_id, "publisher_id": publisher_id, "paused": true }))
    }

    pub fn live_events(&self, group_id: &str) -> Result<crossbeam_channel::Receiver<Result<RoomEvent, String>>> {
        let (tx, rx) = crossbeam_channel::unbounded();
        self.spawn_live_room(group_id, move |event| tx.send(event).is_ok())?.detach();
        Ok(rx)
    }

    /// The live connection as channels (the GPUI app): events in, payloads out. The
    /// connection ends when the receiver is dropped; the flag is kept for the old
    /// signature and does nothing, sends go out as soon as they are queued.
    pub fn live_room(
        &self,
        group_id: &str,
    ) -> Result<(
        crossbeam_channel::Receiver<Result<RoomEvent, String>>,
        crossbeam_channel::Sender<String>,
        Arc<std::sync::atomic::AtomicBool>,
    )> {
        let (tx, rx) = crossbeam_channel::unbounded();
        let handle = self.spawn_live_room(group_id, move |event| tx.send(event).is_ok())?;
        let (out_tx, out_rx) = crossbeam_channel::bounded::<String>(64);
        std::thread::spawn(move || {
            while let Ok(payload) = out_rx.recv() {
                handle.send(payload);
            }
            handle.detach();
        });
        Ok((rx, out_tx, Arc::new(std::sync::atomic::AtomicBool::new(false))))
    }

    /// Opens the live connection of `group_id` on the shared live runtime: every event
    /// goes to `on_event` (returning `false` ends the connection), reconnecting with
    /// `x-resume` when it drops.
    pub fn spawn_live_room(
        &self,
        group_id: &str,
        on_event: impl Fn(Result<RoomEvent, String>) -> bool + Send + Sync + 'static,
    ) -> Result<LiveRoomHandle> {
        let token = self.token.clone().context("sessão ausente")?;
        let url = format!("{}/v1/groups/{group_id}/live", self.base)
            .replacen("https://", "wss://", 1)
            .replacen("http://", "ws://", 1);
        let (outbound, outbound_rx) = tokio::sync::mpsc::channel(256);
        let (stop, stop_rx) = tokio::sync::watch::channel(false);
        live_runtime().spawn(live_task(url, token, outbound_rx, stop_rx, on_event));
        Ok(LiveRoomHandle { outbound, stop: Some(stop) })
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.send(agent().get(&format!("{}{}", self.base, path)))
    }

    fn post<B: Serialize, T: DeserializeOwned>(&self, path: &str, value: &B) -> Result<T> {
        let request = agent().post(&format!("{}{}", self.base, path));
        self.send_json(request, value)
    }

    fn patch<B: Serialize, T: DeserializeOwned>(&self, path: &str, value: &B) -> Result<T> {
        self.send_json(
            agent().request("PATCH", &format!("{}{}", self.base, path)),
            value,
        )
    }

    fn put<B: Serialize, T: DeserializeOwned>(&self, path: &str, value: &B) -> Result<T> {
        self.send_json(agent().put(&format!("{}{}", self.base, path)), value)
    }

    fn empty(&self, mut request: ureq::Request) -> Result<()> {
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        match request.call() {
            Ok(response) => {
                // A connection only goes back to the pool once its body is read to the end.
                let _ = std::io::copy(&mut response.into_reader().take(64 * 1024), &mut std::io::sink());
                Ok(())
            }
            Err(ureq::Error::Status(status, response)) => {
                let text = response.into_string().unwrap_or_default();
                let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                let msg = value
                    .get("error")
                    .or_else(|| value.get("errorDescription"))
                    .or_else(|| value.get("message"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("falha na Cloudflare");
                Err(anyhow!("{msg} (HTTP {status})"))
            }
            Err(error) => Err(error.into()),
        }
    }

    fn send<T: DeserializeOwned>(&self, mut request: ureq::Request) -> Result<T> {
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        parse(request.call())
    }

    fn send_json<B: Serialize, T: DeserializeOwned>(
        &self,
        mut request: ureq::Request,
        value: &B,
    ) -> Result<T> {
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        parse(request.send_json(value))
    }
}

fn parse<T: DeserializeOwned>(response: Result<ureq::Response, ureq::Error>) -> Result<T> {
    match response {
        Ok(response) => {
            let status = response.status();
            let text = response
                .into_string()
                .context("falha ao ler resposta da Cloudflare")?;
            serde_json::from_str(&text).with_context(|| {
                format!("resposta inválida da Cloudflare (status {status}): {text}")
            })
        }
        Err(ureq::Error::Status(status, response)) => {
            let text = response.into_string().unwrap_or_default();
            let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            let msg = value
                .get("error")
                .or_else(|| value.get("errorDescription"))
                .or_else(|| value.get("message"))
                .and_then(|v| v.as_str())
                .unwrap_or("falha na Cloudflare");
            Err(anyhow!("{msg} (HTTP {status})"))
        }
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_room_sends_receives_resumes_and_stops() {
        use futures_util::{SinkExt, StreamExt};
        use std::time::Duration;
        use tokio_tungstenite::tungstenite::{Message, handshake::server::{Request, Response}};
        let listener = live_runtime().block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (seen_tx, seen) = std::sync::mpsc::channel::<String>();
        live_runtime().spawn(async move {
            for round in 0..2 {
                let (stream, _) = listener.accept().await.unwrap();
                let header = seen_tx.clone();
                let mut socket = tokio_tungstenite::accept_hdr_async(stream, move |request: &Request, response: Response| {
                    let resume = request.headers().get("x-resume").is_some();
                    let _ = header.send(format!("resume={resume}"));
                    Ok(response)
                })
                .await
                .unwrap();
                if round == 0 {
                    socket.send(Message::text(r#"{"type":"member.online","user_id":"u1"}"#)).await.unwrap();
                    let Some(Ok(Message::Text(text))) = socket.next().await else { panic!() };
                    let _ = seen_tx.send(text.to_string());
                    socket.close(None).await.unwrap();
                } else {
                    socket.send(Message::text(r#"{"type":"member.offline","user_id":"u1"}"#)).await.unwrap();
                    while let Some(Ok(message)) = socket.next().await {
                        if message.is_close() {
                            let _ = seen_tx.send("closed".into());
                            break;
                        }
                    }
                }
            }
        });
        let api = Api { base: format!("http://127.0.0.1:{port}"), token: Some("t".into()) };
        let (event_tx, events) = std::sync::mpsc::channel::<String>();
        let handle = api
            .spawn_live_room("g", move |event| {
                let _ = event_tx.send(event.map(|event| event.kind).unwrap_or_default());
                true
            })
            .unwrap();
        let wait = Duration::from_secs(10);
        assert_eq!(seen.recv_timeout(wait).unwrap(), "resume=false");
        assert_eq!(events.recv_timeout(wait).unwrap(), "member.online");
        assert!(handle.send("hello".into()));
        assert_eq!(seen.recv_timeout(wait).unwrap(), "hello");
        assert_eq!(events.recv_timeout(wait).unwrap(), "live.reconnecting");
        assert_eq!(seen.recv_timeout(wait).unwrap(), "resume=true");
        assert_eq!(events.recv_timeout(wait).unwrap(), "member.offline");
        drop(handle);
        assert_eq!(seen.recv_timeout(wait).unwrap(), "closed");
    }

    #[test]
    fn chat_paths_name_the_channel() {
        assert_eq!(chat_path("dm-1"), "/v1/groups/dm-1");
        assert_eq!(chat_path("g-1/c-2"), "/v1/groups/g-1/channels/c-2");
    }

    #[test]
    fn groups_from_older_workers_have_no_channels() {
        let group: Group = serde_json::from_str(
            r#"{"id":"g","name":"Filmes","owner_id":"u","members":[{"id":"u","username":"ana","display_name":"Ana","role":"owner"}]}"#,
        )
        .unwrap();
        assert!(group.channels.is_empty() && group.roles.is_empty() && group.members[0].roles.is_empty());
        let stream: StreamInfo = serde_json::from_str(r#"{"user_id":"u","display_name":"Ana"}"#).unwrap();
        assert_eq!(stream.channel_id, None);
        // Streams without a channel are sent as before.
        assert!(!serde_json::to_string(&stream).unwrap().contains("channel_id"));
    }

    #[test]
    fn room_events_preserve_stage_drawings() {
        let draw: RoomEvent = serde_json::from_str(
            r#"{"type":"stage.draw","user_id":"u1","target":"u2","stroke_id":"s-1","pts":[[0.25,0.5],[0.3,0.6]],"color":16730990,"width":2,"done":true}"#,
        )
        .unwrap();
        assert_eq!(draw.kind, "stage.draw");
        assert_eq!(draw.stroke_id.as_deref(), Some("s-1"));
        assert_eq!(draw.width, Some(2));
        assert_eq!(draw.done, Some(true));
        assert_eq!(draw.pts.len(), 2);

        let clear: RoomEvent = serde_json::from_str(
            r#"{"type":"stage.draw.clear","user_id":"u2","target":"u2","clear_all":true}"#,
        )
        .unwrap();
        assert_eq!(clear.kind, "stage.draw.clear");
        assert_eq!(clear.clear_all, Some(true));
    }
    /// Against a local Worker: `TELINHA_TEST_API` (its address), `TELINHA_TEST_TOKEN` (a
    /// session there) and `TELINHA_TEST_ROOM` (a group it belongs to). Never touches the
    /// session saved on this computer.
    #[test]
    #[ignore = "needs a local Worker"]
    fn sends_and_reads_a_picture() {
        let var = |name: &str| std::env::var(name).unwrap();
        let api = Api { base: var("TELINHA_TEST_API"), token: Some(var("TELINHA_TEST_TOKEN")) };
        let room = var("TELINHA_TEST_ROOM");
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
        jpeg.extend(std::iter::repeat_n(7u8, 5000));
        let png = vec![137, 80, 78, 71, 13, 10, 26, 10, 1, 2, 3];
        let upload = ImageUpload { image: jpeg.clone(), preview: png.clone(), width: 1920, height: 1080 };
        let sent = api.send_image_message(&room, "olha \"isso\"", "n-1", None, &upload).unwrap();
        assert_eq!(sent.content, "olha \"isso\"");
        assert_eq!(sent.nonce.as_deref(), Some("n-1"));
        let image = sent.image.unwrap();
        assert_eq!((image.width, image.height, image.bytes, image.recent), (1920, 1080, 5015, true));
        assert_eq!(api.chat_image(&room, &image.id, false, 10_000).unwrap(), jpeg);
        assert_eq!(api.chat_image(&room, &image.id, true, 10_000).unwrap(), png);
        assert!(api.chat_image(&room, &image.id, false, 100).is_err());
        let page = api.messages(&room, None).unwrap();
        assert_eq!(page.messages.last().unwrap().image.as_ref().unwrap().id, image.id);
    }
}
