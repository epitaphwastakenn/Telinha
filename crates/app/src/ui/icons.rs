//! Vector glyphs from the Windows icon font (Segoe Fluent Icons on Windows 11,
//! Segoe MDL2 Assets on Windows 10), so icons stay crisp at any scale.

use crate::ui::theme::ts;
use gpui::{div, prelude::*};
use std::sync::OnceLock;

fn family() -> &'static str {
    static FAMILY: OnceLock<&'static str> = OnceLock::new();
    FAMILY.get_or_init(|| {
        let fonts = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        if std::path::Path::new(&fonts).join("Fonts\\SegoeIcons.ttf").exists() {
            "Segoe Fluent Icons"
        } else {
            "Segoe MDL2 Assets"
        }
    })
}

pub const ADD: &str = "\u{E710}";
pub const BACK: &str = "\u{E76B}";
pub const FORWARD: &str = "\u{E76C}";
pub const CHECK: &str = "\u{E73E}";
pub const CLOSE: &str = "\u{E711}";
pub const COPY: &str = "\u{E8C8}";
pub const DELETE: &str = "\u{E74D}";
pub const EDIT: &str = "\u{E70F}";
pub const ERROR: &str = "\u{E783}";
pub const EYE: &str = "\u{E890}";
pub const FULLSCREEN: &str = "\u{E740}";
pub const EXIT_FULLSCREEN: &str = "\u{E73F}";
pub const INFO: &str = "\u{E946}";
pub const KEYBOARD: &str = "\u{E765}";
pub const LINK: &str = "\u{E71B}";
pub const LOCK: &str = "\u{E72E}";
pub const STAR: &str = "\u{E734}";
pub const STAR_FILL: &str = "\u{E735}";
pub const BOLT: &str = "\u{E945}";
pub const BELL: &str = "\u{EA8F}";
pub const REPAIR: &str = "\u{E90F}";
pub const KEY: &str = "\u{E8D7}";
pub const MUTE: &str = "\u{E74F}";
pub const PALETTE: &str = "\u{E790}";
pub const PHOTO: &str = "\u{E91B}";
pub const PEOPLE: &str = "\u{E716}";
pub const PERSON: &str = "\u{E77B}";
pub const PIN: &str = "\u{E718}";
pub const UNPIN: &str = "\u{E77A}";
pub const REFRESH: &str = "\u{E72C}";
pub const SEARCH: &str = "\u{E721}";
pub const SETTINGS: &str = "\u{E713}";
pub const SIGN_OUT: &str = "\u{F3B1}";
pub const SCREEN: &str = "\u{E7F4}";
pub const STOP: &str = "\u{E71A}";
pub const SUCCESS: &str = "\u{E930}";
pub const VOLUME: &str = "\u{E767}";
pub const VIDEO: &str = "\u{E714}";
pub const SLIDERS: &str = "\u{E9E9}";
pub const DOWNLOAD: &str = "\u{E896}";
pub const UPLOAD: &str = "\u{E898}";
pub const CLOUD: &str = "\u{E753}";
pub const CHROME_MIN: &str = "\u{E921}";
pub const CHROME_MAX: &str = "\u{E922}";
pub const CHROME_CLOSE: &str = "\u{E8BB}";

/// A single glyph sized in (scaled) points.
pub fn icon(glyph: &'static str, size: f32) -> gpui::Div {
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .font_family(family())
        .text_size(ts(size))
        .line_height(ts(size))
        .child(glyph)
}

/// Line icons from Lucide (ISC license, see `assets/icons/LICENSE.txt`), drawn as
/// SVG masks so any color applies.
pub mod line {
    pub const USERS: &str = "icons/users.svg";
    pub const USER_PLUS: &str = "icons/user-plus.svg";
    pub const USER_MINUS: &str = "icons/user-minus.svg";
    pub const USER_CHECK: &str = "icons/user-check.svg";
    pub const MESSAGE: &str = "icons/message-circle.svg";
    pub const MESSAGE_OFF: &str = "icons/message-circle-off.svg";
    pub const AT: &str = "icons/at-sign.svg";
    pub const SHARE: &str = "icons/monitor-up.svg";
    pub const CHECK: &str = "icons/check.svg";
    pub const X: &str = "icons/x.svg";
    pub const MORE: &str = "icons/ellipsis-vertical.svg";
    pub const PLUS: &str = "icons/plus.svg";
    pub const SEARCH: &str = "icons/search.svg";
    pub const LOCK: &str = "icons/lock.svg";
    pub const LIVE: &str = "icons/radio.svg";
    pub const EYE: &str = "icons/eye.svg";
    pub const INBOX: &str = "icons/inbox.svg";
    pub const STAGE: &str = "icons/tv-minimal.svg";
    pub const CROWN: &str = "icons/crown.svg";
    pub const SMILE: &str = "icons/smile.svg";
    pub const SMILE_PLUS: &str = "icons/smile-plus.svg";
    pub const PENCIL: &str = "icons/pencil.svg";
    pub const TRASH: &str = "icons/trash-2.svg";
    pub const HASH: &str = "icons/hash.svg";
    pub const CLOCK: &str = "icons/clock.svg";
    pub const ARROW_DOWN: &str = "icons/arrow-down.svg";
    pub const PIP: &str = "icons/picture-in-picture-2.svg";
    pub const VOLUME: &str = "icons/volume-2.svg";
    pub const VOLUME_OFF: &str = "icons/volume-x.svg";
    pub const GEAR: &str = "icons/settings.svg";
    pub const SHIELD: &str = "icons/shield.svg";
    pub const COPY: &str = "icons/copy.svg";
    pub const LINK: &str = "icons/link.svg";
    pub const OPEN: &str = "icons/external-link.svg";
    /// Filled, for media controls.
    pub const PLAY: &str = "icons/play.svg";
    pub const PAUSE: &str = "icons/pause.svg";
    pub const DOWNLOAD: &str = "icons/download.svg";
    pub const REPLY: &str = "icons/reply.svg";
    pub const CHEVRON_DOWN: &str = "icons/chevron-down.svg";

    #[cfg(test)]
    pub const ALL: [&str; 39] = [
        USERS, USER_PLUS, USER_MINUS, USER_CHECK, MESSAGE, MESSAGE_OFF, AT, SHARE, CHECK, X, MORE, PLUS, SEARCH,
        LOCK, LIVE, EYE, INBOX, STAGE, CROWN, SMILE, SMILE_PLUS, PENCIL, TRASH, HASH, CLOCK,
        ARROW_DOWN, PIP, VOLUME, VOLUME_OFF, GEAR, SHIELD, COPY, LINK, OPEN, PLAY, PAUSE, DOWNLOAD, REPLY,
        CHEVRON_DOWN,
    ];
}

/// A line icon (`line::*`) sized in scaled points and tinted with `color`.
pub fn line_icon(path: &'static str, size: f32, color: u32) -> gpui::Svg {
    gpui::svg()
        .path(path)
        .size(ts(size))
        .flex_shrink_0()
        .text_color(gpui::rgb(color))
}
