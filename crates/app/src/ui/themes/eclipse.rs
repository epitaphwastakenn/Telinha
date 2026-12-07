//! Eclipse: the moon's black disk over the sun, its pearly corona streaming out, pink
//! prominences at the rim and the diamond ring flaring now and then.

use crate::ui::art::{Pen, bezier, css_angle, grad, hash, polar, solid, wave};
use std::f32::consts::{PI, TAU};

/// The diamond ring flaring every few seconds: about 0.3 at rest, up to 1.3 at the peak.
fn flare(t: f32) -> f32 {
    let cycle = (t * 0.14 + 0.35).rem_euclid(1.);
    0.3 + (-((cycle - 0.08) / 0.045).powi(2)).exp() * 0.7 + (-((cycle - 0.1) / 0.16).powi(2)).exp() * 0.3
}

/// A streamer of the corona leaving the limb (radius `rr`) at angle `a`: a wide helmet at
/// the base narrowing to a point `len` out, bent a little sideways.
#[allow(clippy::too_many_arguments)]
fn streamer(p: &mut Pen, cx: f32, cy: f32, rr: f32, a: f32, len: f32, half: f32, bend: f32, color: u32, alpha: f32) {
    if !(len > 0.5 && alpha > 0.01) {
        return;
    }
    let tip = polar(cx, cy, a + bend, rr + len);
    let mut outline = bezier(
        polar(cx, cy, a - half, rr),
        polar(cx, cy, a - half * 1.05, rr + len * 0.3),
        polar(cx, cy, a - half * 0.2 + bend * 0.6, rr + len * 0.62),
        tip,
        9,
    );
    outline.extend(
        bezier(tip, polar(cx, cy, a + half * 0.2 + bend * 0.6, rr + len * 0.62), polar(cx, cy, a + half * 1.05, rr + len * 0.3), polar(cx, cy, a + half, rr), 9)
            .into_iter()
            .skip(1),
    );
    p.poly(&outline, grad(css_angle(a.cos(), a.sin()), color, alpha, color, 0.));
}

/// The corona around a disk of radius `rr`: long streamers along the tilted equator,
/// short plumes at the poles, breathing slowly.
#[allow(clippy::too_many_arguments)]
fn corona(p: &mut Pen, cx: f32, cy: f32, rr: f32, scale: f32, axis: f32, t: f32, alpha: f32, count: usize) {
    for i in 0..count {
        let a = axis + i as f32 / count as f32 * TAU + (hash(i, 5) - 0.5) * 0.3;
        let equator = (a - axis).cos().abs();
        let len = scale * (0.35 + 1.8 * equator.powi(3) + hash(i, 6) * 0.5) * (0.9 + 0.1 * wave(t * 0.6 + i as f32 * 1.3));
        let half = 0.1 + 0.13 * equator;
        let bend = (hash(i, 7) - 0.5) * 0.3 + (t * 0.2 + i as f32).sin() * 0.03;
        streamer(p, cx, cy, rr, a, len * 1.15, half * 1.35, bend, 0xFDE68A, alpha * (0.16 + 0.12 * equator));
        streamer(p, cx, cy, rr, a, len, half * 0.8, bend, 0xFFFBEB, alpha * (0.3 + 0.2 * equator));
    }
}

/// An arch of glowing gas standing on the limb (radius `rr`) at angle `a`.
#[allow(clippy::too_many_arguments)]
fn prominence(p: &mut Pen, cx: f32, cy: f32, rr: f32, a: f32, size: f32, width: f32, flicker: f32, alpha: f32) {
    let spread = (size / rr.max(1.)).min(0.5);
    let rise = size * (1.1 + 0.35 * flicker);
    let arch = bezier(
        polar(cx, cy, a - spread * 0.5, rr),
        polar(cx, cy, a - spread * 0.85, rr + rise),
        polar(cx, cy, a + spread * 0.75, rr + rise * 1.1),
        polar(cx, cy, a + spread * 0.5, rr),
        12,
    );
    let (x, y) = polar(cx, cy, a, rr + rise * 0.5);
    p.glow(x, y, size * 1.6, 0xF43F5E, alpha * 0.45);
    p.line(&arch, width, solid(0xFB7185, alpha * 0.9));
    p.line(&arch, (width * 0.4).max(0.4), solid(0xFFE4E6, alpha * 0.85));
}

