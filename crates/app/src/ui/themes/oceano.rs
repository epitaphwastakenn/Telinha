//! Oceano: rolling waves with a jellyfish, a school of fish and kelp; a ring of water
//! with foam and a fish swimming around the avatar; light rippling down the card.

use crate::ui::art::{Pen, fade, grad, hash, polar, solid, wave};
use std::f32::consts::{PI, TAU};

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Deep water, lighter towards the surface and the art.
    p.rect(0., 0., w, h, r, grad(90., 0x0C4A6E, 0.12, 0x075985, 0.88));
    p.rect(0., 0., w, h, r, grad(180., 0x7DD3FC, 0.16, 0x020617, 0.4));
    // Caustics: light rippling under the surface.
    for k in 0..3 {
        let y0 = h * (0.1 + k as f32 * 0.1);
        let ripple: Vec<_> = (0..=40)
            .map(|i| {
                let x = w * (0.34 + 0.6 * i as f32 / 40.);
                let f = x / h;
                (x, y0 + (f * (3.1 + k as f32) + t * (1.1 + k as f32 * 0.3)).sin() * h * 0.035 + (f * 7.3 - t * 1.7).sin() * h * 0.015)
            })
            .collect();
        p.line(&ripple, 0.7, grad(90., 0xE0F2FE, 0., 0xE0F2FE, 0.26 - k as f32 * 0.07));
    }
    // Sun rays from the surface.
    for i in 0..3 {
        let x = w * (0.52 + i as f32 * 0.15) + (t * 0.4 + i as f32 * 2.).sin() * h * 0.2;
        let (top, bottom) = (h * 0.12, h * 0.4);
        let shine = 0.08 + 0.14 * wave(t * 0.7 + i as f32 * 1.3);
        p.poly(
            &[(x - top, 0.), (x + top, 0.), (x + bottom + h * 0.3, h), (x - bottom + h * 0.3, h)],
            grad(180., 0xE0F2FE, shine, 0xE0F2FE, 0.),
        );
    }
    // A jellyfish drifting in the back.
    let (jx, jy) = (w * 0.6 + (t * 0.23).sin() * h * 0.3, h * (0.36 + (t * 0.5).sin() * 0.08));
    p.jelly(jx, jy, h * 0.26, t, 0xF0ABFC, 0.6);
    // Rolling waves, back to front, with a little school of fish between them.
    let waves = [(0.4, 0x7DD3FC, 0.45, 0.9, 1.), (0.56, 0x0EA5E9, 0.62, -0.7, 1.3), (0.72, 0x075985, 0.92, 0.55, 1.7)];
    for (k, (level, color, alpha, speed, freq)) in waves.into_iter().enumerate() {
        let phase = t * speed + k as f32 * 1.9;
        let top = move |x: f32| {
            h * level + (x / h * 2.4 / freq + phase).sin() * h * 0.07 + (x / h * 5.3 / freq - phase * 1.4).sin() * h * 0.025
        };
        p.band(w * 0.26, w, r, top, move |_| h, grad(90., color, 0., color, alpha));
        let crest: Vec<_> = (0..=48)
            .map(|i| {
                let x = w * (0.42 + 0.56 * i as f32 / 48.);
                (x, top(x))
            })
            .collect();
        p.line(&crest, 0.9, grad(90., 0xE0F2FE, 0., 0xE0F2FE, 0.55 - k as f32 * 0.12));
        // Glints riding the crest.
        for g in 0..2 {
            let life = (t * (0.35 + g as f32 * 0.1) + k as f32 * 0.37 + g as f32 * 0.5) % 1.;
            let x = w * (0.5 + hash(g + k * 2 + (t * 0.35 + k as f32) as usize * 5, 70) * 0.45);
            let shine = (life * PI).sin();
            p.sparkle(x, top(x) - 0.5, h * 0.06 * shine, 0., solid(0xFFFFFF, shine * (0.9 - k as f32 * 0.2)));
        }
        if k == 0 {
            for i in 0..4 {
                let lap = (t * 0.045 + hash(i, 71) * 0.15) % 1.;
                let x = w * (1.02 - lap * 0.62) + (i % 2) as f32 * h * 0.25;
                let y = h * (0.5 + hash(i, 72) * 0.12) + (t * 2. + i as f32).sin() * h * 0.025;
                let edge = ((lap / 0.12).min((1. - lap) / 0.12)).clamp(0., 1.);
                p.fish(x, y, h * 0.16, -1., t + i as f32, 0xFDBA74, 0xF97316, edge * 0.95);
            }
        }
    }
    // Kelp swaying in front, clear of the rounded corner.
    for i in 0..3 {
        let x = w - r - h * (0.2 + i as f32 * 0.18);
        p.kelp(x, h + 1., h * (0.55 + hash(i, 73) * 0.3), (h * 0.035).max(0.8), t + i as f32 * 0.7, 0x064E3B, 0.85);
    }
    // Bubbles.
    for i in 0..8 {
        let life = (t * (0.2 + hash(i, 10) * 0.18) + hash(i, 11)) % 1.;
        let x = w * (0.4 + hash(i, 12) * 0.56) + (life * 7. + i as f32).sin() * h * 0.06;
        let s = h * (0.05 + hash(i, 13) * 0.06) * (0.6 + life * 0.5);
        let alpha = fade(life);
        p.circle(x, h * (1. - life * 1.05), s, solid(0x67E8F9, alpha * 0.15));
        p.ring(x, h * (1. - life * 1.05), s, 0.8, 0xE0F2FE, alpha * 0.8);
        p.circle(x - s * 0.3, h * (1. - life * 1.05) - s * 0.3, s * 0.25, solid(0xFFFFFF, alpha * 0.8));
    }
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    // Width of the main ring, which hugs the photo from the outside.
    let w = (s * 0.07).max(1.6);
    if front {
            ocean_fish(p, c, s, w, t, true);
            // Glints on the water.
            for i in 0..3 {
                let life = (t * 0.8 + i as f32 / 3.) % 1.;
                let n = (t * 0.8 + i as f32 / 3.) as usize * 3 + i;
                let (x, y) = polar(c, c, hash(n, 74) * TAU, c + w * (1.4 + hash(n, 75) * 0.5));
                let k = (life * PI).sin().powi(2);
                p.sparkle(x, y, s * 0.06 * k, 0., solid(0xFFFFFF, k));
            }
            for i in 0..5 {
                let life = (t * (0.4 + hash(i, 12) * 0.25) + hash(i, 13)) % 1.;
                let x = s * (0.75 + hash(i, 14) * 0.35) + (life * 8. + i as f32).sin() * w;
                let y = s * (1.05 - life * 1.35);
                let r = s * (0.05 + hash(i, 15) * 0.06) * (0.6 + life * 0.5);
                let alpha = fade(life);
                p.circle(x, y, r, solid(0x67E8F9, alpha * 0.18));
                p.ring(x, y, r, (s * 0.014).max(0.7), 0xCFFAFE, alpha * 0.9);
                p.circle(x - r * 0.35, y - r * 0.35, r * 0.28, solid(0xFFFFFF, alpha * 0.85));
            }
    } else {
        p.glow(c, c, c * 1.45, 0x0EA5E9, 0.45);
        // Two layers of water with wavy edges, surf running around the outer one.
        for (reach, amp, lobes, speed, from, to) in
            [(1.75, 0.32, 10., 1.6, 0x38BDF8, 0x1E3A8A), (1.05, 0.22, 13., -2.2, 0xA5F3FC, 0x0284C7)]
        {
            let mut shape: Vec<_> = (0..=96)
                .map(|i| {
                    let a = i as f32 / 96. * TAU;
                    polar(c, c, a, c + w * (reach + amp * (a * lobes + t * speed).sin()))
                })
                .collect();
            shape.extend((0..=48).rev().map(|i| polar(c, c, i as f32 / 48. * TAU, c * 0.95)));
            p.poly(&shape, grad(135., from, 1., to, 1.));
        }
        // Foam along the inner crest.
        let foam: Vec<_> = (0..=96)
            .map(|i| {
                let a = i as f32 / 96. * TAU;
                polar(c, c, a, c + w * (1.05 + 0.22 * (a * 13. - t * 2.2).sin()))
            })
            .collect();
        p.line(&foam, (s * 0.012).max(0.5), solid(0xF0F9FF, 0.6));
        for i in 0..3 {
            let head = t * 1.2 + i as f32 * TAU / 3.;
            p.trail(c, c, c + w * 1.6, head, 0.8, w * 0.4, 0xF0F9FF, 0.85);
        }
        ocean_fish(p, c, s, w, t, false);
    }
}

