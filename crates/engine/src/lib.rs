#[cfg(windows)]
pub mod audio;
#[cfg(windows)]
pub mod capture;
#[cfg(windows)]
#[allow(non_upper_case_globals)]
pub mod codec;
pub mod config;
#[cfg(windows)]
#[allow(non_upper_case_globals)]
pub mod gpu;
#[cfg(windows)]
#[allow(non_upper_case_globals)]
pub mod hdr;
#[cfg(windows)]
pub mod layers;
#[cfg(windows)]
#[allow(non_upper_case_globals)]
mod mf;
#[cfg(windows)]
#[allow(non_upper_case_globals)]
pub mod priority;
pub mod realtime;
#[cfg(windows)]
pub mod resize;
#[allow(non_upper_case_globals)]
pub mod sender;

pub fn debug_capture() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SEALSCREEN_DEBUG_CAPTURE").is_some())
}
