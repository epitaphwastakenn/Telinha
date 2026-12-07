//! Animated avatar decorations: vector art (see `art`) painted behind and in front of
//! the avatar. Every decoration scales with the avatar and is driven by the elapsed
//! time `t`.

use crate::ui::art::{Pen, cycle, fade, grad, hash, polar, solid, wave};
use crate::ui::widgets::avatar;
use gpui::{RenderImage, div, prelude::*, px, rgb};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// (id stored on the profile, name shown in the editor)
pub const DECORATIONS: [(&str, &str); 22] = [
    ("galaxia", "Galáxia"),
    ("aurora", "Aurora"),
    ("por-do-sol", "Pôr do sol"),
    ("fogo", "Fogo"),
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
    ("orbita", "Órbita"),
    ("estrelas", "Estrelas"),
    ("cristal", "Cristal"),
    ("bolhas", "Bolhas"),
];

/// How far the art may reach past the avatar, as a fraction of its size.
const MARGIN: f32 = 0.45;

fn known(id: &str) -> Option<&'static str> {
    crate::ui::themes::known(&DECORATIONS, id)
}

/// Paints decoration `id` for an avatar `s` wide whose top-left is the pen's origin:
/// `front` layers go over the photo, the rest behind it.
fn paint(id: &str, p: &mut Pen, front: bool, s: f32, t: f32) {
    if !(s >= 4.) {
        return;
    }
    match crate::ui::themes::by_decoration(id) {
        Some(art) => (art.decoration)(p, front, s, t),
        None => others(id, p, front, s, t),
    }
}

/// The borders that belong to no theme (each theme's is in `themes`).
fn others(id: &str, p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    // Width of the main ring, which hugs the photo from the outside.
    let w = (s * 0.07).max(1.6);
    let ring_r = c + w * 0.5;
    match (id, front) {
        ("bolhas", true) => {
            for i in 0..8 {
                let life = (t * (0.4 + hash(i, 12) * 0.25) + hash(i, 13)) % 1.;
                let side = hash(i, 14) * 1.1 - 0.05;
                let x = s * side + (life * 8. + i as f32).sin() * w;
                let y = s * (1.05 - life * 1.35);
                let r = s * (0.05 + hash(i, 15) * 0.06) * (0.6 + life * 0.5);
                let alpha = fade(life);
                p.circle(x, y, r, solid(0x67E8F9, alpha * 0.18));
                p.ring(x, y, r, (s * 0.014).max(0.7), 0xCFFAFE, alpha * 0.9);
                p.circle(x - r * 0.35, y - r * 0.35, r * 0.28, solid(0xFFFFFF, alpha * 0.85));
            }
        }
        ("bolhas", false) => {
            p.glow(c, c, c * 1.35, 0x22D3EE, 0.3);
            p.conic_ring(c, c, ring_r, w * 0.8, |u| (cycle(&[0x67E8F9, 0x0891B2, 0xA5F3FC, 0x0E7490], u + t * 0.15), 0.9));
            for i in 0..6 {
                let (x, y) = polar(c, c, i as f32 / 6. * TAU + t * 0.4, c + w * 1.9);
                let r = s * (0.035 + hash(i, 16) * 0.02);
                p.ring(x, y, r, (s * 0.012).max(0.6), 0xA5F3FC, 0.7);
            }
        }
        ("orbita", _) => {
            // Two tilted orbits: the far half goes behind the photo, the near half in front.
            let orbits = [(0.45f32, 1.1f32, 0x60A5FA), (-0.45, -0.8, 0xC084FC)];
            if !front {
                p.glow(c, c, c * 1.35, 0x3B82F6, 0.3);
                p.ring(c, c, c + w * 0.6, w * 0.6, 0x1E3A8A, 0.9);
            }
            for (tilt, speed, color) in orbits {
                let (rx, ry) = (c * 1.38, c * 0.42);
                let (from, to) = if front { (0., PI) } else { (PI, TAU) };
                let path = Pen::ellipse_points(c, c, rx, ry, tilt, from, to, 32);
                p.line(&path, (s * 0.014).max(0.6), solid(0x93C5FD, if front { 0.55 } else { 0.35 }));
                let a = (t * speed).rem_euclid(TAU);
                if (a < PI) == front {
                    let tail: Vec<_> = Pen::ellipse_points(c, c, rx, ry, tilt, a - 0.9 * speed.signum(), a, 12);
                    p.line(&tail, (s * 0.03).max(0.8), grad(90., color, 0., color, 0.6));
                    let (x, y) = Pen::ellipse_point(c, c, rx, ry, tilt, a);
                    let r = s * 0.06;
                    p.glow(x, y, r * 2.5, color, 0.8);
                    p.circle(x, y, r, grad(150., 0xFFFFFF, 1., color, 1.));
                }
            }
        }
        ("estrelas", false) => {
            p.glow(c, c, c * 1.4, 0xFBBF24, 0.35);
            p.conic_ring(c, c, ring_r, w * 0.95, |u| (cycle(&[0xFDE68A, 0xF59E0B, 0xFBBF24, 0xFEF3C7], u + t * 0.1), 1.));
        }
        ("estrelas", true) => {
            for i in 0..7 {
                let a = i as f32 / 7. * TAU + t * 0.25;
                let (x, y) = polar(c, c, a, c + w * (1.9 + hash(i, 31) * 0.8));
                let twinkle = wave(t * (1.5 + hash(i, 32) * 2.) + i as f32).powi(2);
                let r = s * (0.07 + hash(i, 33) * 0.05) * (0.7 + twinkle * 0.4);
                p.glow(x, y, r * 2.2, 0xFBBF24, 0.3 + twinkle * 0.5);
                p.star(x, y, r, 0.45, 5, t * 0.3 + i as f32, grad(180., 0xFFFBEB, 1., 0xFBBF24, 1.));
            }
        }
        ("cristal", false) => {
            p.glow(c, c, c * 1.45, 0x7DD3FC, 0.4);
            for i in 0..10 {
                let a = i as f32 / 10. * TAU + hash(i, 34) * 0.3 + t * 0.05;
                let len = s * (0.14 + hash(i, 35) * 0.16);
                let root = c * 0.9;
                let spread = 0.16;
                let shimmer = 0.75 + 0.25 * wave(t * 2. + i as f32);
                let shard = [
                    polar(c, c, a - spread, root),
                    polar(c, c, a - spread * 0.45, root + len * 0.55),
                    polar(c, c, a, root + len + w),
                    polar(c, c, a + spread * 0.45, root + len * 0.55),
                    polar(c, c, a + spread, root),
                ];
                p.poly(&shard, grad(135., 0xF0F9FF, shimmer, 0x38BDF8, 0.9));
                p.line(&[polar(c, c, a, root + w), polar(c, c, a, root + len + w * 0.6)], (s * 0.012).max(0.5), solid(0xFFFFFF, 0.6));
            }
            p.conic_ring(c, c, ring_r, w * 0.85, |u| (cycle(&[0xE0F2FE, 0x7DD3FC, 0xC4B5FD, 0xBAE6FD], u - t * 0.08), 1.));
        }
        ("cristal", true) => {
            for i in 0..3 {
                let life = (t * 0.9 + i as f32 / 3.) % 1.;
                let n = (t * 0.9 + i as f32 / 3.) as usize * 3 + i;
                let k = (hash(n, 36) * 10.).floor() as usize;
                let a = k as f32 / 10. * TAU + hash(k, 34) * 0.3 + t * 0.05;
                let (x, y) = polar(c, c, a, c * 0.9 + s * (0.14 + hash(k, 35) * 0.16) + w);
                let glint = (life * PI).sin();
                p.glow(x, y, s * 0.1, 0xE0F2FE, glint * 0.8);
                p.sparkle(x, y, s * 0.075 * glint, 0.3, solid(0xFFFFFF, glint));
            }
        }
        _ => {}
    }
}

