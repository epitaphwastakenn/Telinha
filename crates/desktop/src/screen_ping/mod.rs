//! Topmost click-through overlay windows that draw multiple concurrent viewer pings AND
//! live laser pointers (with each viewer's circular avatar photo + display name badge and
//! customizable styles/sizes) directly on the screensharer's physical monitor.

#[cfg(windows)]
mod badge;
#[cfg(windows)]
mod canvas;
#[cfg(windows)]
mod commands;
#[cfg(windows)]
mod draw;
#[cfg(windows)]
mod event_loop;
#[cfg(windows)]
mod gif;
#[cfg(windows)]
mod laser;
#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod ping;
#[cfg(windows)]
mod raster;
#[cfg(windows)]
mod reaction;
#[cfg(windows)]
mod requests;
#[cfg(windows)]
mod wake;
#[cfg(not(windows))]
mod stub;

#[cfg(windows)]
pub use overlay::ScreenPingOverlay;
#[cfg(windows)]
pub use requests::{DrawClearRequest, DrawRequest, GifRequest, LaserRequest, PingRequest, ReactionRequest};
#[cfg(not(windows))]
pub use stub::{DrawClearRequest, DrawRequest, GifRequest, LaserRequest, PingRequest, ReactionRequest, ScreenPingOverlay};

impl Default for ScreenPingOverlay {
    fn default() -> Self {
        Self::new()
    }
}
