//! Arco-íris: a glossy rainbow. The nameplate is a seven-band arc standing on two fluffy
//! clouds, with a little golden star sliding over it and a light running along the bands;
//! the avatar border is a wavy rainbow ribbon flowing around the photo with clouds
//! resting on it; the card has a faint rainbow coming in from its right edge and pastel
//! sparkles.

use crate::ui::art::{Paint, Pen, fade, grad, hash, polar, shows, smoothstep, solid, wave};
use crate::ui::picker::hsv_to_rgb;
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Outermost band first.
const BANDS: [u32; 7] = [0xEF4444, 0xF97316, 0xFACC15, 0x22C55E, 0x0EA5E9, 0x6366F1, 0xA855F7];

/// Puffs of a cloud (x, y, radius), in fractions of its width around the middle of its
/// flat base; back ones first.
const PUFFS: [(f32, f32, f32); 5] = [(-0.12, -0.15, 0.22), (0.15, -0.19, 0.25), (-0.32, -0.05, 0.16), (0.35, -0.06, 0.15), (0.03, -0.04, 0.2)];

/// A fluffy cloud `s` wide whose flat base is centered at (x, y): a soft lavender
/// outline and shadow, puffs lit from the top and a shine on the biggest one.
fn cloud(p: &mut Pen, x: f32, y: f32, s: f32, alpha: f32) {
    if !(s >= 2.) || !shows(alpha) {
        return;
    }
    let edge = (s * 0.025).max(0.6);
    let drop = s * 0.035;
    let base = |p: &mut Pen, grow: f32, dy: f32, bg: Paint| {
        p.rect(x - s * 0.46 - grow, y - s * 0.13 - grow + dy, s * 0.92 + grow * 2., s * 0.15 + grow * 2., s * 0.075 + grow, bg);
    };
    base(p, edge, drop, solid(0x6D28D9, alpha * 0.35));
    for &(u, v, k) in &PUFFS {
        p.circle(x + u * s, y + v * s + drop, k * s + edge, solid(0x6D28D9, alpha * 0.35));
    }
    base(p, 0., 0., grad(180., 0xFFFFFF, alpha, 0xDDD6FE, alpha));
    for &(u, v, k) in &PUFFS {
        p.circle(x + u * s, y + v * s, k * s, grad(180., 0xFFFFFF, alpha, 0xE0E7FF, alpha));
    }
    p.glow_box(x + s * 0.08, y - s * 0.32, s * 0.16, s * 0.07, 0xFFFFFF, alpha * 0.9);
}

/// The seven bands between angles `from` and `to` around (cx, cy), the outer edge at
/// `outer`, each `band` thick, lighter towards the top.
fn arc_bands(p: &mut Pen, cx: f32, cy: f32, outer: f32, band: f32, from: f32, to: f32, alpha: f32) {
    let steps = ((to - from).abs() * outer / 4.).ceil().clamp(8., 48.) as usize;
    let mut points = Vec::with_capacity(steps * 2 + 2);
    for (i, &color) in BANDS.iter().enumerate() {
        let r0 = outer - i as f32 * band;
        let r1 = (r0 - band - 0.4).max(0.);
        points.clear();
        for k in 0..=steps {
            let a = from + (to - from) * k as f32 / steps as f32;
            points.push((cx + r0 * a.cos(), cy + r0 * a.sin()));
        }
        for k in (0..=steps).rev() {
            let a = from + (to - from) * k as f32 / steps as f32;
            points.push((cx + r1 * a.cos(), cy + r1 * a.sin()));
        }
        p.poly(&points, grad(180., mix(color, 0xFFFFFF, 0.42), alpha, mix(color, 0xFFFFFF, 0.08), alpha));
    }
}

