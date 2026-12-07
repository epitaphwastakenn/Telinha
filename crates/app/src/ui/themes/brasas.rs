//! Brasas: a campfire at night. The nameplate is a crackling fire on crossed logs ringed
//! by stones, throwing embers and heat haze into the dark; the avatar border is a ring of
//! living flames fed by two logs; the card layer is a low fire glowing along its bottom
//! with embers drifting up.

use crate::ui::art::{Pen, css_angle, fade, grad, hash, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Fire flicker: an irregular 0..1 that never sits still.
fn flicker(t: f32, salt: f32) -> f32 {
    wave(t * 7.3 + salt) * 0.45 + wave(t * 12.9 + salt * 2.3) * 0.3 + wave(t * 2.7 + salt * 0.7) * 0.25
}

/// Now and then the fire flares up for a moment (0 most of the time, up to 1).
fn flare(t: f32) -> f32 {
    let c = (t * 0.16) % 1.;
    (-(c - 0.5).powi(2) / 0.0035).exp()
}

/// Layered fire `s` tall rising from (cx, base): dark red outer tongues, then orange,
/// amber and a pale hot core, every tongue swaying and flickering on its own.
fn fire(p: &mut Pen, cx: f32, base: f32, s: f32, t: f32, boost: f32) {
    // (x offset, lean, length) per tongue, in fractions of `s`.
    const OUTER: [(f32, f32, f32); 6] = [(-0.32, -0.5, 0.46), (-0.2, -0.24, 0.72), (-0.06, -0.06, 0.94), (0.07, 0.08, 1.), (0.2, 0.26, 0.7), (0.32, 0.5, 0.44)];
    const MIDDLE: [(f32, f32, f32); 5] = [(-0.22, -0.32, 0.54), (-0.1, -0.12, 0.78), (0.02, 0.02, 0.86), (0.13, 0.16, 0.72), (0.24, 0.34, 0.5)];
    const INNER: [(f32, f32, f32); 4] = [(-0.13, -0.18, 0.5), (-0.03, -0.04, 0.66), (0.07, 0.08, 0.6), (0.15, 0.2, 0.42)];
    const CORE: [(f32, f32, f32); 3] = [(-0.06, -0.08, 0.34), (0.02, 0.02, 0.42), (0.08, 0.1, 0.3)];
    let layers: [(&[(f32, f32, f32)], f32, u32, u32, f32); 4] = [
        (&OUTER, 0.3, 0xB91C1C, 0xF97316, 0.25),
        (&MIDDLE, 0.26, 0xEA580C, 0xFBBF24, 0.35),
        (&INNER, 0.2, 0xFBBF24, 0xFEF08A, 0.45),
        (&CORE, 0.13, 0xFFFFFF, 0xFEF9C3, 0.55),
    ];
    for (k, (tongues, width, from, to, tip)) in layers.into_iter().enumerate() {
        for (i, &(dx, lean, len)) in tongues.iter().enumerate() {
            let salt = i as f32 * 1.9 + k as f32 * 3.1;
            let f = flicker(t, salt);
            let sway = (t * 2.4 + salt).sin() * 0.15 + (t * 5.3 + salt * 1.3).sin() * 0.05 + lean;
            let norm = (1. + sway * sway).sqrt();
            let length = s * len * (0.78 + f * 0.32) * (1. + boost * 0.25);
            let wide = s * width * (0.9 + f * 0.15);
            p.flame(cx + dx * s, base, sway / norm, -1. / norm, length, wide, grad(0., from, 1., to, tip));
        }
    }
    // Wisps of flame breaking off the top and vanishing.
    for k in 0..3 {
        let phase = t * 1.25 + k as f32 / 3.;
        let life = phase % 1.;
        let n = phase as usize * 3 + k;
        let x = cx + (hash(n, 3) - 0.5) * s * 0.36 + (life * 4. + k as f32).sin() * s * 0.04;
        let y = base - s * (0.5 + life * 0.55);
        let size = s * 0.2 * (1. - life);
        p.flame(x, y + size * 0.4, 0., -1., size, size * 0.5, grad(0., 0xF97316, fade(life) * 0.9, 0xFDE047, 0.));
    }
}

/// A log from `a` to `b`, `thick` across, lit from above by the fire, with its cut end
/// (showing the rings) at `a` and embers glowing in its cracks.
fn log(p: &mut Pen, a: (f32, f32), b: (f32, f32), thick: f32, lit: f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    if !(len > 1. && thick > 0.5) {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    // The side facing up.
    let (nx, ny) = if ux > 0. { (uy, -ux) } else { (-uy, ux) };
    let half = thick / 2.;
    let at = |u: f32, v: f32| (a.0 + ux * u + nx * v, a.1 + uy * u + ny * v);
    let mut body = vec![at(0., half), at(len, half)];
    for i in 1..6 {
        let k = i as f32 / 6. * PI;
        body.push(at(len + k.sin() * half * 0.45, half * k.cos()));
    }
    body.push(at(len, -half));
    body.push(at(0., -half));
    p.poly(&body, grad(css_angle(-nx, -ny), 0xA0603A, 1., 0x2A160C, 1.));
    let fine = (thick * 0.07).max(0.45);
    // Bark.
    p.line(&[at(len * 0.18, half * 0.3), at(len * 0.62, half * 0.22)], fine, solid(0x2A140A, 0.75));
    p.line(&[at(len * 0.36, -half * 0.35), at(len * 0.9, -half * 0.28)], fine, solid(0x2A140A, 0.75));
    // Firelight along the top.
    p.line(&[at(len * 0.1, half * 0.7), at(len * 0.97, half * 0.62)], thick * 0.16, solid(0xFDBA74, 0.4 + lit * 0.4));
    // An ember crack.
    let (gx, gy) = at(len * 0.66, -half * 0.05);
    p.glow(gx, gy, thick * 1.1, 0xF97316, 0.3 + lit * 0.4);
    p.line(&[at(len * 0.58, half * 0.15), at(len * 0.65, -half * 0.25), at(len * 0.73, half * 0.05)], fine * 1.5, solid(0xFDE68A, 0.55 + lit * 0.45));
    let mut rim = body.clone();
    rim.push(body[0]);
    p.line(&rim, fine, solid(0x1A0904, 0.9));
    // The cut end, turned towards us, its rings showing.
    let tilt = uy.atan2(ux);
    let cap = Pen::ellipse_points(a.0, a.1, half * 0.55, half * 1.02, tilt, 0., TAU, 18);
    p.poly(&cap, grad(css_angle(-nx, -ny), 0xFCD9A6, 1., 0xB9783F, 1.));
    let ring = Pen::ellipse_points(a.0, a.1, half * 0.32, half * 0.6, tilt, 0., TAU, 14);
    p.line(&ring, fine * 0.9, solid(0x9A5B2A, 0.75));
    p.circle(a.0, a.1, (half * 0.14).max(0.4), solid(0x7C4A1E, 0.8));
    let mut edge = cap.clone();
    edge.push(cap[0]);
    p.line(&edge, fine, solid(0x4A2412, 0.95));
}

/// A rounded stone, its top warmed by the fire.
fn stone(p: &mut Pen, x: f32, y: f32, rx: f32, ry: f32, lit: f32) {
    p.rect(x - rx, y - ry, rx * 2., ry * 2., ry, grad(180., mix(0x78716C, 0xFB923C, 0.25 + lit * 0.2), 1., 0x1C1917, 1.));
    p.rect(x - rx * 0.55, y - ry * 0.85, rx * 1.1, ry * 0.45, ry * 0.22, solid(0xFED7AA, 0.12 + lit * 0.12));
}

/// An ember: a hot core in a soft glow, cooling from yellow to red as it rises.
fn ember(p: &mut Pen, x: f32, y: f32, size: f32, life: f32, alpha: f32) {
    let a = fade(life) * alpha;
    if a <= 0.01 {
        return;
    }
    p.glow(x, y, size * 4.5, 0xF97316, a * 0.5);
    p.circle(x, y, size, solid(mix(0xFEF08A, 0xF97316, life), a));
}

/// A pine standing in the dark at (x, base), `tall` high, its side facing the fire
/// (`toward` -1 left, 1 right) catching the light.
fn pine(p: &mut Pen, x: f32, base: f32, tall: f32, toward: f32, lit: f32) {
    let ink = solid(0x14060A, 0.96);
    p.rect(x - tall * 0.025, base - tall * 0.16, tall * 0.05, tall * 0.18, 0., ink);
    for k in 0..4 {
        let f = k as f32 / 4.;
        let y = base - tall * (0.1 + f * 0.6);
        let half = tall * 0.24 * (1. - f * 0.62);
        let top = y - tall * 0.34;
        p.poly(&[(x - half, y), (x - half * 0.25, y - tall * 0.04), (x, top), (x + half * 0.25, y - tall * 0.04), (x + half, y)], ink);
        let edge = [(x, top + tall * 0.02), (x + toward * half * 0.95, y - tall * 0.01)];
        p.line(&edge, (tall * 0.018).max(0.5), solid(0xF97316, (0.18 + lit * 0.14) * (1. - f * 0.4)));
    }
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let fl = flicker(t, 0.);
    let boost = flare(t);
    // Night, warmed from the right by the fire.
    p.rect(0., 0., w, h, r, grad(90., 0x1F0707, 0.1, 0x2A0B06, 0.92));
    p.rect(0., 0., w, h, r, grad(180., 0x0A0310, 0.4, 0x7C2D12, 0.3));
    let s = h * 0.92;
    let cx = w - r - s * 0.86;
    let base = h * 0.86;
    // Stars, dimmer near the fire.
    for i in 0..10 {
        let x = w * (0.4 + hash(i, 1) * 0.58);
        let y = h * (0.05 + hash(i, 2) * 0.42);
        let near_fire = ((x - cx).abs() / (s * 0.7)).min(1.);
        let twinkle = wave(t * (1. + hash(i, 3) * 2.) + i as f32 * 1.7).powi(2);
        p.circle(x, y, 0.45 + hash(i, 4) * 0.6, solid(0xFFEDD5, (0.15 + twinkle * 0.55) * near_fire * ((x / w - 0.38) / 0.1).clamp(0., 1.)));
    }
    // Pines in the dark around the camp.
    for (dx, tall, toward) in [(-1.05, 0.95, 1.), (-0.78, 0.7, 1.), (0.62, 0.78, -1.)] {
        let x = cx + dx * s;
        if x > w * 0.42 {
            pine(p, x, base + s * 0.08, h * tall, toward, fl);
        }
    }
    // Firelight: a wide warm wash, then the hot heart of the fire.
    p.glow_box(cx, base - s * 0.3, s * 2.4, s * 1.1, 0xC2410C, 0.42 + fl * 0.1 + boost * 0.15);
    p.glow(cx, base - s * 0.36, s * 0.95, 0xF97316, 0.42 + fl * 0.14 + boost * 0.2);
    // Smoke curling up and drifting off.
    for k in 0..3 {
        let life = (t * 0.12 + k as f32 / 3.) % 1.;
        let x = cx - life * s * 1.2 + (life * 6. + k as f32).sin() * s * 0.08;
        let y = base - s * (0.95 + life * 0.35);
        p.glow_box(x, y, s * (0.25 + life * 0.35), s * (0.12 + life * 0.1), 0xA8A29E, fade(life) * 0.1);
    }
    // The ground, darker away from the fire.
    let ground = move |x: f32| base + s * 0.06 + (x / h * 1.3).sin() * h * 0.015;
    p.band(0., w, r, ground, move |_| h, grad(180., 0x0C0302, 0.2, 0x0C0302, 0.85));
    p.glow_box(cx, base + s * 0.1, s * 1.6, s * 0.2, 0xEA580C, 0.45 + fl * 0.15);
    // Embers glowing on the ground.
    for i in 0..5 {
        let x = cx + (hash(i, 12) - 0.5) * s * 1.9;
        let y = base + s * (0.1 + hash(i, 13) * 0.05);
        let pulse = wave(t * (1.5 + hash(i, 14)) + i as f32 * 2.);
        p.glow(x, y, s * 0.06, 0xF97316, 0.3 + pulse * 0.3);
        p.circle(x, y, (s * 0.012).max(0.5), solid(0xFDBA74, 0.4 + pulse * 0.6));
    }
    // Heat haze rippling above the flames.
    for k in 0..3 {
        let life = (t * 0.45 + k as f32 / 3.) % 1.;
        let y = base - s * (0.88 + life * 0.5);
        let haze: Vec<_> = (0..=12)
            .map(|i| {
                let f = i as f32 / 12.;
                (cx + (f - 0.5) * s * (0.45 + life * 0.3), y + (f * 9. + t * 6. + k as f32 * 2.).sin() * s * 0.025)
            })
            .collect();
        p.line(&haze, (s * 0.014).max(0.5), solid(0xFED7AA, fade(life) * 0.16));
    }
    fire(p, cx, base - s * 0.03, s, t, boost);
    p.glow(cx, base - s * 0.2, s * 0.4, 0xFDE68A, 0.3 + fl * 0.15 + boost * 0.2);
    // Glowing coals under the logs.
    for i in 0..5 {
        let x = cx + (i as f32 - 2.) * s * 0.07;
        let pulse = wave(t * 2.3 + i as f32 * 1.7);
        p.circle(x, base + s * 0.02 - (2. - (i as f32 - 2.).abs()) * s * 0.012, s * 0.042, solid(mix(0xDC2626, 0xFDE68A, pulse), 1.));
    }
    // Two logs crossed under the fire, with small flames licking over them.
    let th = s * 0.14;
    log(p, (cx - s * 0.5, base + s * 0.06), (cx + s * 0.36, base - s * 0.08), th, fl);
    log(p, (cx + s * 0.52, base + s * 0.08), (cx - s * 0.34, base - s * 0.06), th, fl);
    for (k, dx) in [-0.07f32, 0.08].into_iter().enumerate() {
        let f = flicker(t, 5. + k as f32 * 2.);
        let sway = (t * 3. + k as f32 * 2.).sin() * 0.2;
        let norm = (1. + sway * sway).sqrt();
        p.flame(cx + dx * s, base - s * 0.03, sway / norm, -1. / norm, s * (0.22 + f * 0.1), s * 0.11, grad(0., 0xF97316, 1., 0xFEF08A, 0.3));
    }
    // Stones around the fire.
    for (dx, dy, rx, ry) in [(-0.72, 0.13, 0.11, 0.07), (-0.6, 0.17, 0.08, 0.06), (0.64, 0.17, 0.08, 0.06), (0.75, 0.12, 0.08, 0.065)] {
        stone(p, cx + dx * s, base + dy * s, rx * s, ry * s, fl);
    }
    // Embers rising and drifting off with the breeze.
    let grain = (h / 44.).clamp(0.8, 1.8);
    for i in 0..18 {
        let speed = 0.2 + hash(i, 5) * 0.3;
        let life = (t * speed + hash(i, 6)) % 1.;
        let x = cx + (hash(i, 7) - 0.5) * s * 0.55 + (life * 5. + i as f32).sin() * s * 0.1 - life * life * s * (0.4 + hash(i, 8) * 1.6);
        let y = base - s * 0.3 - life * (base - s * 0.15);
        let edge = ((x - w * 0.3) / (w * 0.12)).clamp(0., 1.);
        ember(p, x, y, (0.6 + hash(i, 9) * 0.8) * grain, life, edge);
    }
    // Sparks popping out of the fire.
    for k in 0..3 {
        let phase = t * 0.85 + k as f32 / 3.;
        let life = phase % 1.;
        let n = phase as usize * 3 + k;
        let (x, y) = (cx + (hash(n, 10) - 0.5) * s * 0.7, base - s * (0.4 + hash(n, 11) * 0.55));
        let glint = (life * PI).sin().powi(3);
        p.glow(x, y, s * 0.18, 0xFDBA74, glint * 0.5);
        p.sparkle(x, y, s * 0.08 * glint, life, solid(0xFFFBEB, glint));
    }
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let fl = flicker(t, 0.);
    let boost = flare(t);
    let ring_r = c + w * 1.1;
    if !front {
        p.glow(c, c * 0.75, c * 1.75, 0xEA580C, 0.4 + fl * 0.12 + boost * 0.15);
        p.glow(c, c, c * 1.3, 0xDC2626, 0.3);
        // Living flames all around but the bottom, where the logs feed them: three
        // layers, tallest on top, with a surge running around the ring.
        let base_r = c + w * 0.55;
        let layers = [(15, 0., 0.24, 1., 0xB91C1C, 0xF97316, 0.15), (15, 0.5, 0.18, 0.78, 0xEA580C, 0xFBBF24, 0.3), (11, 0.25, 0.12, 0.52, 0xFBBF24, 0xFEF9C3, 0.45)];
        for (k, (n, offset, width, reach, from, to, tip)) in layers.into_iter().enumerate() {
            for i in 0..n {
                let a = (i as f32 + offset) / n as f32 * TAU - FRAC_PI_2;
                let down = a.sin();
                if down > 0.6 {
                    continue;
                }
                let salt = i as f32 * 2.3 + k as f32 * 1.1;
                let f = flicker(t, salt);
                let surge = wave(t * 3. - a * 2.);
                let (bx, by) = (c + a.cos() * base_r, c + a.sin() * base_r);
                let sway = (t * 2.2 + salt).sin() * 0.25;
                let (ox, oy) = (a.cos() + sway * 0.4, a.sin() - 1.25);
                let norm = (ox * ox + oy * oy).sqrt().max(0.001);
                let up = 0.45 + 0.55 * (-down).max(0.);
                let len = s * (0.16 + f * 0.1 + surge * 0.06) * up * reach * (1. + boost * 0.3) + w;
                p.flame(bx, by, ox / norm, oy / norm, len, s * width, grad(0., from, 1., to, tip));
            }
        }
        // The ring: glowing charcoal with heat running around it.
        p.ring(c, c, ring_r, w * 1.3, 0x7C2D12, 1.);
        p.ring(c, c, ring_r - w * 0.2, w * 0.75, 0xF97316, 0.8 + fl * 0.2);
        p.ring(c, c, ring_r - w * 0.4, (w * 0.3).max(0.6), 0xFEF08A, 0.45 + fl * 0.35);
        for k in 0..2 {
            let head = t * 1.4 + k as f32 * PI;
            p.trail(c, c, ring_r - w * 0.55, head, 1.6, w * 0.55, 0xFFFBEB, 0.75);
        }
    } else {
        // Two logs crossed under the ring, small flames licking up from them.
        let (lx, ly) = (c, s + w * 0.35);
        let th = (s * 0.085).max(1.4);
        for (k, dx) in [-0.06f32, 0.05, 0.].into_iter().enumerate() {
            let f = flicker(t, 3. + k as f32 * 1.7);
            let sway = (t * 2.8 + k as f32 * 2.).sin() * 0.25 + dx * 3.;
            let norm = (1. + sway * sway).sqrt();
            let (from, to) = if k == 2 { (0xFDE047, 0xFFFBEB) } else { (0xEA580C, 0xFDE047) };
            let size = if k == 2 { 0.62 } else { 1. };
            p.flame(lx + dx * s, ly - th * 0.2, sway / norm, -1. / norm, s * (0.13 + f * 0.06) * size, s * 0.1 * size, grad(0., from, 0.95, to, 0.1));
        }
        log(p, (lx - s * 0.34, ly + s * 0.035), (lx + s * 0.24, ly - s * 0.045), th, fl);
        log(p, (lx + s * 0.34, ly + s * 0.035), (lx - s * 0.24, ly - s * 0.045), th, fl);
        // Embers flying off the flames, outside the photo.
        for i in 0..7 {
            let life = (t * (0.4 + hash(i, 20) * 0.3) + hash(i, 21)) % 1.;
            let a = -FRAC_PI_2 + (hash(i, 22) - 0.5) * 2.6;
            let rr = c + w * 1.5 + life * s * 0.35;
            let x = c + a.cos() * rr + (life * 7. + i as f32).sin() * w * 0.6;
            let y = c + a.sin() * rr - life * s * 0.15;
            ember(p, x, y, (s * 0.014).max(0.55), life, 1.);
        }
        // A spark flashing at a flame tip.
        let phase = t * 0.7;
        let life = phase % 1.;
        let a = -FRAC_PI_2 + (hash(phase as usize, 23) - 0.5) * 2.2;
        let (x, y) = (c + a.cos() * (c + w * 3.), c + a.sin() * (c + w * 3.));
        let glint = (life * PI).sin().powi(3);
        p.glow(x, y, s * 0.12, 0xFDBA74, glint * 0.6);
        p.sparkle(x, y, s * 0.07 * glint, life, solid(0xFFFBEB, glint));
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let fl = flicker(t, 0.);
    // A bed of fire glowing along the bottom.
    p.glow_box(w * 0.5, h + 4., w * 0.6, 36., 0xEA580C, 0.26 + fl * 0.08);
    p.glow_box(w * 0.3, h, w * 0.25, 18., 0xFBBF24, 0.12 + fl * 0.06);
    // Low flames licking up from the bottom edge, clear of the rounded corners.
    let span = w - radius * 2. - 24.;
    if span > 20. {
        let n = ((span / 22.) as usize).clamp(1, 40);
        for layer in 0..2 {
            for i in 0..n {
                let f = (i as f32 + 0.5 + layer as f32 * 0.5) / n as f32;
                if f > 1. {
                    continue;
                }
                let x = radius + 12. + span * f;
                let salt = i as f32 * 1.7 + layer as f32 * 5.;
                let flick = flicker(t * 0.8, salt);
                let sway = (t * 1.9 + salt).sin() * 0.2;
                let norm = (1. + sway * sway).sqrt();
                let len = (12. + hash(i, 30 + layer as u32) * 20. + flick * 10.) * if layer == 0 { 1. } else { 0.6 };
                let (from, to, alpha) = if layer == 0 { (0xDC2626, 0xF97316, 0.2) } else { (0xF97316, 0xFDE047, 0.16) };
                p.flame(x, h + 3., sway / norm, -1. / norm, len, if layer == 0 { 20. } else { 13. }, grad(0., from, alpha, to, 0.));
            }
        }
    }
    // Heat shimmer over the flames.
    for k in 0..2 {
        let life = (t * 0.3 + k as f32 * 0.5) % 1.;
        let y = h - 30. - life * 50.;
        let x0 = radius + w * (0.15 + k as f32 * 0.4);
        let haze: Vec<_> = (0..=14)
            .map(|i| {
                let f = i as f32 / 14.;
                (x0 + f * w * 0.3, y + (f * 11. + t * 4. + k as f32).sin() * 2.5)
            })
            .collect();
        p.line(&haze, 1., solid(0xFED7AA, fade(life) * 0.1));
    }
    // Embers drifting up through the card.
    for i in 0..20 {
        let life = (t * (0.06 + hash(i, 31) * 0.08) + hash(i, 32)) % 1.;
        let x = w * hash(i, 33) + (life * 6. + i as f32).sin() * 12. + life * 20.;
        let y = h * (1.02 - life * 1.06);
        let edge = (x / 20.).min((w - x) / 20.).clamp(0., 1.);
        ember(p, x, y, 0.8 + hash(i, 34) * 0.7, life, 0.55 * edge);
    }
    // A spark or two winking in the dark.
    for k in 0..2 {
        let phase = t * 0.3 + k as f32 * 0.5;
        let life = phase % 1.;
        let n = phase as usize * 2 + k;
        let (x, y) = (w * (0.1 + hash(n, 35) * 0.8), h * (0.35 + hash(n, 36) * 0.5));
        let glint = (life * PI).sin().powi(3);
        p.glow(x, y, 10., 0xF97316, glint * 0.3);
        p.sparkle(x, y, 3.5 * glint, life, solid(0xFFEDD5, glint * 0.6));
    }
}
