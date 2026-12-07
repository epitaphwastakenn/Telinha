//! Neon: a synthwave sunset with wireframe mountains, a palm tree and a glowing grid;
//! neon tubes around the avatar with a spark running on them; the card's edge a tube too.

use crate::ui::art::{Pen, bezier, fade, grad, hash, polar, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The theme's accent, which the card's grid is drawn in.
const ACCENT: u32 = 0xF0ABFC;

/// Twinkling dots, brighter towards the right.
fn stars(p: &mut Pen, count: usize, from: f32, salt: u32, t: f32, color: u32) {
    let (w, h) = (p.w, p.h);
    for i in 0..count {
        let x = w * (from + hash(i, salt) * (0.98 - from));
        let y = h * (0.08 + hash(i, salt + 1) * 0.84);
        let twinkle = wave(t * (1. + hash(i, salt + 2) * 2.5) + i as f32 * 1.7).powi(2);
        let size = 0.45 + hash(i, salt + 3) * 0.75;
        p.circle(x, y, size, solid(color, (0.2 + twinkle * 0.7) * (x / w).powf(0.7)));
    }
}

/// Neon sign flicker: mostly lit, with a quick double blink every few seconds.
fn flicker(t: f32, salt: f32) -> f32 {
    let cycle = (t * 0.23 + salt) % 1.;
    if (0.0..0.018).contains(&cycle) || (0.03..0.042).contains(&cycle) { 0.25 } else { 1. }
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let beat = wave(t * 2.2);
    let flicker = flicker(t, 0.3);
    p.rect(0., 0., w, h, r, grad(90., 0x1E1B4B, 0.12, 0x2E1065, 0.92));
    stars(p, 12, 0.4, 80, t, 0xFBCFE8);
    let horizon = h * 0.64;
    let (sx, sr) = (w - h * 1.15, h * 0.42);
    let cy = horizon - sr * 0.15;
    p.glow(sx, cy, sr * 2.8, 0xEC4899, 0.45 + beat * 0.2);
    // Sun cut in slices that thin out towards the horizon.
    let top = cy - sr;
    let slices = [(0., 0.52), (0.56, 0.68), (0.73, 0.82), (0.88, 0.95), (1.02, 1.08)];
    for (a, b) in slices {
        let (y0, y1) = (top + a * sr, (top + b * sr).min(horizon));
        if y1 <= y0 {
            continue;
        }
        let half = |y: f32| (sr * sr - (y - cy).powi(2)).max(0.).sqrt();
        let mut points = Vec::new();
        for i in 0..=8 {
            let y = y0 + (y1 - y0) * i as f32 / 8.;
            points.push((sx + half(y), y));
        }
        for i in (0..=8).rev() {
            let y = y0 + (y1 - y0) * i as f32 / 8.;
            points.push((sx - half(y), y));
        }
        let (c0, c1) = (mix(0xFDE047, 0xF472B6, a / 1.1), mix(0xFDE047, 0xF472B6, b / 1.1));
        p.poly(&points, grad(180., c0, 1., c1, 1.));
    }
    // Wireframe mountains in front of the sun, on both sides.
    let (x0, x1) = (w * 0.38, sx - sr * 0.4);
    if x1 > x0 + 4. {
        let ridge: Vec<_> = (0..=8)
            .map(|i| {
                let f = i as f32 / 8.;
                let lift = if i % 2 == 1 { 0.3 * (0.6 + hash(i, 81) * 0.6) } else { 0.075 * hash(i, 82) };
                (x0 + (x1 - x0) * f, horizon - h * lift * (f * PI).sin().max(0.2))
            })
            .collect();
        p.poly(&[ridge.clone(), vec![(x1, horizon), (x0, horizon)]].concat(), grad(180., 0x1E1B4B, 0.95, 0x2E1065, 0.95));
        p.neon(&[&ridge], 0.7, 0x22D3EE, 0.55 * flicker);
    }
    // And low ones on the far side, behind the palm.
    let (x0, x1) = (sx + sr * 0.35, w - r);
    if x1 > x0 + h * 0.3 {
        let ridge: Vec<_> = (0..=4)
            .map(|i| {
                let f = i as f32 / 4.;
                (x0 + (x1 - x0) * f, horizon - h * if i % 2 == 1 { 0.12 + hash(i, 83) * 0.06 } else { 0.03 })
            })
            .collect();
        p.poly(&[ridge.clone(), vec![(x1, horizon), (x0, horizon)]].concat(), solid(0x1E1B4B, 0.96));
        p.neon(&[&ridge], 0.7, 0xF472B6, 0.6 * flicker);
    }
    // Neon floor.
    p.strip(w * 0.34, w, horizon, h, r, grad(90., 0x3B0764, 0., 0x1E1B4B, 0.95));
    let (vx, spread) = (sx, h * 1.3);
    for i in -6i32..=6 {
        let bottom_x = vx + i as f32 * spread * 0.55;
        if bottom_x < w * 0.3 {
            continue;
        }
        let from_x = vx + i as f32 * h * 0.12;
        p.line(&[(from_x, horizon), (bottom_x, h + 2.)], 0.9, grad(180., 0xF0ABFC, 0.15, 0xF0ABFC, 0.75));
    }
    for j in 0..5 {
        let f = (j as f32 + (t * 0.9) % 1.) / 5.;
        let y = horizon + (h - horizon) * f * f;
        p.strip(w * 0.36, w, y - 0.45, y + 0.45, r, grad(90., 0xF0ABFC, 0., 0xF0ABFC, 0.25 + f * 0.6));
    }
    p.glow_box(w * 0.78, horizon, w * 0.25, h * 0.1, 0x22D3EE, (0.5 + beat * 0.3) * flicker);
    p.strip(w * 0.34, w, horizon - 1.4, horizon + 1.4, r, grad(90., 0x22D3EE, 0., 0x22D3EE, 0.35 * flicker));
    p.strip(w * 0.34, w, horizon - 0.6, horizon + 0.6, r, grad(90., 0x67E8F9, 0., 0xCFFAFE, flicker));
    // A palm tree against the sky, at the right.
    let (px, base) = (w - r - h * 0.42, h + 1.);
    let sway = (t * 0.8).sin() * h * 0.02;
    let trunk = bezier((px, base), (px - h * 0.02, h * 0.6), (px + h * 0.12, h * 0.35), (px + h * 0.08 + sway, h * 0.16), 10);
    p.line(&trunk, (h * 0.07).max(1.), solid(0x0F0524, 0.95));
    let (tx, ty) = trunk[10];
    for (k, a) in [-2.7f32, -2.15, -1.6, -1.05, -0.45, 0.15].into_iter().enumerate() {
        let a = a + (t * 1.1 + k as f32).sin() * 0.06;
        p.leaf(tx, ty, h * (0.36 + (k % 2) as f32 * 0.06), h * 0.07, a, solid(0x0F0524, 0.95));
    }
    p.neon(&[&trunk], 0.5, 0xF472B6, 0.35 * flicker);
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    // Width of the main ring, which hugs the photo from the outside.
    let w = (s * 0.07).max(1.6);
    if front {
        let tick = (t * 2.5) as usize;
        let life = (t * 2.5).fract();
        if life < 0.5 {
            let (x, y) = polar(c, c, hash(tick, 19) * TAU, c + w * 1.55);
            let k = (life * 2. * PI).sin();
            p.glow(x, y, s * 0.12, 0xFF2E97, k * 0.8);
            p.sparkle(x, y, s * 0.07 * k, 0.4, solid(0xFFFFFF, k));
        }
        // Sparks falling off the tube now and then.
        for i in 0..3 {
            let life = (t * 0.9 + i as f32 / 3.) % 1.;
            let n = (t * 0.9 + i as f32 / 3.) as usize * 3 + i;
            let a = FRAC_PI_2 + (hash(n, 76) - 0.5) * 1.6;
            let (x0, y0) = polar(c, c, a, c + w * 1.55);
            let (x, y) = (x0 + (hash(n, 77) - 0.5) * s * 0.2 * life, y0 + life * life * s * 0.35);
            p.circle(x, y, (s * 0.012).max(0.5), solid(0xFFE4F2, fade(life)));
        }
    } else {
        let beat = wave(t * 2.4);
        let flicker = flicker(t, 0.6);
        p.glow(c, c, c * 1.6, 0xFF2E97, (0.35 + beat * 0.3) * flicker);
        // Two tubes: a pink one hugging the photo and a thin cyan one outside it.
        for (radius, width, color, alpha) in [(c + w * 1.15, w * 0.8, 0xFF2E97, flicker), (c + w * 2.3, w * 0.35, 0x22D3EE, 0.9)] {
            p.ring(c, c, radius + width * 2., width * 4., color, alpha * 0.08);
            p.ring(c, c, radius + width * 0.9, width * 1.8, color, alpha * 0.2);
            p.ring(c, c, radius + width * 0.5, width, color, alpha);
            p.ring(c, c, radius + width * 0.2, width * 0.4, mix(color, 0xFFFFFF, 0.75), alpha);
        }
        // Dashes turning around the cyan tube (far enough apart to share paths).
        let dashes: [[(f32, f32); 9]; 6] = std::array::from_fn(|i| {
            let a = i as f32 / 6. * TAU - t * 0.6;
            std::array::from_fn(|k| polar(c, c, a + k as f32 * 0.05, c + w * 3.))
        });
        p.neon(&dashes.each_ref().map(|dash| &dash[..]), w * 0.32, 0x22D3EE, 0.85);
        // A spark running around the pink tube.
        let head = t * 2.2;
        p.trail(c, c, c + w * 1.55, head, 1.4, w * 0.5, 0xFFE4F2, 0.9 * flicker);
        let (x, y) = polar(c, c, head, c + w * 1.55);
        p.glow(x, y, s * 0.1, 0xFF2E97, 0.8 * flicker);
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let accent = ACCENT;
    let flicker = flicker(t, 0.1);
    let horizon = h * 0.72;
    let vx = w * 0.5;
    // A sun setting behind the grid and stars above it.
    p.glow_box(vx, horizon, w * 0.35, h * 0.12, 0xEC4899, 0.22);
    for i in 0..18 {
        let (x, y) = (radius + (w - radius * 2.) * hash(i, 46), h * 0.6 * hash(i, 47));
        let twinkle = wave(t * (0.8 + hash(i, 48) * 2.) + i as f32 * 1.7).powi(2);
        p.circle(x, y, 0.5 + hash(i, 49) * 0.6, solid(0xFBCFE8, 0.1 + twinkle * 0.3));
    }
    for i in -7i32..=7 {
        // Each line runs from the horizon towards the viewer, cut before the
        // rounded corners.
        let (ax, bx) = (vx + i as f32 * 6., vx + i as f32 * 60.);
        let (lo, hi) = (radius, w - radius);
        let reach = if bx < lo { (lo - ax) / (bx - ax) } else if bx > hi { (hi - ax) / (bx - ax) } else { 1. };
        let end = (ax + (bx - ax) * reach, horizon + (h - 2. - horizon) * reach);
        p.line(&[(ax, horizon), end], 0.8, grad(180., accent, 0., accent, 0.3 * reach.max(0.3)));
    }
    for j in 0..6 {
        let f = (j as f32 + (t * 0.5) % 1.) / 6.;
        let y = horizon + (h - horizon) * f * f;
        p.strip(0., w, y - 0.4, y + 0.4, radius, solid(accent, 0.28 * f));
    }
    p.strip(0., w, horizon - 1.5, horizon + 1.5, radius, grad(90., 0x22D3EE, 0., 0x22D3EE, 0.25 * flicker));
    p.strip(0., w, horizon - 0.5, horizon + 0.5, radius, solid(0xCFFAFE, 0.5 * flicker));
    // The card's edge is a neon tube too.
    for (inset, width, alpha) in [(0., 5., 0.06), (1., 2.5, 0.14), (1.5, 1.2, 0.45)] {
        p.frame(inset, inset, w - inset * 2., h - inset * 2., radius - inset, width, 0xFF2E97, alpha * flicker);
    }
}