/// A light fading out both ways from angle `at` along a circle.
fn shine(p: &mut Pen, cx: f32, cy: f32, r: f32, at: f32, len: f32, width: f32, alpha: f32) {
    p.trail(cx, cy, r, at, len, width, 0xFFFFFF, alpha);
    p.trail(cx, cy, r, at, -len, width, 0xFFFFFF, alpha);
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let hue = (t * 24.) % 360.;
    // Twilight sky, deepening to the right, with a warm blush low down.
    p.rect(0., 0., w, h, r, grad(90., 0x1F1646, 0.1, 0x3B1D78, 0.82));
    p.rect(0., 0., w, h, r, grad(180., 0x0C4A6E, 0., 0xDB2777, 0.26));

    let outer = h * 0.98;
    let band = h * 0.062;
    let mid = outer - band * 3.5;
    let (cx, cy) = (w - r * 0.4 - h * 1.2, h * 1.16);
    p.glow_box(cx, cy - outer * 0.62, outer * 1.25, outer * 0.62, hsv_to_rgb(hue, 0.45, 1.), 0.3);
    p.glow_box(cx, cy - outer * 0.75, outer * 0.8, outer * 0.35, 0xFFFFFF, 0.12);

    // Tiny stars twinkling in the dusk.
    let from = w * 0.34;
    for i in 0..12 {
        let x = from + (w - from - r) * hash(i, 1);
        let y = h * (0.06 + hash(i, 2) * 0.55);
        let twinkle = wave(t * (1.2 + hash(i, 3) * 2.) + i as f32 * 1.9).powi(2);
        let reveal = ((x - from) / (w * 0.15).max(1.)).clamp(0., 1.);
        p.circle(x, y, 0.45 + hash(i, 4) * 0.6, solid(0xFFFFFF, (0.15 + twinkle * 0.7) * reveal));
    }
    // Little clouds drifting far behind.
    for i in 0..2 {
        let lap = (t * 0.018 + hash(i, 5)) % 1.;
        let x = from + (w - from + h) * lap - h * 0.5;
        let y = h * (0.3 + i as f32 * 0.22);
        let alpha = 0.16 * fade(lap) * ((x - from) / (h * 0.5).max(1.)).clamp(0., 1.);
        let s = h * (0.38 - i as f32 * 0.08);
        p.rect(x - s * 0.5, y - s * 0.1, s, s * 0.2, s * 0.1, solid(0xE0E7FF, alpha));
        p.circle(x - s * 0.12, y - s * 0.1, s * 0.2, solid(0xE0E7FF, alpha));
        p.circle(x + s * 0.15, y - s * 0.06, s * 0.15, solid(0xE0E7FF, alpha));
    }

    // The rainbow: seven glossy bands, a bright rim, a darker inner edge and a shine on
    // its shoulder.
    arc_bands(p, cx, cy, outer, band, PI, TAU, 0.95);
    let rim = (band * 0.22).max(0.6);
    p.arc(cx, cy, outer - rim * 0.4, PI, TAU, rim, solid(0xFFFFFF, 0.5));
    p.arc(cx, cy, outer - band * 7. + rim * 0.3, PI, TAU, rim, solid(0x4C1D95, 0.45));
    shine(p, cx, cy, outer - band * 1.2, PI * 1.3, 0.32, band * 0.7, 0.4);
    // A light running along the bands behind the star that slides over them.
    let period = 5.2;
    let ride = (t / period).fract() / 0.55;
    if ride < 1. {
        let ease = smoothstep(ride);
        let a = PI + 0.32 + ease * (PI - 0.64);
        let show = (ride / 0.12).min((1. - ride) / 0.12).clamp(0., 1.);
        p.trail(cx, cy, mid, a, 0.55, band * 6.5, 0xFFFFFF, 0.32 * show);
        let (gx, gy) = (cx + a.cos() * mid, cy + a.sin() * mid);
        p.glow(gx, gy, band * 4., 0xFFFFFF, 0.35 * show);
        // The star, with sparkles dropping off behind it.
        let sr = h * 0.11;
        let (sx, sy) = (cx + a.cos() * (outer + sr * 0.55), cy + a.sin() * (outer + sr * 0.55));
        for k in 1..4 {
            let back = a - k as f32 * 0.09;
            let fall = k as f32 * h * 0.035;
            let (x, y) = (cx + back.cos() * (outer + sr * 0.3), cy + back.sin() * (outer + sr * 0.3) + fall);
            let size = sr * (0.55 - k as f32 * 0.12);
            p.sparkle(x, y, size, t * 2. + k as f32, solid(hsv_to_rgb(hue + k as f32 * 70., 0.35, 1.), show * (1. - k as f32 * 0.25)));
        }
        p.glow(sx, sy, sr * 2.6, 0xFDE68A, 0.55 * show);
        let spin = a + FRAC_PI_2;
        p.star(sx, sy, sr * 1.18, 0.5, 5, spin, solid(0xB45309, 0.9 * show));
        p.star(sx, sy, sr, 0.5, 5, spin, grad(180., 0xFEF9C3, show, 0xF59E0B, show));
        p.circle(sx - sr * 0.22, sy - sr * 0.25, sr * 0.16, solid(0xFFFFFF, 0.85 * show));
    }
    // Glints popping on the bands.
    for i in 0..2 {
        let cyc = t * 0.55 + i as f32 * 0.5;
        let life = cyc.fract();
        let n = cyc.floor() as usize * 2 + i;
        let a = PI + 0.35 + hash(n, 6) * (PI - 0.7);
        let rr = outer - band * (0.5 + hash(n, 7) * 6.);
        let k = (life * PI).sin().powi(2);
        let (x, y) = (cx + a.cos() * rr, cy + a.sin() * rr);
        p.sparkle(x, y, band * 1.6 * k, 0., solid(0xFFFFFF, k));
    }

    // Clouds at its feet, bobbing gently.
    let bob = |k: f32| (t * 1.1 + k).sin() * h * 0.015;
    cloud(p, cx - mid - h * 0.04, h * 0.95 + bob(0.), h * 0.78, 1.);
    cloud(p, cx + mid + h * 0.06, h * 0.92 + bob(2.), h * 0.64, 1.);

    // Pastel sparkles coming and going around it.
    for i in 0..4 {
        let cyc = t * (0.42 + hash(i, 8) * 0.2) + hash(i, 9) * 3.;
        let phase = cyc % 2.;
        if phase >= 1. {
            continue;
        }
        let life = (phase * PI).sin();
        let n = cyc.floor() as usize * 4 + i;
        let x = w * (0.42 + hash(n, 10) * 0.54) - r * 0.5;
        let y = h * (0.12 + hash(n, 11) * 0.5);
        let color = hsv_to_rgb(hue + i as f32 * 90., 0.45, 1.);
        let s = h * (0.07 + hash(i, 12) * 0.05) * life;
        p.glow(x, y, s * 2.6, color, life * 0.5);
        p.sparkle(x, y, s, phase * 0.5, solid(mix(color, 0xFFFFFF, 0.6), life));
    }
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let band = w * 0.27;
    let inner = c - w * 0.05;
    let outer = inner + band * 7.;
    // The ribbon ripples more towards its outer edge.
    let flow = |a: f32, k: f32| (a * 5. - t * 1.7).sin() * w * 0.3 * k + (a * 3. + t * 1.1).sin() * w * 0.12 * k;
    if !front {
        let hue = (t * 40.) % 360.;
        p.glow(c, c, c * 1.6, hsv_to_rgb(hue, 0.55, 1.), 0.42);
        p.glow(c, c, c * 1.3, hsv_to_rgb(hue + 180., 0.4, 1.), 0.2);
        let steps = ((TAU * outer / 4.).ceil() as usize).clamp(24, 72);
        let mut points = Vec::with_capacity(steps * 2 + 2);
        for (i, &color) in BANDS.iter().enumerate() {
            let (k0, k1) = ((7 - i) as f32 / 7., (6 - i) as f32 / 7.);
            let (r0, r1) = (inner + band * (7 - i) as f32, inner + band * (6 - i) as f32 - 0.35);
            points.clear();
            for j in 0..=steps {
                let a = j as f32 / steps as f32 * TAU;
                points.push(polar(c, c, a, r0 + flow(a, k0)));
            }
            for j in (0..=steps).rev() {
                let a = j as f32 / steps as f32 * TAU;
                points.push(polar(c, c, a, (r1 + flow(a, k1)).max(0.)));
            }
            p.poly(&points, grad(160., mix(color, 0xFFFFFF, 0.42), 1., mix(color, 0xFFFFFF, 0.05), 1.));
            if i == 0 {
                // A glossy rim along the outer edge.
                let rim: Vec<_> = points.iter().take(steps + 1).copied().collect();
                p.line(&rim, (w * 0.12).max(0.5), solid(0xFFFFFF, 0.45));
            }
        }
        // Gloss on the top left, a shade on the lower right, and a sheen flowing round.
        shine(p, c, c, inner + band * 5., PI * 1.22, 0.5, band * 2., 0.5);
        p.trail(c, c, inner + band * 3.5, PI * 0.25, 0.7, band * 6., 0x1E1B4B, 0.12);
        p.trail(c, c, inner + band * 3.5, PI * 0.25, -0.7, band * 6., 0x1E1B4B, 0.12);
        let head = t * 1.3;
        p.trail(c, c, inner + band * 3.5, head, 1.3, band * 5.5, 0xFFFFFF, 0.3);
        p.ring(c, c, inner + 0.5, (w * 0.12).max(0.5), 0x4C1D95, 0.55);
        // Tiny stars twinkling around it.
        for i in 0..6 {
            let a = hash(i, 20) * TAU + t * 0.08;
            let (x, y) = polar(c, c, a, outer + w * (0.9 + hash(i, 21) * 1.4));
            let twinkle = wave(t * (1.5 + hash(i, 22) * 2.) + i as f32 * 1.3).powi(2);
            p.circle(x, y, (s * 0.012).max(0.5) * (0.7 + hash(i, 23) * 0.6), solid(0xFFFFFF, 0.25 + twinkle * 0.7));
        }
    } else {
        // Two clouds resting on the ribbon, bobbing.
        let bob = |k: f32| (t * 1.2 + k).sin() * s * 0.012;
        let (x, y) = polar(c, c, PI * 0.76, outer - w * 0.3);
        cloud(p, x - s * 0.02, y + s * 0.08 + bob(0.), s * 0.46, 1.);
        let (x, y) = polar(c, c, -PI * 0.22, outer + w * 0.1);
        cloud(p, x + s * 0.02, y + s * 0.05 + bob(1.7), s * 0.34, 1.);
        // A sparkle popping somewhere on the ribbon.
        let cyc = t * 0.7;
        let life = cyc.fract();
        let n = cyc.floor() as usize;
        let a = -FRAC_PI_2 + (hash(n, 24) - 0.5) * 2.6;
        let (x, y) = polar(c, c, a, inner + band * (2. + hash(n, 25) * 4.));
        let k = (life * PI).sin().powi(2);
        p.glow(x, y, s * 0.1, 0xFFFFFF, k * 0.6);
        p.sparkle(x, y, s * 0.075 * k, 0., solid(0xFFFFFF, k));
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let hue = (t * 18.) % 360.;
    for i in 0..3 {
        let a = t * (0.1 + i as f32 * 0.04) + i as f32 * 2.1;
        let color = hsv_to_rgb(hue + i as f32 * 120., 0.6, 1.);
        p.glow_box(w * (0.5 + a.cos() * 0.35), h * (0.5 + a.sin() * 0.32), w * 0.32, h * 0.14, color, 0.13);
    }
    // A faint rainbow coming in from the right edge, beside the name, a light running
    // along it now and then and a cloud at its foot.
    let (ax, ay, ar) = (w * 0.98, h * 0.66, w * 0.3);
    let band = ar * 0.05;
    arc_bands(p, ax, ay, ar, band, PI, PI * 1.56, 0.17);
    let lap = (t * 0.11).fract();
    if lap < 0.35 {
        let k = lap / 0.35;
        let show = (k / 0.2).min((1. - k) / 0.2).clamp(0., 1.);
        p.trail(ax, ay, ar - band * 3.5, PI * 1.02 + k * PI * 0.5, 0.45, band * 6., 0xFFFFFF, 0.16 * show);
    }
    // A misty cloud at its foot.
    let (fx, fy) = (ax - ar + band * 3.5, ay - band * 0.6 + (t * 0.9).sin() * 1.5);
    for (u, v, k, a) in [(-0.55, 0.12, 0.55, 0.32), (0.5, 0.08, 0.6, 0.32), (0., -0.22, 0.75, 0.42), (0., 0.2, 0.65, 0.3)] {
        p.glow_box(fx + u * band * 4., fy + v * band * 4., band * 4. * k, band * 3. * k, 0xF5F3FF, a);
    }
    // Pastel sparkles rising slowly and tiny twinkles.
    for i in 0..9 {
        let life = (t * (0.05 + hash(i, 32) * 0.05) + hash(i, 33)) % 1.;
        let x = w * (0.04 + hash(i, 34) * 0.92) + (life * 5. + i as f32).sin() * 10.;
        let y = h * (1.02 - life * 1.04);
        let alpha = fade(life) * (x.min(w - x) / radius.max(1.)).clamp(0., 1.);
        let color = hsv_to_rgb(hue + i as f32 * 40., 0.45, 1.);
        p.glow(x, y, 8., color, alpha * 0.4);
        p.sparkle(x, y, 2.5 + hash(i, 35) * 2.5, life * 3., solid(mix(color, 0xFFFFFF, 0.5), alpha * 0.7));
    }
    for i in 0..16 {
        let (x, y) = (radius + (w - radius * 2.) * hash(i, 36), radius + (h - radius * 2.) * hash(i, 37));
        let twinkle = wave(t * (0.8 + hash(i, 38) * 2.) + i as f32 * 1.7).powi(2);
        p.circle(x, y, 0.5 + hash(i, 39) * 0.6, solid(hsv_to_rgb(hue + i as f32 * 25., 0.25, 1.), 0.08 + twinkle * 0.3));
    }
}