/// A little fish circling the avatar: in front of it on the lower half of its loop,
/// behind it on the upper half.
fn ocean_fish(p: &mut Pen, c: f32, s: f32, w: f32, t: f32, front: bool) {
    let a = t * 0.7;
    let near = a.sin() > 0.;
    if near != front {
        return;
    }
    let (x, y) = (c + a.cos() * (c + w * 2.2), c + a.sin() * (c + w * 0.9) * 0.55 + s * 0.12);
    let depth = 0.75 + a.sin() * 0.25;
    // Swimming counterclockwise as seen from the front: left on the near side.
    let dir = if near { -1. } else { 1. };
    p.fish(x, y, s * 0.2 * depth, dir, t, 0xFDBA74, 0xF97316, if near { 1. } else { 0.75 });
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Light rippling down from the surface.
    for k in 0..3 {
        let y0 = h * (0.04 + k as f32 * 0.035);
        let ripple: Vec<_> = (0..=48)
            .map(|i| {
                let x = radius + (w - radius * 2.) * i as f32 / 48.;
                let f = x / 40.;
                (x, y0 + (f * (1.3 + k as f32 * 0.4) + t * (0.9 + k as f32 * 0.25)).sin() * 5. + (f * 3.1 - t * 1.4).sin() * 2.)
            })
            .collect();
        p.line(&ripple, 0.8, solid(0xE0F2FE, 0.1 - k as f32 * 0.025));
    }
    for i in 0..3 {
        let x = w * (0.2 + i as f32 * 0.3) + (t * 0.25 + i as f32 * 2.).sin() * w * 0.08;
        let shine = 0.05 + 0.06 * wave(t * 0.5 + i as f32 * 1.7);
        let (top, bottom) = (w * 0.05, w * 0.16);
        p.poly(
            &[(x - top, 0.), (x + top, 0.), (x + bottom + w * 0.15, h * 0.75), (x - bottom + w * 0.15, h * 0.75)],
            grad(180., 0xE0F2FE, shine, 0xE0F2FE, 0.),
        );
    }
    // Fish passing by now and then, far in the back.
    for i in 0..3 {
        let lap = (t * (0.025 + hash(i, 41) * 0.015) + hash(i, 42)) % 1.;
        let dir = if i % 2 == 0 { 1. } else { -1. };
        let x = if dir > 0. { -20. + lap * (w + 40.) } else { w + 20. - lap * (w + 40.) };
        let y = h * (0.3 + hash(i, 43) * 0.45) + (t * 1.3 + i as f32).sin() * 4.;
        let edge = ((x - radius) / 30.).min((w - radius - x) / 30.).clamp(0., 1.);
        p.fish(x, y, 11. + hash(i, 44) * 5., dir, t + i as f32, 0x7DD3FC, 0x38BDF8, edge * 0.22);
    }
    // Kelp in the lower corners.
    for i in 0..4 {
        let x = if i < 2 { radius + 4. + i as f32 * 9. } else { w - radius - 4. - (i - 2) as f32 * 9. };
        p.kelp(x, h - radius * 0.6, h * (0.16 + hash(i, 45) * 0.1), 1.6, t + i as f32, 0x0D9488, 0.2);
    }
    for i in 0..12 {
        let life = (t * (0.05 + hash(i, 10) * 0.05) + hash(i, 11)) % 1.;
        let x = w * hash(i, 12) + (life * 7. + i as f32).sin() * 8.;
        let r = 2.5 + hash(i, 13) * 4.5;
        let y = h * (1.05 - life * 1.1);
        p.ring(x, y, r, 0.9, 0xE0F2FE, fade(life) * 0.4);
        p.circle(x - r * 0.35, y - r * 0.35, r * 0.25, solid(0xFFFFFF, fade(life) * 0.35));
    }
}
