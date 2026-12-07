//! Corações: a glossy heart pierced by Cupid's arrow beats in the nameplate, sending out
//! heart-shaped ripples over a satin ribbon, bokeh and rising hearts; the avatar wears a
//! ring of glossy hearts with the heartbeat running around it under a big beating heart;
//! the card glows with every beat while hearts and bokeh rise along its sides.

use crate::ui::art::{Pen, fade, grad, hash, polar, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const WINE: u32 = 0x4C0519;
const DEEP: u32 = 0x881337;
const CRIMSON: u32 = 0xBE123C;
const RED: u32 = 0xE11D48;
const ROSE: u32 = 0xFB7185;
const PINK: u32 = 0xFDA4AF;
const BLUSH: u32 = 0xFECDD3;
const CREAM: u32 = 0xFFF1F2;

/// Lub-dub: two quick beats, then a rest (0 at rest, about 1 on a beat).
fn beat(t: f32) -> f32 {
    let cycle = (t * 0.85).rem_euclid(1.);
    (-((cycle - 0.1) / 0.05).powi(2)).exp() + 0.7 * (-((cycle - 0.27) / 0.05).powi(2)).exp()
}

/// Time since beat `k` (0 = lub, 1 = dub) last struck, as a fraction of the cycle.
fn since(t: f32, k: usize) -> f32 {
    (t * 0.85 - [0.1, 0.27][k.min(1)]).rem_euclid(1.)
}

/// Point at parameter `a` (0..TAU, clockwise from the dip between the lobes) on a heart
/// `s` wide centered at (cx, cy), turned by `rot`.
fn heart_at(cx: f32, cy: f32, s: f32, rot: f32, a: f32) -> (f32, f32) {
    let (sn, cs) = a.sin_cos();
    let x = sn * sn * sn * 0.5;
    let y = -(13. * cs - 5. * (2. * a).cos() - 2. * (3. * a).cos() - (4. * a).cos() + 2.5) / 32.;
    let (rs, rc) = rot.sin_cos();
    (cx + (x * rc - y * rs) * s, cy + (x * rs + y * rc) * s)
}

fn heart_outline(cx: f32, cy: f32, s: f32, rot: f32, n: usize) -> Vec<(f32, f32)> {
    (0..n).map(|i| heart_at(cx, cy, s, rot, i as f32 / n as f32 * TAU)).collect()
}

/// `points` with the first one repeated at the end, for outlines.
fn closed(mut points: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    if let Some(&first) = points.first() {
        points.push(first);
    }
    points
}

/// A glossy heart `s` wide: shaded towards its lower right, a soft light and a gloss on
/// the upper-left lobe, light down its lit edge and a darker outline.
fn glossy_heart(p: &mut Pen, cx: f32, cy: f32, s: f32, rot: f32, alpha: f32) {
    if !(s >= 2.) || !(alpha > 0.01) || !cx.is_finite() || !cy.is_finite() {
        return;
    }
    let n = if s >= 30. { 60 } else if s >= 12. { 40 } else { 24 };
    let (rs, rc) = rot.sin_cos();
    let at = |u: f32, v: f32| (cx + (u * rc - v * rs) * s, cy + (u * rs + v * rc) * s);
    let deg = rot.to_degrees();
    let edge = (s * 0.028).max(0.5);
    let body = heart_outline(cx, cy, s, rot, n);
    p.poly(&body, grad(150. + deg, PINK, alpha, RED, alpha));
    // Shade: a crescent down the right lobe to the tip, darker towards the bottom.
    if s >= 6. {
        let (ox, oy) = at(-0.08, -0.12);
        let steps = n / 3;
        let (a0, a1) = (0.5, 3.95);
        let mut shade = Vec::with_capacity(steps * 2 + 2);
        for i in 0..=steps {
            shade.push(heart_at(cx, cy, s, rot, a0 + (a1 - a0) * i as f32 / steps as f32));
        }
        for i in (0..=steps).rev() {
            let f = i as f32 / steps as f32;
            let (x, y) = heart_at(cx, cy, s, rot, a0 + (a1 - a0) * f);
            let k = 1. - 0.34 * (f * PI).sin();
            shade.push((ox + (x - ox) * k, oy + (y - oy) * k));
        }
        p.poly(&shade, grad(150. + deg, CRIMSON, 0., DEEP, 0.8 * alpha));
    }
    if s >= 8. {
        let (gx, gy) = at(-0.2, -0.16);
        p.glow(gx, gy, s * 0.22, BLUSH, 0.4 * alpha);
    }
    // Light down the lit left edge, and reflected light on the right lobe.
    if s >= 7. {
        let (lx, ly) = at(-0.24, -0.18);
        let rim: Vec<_> = (0..=10)
            .map(|i| {
                let (x, y) = heart_at(cx, cy, s, rot, 4.15 + 1.45 * i as f32 / 10.);
                (lx + (x - lx) * 0.86, ly + (y - ly) * 0.86)
            })
            .collect();
        p.line(&rim, edge * 1.1, solid(0xFFFFFF, 0.5 * alpha));
        let (rx, ry) = at(0.24, -0.2);
        let back: Vec<_> = (0..=8)
            .map(|i| {
                let (x, y) = heart_at(cx, cy, s, rot, 0.75 + 0.9 * i as f32 / 8.);
                (rx + (x - rx) * 0.84, ry + (y - ry) * 0.84)
            })
            .collect();
        p.line(&back, edge * 0.9, solid(0xFFE4E6, 0.3 * alpha));
    }
    if s >= 5. {
        let (gx, gy) = at(-0.26, -0.27);
        let gloss = Pen::ellipse_points(gx, gy, s * 0.11, s * 0.05, rot - 0.8, 0., TAU, 16);
        p.poly(&gloss, grad(135. + deg, 0xFFFFFF, 0.92 * alpha, 0xFFFFFF, 0.3 * alpha));
        let (dx, dy) = at(-0.12, -0.37);
        p.circle(dx, dy, s * 0.028, solid(0xFFFFFF, 0.85 * alpha));
    }
    p.line(&closed(body), edge, solid(DEEP, 0.9 * alpha));
}

/// A small heart `s` wide with a gradient and a dot of gloss (and an outline if asked).
fn little_heart(p: &mut Pen, x: f32, y: f32, s: f32, rot: f32, light: u32, dark: u32, alpha: f32, outline: bool) {
    if !(s >= 1.5) || !(alpha > 0.01) || !x.is_finite() || !y.is_finite() {
        return;
    }
    let n = if s >= 10. { 28 } else { 18 };
    let body = heart_outline(x, y, s, rot, n);
    p.poly(&body, grad(150. + rot.to_degrees(), light, alpha, dark, alpha));
    if outline && s >= 5. {
        p.line(&closed(body), (s * 0.05).max(0.5), solid(DEEP, 0.75 * alpha));
    }
    if s >= 4. {
        let (sn, cs) = rot.sin_cos();
        let (u, v) = (-0.22 * s, -0.22 * s);
        p.circle(x + u * cs - v * sn, y + u * sn + v * cs, s * 0.085, solid(0xFFFFFF, 0.8 * alpha));
    }
}

/// Cupid's arrow through a heart `s` wide centered at (cx, cy), its head along `ang`.
/// Drawn before the heart, so only the tail and the head show.
fn arrow(p: &mut Pen, cx: f32, cy: f32, s: f32, ang: f32, alpha: f32) {
    if !(s >= 8.) || !(alpha > 0.01) {
        return;
    }
    let (dy, dx) = ang.sin_cos();
    let (nx, ny) = (-dy, dx);
    let at = |u: f32, v: f32| (cx + (dx * u + nx * v) * s, cy + (dy * u + ny * v) * s);
    let deg = ang.to_degrees();
    for k in 0..2 {
        let u = -0.66 - k as f32 * 0.13;
        for side in [-1f32, 1.] {
            let feather = [at(u + 0.02, 0.), at(u - 0.08, side * 0.1), at(u - 0.2, side * 0.1), at(u - 0.11, 0.)];
            p.poly(&feather, solid(if k == 0 { CREAM } else { PINK }, alpha));
        }
    }
    p.line(&[at(-0.95, 0.), at(0.74, 0.)], s * 0.036, solid(0xFBBF24, alpha));
    p.line(&[at(-0.95, -0.006), at(0.74, -0.006)], s * 0.012, solid(0xFEF3C7, 0.8 * alpha));
    let head = [at(0.97, 0.), at(0.7, 0.095), at(0.77, 0.), at(0.7, -0.095)];
    p.poly(&head, grad(deg + 180., 0xFEF3C7, alpha, 0xF59E0B, alpha));
    p.line(&closed(head.to_vec()), (s * 0.012).max(0.5), solid(0xB45309, 0.85 * alpha));
}

/// A satin ribbon waving from x0 to x1 around height `y`: its tail tapers to a point on
/// the left and it twists once, showing its darker back.
fn ribbon(p: &mut Pen, x0: f32, x1: f32, y: f32, amp: f32, half: f32, t: f32) {
    if !(x1 - x0 >= 4.) || !(half > 0.2) {
        return;
    }
    const N: usize = 30;
    let at = |f: f32| {
        let x = x0 + (x1 - x0) * f;
        let yc = y + (f * 4.6 - t * 1.1).sin() * amp + (f * 1.9 + t * 0.45).sin() * amp * 0.4;
        // Mostly showing its satin front, flipping over now and then.
        let twist = (0.3 + 0.7 * (f * 2.8 - t * 0.6 + 0.6).cos()).clamp(-1., 1.);
        let taper = (f / 0.3).min((1. - f) / 0.12).clamp(0., 1.).sqrt();
        (x, yc, twist, half * taper)
    };
    let points: Vec<_> = (0..=N).map(|i| at(i as f32 / N as f32)).collect();
    for i in 0..N {
        let ((xa, ya, ta, wa), (xb, yb, tb, wb)) = (points[i], points[i + 1]);
        let (ha, hb) = (wa * (0.12 + 0.88 * ta.abs()) * ta.signum(), wb * (0.12 + 0.88 * tb.abs()) * tb.signum());
        let facing = (ta + tb) * 0.5;
        let color = if facing >= 0. { mix(CRIMSON, ROSE, facing.abs().sqrt()) } else { mix(DEEP, 0x9F1239, facing.abs()) };
        // A hair of overlap hides the seams between pieces.
        let lap = (xb - xa) * 0.2;
        p.poly(&[(xa - lap, ya - ha), (xb, yb - hb), (xb, yb + hb), (xa - lap, ya + ha)], solid(color, 1.));
        if facing > 0.3 {
            let k = ((facing - 0.3) / 0.7).min(1.);
            let sheen = [(xa - lap, ya - ha * 0.55), (xb, yb - hb * 0.55), (xb, yb - hb * 0.15), (xa - lap, ya - ha * 0.15)];
            p.poly(&sheen, solid(mix(ROSE, CREAM, 0.6), 0.55 * k));
        }
    }
    for side in [-1f32, 1.] {
        let edge: Vec<_> = points
            .iter()
            .map(|&(x, yc, tw, wd)| (x, yc + side * wd * (0.12 + 0.88 * tw.abs()) * tw.signum()))
            .collect();
        p.line(&edge, (half * 0.14).max(0.5), solid(DEEP, 0.85));
    }
}

/// Hearts rising through the plate: small pale ones far away, glossy ones near.
fn rising(p: &mut Pen, r: f32, t: f32, near: bool, limit: f32) {
    let (w, h) = (p.w, p.h);
    let (count, salt) = if near { (4, 40) } else { (6, 50) };
    for i in 0..count {
        let life = (t * (0.1 + hash(i, salt) * 0.08) + hash(i, salt + 1)).rem_euclid(1.);
        let s = h * if near { 0.19 + hash(i, salt + 2) * 0.08 } else { 0.1 + hash(i, salt + 2) * 0.07 };
        let span = if near { (limit - w * 0.46).max(0.) } else { w * 0.52 };
        let x = (w * 0.44 + hash(i, salt + 3) * span + (life * 5. + i as f32).sin() * h * 0.1).min(w - r - s * 0.6);
        let y = h * (1.15 - life * 1.35);
        let rot = (life * 4. + i as f32).sin() * 0.3;
        let a = fade(life);
        if near {
            p.glow(x, y, s * 1.3, ROSE, a * 0.45);
            little_heart(p, x, y, s, rot, PINK, RED, a * 0.95, true);
        } else {
            little_heart(p, x, y, s, rot, BLUSH, ROSE, a * 0.5, false);
        }
    }
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    p.rect(0., 0., w, h, r, grad(90., DEEP, 0.1, 0x9F1239, 0.88));
    p.rect(0., 0., w, h, r, grad(180., ROSE, 0.14, WINE, 0.42));
    let b = beat(t);
    let (hx, hy) = (w - r - h * 0.95, h * 0.5 + (t * 1.1).sin() * h * 0.025);
    let size = h * 0.74 * (1. + b * 0.08);
    // Bokeh: discs of out-of-focus light drifting about.
    for i in 0..6 {
        let rad = h * (0.08 + hash(i, 1) * 0.1);
        let x = (w * (0.42 + hash(i, 2) * 0.56) + (t * (0.05 + hash(i, 3) * 0.06) + i as f32 * 1.3).sin() * h * 0.3).min(w - r - rad);
        let y = h * (0.22 + hash(i, 4) * 0.56) + (t * 0.11 + i as f32 * 2.).cos() * h * 0.08;
        let a = 0.06 + 0.06 * wave(t * 0.6 + i as f32 * 1.7);
        let color = [PINK, 0xF9A8D4, BLUSH][i % 3];
        p.circle(x, y, rad, solid(color, a));
    }
    // Warm light behind the heart, swelling with each beat.
    p.glow(hx, hy, h * 1.3, RED, 0.38 + b * 0.15);
    p.glow(hx, hy - h * 0.04, h * 0.75, ROSE, 0.4 + b * 0.35);
    rising(p, r, t, false, w);
    ribbon(p, w * 0.4, w - r * 0.6, h * 0.7, h * 0.09, h * 0.085, t);
    // Heart-shaped ripples sent out by each beat.
    for k in 0..2 {
        let age = since(t, k) / 0.75;
        if age < 1. {
            let ring = heart_outline(hx, hy, size * (1.05 + age * 0.7), -0.1, 40);
            let alpha = (1. - age).powi(2) * [0.6, 0.38][k];
            p.line(&closed(ring), (h * 0.035 * (1. - age)).max(0.5), solid(BLUSH, alpha));
        }
    }
    // Laid out around its middle: between beats the heart only bobs, and comes from the cache.
    p.translated(hx, hy, |p| {
        arrow(p, 0., 0., size, -0.42, 1.);
        glossy_heart(p, 0., 0., size, -0.1, 1.);
    });
    // Glints popping on the lobes.
    let (rs, rc) = (-0.1f32).sin_cos();
    for k in 0..2 {
        let life = (t * 0.55 + k as f32 * 0.5).rem_euclid(1.);
        let (u, v) = [(-0.3, -0.27), (0.23, -0.33)][k];
        let (x, y) = (hx + (u * rc - v * rs) * size, hy + (u * rs + v * rc) * size);
        let shine = (life * PI).sin().powi(3);
        p.glow(x, y, h * 0.18, 0xFFFFFF, shine * 0.4);
        p.sparkle(x, y, h * 0.13 * shine, life, solid(0xFFFFFF, shine));
    }
    rising(p, r, t, true, hx - size * 0.6);
    p.sparkles(4, 0.42, w - r, (0.18, 0.64), 70, t, 0xFFFFFF, PINK);
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let b = beat(t);
    // The big heart sits on the upper left of the ring.
    let hero = -FRAC_PI_2 - 0.78;
    if !front {
        p.glow(c, c, c * 1.5, ROSE, 0.3 + b * 0.25);
        // A ring of light thrown out by each beat.
        let age = since(t, 0) / 0.6;
        if age < 1. {
            p.ring(c, c, c + w * (1.2 + age * 3.), (w * 0.4 * (1. - age)).max(0.4), BLUSH, (1. - age).powi(2) * 0.6);
        }
        // The band under the hearts.
        p.ring(c, c, c + w * 1.05, w * 1.05, 0x9F1239, 1.);
        p.ring(c, c, c + w * 0.7, w * 0.35, ROSE, 0.85);
        p.ring(c, c, c + w * 0.32, (w * 0.16).max(0.4), CREAM, 0.75);
        p.ring(c, c, c + w * 1.12, (w * 0.14).max(0.4), DEEP, 0.9);
        // Glossy hearts all around, the heartbeat running from the big heart down both sides.
        let n = if s >= 70. { 16 } else if s >= 36. { 13 } else { 10 };
        for i in 0..n {
            let a = hero + (i as f32 + 0.5) / n as f32 * TAU;
            let along = (a - hero).rem_euclid(TAU) / PI;
            let d = if along > 1. { 2. - along } else { along };
            let bi = beat(t - d * 0.22);
            let size = w * 2.15 * (1. + bi * 0.2);
            let (x, y) = polar(c, c, a, c + w * 1.1);
            if bi > 0.05 {
                p.glow(x, y, size * 1.3, ROSE, (bi * 0.6).min(0.6));
            }
            let light = mix(PINK, CREAM, bi.min(1.) * 0.5);
            little_heart(p, x, y, size, a + FRAC_PI_2, light, RED, 1., true);
        }
    } else {
        let size = s * 0.3 * (1. + b * 0.1);
        let (x, y) = polar(c, c, hero, c + w * 0.9);
        p.glow(x, y, size * 1.15, ROSE, 0.35 + b * 0.35);
        if s >= 50. {
            arrow(p, x, y, size, -0.55, 1.);
        }
        glossy_heart(p, x, y, size, -0.32, 1.);
        let life = (t * 0.5).rem_euclid(1.);
        let shine = (life * PI).sin().powi(3);
        let (gx, gy) = (x - size * 0.2, y - size * 0.24);
        p.glow(gx, gy, s * 0.08, 0xFFFFFF, shine * 0.5);
        p.sparkle(gx, gy, s * 0.07 * shine, life, solid(0xFFFFFF, shine));
        // Little hearts floating up beside the photo.
        for i in 0..4 {
            let life = (t * (0.32 + hash(i, 23) * 0.12) + hash(i, 24)).rem_euclid(1.);
            let side = if i % 2 == 0 { 1. } else { -1. };
            let x = c + side * (c + w * (1.2 + hash(i, 25) * 0.8)) + (life * 8. + i as f32).sin() * w * 0.6;
            let y = s * (1.05 - life * 0.9);
            let size = s * (0.1 + hash(i, 26) * 0.05);
            let a = fade(life);
            p.glow(x, y, size, ROSE, a * 0.4);
            little_heart(p, x, y, size, side * 0.25, if i % 3 == 0 { CREAM } else { PINK }, RED, a, false);
        }
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let b = beat(t);
    // The whole card warms up with each heartbeat.
    p.glow_box(w * 0.5, h, w * 0.65, h * 0.2, RED, 0.08 + b * 0.08);
    p.glow_box(w * 0.5, 0., w * 0.6, h * 0.14, ROSE, 0.05 + b * 0.06);
    // Bokeh discs.
    for i in 0..7 {
        let rad = 8. + hash(i, 60) * 14.;
        let x = (w * hash(i, 61) + (t * (0.04 + hash(i, 62) * 0.04) + i as f32).sin() * 24.).clamp(radius + rad, (w - radius - rad).max(radius + rad));
        let y = h * (0.1 + hash(i, 63) * 0.85) + (t * 0.09 + i as f32 * 2.).cos() * 14.;
        let a = 0.03 + 0.03 * wave(t * 0.5 + i as f32 * 1.9);
        let color = [PINK, 0xF9A8D4, BLUSH][i % 3];
        p.circle(x, y, rad, solid(color, a));
    }
    // Hearts rising, mostly along the sides.
    for i in 0..14 {
        let life = (t * (0.05 + hash(i, 64) * 0.05) + hash(i, 65)).rem_euclid(1.);
        let s = 7. + hash(i, 66) * 9.;
        let u = hash(i, 67);
        let fx = if u < 0.42 { u / 0.42 * 0.2 } else if u > 0.58 { 0.8 + (u - 0.58) / 0.42 * 0.2 } else { 0.2 + (u - 0.42) / 0.16 * 0.6 };
        let middle = (0.2..0.8).contains(&fx);
        let x = (w * fx + (life * 5. + i as f32).sin() * 10.).clamp(radius + s, (w - radius - s).max(radius + s));
        let y = h * (1.02 - life * 1.06);
        let a = fade(life) * if middle { 0.18 } else { 0.42 };
        let rot = (life * 4. + i as f32).sin() * 0.3;
        if !middle {
            p.glow(x, y, s * 1.3, ROSE, a * 0.5);
        }
        little_heart(p, x, y, s, rot, PINK, RED, a, false);
    }
    // Twinkles.
    for i in 0..4 {
        let phase = (t * 0.3 + i as f32 / 4.) % 1.;
        let life = (phase * PI).sin();
        let n = (t * 0.3 + i as f32 / 4.) as usize * 4 + i;
        let fx = hash(n, 68);
        let fx = if fx < 0.5 { 0.04 + fx * 0.3 } else { 0.66 + (fx - 0.5) * 0.6 };
        let (x, y) = (w * fx, h * (0.1 + hash(n, 69) * 0.85));
        p.glow(x, y, 12., PINK, life * 0.3);
        p.sparkle(x, y, 4.5 * life, 0., solid(0xFFFFFF, life * 0.6));
    }
}
