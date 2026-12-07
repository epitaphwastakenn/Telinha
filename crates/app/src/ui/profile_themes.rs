//! Profile themes: a look for the whole user card (its colors, an ambient animation
//! behind the content and a scene in the banner) that comes with a matching nameplate
//! and avatar border.

use crate::ui::art::{Pen, grad};
use crate::ui::theme::{Palette, mix};
use gpui::{div, prelude::*, px};

pub struct ProfileTheme {
    pub id: &'static str,
    pub name: &'static str,
    /// Nameplate and avatar border that match the theme.
    pub nameplate: &'static str,
    pub decoration: &'static str,
    /// Card gradient, top to bottom.
    pub top: u32,
    pub bottom: u32,
    /// Outline, glow and highlights.
    pub accent: u32,
}

const fn theme(
    id: &'static str,
    name: &'static str,
    decoration: &'static str,
    top: u32,
    bottom: u32,
    accent: u32,
) -> ProfileTheme {
    ProfileTheme { id, name, nameplate: id, decoration, top, bottom, accent }
}

pub const THEMES: [ProfileTheme; 18] = [
    theme("galaxia", "Galáxia", "galaxia", 0x1B1545, 0x3B0764, 0xC4B5FD),
    theme("aurora", "Aurora", "aurora", 0x06302E, 0x1A1646, 0x5EEAD4),
    theme("por-do-sol", "Pôr do sol", "por-do-sol", 0x3A0B3F, 0x6B2410, 0xFDBA74),
    theme("brasas", "Brasas", "fogo", 0x220707, 0x4A1206, 0xFB923C),
    theme("oceano", "Oceano", "oceano", 0x06304A, 0x0B1B3D, 0x7DD3FC),
    theme("sakura", "Sakura", "sakura", 0x3E1433, 0x5A1840, 0xF9A8D4),
    theme("neon", "Neon", "neon", 0x160A2E, 0x2E0B4A, 0xF0ABFC),
    theme("vagalumes", "Vagalumes", "vagalumes", 0x062516, 0x0B1F12, 0xBEF264),
    theme("ouro", "Ouro", "ouro", 0x1C1712, 0x42210B, 0xFCD34D),
    theme("coracoes", "Corações", "coracoes", 0x3D0A1F, 0x64102F, 0xFDA4AF),
    theme("neve", "Neve", "neve", 0x0D2A48, 0x1C3A5E, 0xBAE6FD),
    theme("tempestade", "Tempestade", "tempestade", 0x0F172A, 0x1E2740, 0xA5B4FC),
    theme("arcade", "Arcade", "arcade", 0x0A0F26, 0x1C1650, 0x22D3EE),
    theme("arco-iris", "Arco-íris", "arco-iris", 0x1F1646, 0x0E2E48, 0xF9A8D4),
    theme("eclipse", "Eclipse", "eclipse", 0x15120E, 0x221807, 0xFBBF24),
    theme("gatinho", "Gatinho", "gatinho", 0x2A1845, 0x4A2159, 0xF0ABFC),
    theme("hacker", "Hacker", "hacker", 0x061A10, 0x0B1510, 0x4ADE80),
    theme("astrolabio", "Astrolábio", "astrolabio", 0x13193B, 0x221545, 0x67E8F9),
];

/// The theme saved as `id`, when this version knows it.
pub fn find(id: Option<&str>) -> Option<&'static ProfileTheme> {
    let id = id?;
    THEMES.iter().find(|theme| theme.id == id)
}

impl ProfileTheme {
    /// Colors used inside a themed card: the theme's dark surfaces with light text,
    /// whatever the viewer's own theme is.
    pub fn palette(&self, p: Palette) -> Palette {
        let text = 0xF8FAFC;
        let elevated = mix(self.top, self.accent, 0.16);
        Palette {
            base: mix(self.bottom, 0x000000, 0.35),
            panel: self.top,
            elevated,
            text,
            muted: mix(mix(text, self.accent, 0.3), self.top, 0.3),
            accent: self.accent,
            border: mix(self.top, self.accent, 0.4),
            glass_elevated: (elevated << 8) | 0xB8,
            glass_border: (self.accent << 8) | 0x50,
            ..p
        }
    }

