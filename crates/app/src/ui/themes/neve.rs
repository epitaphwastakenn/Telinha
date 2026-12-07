//! Neve: a winter night in the nameplate (a log cabin with firelight in its window and
//! smoke from the chimney among snow-laden pines, a haloed moon and snow falling at three
//! depths, with crystal flakes drifting in front); the avatar wears a frosted ice ring
//! with dripping icicles, a snow cap and a big crystalline snowflake; the card has snow
//! falling, frost ferns creeping from its lower corners and a glinting drift.

use crate::ui::art::{Pen, bezier, cycle, fade, grad, hash, polar, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const SNOW: u32 = 0xF8FAFC;
const SNOW_SHADE: u32 = 0xC7DDF5;
const ICE: u32 = 0xBAE6FD;
const FROST: u32 = 0xE0F2FE;
const SKY_BLUE: u32 = 0x93C5FD;
const PINE: u32 = 0x0F3D3A;
const WARM: u32 = 0xFBBF24;
const EMBER: u32 = 0xF59E0B;

/// Crystalline snowflake of radius `r`: six arms with branches, a jewel near each tip
/// and a hexagonal plate in the middle (simpler when small).
fn crystal(p: &mut Pen, x: f32, y: f32, r: f32, rot: f32, alpha: f32) {
    if !(r >= 1.) || !(alpha > 0.01) || !x.is_finite() || !y.is_finite() || !rot.is_finite() {
        return;
    }
    if r < 4.5 {
        p.snowflake(x, y, r, rot, (r * 0.16).max(0.5), 0xFFFFFF, alpha);
        return;
    }
    let lw = (r * 0.07).max(0.55);
    let fine = r >= 9.;
    let arm = |i: usize| {
        let a = rot + i as f32 * TAU / 6.;
        let (sn, cs) = a.sin_cos();
        (a, sn, cs, move |d: f32, v: f32| (x + cs * d - sn * v, y + sn * d + cs * v))
    };
    // The arms, then all the branches, then all the jewels: those keep clear of the other
    // arms, so drawing the arms first changes nothing, and each kind shares one path.
    for i in 0..6 {
        let (a, _, _, at) = arm(i);
        p.poly(
            &[at(r * 0.1, 0.), at(r * 0.45, r * 0.075), at(r, 0.), at(r * 0.45, -r * 0.075)],
            grad(a.to_degrees() + 90., 0xFFFFFF, alpha, ICE, alpha),
        );
    }
    for i in 0..6 {
        let (a, _, _, at) = arm(i);
        let branches: &[(f32, f32)] = if fine { &[(0.36, 0.32), (0.62, 0.22)] } else { &[(0.45, 0.3)] };
        for &(d, len) in branches {
            let (bx, by) = at(r * d, 0.);
            for side in [-1f32, 1.] {
                let b = a + side * 1.0;
                p.line(&[(bx, by), (bx + b.cos() * r * len, by + b.sin() * r * len)], lw, solid(0xF0F9FF, alpha));
            }
        }
    }
    if fine {
        for i in 0..6 {
            let (_, sn, cs, at) = arm(i);
            let (tx, ty) = at(r * 0.82, 0.);
            let d = r * 0.07;
            p.poly(
                &[(tx + cs * d * 1.4, ty + sn * d * 1.4), (tx - sn * d, ty + cs * d), (tx - cs * d * 1.4, ty - sn * d * 1.4), (tx + sn * d, ty - cs * d)],
                solid(0xFFFFFF, alpha),
            );
        }
    }
    let hex: Vec<_> = (0..6)
        .map(|i| {
            let a = rot + PI / 6. + i as f32 * TAU / 6.;
            (x + a.cos() * r * 0.2, y + a.sin() * r * 0.2)
        })
        .collect();
    p.poly(&hex, grad(135., 0xFFFFFF, alpha, SKY_BLUE, alpha));
    if fine {
        let mut rim = hex.clone();
        rim.push(hex[0]);
        p.line(&rim, lw * 0.8, solid(0xFFFFFF, 0.9 * alpha));
    }
}

/// Pine `height` tall standing at (x, base): three tiers with drooping hems, laden with
/// snow when `snowy`.
fn pine(p: &mut Pen, x: f32, base: f32, height: f32, body: u32, alpha: f32, snowy: bool) {
    if !(height >= 3.) || !(alpha > 0.01) || !x.is_finite() || !base.is_finite() {
        return;
    }
    let th = height * 0.38;
    let trunk = height * 0.12;
    if snowy {
        p.rect(x - height * 0.035, base - trunk - 1., height * 0.07, trunk + 1.5, 0., solid(0x1C1410, alpha));
    }
    let lit = mix(body, 0x3F7A6E, 0.45);
    for k in 0..3 {
        let kf = k as f32;
        let bottom = base - trunk - kf * height * 0.25;
        let apex = bottom - th;
        let half = height * (0.38 - kf * 0.09);
        let right = bezier((x, apex), (x + half * 0.22, apex + th * 0.45), (x + half * 0.62, bottom - th * 0.18), (x + half, bottom), 8);
        let hem = bezier((x + half, bottom), (x + half * 0.45, bottom - th * 0.24), (x - half * 0.45, bottom - th * 0.24), (x - half, bottom), 6);
        let left = bezier((x - half, bottom), (x - half * 0.62, bottom - th * 0.18), (x - half * 0.22, apex + th * 0.45), (x, apex), 8);
        let mut tier = right.clone();
        tier.extend(hem.iter().skip(1));
        tier.extend(left.iter().skip(1));
        p.poly(&tier, grad(100., lit, alpha, body, alpha));
        if snowy {
            // Snow on the top of the tier and along its branches, hanging in lumps.
            let ((x0, y0), (x1, y1)) = (right[3], left[5]);
            let mut cap: Vec<_> = right[..=3].to_vec();
            for (j, drop) in [0.07f32, 0.0, 0.09, 0.01].into_iter().enumerate() {
                let f = (j + 1) as f32 / 5.;
                cap.push((x0 + (x1 - x0) * f, y0 + (y1 - y0) * f + th * drop));
            }
            cap.extend(left[5..].iter().copied());
            p.poly(&cap, grad(180., 0xFFFFFF, alpha, SNOW_SHADE, alpha));
        }
    }
}

/// Log cabin `s` wide standing at (x, ground): firelight in its window, a snowed-in
/// gable roof with icicles and smoke curling from the chimney.
fn cabin(p: &mut Pen, x: f32, ground: f32, s: f32, t: f32) {
    if !(s >= 6.) || !x.is_finite() || !ground.is_finite() {
        return;
    }
    let wall = s * 0.46;
    let (l, r) = (x - s * 0.5, x + s * 0.5);
    let top = ground - wall;
    let peak = top - s * 0.4;
    let eave = s * 0.12;
    let flicker = fire(t);
    // Chimney (behind the roof) and its smoke drifting away.
    let (chx, chw) = (x + s * 0.2, s * 0.11);
    let ch_top = peak + s * 0.03;
    p.rect(chx, ch_top, chw, top - ch_top, 0., grad(90., 0x6B4A3A, 1., 0x3F2A20, 1.));
    for i in 0..4 {
        let life = (t * 0.2 + i as f32 / 4.).rem_euclid(1.);
        let sx = chx + chw * 0.5 + life * s * 0.5 + (life * 6. + i as f32).sin() * s * 0.05;
        let sy = ch_top - life * s * 0.7;
        p.glow(sx, sy, s * (0.08 + life * 0.16), 0xCBD5E1, fade(life) * 0.32);
    }
    // Walls of logs.
    p.rect(l, top, s, wall + s * 0.06, 0., grad(90., 0x7C4A2A, 1., 0x4A2C1A, 1.));
    if s >= 14. {
        for k in 1..4 {
            p.rect(l, top + wall * k as f32 / 4., s, (s * 0.018).max(0.5), 0., solid(0x2A170D, 0.5));
        }
    }
    // The window, glowing with firelight.
    let (wx, wy, ww, wh) = (x - s * 0.36, top + wall * 0.26, s * 0.26, wall * 0.42);
    p.glow(wx + ww * 0.5, wy + wh * 0.5, s * 0.5, WARM, 0.55 * flicker);
    p.rect(wx, wy, ww, wh, s * 0.015, grad(180., 0xFEF3C7, 1., mix(EMBER, WARM, flicker), 1.));
    let bar = (s * 0.025).max(0.5);
    p.rect(wx + ww * 0.5 - bar * 0.5, wy, bar, wh, 0., solid(0x3B2314, 0.9));
    p.rect(wx, wy + wh * 0.5 - bar * 0.5, ww, bar, 0., solid(0x3B2314, 0.9));
    p.rect(wx - s * 0.03, wy + wh - s * 0.01, ww + s * 0.06, s * 0.045, s * 0.022, solid(SNOW, 1.));
    // Door, with a little warm light leaking around it.
    let (dx, dw) = (x + s * 0.08, s * 0.22);
    p.rect(dx - s * 0.01, top + wall * 0.3 - s * 0.01, dw + s * 0.02, wall * 0.7 + s * 0.07, s * 0.02, solid(EMBER, 0.35 * flicker));
    p.rect(dx, top + wall * 0.3, dw, wall * 0.7 + s * 0.06, s * 0.02, grad(90., 0x4A2C1A, 1., 0x2A170D, 1.));
    if s >= 16. {
        p.circle(dx + dw * 0.78, top + wall * 0.66, s * 0.017, solid(WARM, 0.95));
    }
    // Gable roof under a thick blanket of snow, icicles along its eaves.
    p.poly(&[(l - eave, top + s * 0.03), (x, peak), (r + eave, top + s * 0.03)], solid(0x3B2418, 1.));
    let snow = [
        (l - eave - s * 0.04, top + s * 0.035),
        (x - s * 0.06, peak - s * 0.075),
        (x + s * 0.06, peak - s * 0.075),
        (r + eave + s * 0.04, top + s * 0.035),
        (r + eave - s * 0.02, top + s * 0.085),
        (x, peak + s * 0.075),
        (l - eave + s * 0.02, top + s * 0.085),
    ];
    p.poly(&snow, grad(180., 0xFFFFFF, 1., SNOW_SHADE, 1.));
    p.rect(chx - s * 0.025, ch_top - s * 0.04, chw + s * 0.05, s * 0.06, s * 0.03, solid(SNOW, 1.));
    if s >= 12. {
        for (side, from) in [(-1f32, l - eave + s * 0.02), (1., r + eave - s * 0.02)] {
            for k in 0..3 {
                let f = 0.06 + k as f32 * 0.13;
                let ex = from + (x - from) * f;
                let ey = top + s * 0.085 + (peak - top) * f;
                let len = s * (0.06 + hash(k + if side > 0. { 3 } else { 0 }, 9) * 0.07);
                let iw = s * 0.022;
                p.poly(&[(ex - iw, ey - 0.5), (ex + iw, ey - 0.5), (ex, ey + len)], grad(180., 0xFFFFFF, 0.95, SKY_BLUE, 0.6));
            }
        }
    }
}

/// Lantern on a post `height` tall standing at (x, ground), throwing a cone of warm
/// light down on the snow.
fn lantern(p: &mut Pen, x: f32, ground: f32, height: f32, t: f32) {
    if !(height >= 6.) || !x.is_finite() || !ground.is_finite() {
        return;
    }
    let flicker = fire(t + 1.3);
    let k = height;
    let (hx, hy) = (x, ground - k * 0.9);
    p.poly(&[(hx - k * 0.05, hy), (hx + k * 0.05, hy), (hx + k * 0.45, ground + k * 0.04), (hx - k * 0.45, ground + k * 0.04)], grad(180., WARM, 0.26 * flicker, WARM, 0.04));
    p.glow_box(x, ground + k * 0.03, k * 0.5, k * 0.08, WARM, 0.35 * flicker);
    p.glow(hx, hy, k * 0.5, WARM, 0.5 * flicker);
    p.line(&[(x, ground + k * 0.03), (x, hy)], (k * 0.05).max(0.8), solid(0x1C2533, 1.));
    if k >= 16. {
        p.line(&[(x - k * 0.08, ground - k * 0.5), (x + k * 0.08, ground - k * 0.5)], (k * 0.03).max(0.5), solid(0x1C2533, 1.));
    }
    p.rect(hx - k * 0.075, hy - k * 0.08, k * 0.15, k * 0.15, k * 0.02, grad(180., 0xFFFBEB, 1., WARM, 1.));
    p.poly(&[(hx - k * 0.12, hy - k * 0.075), (hx, hy - k * 0.17), (hx + k * 0.12, hy - k * 0.075)], solid(0x1C2533, 1.));
    p.rect(hx - k * 0.09, hy - k * 0.2, k * 0.18, k * 0.06, k * 0.03, solid(SNOW, 1.));
}

/// Firelight: a calm flicker around 0.8..1.
fn fire(t: f32) -> f32 {
    0.82 + 0.18 * wave(t * 7.3) * wave(t * 4.1 + 1.)
}

/// The moon, with a faint halo drawn by ice crystals in the air.
fn moon(p: &mut Pen, x: f32, y: f32, r: f32, t: f32) {
    let breathe = wave(t * 0.5);
    p.glow(x, y, r * 6., 0x7DD3FC, 0.16 + breathe * 0.05);
    p.ring(x, y, r * 3.4, (r * 0.32).max(0.6), FROST, 0.1 + breathe * 0.06);
    p.ring(x, y, r * 3.08, (r * 0.14).max(0.5), 0xFCA5A5, 0.06);
    p.glow(x, y, r * 2.4, FROST, 0.4);
    p.circle(x, y, r, grad(135., 0xFFFFFF, 1., SNOW_SHADE, 1.));
    if r >= 3. {
        p.circle(x + r * 0.3, y + r * 0.15, r * 0.22, solid(SKY_BLUE, 0.3));
        p.circle(x - r * 0.28, y - r * 0.3, r * 0.15, solid(SKY_BLUE, 0.25));
        p.circle(x - r * 0.05, y + r * 0.5, r * 0.11, solid(SKY_BLUE, 0.22));
    }
}

/// Snow falling over x in from..to: `count` flakes `size` big at speed `speed`.
fn snowfall(p: &mut Pen, from: f32, to: f32, count: usize, size: f32, speed: f32, alpha: f32, salt: u32, t: f32) {
    let h = p.h;
    for i in 0..count {
        let life = (t * speed * (0.8 + hash(i, salt) * 0.4) + hash(i, salt + 1)).rem_euclid(1.);
        let x = from + (to - from) * hash(i, salt + 2) + (life * 5. + i as f32).sin() * size * 3.;
        let y = h * (-0.08 + life * 1.16);
        p.circle(x, y, size * (0.6 + hash(i, salt + 3) * 0.6), solid(0xFFFFFF, fade(life) * alpha));
    }
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Night sky, deepest at the top.
    p.rect(0., 0., w, h, r, grad(90., 0x0C4A6E, 0.08, 0x1E3A5F, 0.9));
    p.rect(0., 0., w, h, r, grad(180., 0x020617, 0.35, 0x3B82F6, 0.14));
    for i in 0..6 {
        let x = (w * (0.42 + hash(i, 1) * 0.55)).min(w - r);
        let y = h * (0.08 + hash(i, 2) * 0.38);
        let twinkle = wave(t * (1. + hash(i, 3) * 2.) + i as f32 * 1.7).powi(2);
        p.circle(x, y, 0.5 + hash(i, 4) * 0.5, solid(0xFFFFFF, 0.2 + twinkle * 0.6));
    }
    let cx = w - r - h * 1.6;
    moon(p, (cx - h * 1.25).max(w * 0.52), h * 0.26, h * 0.1, t);
    // The far hill with a row of hazy pines.
    let back = move |x: f32| h * (0.6 + 0.06 * (x / h * 1.3 + 0.5).sin());
    p.band(w * 0.34, w, r, back, move |_| h, grad(90., ICE, 0., 0xA5C8E8, 0.5));
    for i in 0..5 {
        let x = w * (0.5 + i as f32 * 0.1 + hash(i, 5) * 0.05);
        if x > w - r - h * 0.15 {
            continue;
        }
        pine(p, x, back(x) + h * 0.04, h * (0.2 + hash(i, 6) * 0.12), 0x24425E, 0.8, false);
    }
    snowfall(p, w * 0.36, w - r, 10, (h * 0.012).max(0.45), 0.09, 0.55, 20, t);
    // The cabin among its pines, sunk a little in the snow.
    let front = move |x: f32| h * (0.86 + 0.035 * (x / h * 1.7 + 1.9).sin());
    let size = h * 0.55;
    pine(p, cx - h * 1.02, front(cx - h * 1.02) + h * 0.05, h * 0.36, PINE, 1., true);
    pine(p, cx - h * 0.62, front(cx - h * 0.62) + h * 0.05, h * 0.56, PINE, 1., true);
    cabin(p, cx, front(cx) + h * 0.03, size, t);
    let bx = w - r - h * 0.4;
    pine(p, bx, front(bx) + h * 0.05, h * 0.84, PINE, 1., true);
    p.band(w * 0.3, w, r, front, move |_| h, grad(90., SNOW, 0., SNOW, 0.96));
    p.band(w * 0.3, w, r, move |x| front(x) + h * 0.05, move |_| h, grad(90., 0xBFDBFE, 0., 0xBFDBFE, 0.35));
    // Firelight spilling on the snow, and a lantern by the door.
    let flicker = fire(t);
    p.glow_box(cx - size * 0.2, front(cx) + h * 0.05, size * 0.55, h * 0.06, EMBER, 0.4 * flicker);
    let lx = cx + h * 0.56;
    lantern(p, lx, front(lx) + h * 0.03, h * 0.44, t);
    // Frost glinting on the snow.
    for i in 0..3 {
        let phase = (t * 0.6 + i as f32 / 3.) % 1.;
        let n = (t * 0.6 + i as f32 / 3.) as usize * 3 + i;
        let x = (w * (0.4 + hash(n, 7) * 0.56)).min(w - r * 1.5);
        let y = front(x) + h * (0.03 + hash(n, 8) * 0.06);
        let k = (phase * PI).sin().powi(2);
        p.glow(x, y, h * 0.1, FROST, k * 0.5);
        p.sparkle(x, y, h * 0.06 * k, 0., solid(0xFFFFFF, k));
    }
    snowfall(p, w * 0.34, w - r, 11, (h * 0.022).max(0.7), 0.16, 0.9, 30, t);
    // Big crystal flakes drifting past in front.
    for i in 0..2 {
        let life = (t * (0.045 + i as f32 * 0.012) + i as f32 * 0.55).rem_euclid(1.);
        let x = w * (0.5 + i as f32 * 0.27) + (life * 4. + i as f32 * 2.).sin() * h * 0.2;
        let y = h * (-0.2 + life * 1.4);
        let rr = h * (0.12 + i as f32 * 0.02);
        let a = fade(life);
        p.glow(x, y, rr * 1.8, ICE, 0.3 * a);
        crystal(p, x, y, rr, t * (0.3 + i as f32 * 0.1) + i as f32, a);
    }
}

/// Icicle hanging from (x, y), `len` long and `half` wide at its root.
fn icicle(p: &mut Pen, x: f32, y: f32, len: f32, half: f32, alpha: f32) {
    if !(len >= 1.) {
        return;
    }
    let shape = [(x - half, y), (x + half, y), (x + half * 0.35, y + len * 0.55), (x + half * 0.08, y + len), (x - half * 0.3, y + len * 0.5)];
    p.poly(&shape, grad(180., 0xF0F9FF, 0.95 * alpha, 0x7DD3FC, 0.55 * alpha));
    if len >= 5. {
        p.line(&[(x - half * 0.45, y + len * 0.05), (x - half * 0.12, y + len * 0.6)], (half * 0.3).max(0.4), solid(0xFFFFFF, 0.75 * alpha));
    }
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let ring_r = c + w * 0.6;
    if !front {
        p.glow(c, c, c * 1.5, 0x7DD3FC, 0.35);
        // Icicles hanging from the lower half of the ring, a drop gathering at each tip.
        let n = if s >= 60. { 9 } else { 7 };
        for i in 0..n {
            let f = (i as f32 + 0.5) / n as f32;
            let a = (0.1 + 0.8 * f) * PI;
            let (x, y) = polar(c, c, a, c + w * 1.05);
            let len = s * (0.05 + 0.13 * a.sin().powi(2) * (0.6 + 0.4 * hash(i, 1)));
            let half = w * (0.42 + 0.15 * hash(i, 2));
            icicle(p, x, y - w * 0.5, len + w * 0.5, half, 1.);
            let life = (t * (0.2 + hash(i, 3) * 0.15) + hash(i, 4)).rem_euclid(1.);
            let (tx, tip) = (x + half * 0.08, y + len);
            let dr = (s * 0.014).max(0.6);
            if life < 0.75 {
                let k = life / 0.75;
                p.circle(tx, tip + dr * k * 0.6, dr * k, solid(FROST, 0.9 * k));
            } else {
                let k = (life - 0.75) / 0.25;
                p.circle(tx, tip + dr + k * k * s * 0.3, dr, solid(FROST, 0.9 * (1. - k)));
            }
        }
        // The frosted ice ring, a shine running around it.
        p.conic_ring(c, c, ring_r, w * 1.2, |u| {
            let base = cycle(&[0xE0F2FE, SKY_BLUE, ICE, 0x7DD3FC, 0xDBEAFE], u);
            let shine = wave((u - t * 0.12) * TAU).powi(16);
            (mix(base, 0xFFFFFF, shine * 0.9), 1.)
        });
        p.ring(c, c, ring_r + w * 0.6, (w * 0.16).max(0.5), 0x3B82F6, 0.5);
        p.ring(c, c, c + w * 0.14, (w * 0.14).max(0.5), 0xFFFFFF, 0.85);
        // Frost glinting on the ice.
        for i in 0..3 {
            let phase = (t * 0.7 + i as f32 / 3.) % 1.;
            let n = (t * 0.7 + i as f32 / 3.) as usize * 3 + i;
            let (x, y) = polar(c, c, hash(n, 30) * TAU, ring_r);
            let k = (phase * PI).sin().powi(2);
            p.glow(x, y, s * 0.06, 0xFFFFFF, k * 0.5);
            p.sparkle(x, y, s * 0.05 * k, 0., solid(0xFFFFFF, k));
        }
        // Snow falling behind.
        for i in 0..6 {
            let life = (t * (0.3 + hash(i, 26) * 0.15) + hash(i, 27)).rem_euclid(1.);
            let x = s * (-0.3 + hash(i, 28) * 1.6) + (life * 5. + i as f32).sin() * w;
            p.circle(x, s * (-0.3 + life * 1.6), (s * 0.016).max(0.5), solid(0xFFFFFF, fade(life) * 0.8));
        }
    } else {
        // Snow piled on top of the ring, shaded underneath and lit along its crest.
        let (from, to) = ((-158f32).to_radians(), (-22f32).to_radians());
        let steps = 28;
        let crest: Vec<_> = (0..=steps)
            .map(|i| {
                let f = i as f32 / steps as f32;
                let a = from + (to - from) * f;
                let lump = 0.72 + 0.2 * (f * 11. + 0.5).sin() + 0.08 * (f * 29.).sin();
                polar(c, c, a, c + w * (0.9 + 1.25 * (f * PI).sin().max(0.).powf(0.7) * lump))
            })
            .collect();
        let under = |f: f32| c + w * (0.2 - 0.3 * (f * PI).sin());
        let mut cap = crest.clone();
        cap.extend((0..=steps).rev().map(|i| {
            let f = i as f32 / steps as f32;
            polar(c, c, from + (to - from) * f, under(f))
        }));
        p.poly(&cap, grad(180., 0xFFFFFF, 1., 0xDBEAFE, 1.));
        let mut shade: Vec<_> = (0..=steps)
            .map(|i| {
                let f = i as f32 / steps as f32;
                polar(c, c, from + (to - from) * f, under(f) + w * 0.55 * (f * PI).sin())
            })
            .collect();
        shade.extend((0..=steps).rev().map(|i| {
            let f = i as f32 / steps as f32;
            polar(c, c, from + (to - from) * f, under(f))
        }));
        p.poly(&shade, solid(SKY_BLUE, 0.4));
        let lit: Vec<_> = crest[3..steps - 2].iter().map(|&(x, y)| (c + (x - c) * 0.985, c + (y - c) * 0.985)).collect();
        p.line(&lit, (w * 0.22).max(0.5), solid(0xFFFFFF, 0.9));
        // The big crystal at the upper right, glinting.
        let bob = (t * 0.9).sin() * s * 0.012;
        let (x, y) = polar(c, c, -FRAC_PI_2 + 0.85, c + w * 1.3);
        let y = y + bob;
        let rr = s * 0.17;
        let spin = t * 0.2;
        p.glow(x, y, rr * 2.2, ICE, 0.5);
        crystal(p, x, y, rr, spin, 1.);
        let life = (t * 0.6).rem_euclid(1.);
        let a = spin + ((t * 0.6) as usize % 6) as f32 * TAU / 6.;
        let (gx, gy) = (x + a.cos() * rr * 0.86, y + a.sin() * rr * 0.86);
        let shine = (life * PI).sin().powi(2);
        p.glow(gx, gy, s * 0.07, 0xFFFFFF, shine * 0.6);
        p.sparkle(gx, gy, s * 0.06 * shine, 0., solid(0xFFFFFF, shine));
        // Small flakes drifting down past the left side.
        for i in 0..3 {
            let life = (t * (0.16 + hash(i, 10) * 0.08) + hash(i, 11)).rem_euclid(1.);
            let x = s * (-0.3 + hash(i, 12) * 0.22) + (life * 4. + i as f32).sin() * w * 0.8;
            let y = s * (-0.1 + life * 1.25);
            crystal(p, x, y, s * (0.05 + hash(i, 13) * 0.035), t * 0.5 + i as f32, fade(life));
        }
    }
}

/// Frost fern growing from (x, y) along `ang`, `len` long, curling by `curl`.
fn fern(p: &mut Pen, x: f32, y: f32, ang: f32, curl: f32, len: f32, alpha: f32) {
    if !(len >= 4.) {
        return;
    }
    let point = |f: f32| {
        let a = ang + curl * f * f;
        let d = len * f;
        (x + a.cos() * d, y + a.sin() * d, a)
    };
    let stem: Vec<_> = (0..=8).map(|i| point(i as f32 / 8.)).map(|(x, y, _)| (x, y)).collect();
    p.line(&stem, 1.1, solid(0xF0F9FF, alpha));
    for k in 0..6 {
        let f = 0.18 + k as f32 * 0.13;
        let (bx, by, a) = point(f);
        let side = if k % 2 == 0 { 1. } else { -1. };
        let b = a + side * 0.85;
        let l = len * 0.3 * (1. - f * 0.75);
        let mid = (bx + (b - side * 0.15).cos() * l * 0.5, by + (b - side * 0.15).sin() * l * 0.5);
        p.line(&[(bx, by), mid, (bx + b.cos() * l, by + b.sin() * l)], 0.8, solid(0xF0F9FF, alpha * 0.85));
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Cold light along the bottom and a soft drift of snow.
    p.glow_box(w * 0.5, h, w * 0.6, h * 0.12, ICE, 0.1);
    let drift = move |x: f32| h - 9. - (x * 0.035 + 0.8).sin() * 3.5 - (x * 0.011).sin() * 4.5;
    p.band(0., w, radius, drift, move |_| h, grad(180., 0xF0F9FF, 0.16, 0xBFDBFE, 0.07));
    // Frost ferns creeping in from the lower corners.
    let reach = (w.min(h) * 0.28).min(110.);
    for (sx, x0) in [(1f32, radius * 0.75), (-1., w - radius * 0.75)] {
        let up = -FRAC_PI_2 + sx * 0.5;
        let flat = -FRAC_PI_2 + sx * 1.15;
        fern(p, x0, h - radius * 0.75, up, sx * 0.3, reach, 0.12);
        fern(p, x0 + sx * 6., h - radius * 0.75, flat, -sx * 0.25, reach * 0.7, 0.1);
    }
    // Snow at three depths.
    let (lo, hi) = (radius, (w - radius).max(radius));
    let far = (lo, hi);
    snowfall(p, far.0, far.1, 22, 0.7, 0.035, 0.32, 40, t);
    snowfall(p, lo, hi, 10, 1.4, 0.06, 0.5, 50, t);
    for i in 0..2 {
        let life = (t * (0.025 + i as f32 * 0.008) + i as f32 * 0.5).rem_euclid(1.);
        let x = (w * (0.12 + i as f32 * 0.74) + (life * 4. + i as f32).sin() * 18.).clamp(lo, hi);
        let y = h * (-0.05 + life * 1.1);
        crystal(p, x, y, 7., t * 0.3 + i as f32, fade(life) * 0.35);
    }
    // Glints on the drift and the frost.
    for i in 0..4 {
        let phase = (t * 0.45 + i as f32 / 4.) % 1.;
        let n = (t * 0.45 + i as f32 / 4.) as usize * 4 + i;
        let x = lo + (hi - lo) * hash(n, 60);
        let y = if i % 2 == 0 { drift(x) + 4. } else { h - radius - hash(n, 61) * reach * 0.8 };
        let x = if i % 2 == 0 { x } else if hash(n, 62) < 0.5 { lo + reach * 0.4 * hash(n, 63) } else { hi - reach * 0.4 * hash(n, 63) };
        let k = (phase * PI).sin().powi(2);
        p.glow(x, y, 9., FROST, k * 0.35);
        p.sparkle(x, y, 3.5 * k, 0., solid(0xFFFFFF, k * 0.75));
    }
}
