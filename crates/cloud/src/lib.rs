use std::path::PathBuf;
use std::sync::OnceLock;
mod api;
mod customization;
pub mod embed;
mod guard;
mod http;
mod live;
pub mod alerts;
pub mod media;
mod net;
pub mod provision;
mod secret;
pub mod server;
mod types;
pub mod update;
pub use api::Api;
pub use customization::{Appearance, ThemeColors, ThemeDesign, ThemeGradient, ThemeMode};
pub use live::{LiveRoomHandle, poke_passive};
pub use secret::{adopt_built_in, deploy_token, save_deploy_token};
pub use types::*;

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