    /// Card color at `f` (0..1) of its height.
    pub fn at(&self, f: f32) -> u32 {
        mix(self.top, self.bottom, f)
    }

    /// Animated layer behind a themed card's content (`radius` rounds its corners).
    pub fn ambience(&'static self, radius: f32, t: f32) -> gpui::Div {
        div().absolute().inset_0().overflow_hidden().child(
            gpui::canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    if let Some(t) = crate::ui::anim::art_frame(window, cx, bounds, t) {
                        self.paint_ambience(&mut Pen::new(window, bounds), radius, t);
                    }
                },
            )
            .size_full(),
        )
    }

    /// The banner when the profile has none of its own: the nameplate scene over the
    /// theme's colors, `height` tall with top corners of `radius`.
    pub fn banner(&'static self, height: f32, radius: f32, t: f32) -> gpui::Div {
        let (top, accent) = (self.top, self.accent);
        div()
            .relative()
            .h(px(height))
            .w_full()
            .rounded_t(px(radius))
            .overflow_hidden()
            .bg(gpui::Background::from(grad(160., mix(accent, top, 0.6), 1., top, 1.)))
            .child(
                gpui::canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        let Some(t) = crate::ui::anim::art_frame(window, cx, bounds, t) else {
                            return;
                        };
                        let mut pen = Pen::new(window, bounds).flat_bottom();
                        crate::ui::nameplates::paint(self.nameplate, &mut pen, radius, t);
                    },
                )
                .absolute()
                .size_full(),
            )
    }

    fn paint_ambience(&self, p: &mut Pen, radius: f32, t: f32) {
        let (w, h) = (p.w, p.h);
        if !(w >= 8. && h >= 8.) {
            return;
        }
        let accent = self.accent;
        // Two slow lights give every theme some depth.
        let drift = (t * 0.2).sin();
        p.glow_box(w * (0.85 + drift * 0.05), h * 0.35, w * 0.45, h * 0.3, accent, 0.18);
        p.glow_box(w * (0.15 - drift * 0.05), h * 0.85, w * 0.45, h * 0.25, mix(accent, self.bottom, 0.4), 0.16);
        if let Some(art) = crate::ui::themes::by_theme(self.id) {
            (art.ambience)(p, radius, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_point_to_real_styles() {
        for theme in &THEMES {
            assert!(theme.id.len() <= 24 && theme.id.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'));
            assert!(crate::ui::nameplates::NAMEPLATES.iter().any(|(id, _)| *id == theme.nameplate), "{}", theme.id);
            assert!(crate::ui::decorations::DECORATIONS.iter().any(|(id, _)| *id == theme.decoration), "{}", theme.id);
            assert_eq!(find(Some(theme.id)).map(|t| t.id), Some(theme.id));
        }
        assert!(find(Some("desconhecido")).is_none());
    }
}

#[cfg(test)]
mod geometry {
    use super::*;

    #[test]
    fn ambience_builds_at_any_size() {
        let mut cases = Vec::new();
        for i in 0..THEMES.len() {
            for w in (120..=1400).step_by(9) {
                for (h, r) in [(132., 12.), (330., 16.), (380., 16.), (132., 19.2), (300., 25.6)] {
                    cases.push((i, w as f32, h, r, (w % 5) as f32 * 5.3 + h * 0.1));
                }
            }
        }
        crate::ui::art::sweep(cases, |(i, w, h, r, t), x, y| {
            THEMES[i].paint_ambience(&mut Pen::offscreen(x, y, w, h), r, t);
        });
    }
}

#[cfg(test)]
mod degenerate {
    use super::*;

    #[test]
    fn ambience_survives_tiny_areas() {
        let mut cases = Vec::new();
        for i in 0..THEMES.len() {
            for w in [0., 0.5, 3., 20., 60.] {
                for h in [0., 0.5, 3., 20., 60.] {
                    cases.push((i, w, h));
                }
            }
        }
        crate::ui::art::sweep(cases, |(i, w, h), x, y| THEMES[i].paint_ambience(&mut Pen::offscreen(x, y, w, h), 16., 9.1));
    }
}