/// The diamond ring: one blinding bead of sunlight on the rim, with Baily's beads trailing
/// along it and a long flare streak.
#[allow(clippy::too_many_arguments)]
fn diamond(p: &mut Pen, cx: f32, cy: f32, rr: f32, a: f32, size: f32, streak: f32, t: f32, bright: f32) {
    let (x, y) = polar(cx, cy, a, rr);
    for b in 0..4 {
        let twinkle = wave(t * 3. + b as f32 * 1.7);
        let (bx, by) = polar(cx, cy, a + 0.16 + b as f32 * 0.13, rr);
        p.circle(bx, by, size * 0.07 * (0.6 + twinkle * 0.5), solid(0xFFFBEB, (0.45 + 0.5 * twinkle) * (1. - b as f32 * 0.2)));
    }
    p.glow(x, y, size * 2.6 * bright.max(0.4), 0xFDE68A, 0.45 * bright.min(1.));
    p.glow(x, y, size * 1.2, 0xFFFFFF, 0.8);
    if streak > 1. {
        let thick = (size * 0.06).max(0.6);
        p.line(&[(x - streak, y), (x, y)], thick, grad(90., 0xFDE68A, 0., 0xFFFBEB, 0.7 * bright.min(1.)));
        p.line(&[(x, y), (x + streak * 0.6, y)], thick, grad(90., 0xFFFBEB, 0.7 * bright.min(1.), 0xFDE68A, 0.));
    }
    let spike = size * (0.55 + 0.4 * bright);
    let th = (spike * 0.08).max(0.35);
    for rot in [PI / 4., -PI / 4.] {
        let (s, c) = rot.sin_cos();
        let pt = |u: f32, v: f32| (x + u * c - v * s, y + u * s + v * c);
        p.poly(&[pt(-spike, 0.), pt(0., -th), pt(spike, 0.), pt(0., th)], solid(0xFFFBEB, 0.7));
    }
    p.sparkle(x, y, size * (0.75 + 0.3 * bright), 0., solid(0xFFFFFF, 1.));
    p.circle(x, y, size * 0.16, solid(0xFFFFFF, 1.));
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let er = h * 0.26;
    let (ex, ey) = (w - r * 0.4 - h * 1.25, h * 0.5);
    let pulse = wave(t * 0.9);
    let bright = flare(t);
    // The darkened sky, warm close to the sun.
    // (Gradients between near-black colors punch see-through seams into the window on
    // the GPU once other layers stack over them, so the darkest stops stay above ~0x12.)
    p.plate(r, grad(90., 0x1C1712, 0.22, 0x120E0A, 0.96));
    let x0 = ex - h * 2.4;
    p.rect(x0, 0., w - x0, h, r, grad(90., 0x78350F, 0., 0x78350F, 0.3));
    for i in 0..22 {
        let x = w * (0.26 + hash(i, 1) * 0.72);
        let y = h * (0.06 + hash(i, 2) * 0.88);
        let inset = p.inset(x, r);
        let close = ((x - ex).powi(2) + (y - ey).powi(2)).sqrt() < er * 2.2;
        if y < inset + 1. || y > h - inset - 1. || close {
            continue;
        }
        let twinkle = wave(t * (0.8 + hash(i, 3) * 2.) + i as f32 * 1.7).powi(3);
        let reveal = ((x / w - 0.24) / 0.2).clamp(0., 1.);
        p.circle(x, y, 0.4 + hash(i, 4) * 0.55 + twinkle * 0.3, solid(0xFEF3C7, (0.2 + twinkle * 0.7) * reveal));
    }
    // Faint beams reaching far out, turning very slowly.
    let reach_limit = move |a: f32| {
        let (dx, dy) = (a.cos(), a.sin());
        let mut reach = f32::MAX;
        if dy < -0.01 {
            reach = reach.min(ey / -dy);
        } else if dy > 0.01 {
            reach = reach.min((h - ey) / dy);
        }
        if dx > 0.01 {
            reach = reach.min((w - r - ex) / dx);
        } else if dx < -0.01 {
            reach = reach.min((ex - w * 0.3) / -dx);
        }
        reach
    };
    for i in 0..12 {
        let a = i as f32 / 12. * TAU + t * 0.015 + hash(i, 8) * 0.25;
        let reach = (h * (1.3 + hash(i, 9) * 1.2)).min(reach_limit(a));
        if reach < er * 1.5 {
            continue;
        }
        let half = 0.012 + hash(i, 10) * 0.012;
        let shine = 0.4 + 0.6 * wave(t * 0.5 + i as f32 * 1.9);
        p.poly(
            &[polar(ex, ey, a - half * 3., er), polar(ex, ey, a + half * 3., er), polar(ex, ey, a + half, reach), polar(ex, ey, a - half, reach)],
            grad(css_angle(a.cos(), a.sin()), 0xFDE68A, 0.32 * shine, 0xFDE68A, 0.),
        );
    }
    // The corona: outer glow, streamers, then the pearly inner light.
    p.glow(ex, ey, er * 4., 0xD97706, 0.35 + pulse * 0.08);
    p.glow(ex, ey, er * 2.5, 0xFEF3C7, 0.42 + pulse * 0.1);
    let axis = -0.35 + (t * 0.03).sin() * 0.05;
    corona(p, ex, ey, er * 0.96, er, axis, t, 0.75, 14);
    p.glow(ex, ey, er * 1.6, 0xFFFFFF, 0.65 + bright * 0.1);
    // The moon, faintly lit by earthshine, and the thin bright chromosphere around it.
    p.circle(ex, ey, er, grad(135., 0x221E1B, 1., 0x0E0D0C, 1.));
    p.arc(ex, ey, er * 0.88, PI * 0.55, PI * 1.05, er * 0.07, solid(0x78716C, 0.16));
    let rim = (er * 0.06).max(0.9);
    p.ring(ex, ey, er + rim, rim, 0xFFFBEB, 0.95);
    // Prominences: two arches and a little flame.
    for (k, da) in [2.25f32, 3.75].into_iter().enumerate() {
        let flicker = wave(t * (1.2 + k as f32 * 0.5) + k as f32 * 2.);
        prominence(p, ex, ey, er + rim * 0.5, axis + da, er * 0.2, (er * 0.07).max(0.8), flicker, 0.9);
    }
    let fa = axis + 5.2;
    let lick = wave(t * 2.3);
    let (fx, fy) = polar(ex, ey, fa, er + rim * 0.3);
    p.flame(fx, fy, fa.cos(), fa.sin(), er * (0.24 + 0.08 * lick), er * 0.12, grad(css_angle(fa.cos(), fa.sin()), 0xFB7185, 0.95, 0xFDA4AF, 0.2));
    // The diamond ring, with its flare streak.
    let da = -0.95 + (t * 0.08).sin() * 0.08;
    diamond(p, ex, ey, er + rim * 0.5, da, h * 0.22, h * (0.8 + 1.4 * bright), t, bright);
    // Golden dust drifting in the dark.
    for i in 0..8 {
        let u = (hash(i, 20) + t * (0.004 + hash(i, 21) * 0.005)).rem_euclid(1.);
        let x = w * (0.34 + u * 0.62);
        let y = h * (0.12 + hash(i, 22) * 0.76) + (t * 0.5 + i as f32).sin() * h * 0.03;
        let edge = (u / 0.12).min((1. - u) / 0.12).clamp(0., 1.);
        let a = (0.25 + 0.35 * wave(t * 1.3 + i as f32 * 2.)) * edge;
        p.glow(x, y, h * 0.07, 0xF59E0B, a * 0.5);
        p.circle(x, y, (h * 0.011).max(0.5), solid(0xFEF3C7, a));
    }
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    // The moon's edge: a dark ring hugging the photo, then the bright chromosphere.
    let limb = c + w * 0.5;
    let rim = (w * 0.3).max(0.6);
    let bright = flare(t);
    if !front {
        let pulse = wave(t * 1.1);
        p.glow(c, c, c * 2.05, 0xB45309, 0.32 + pulse * 0.08);
        p.glow(c, c, c * 1.5, 0xFDE68A, 0.4 + pulse * 0.1 + bright * 0.06);
        // Faint long beams.
        for i in 0..10 {
            let a = i as f32 / 10. * TAU + t * 0.02 + hash(i, 8) * 0.3;
            let reach = limb + w * (3.2 + hash(i, 9) * 1.4);
            let half = 0.02 + hash(i, 10) * 0.015;
            let shine = 0.4 + 0.6 * wave(t * 0.5 + i as f32 * 1.9);
            p.poly(
                &[polar(c, c, a - half * 2.5, limb), polar(c, c, a + half * 2.5, limb), polar(c, c, a + half, reach), polar(c, c, a - half, reach)],
                grad(css_angle(a.cos(), a.sin()), 0xFDE68A, 0.4 * shine, 0xFDE68A, 0.),
            );
        }
        let axis = -0.4 + (t * 0.04).sin() * 0.06;
        corona(p, c, c, limb * 0.97, w * 1.9, axis, t, 0.8, 14);
        p.glow(c, c, limb * 1.25, 0xFFFFFF, 0.5);
        p.ring(c, c, limb, limb - c + 0.6, 0x14100C, 1.);
        p.ring(c, c, limb + rim + w * 0.7, w * 0.7, 0xFFFBEB, 0.18);
        p.ring(c, c, limb + rim, rim, 0xFFFBEB, 0.95);
        for (k, da) in [2.3f32, 3.9].into_iter().enumerate() {
            let flicker = wave(t * (1.2 + k as f32 * 0.5) + k as f32 * 2.);
            prominence(p, c, c, limb + rim * 0.5, axis + da, w * 0.75, (w * 0.28).max(0.6), flicker, 0.9);
        }
        let fa = axis + 5.3;
        let (fx, fy) = polar(c, c, fa, limb + rim * 0.3);
        p.flame(fx, fy, fa.cos(), fa.sin(), w * (0.9 + 0.3 * wave(t * 2.3)), w * 0.45, grad(css_angle(fa.cos(), fa.sin()), 0xFB7185, 0.95, 0xFDA4AF, 0.2));
    } else {
        // The diamond ring on the upper right of the rim.
        let da = -0.8 + (t * 0.1).sin() * 0.08;
        diamond(p, c, c, limb + rim * 0.5, da, s * 0.12, s * 0.3 * bright, t, bright);
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Warm stars.
    for i in 0..34 {
        let (x, y) = (w * hash(i, 1), h * hash(i, 2));
        let inset = p.inset(x, radius);
        if y < inset + 1. || y > h - inset - 1. {
            continue;
        }
        let twinkle = wave(t * (0.8 + hash(i, 3) * 2.) + i as f32 * 1.7).powi(3);
        p.circle(x, y, 0.45 + hash(i, 4) * 0.7, solid(0xFEF3C7, 0.1 + twinkle * 0.42));
    }
    // A second eclipse rising past the lower right corner: a ring of light, a hint of
    // corona and the diamond flashing on it.
    let size = (w.min(h) * 0.3).max(4.);
    let (cx, cy) = (w + size * 0.25, h + size * 0.3);
    let axis = -2.4;
    let (gx, gy) = polar(cx, cy, axis, size);
    p.glow_box(gx, gy, size * 0.9, size * 0.6, 0xB45309, 0.13);
    corona(p, cx, cy, size, size * 0.35, axis, t, 0.18, 10);
    // The disk, cut by the card's rounded corner.
    let disk = move |x: f32| cy - (size * size - (x - cx).powi(2)).max(0.).sqrt();
    p.band(cx - size, w, radius, disk, move |_| h, solid(0x14100C, 0.55));
    p.arc(cx, cy, size + 0.8, PI * 1.02, PI * 1.48, 1.4, solid(0xFFFBEB, 0.35));
    let da = PI * 1.25 + (t * 0.05).sin() * 0.1;
    let bright = flare(t);
    let (dx, dy) = polar(cx, cy, da, size + 0.8);
    let inset = p.inset(dx, radius);
    if dx > radius && dx < w - radius && dy > inset && dy < h - inset {
        p.glow(dx, dy, 18. * bright, 0xFDE68A, 0.3);
        p.sparkle(dx, dy, 5. + 4. * bright, 0., solid(0xFFFFFF, 0.75));
    }
    // Long beams of light raking across from the upper right, very faint.
    let (ox, oy) = (w - radius * 2., radius * 2.);
    for i in 0..6 {
        let a = 1.9 + i as f32 * 0.17 + (t * 0.04 + i as f32).sin() * 0.03;
        let len = h * (0.75 + hash(i, 11) * 0.4);
        let half = 0.025 + hash(i, 12) * 0.02;
        let shine = 0.4 + 0.6 * wave(t * 0.35 + i as f32 * 1.4);
        p.poly(
            &[polar(ox, oy, a - half * 0.3, 0.), polar(ox, oy, a + half * 0.3, 0.), polar(ox, oy, a + half, len), polar(ox, oy, a - half, len)],
            grad(css_angle(a.cos(), a.sin()), 0xFDE68A, 0.07 * shine, 0xFDE68A, 0.),
        );
    }
    // Golden dust drifting.
    for i in 0..12 {
        let u = (hash(i, 20) + t * (0.004 + hash(i, 21) * 0.004)).rem_euclid(1.);
        let x = radius + (w - radius * 2.) * u;
        let y = h * (0.12 + hash(i, 22) * 0.78) + (t * 0.4 + i as f32).sin() * 6.;
        let edge = (u / 0.1).min((1. - u) / 0.1).clamp(0., 1.);
        let a = (0.14 + 0.2 * wave(t * 1.1 + i as f32 * 2.)) * edge;
        p.glow(x, y, 6., 0xF59E0B, a * 0.6);
        p.circle(x, y, 0.75, solid(0xFEF3C7, a * 1.4));
    }
}