/// Canvas layer covering the avatar and the margin around it.
fn layer(id: &'static str, size: f32, t: f32, front: bool) -> gpui::Div {
    let margin = size * MARGIN;
    div()
        .absolute()
        .left(px(-margin))
        .top(px(-margin))
        .size(px(size + margin * 2.))
        .child(
            gpui::canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    let Some(t) = crate::ui::anim::art_frame(window, cx, bounds, t) else {
                        return;
                    };
                    let mut pen = Pen::new(window, bounds);
                    pen.shift(margin, margin);
                    paint(id, &mut pen, front, size, t);
                },
            )
            .size_full(),
        )
}

/// An avatar wearing decoration `id` (plain avatar when `None` or unknown).
pub fn decorated_avatar(
    image: Option<Arc<RenderImage>>,
    size: f32,
    decoration: Option<&str>,
    t: f32,
) -> gpui::Div {
    let id = decoration.and_then(known);
    div()
        .relative()
        .flex_shrink_0()
        .size(px(size))
        .children(id.map(|id| layer(id, size, t, false)))
        .child(avatar(image, size))
        .children(id.map(|id| layer(id, size, t, true)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_decoration_is_known() {
        for (id, _) in DECORATIONS {
            assert!(id.len() <= 24 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
            assert_eq!(known(id), Some(id));
        }
        assert!(known("desconhecida").is_none());
    }
}

/// Decorated avatar with a status dot in the corner (`panel` draws the dot's cutout).
pub fn status_avatar(
    image: Option<Arc<RenderImage>>,
    size: f32,
    decoration: Option<&str>,
    t: f32,
    status: u32,
    panel: u32,
) -> gpui::Div {
    let dot = (size * 0.32).max(9.);
    div()
        .relative()
        .flex_shrink_0()
        .child(decorated_avatar(image, size, decoration, t))
        .child(
            div()
                .absolute()
                .right(px(-1.))
                .bottom(px(-1.))
                .size(px(dot))
                .rounded_full()
                .bg(rgb(status))
                .border_2()
                .border_color(rgb(panel)),
        )
}

#[cfg(test)]
mod geometry {
    use super::*;

    #[test]
    fn decorations_build_at_any_size() {
        let mut cases = Vec::new();
        for (id, _) in DECORATIONS {
            for size in (12..=140).step_by(2) {
                for front in [false, true] {
                    for k in 0..6 {
                        cases.push((id, size as f32, front, k as f32 * 3.17 + size as f32 * 0.07));
                    }
                }
            }
        }
        crate::ui::art::sweep(cases, |(id, s, front, t), x, y| {
            paint(id, &mut Pen::offscreen(x, y, s * 1.9, s * 1.9), front, s, t);
        });
    }
}

#[cfg(test)]
mod degenerate {
    use super::*;

    #[test]
    fn decorations_survive_tiny_sizes() {
        let mut cases = Vec::new();
        for (id, _) in DECORATIONS {
            for s in [0., 0.3, 1., 2., 4., 7.] {
                for front in [false, true] {
                    cases.push((id, s, front));
                }
            }
        }
        crate::ui::art::sweep(cases, |(id, s, front), x, y| paint(id, &mut Pen::offscreen(x, y, s * 1.9, s * 1.9), front, s, 5.5));
    }
}
