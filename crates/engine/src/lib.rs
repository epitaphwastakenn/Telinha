#[cfg(windows)]
pub mod audio;
#[cfg(windows)]
pub mod capture;
#[cfg(windows)]
pub mod codec;
pub mod config;
#[cfg(windows)]
pub mod gpu;
#[cfg(windows)]
#[allow(non_upper_case_globals)]
pub mod hdr;
#[cfg(windows)]
pub mod layers;
#[cfg(windows)]
pub mod media;
/// What watched streams sound through: WASAPI on Windows, AAudio on Android.
#[cfg(windows)]
pub mod playback;
#[cfg(not(windows))]
#[path = "playback_android.rs"]
pub mod playback;
pub mod realtime;
#[cfg(windows)]
pub mod resize;

pub fn debug_capture() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SEALSCREEN_DEBUG_CAPTURE").is_some())
}
