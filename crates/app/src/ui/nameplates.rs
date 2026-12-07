//! Animated nameplates, like Discord's: a scene behind someone's name in the lists and
//! on the user card. Painted as vector art (see `art`) and driven by the elapsed time
//! `t`. Scenes are laid out in fractions of the plate and of its height, so a plate fits
//! any row; the art sits towards the right, leaving the avatar and the name readable.

use crate::ui::art::{Pen, grad};
use crate::ui::theme::rad;
use gpui::{div, prelude::*};

/// (id stored on the profile, name shown in the editor)
pub const NAMEPLATES: [(&str, &str); 18] = [
    ("galaxia", "Galáxia"),
    ("aurora", "Aurora"),
    ("por-do-sol", "Pôr do sol"),
    ("brasas", "Brasas"),
    ("oceano", "Oceano"),
    ("sakura", "Sakura"),
    ("neon", "Neon"),
    ("vagalumes", "Vagalumes"),
    ("ouro", "Ouro"),
    ("coracoes", "Corações"),
    ("neve", "Neve"),
    ("tempestade", "Tempestade"),
    ("arcade", "Arcade"),
    ("arco-iris", "Arco-íris"),
    ("eclipse", "Eclipse"),
    ("gatinho", "Gatinho"),
    ("hacker", "Hacker"),
    ("astrolabio", "Astrolábio"),
];

/// The static id for `id`, when this version draws it.
fn known(id: &str) -> Option<&'static str> {
    crate::ui::themes::known(&NAMEPLATES, id)
}

/// Paints nameplate `id` over the pen's area, rounded by `r`.
pub fn paint(id: &str, p: &mut Pen, r: f32, t: f32) {
    // A zero-sized plate (a layout frame mid-resize) has nothing to show.
    if !(p.w >= 4. && p.h >= 4.) {
        return;
    }
    let Some(art) = crate::ui::themes::by_theme(id) else { return };
    (art.nameplate)(p, r, t);
    // Glassy light along the top edge ties every plate together.
    let (w, h) = (p.w, p.h);
    p.rect(0., 0., w, h * 0.5, r.min(h * 0.25), grad(180., 0xFFFFFF, 0.07, 0xFFFFFF, 0.));
}

/// Background layer for a row whose owner wears nameplate `id`. Add it as the first
/// child of a `relative()` row so the row's content is drawn over it. `None` when the
/// profile has no nameplate (or one this version does not know).
pub fn nameplate(id: Option<&str>, radius: f32, t: f32) -> Option<gpui::Div> {
    let id = known(id?)?;
    let r = f32::from(rad(radius));
    Some(
        div()
            .absolute()
            .inset_0()
            .rounded(rad(radius))
            .overflow_hidden()
            .child(
                gpui::canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        if let Some(t) = crate::ui::anim::art_frame(window, cx, bounds, t) {
                            paint(id, &mut Pen::new(window, bounds), r, t);
                        }
                    },
                )
                .size_full(),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_nameplate_is_known() {
        for (id, _) in NAMEPLATES {
            // The worker only stores ids in this shape.
            assert!(id.len() <= 24 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
            assert_eq!(known(id), Some(id));
        }
        assert!(nameplate(Some("desconhecida"), 10., 0.).is_none());
        assert!(nameplate(None, 10., 0.).is_none());
    }
}

#[cfg(test)]
mod geometry {
    use super::*;

    /// Every scene tessellates at any plate size, corner, position and moment: lyon
    /// panics on some degenerate shapes, which aborts the app.
    #[test]
    fn scenes_build_at_any_size() {
        let mut cases = Vec::new();
        for (id, _) in NAMEPLATES {
            for w in (60..=1500).step_by(11) {
                for (h, r, flat) in [(46., 10., false), (54., 11., true), (96., 16., true), (62., 8., false), (44., 6., false), (54., 17.6, true), (96., 25.6, true)] {
                    cases.push((id, w as f32, h, r, flat, (w % 7) as f32 * 4.1 + h));
                }
            }
        }
        crate::ui::art::sweep(cases, |(id, w, h, r, flat, t), x, y| {
            let pen = Pen::offscreen(x, y, w, h);
            let mut pen = if flat { pen.flat_bottom() } else { pen };
            paint(id, &mut pen, r, t);
        });
    }
}

#[cfg(test)]
mod degenerate {
    use super::*;

    #[test]
    fn scenes_survive_tiny_areas() {
        let mut cases = Vec::new();
        for (id, _) in NAMEPLATES {
            for w in [0., 0.4, 1., 2., 5., 9., 17., 33.] {
                for h in [0., 0.4, 1., 3., 9., 20., 54.] {
                    for (r, flat) in [(0., false), (10., false), (11., true), (16., true)] {
                        cases.push((id, w, h, r, flat));
                    }
                }
            }
        }
        crate::ui::art::sweep(cases, |(id, w, h, r, flat), x, y| {
            let pen = Pen::offscreen(x, y, w, h);
            let mut pen = if flat { pen.flat_bottom() } else { pen };
            paint(id, &mut pen, r, 12.34);
        });
    }
}
