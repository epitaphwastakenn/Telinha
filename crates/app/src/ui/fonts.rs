//! Display-name fonts, picked from typefaces that ship with Windows 10 and 11.

use crate::ui::theme::ts;
use gpui::{div, prelude::*};

/// Typefaces for the whole interface: (label, family; empty for Windows' own).
pub const APP_FONTS: [(&str, &str); 12] = [
    ("Padrão do Windows", ""),
    ("Segoe UI Variable", "Segoe UI Variable Text"),
    ("Bahnschrift", "Bahnschrift"),
    ("Arial", "Arial"),
    ("Verdana", "Verdana"),
    ("Tahoma", "Tahoma"),
    ("Trebuchet", "Trebuchet MS"),
    ("Calibri", "Calibri"),
    ("Candara", "Candara"),
    ("Georgia", "Georgia"),
    ("Comic Sans", "Comic Sans MS"),
    ("Consolas", "Consolas"),
];

/// The family of interface font `index`, when it is not Windows' own.
pub fn app_font(index: u8) -> Option<&'static str> {
    APP_FONTS.get(usize::from(index)).map(|(_, family)| *family).filter(|family| !family.is_empty())
}

/// (id stored on the profile, label, font family, size correction)
pub const NAME_FONTS: [(&str, &str, &str, f32); 11] = [
    ("padrao", "Padrão", "", 1.0),
    ("classica", "Clássica", "Georgia", 1.0),
    ("manuscrita", "Manuscrita", "Segoe Script", 0.9),
    ("caneta", "Caneta", "Ink Free", 1.08),
    ("desenhada", "Desenhada", "Segoe Print", 0.9),
    ("divertida", "Divertida", "Comic Sans MS", 0.98),
    ("moderna", "Moderna", "Bahnschrift", 1.0),
    ("codigo", "Código", "Consolas", 0.98),
    ("impacto", "Impacto", "Impact", 1.02),
    ("elegante", "Elegante", "Gabriola", 1.35),
    ("maquina", "Máquina", "Courier New", 1.0),
];

fn lookup(id: Option<&str>) -> Option<(&'static str, f32)> {
    let id = id?;
    NAME_FONTS
        .iter()
        .find(|(key, ..)| *key == id)
        .filter(|(_, _, family, _)| !family.is_empty())
        .map(|(_, _, family, scale)| (*family, *scale))
}

/// A display name rendered in the user's font at (scaled) `size` points.
pub fn styled_name(text: impl Into<gpui::SharedString>, font: Option<&str>, size: f32) -> gpui::Div {
    let name = div().text_size(ts(size)).child(text.into());
    match lookup(font) {
        Some((family, scale)) => name.font_family(family).text_size(ts(size * scale)),
        None => name,
    }
}
