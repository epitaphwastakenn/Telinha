//! Arcade: a little Space Invaders cabinet. The nameplate is a pixel scene where a big
//! glossy invader marches in pixel steps while a cannon below takes shots at it (with a
//! score counting up); the avatar border is a pixel ring of chasing lights and blinking
//! marquee bulbs with the invader peeking over it; the card drifts pixel stars and a
//! tiny marching formation.

use crate::ui::art::{Pen, cycle, grad, hash, polar, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const INVADER: [[&str; 8]; 2] = [
    [
        "..X.....X..",
        "...X...X...",
        "..XXXXXXX..",
        ".XX.XXX.XX.",
        "XXXXXXXXXXX",
        "X.XXXXXXX.X",
        "X.X.....X.X",
        "...XX.XX...",
    ],
    [
        "..X.....X..",
        "X..X...X..X",
        "X.XXXXXXX.X",
        "XXX.XXX.XXX",
        "XXXXXXXXXXX",
        ".XXXXXXXXX.",
        "..X.....X..",
        ".X.......X.",
    ],
];

const SQUID: [[&str; 8]; 2] = [
    ["...XX...", "..XXXX..", ".XXXXXX.", "XX.XX.XX", "XXXXXXXX", "..X..X..", ".X.XX.X.", "X.X..X.X"],
    ["...XX...", "..XXXX..", ".XXXXXX.", "XX.XX.XX", "XXXXXXXX", ".X.XX.X.", "X......X", ".X....X."],
];

const CANNON: [&str; 4] = ["...X...", "..XXX..", "XXXXXXX", "XXXXXXX"];

/// 3x5 pixel digits as rectangles (x, y, w, h) on their grid.
const DIGITS: [&[(u8, u8, u8, u8)]; 10] = [
    &[(0, 0, 3, 1), (0, 4, 3, 1), (0, 1, 1, 3), (2, 1, 1, 3)],
    &[(1, 0, 1, 5), (0, 0, 1, 1), (0, 4, 3, 1)],
    &[(0, 0, 3, 1), (2, 1, 1, 1), (0, 2, 3, 1), (0, 3, 1, 1), (0, 4, 3, 1)],
    &[(2, 0, 1, 5), (0, 0, 2, 1), (0, 2, 2, 1), (0, 4, 2, 1)],
    &[(0, 0, 1, 3), (2, 0, 1, 5), (1, 2, 1, 1)],
    &[(0, 0, 3, 1), (0, 1, 1, 1), (0, 2, 3, 1), (2, 3, 1, 1), (0, 4, 3, 1)],
    &[(0, 0, 3, 1), (0, 1, 1, 4), (1, 2, 2, 1), (2, 3, 1, 1), (1, 4, 2, 1)],
    &[(0, 0, 3, 1), (2, 1, 1, 4)],
    &[(0, 0, 1, 5), (2, 0, 1, 5), (1, 0, 1, 1), (1, 2, 1, 1), (1, 4, 1, 1)],
    &[(0, 0, 3, 1), (0, 1, 1, 2), (2, 1, 1, 4), (1, 2, 1, 1), (0, 4, 2, 1)],
];

/// "1UP" in the same 3x5 font.
const ONE_UP: [&[(u8, u8, u8, u8)]; 3] = [
    &[(1, 0, 1, 5), (0, 0, 1, 1), (0, 4, 3, 1)],
    &[(0, 0, 1, 5), (2, 0, 1, 5), (1, 4, 1, 1)],
    &[(0, 0, 1, 5), (1, 0, 2, 1), (2, 1, 1, 1), (1, 2, 2, 1)],
];

const NEON: [u32; 5] = [0x22D3EE, 0xA78BFA, 0xF472B6, 0xFACC15, 0xA3E635];

/// Pixel sprite with its top-left at (x, y) and pixels `q` wide, each row tinted from
/// `top` to `bottom` so it reads as lit from above. Runs of pixels merge into one quad.
fn shaded(p: &mut Pen, rows: &[&str], x: f32, y: f32, q: f32, top: u32, bottom: u32, alpha: f32) {
    let last = rows.len().saturating_sub(1).max(1) as f32;
    // Opaque rows overlap a hair so no seam shows between them.
    let seam = if alpha >= 0.99 { (q * 0.12).min(0.5) } else { 0. };
    for (row, line) in rows.iter().enumerate() {
        let color = mix(top, bottom, row as f32 / last);
        let bytes = line.as_bytes();
        let mut col = 0;
        while col < bytes.len() {
            if bytes[col] != b'X' {
                col += 1;
                continue;
            }
            let start = col;
            while col < bytes.len() && bytes[col] == b'X' {
                col += 1;
            }
            p.rect(x + start as f32 * q, y + row as f32 * q, (col - start) as f32 * q, q + seam, 0., solid(color, alpha));
        }
    }
}

/// Pixel glyph (rectangles on a 3x5 grid) with its top-left at (x, y).
fn glyph(p: &mut Pen, rects: &[(u8, u8, u8, u8)], x: f32, y: f32, q: f32, color: u32, alpha: f32) {
    for &(gx, gy, gw, gh) in rects {
        p.rect(x + gx as f32 * q, y + gy as f32 * q, gw as f32 * q, gh as f32 * q, 0., solid(color, alpha));
    }
}

/// Side step of the marching invaders (in pixels of the sprite) at `step`: six steps
/// one way, six back.
fn march(step: f32) -> f32 {
    let k = step.rem_euclid(12.);
    (if k < 6. { k } else { 12. - k }) - 3.
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Deep space, darker on the left where the name sits, with a purple haze low down.
    p.rect(0., 0., w, h, r, grad(90., 0x020617, 0.2, 0x1E1B4B, 0.96));
    p.rect(0., 0., w, h, r, grad(180., 0x312E81, 0., 0x86198F, 0.3));

    let q = (h * 0.06).round().max(1.);
    let step = (t * 3.).floor();
    let frame = step.rem_euclid(2.) as usize;
    let home = w - r * 0.5 - h * 1.05;
    let ix = home - 5.5 * q + march(step) * q;
    let iy = (h * 0.34 - 4. * q).max(1.);
    let left = home - 8.5 * q;

    // Shots: the cannon fires, the laser climbs, the invader flashes and sparks fly.
    let period = 1.9;
    let shots = (t / period).floor();
    let phase = (t / period).fract();
    let travel = 0.16;
    let hit_at = (shots + travel) * period;
    let target = home + march((hit_at * 3.).floor()) * q;
    let flash = if phase >= travel { (-(phase - travel) / 0.045).exp() } else { 0. };

    p.glow_box(w * 0.82, h * 1.05, w * 0.3, h * 0.45, 0xC026D3, 0.32);
    p.glow(home, iy + 4. * q, h * 0.95, 0x0891B2, 0.32 + flash * 0.2);
    p.glow(home, iy + 4. * q, h * 0.5, 0x22D3EE, 0.3 + flash * 0.35);

    // Pixel stars streaming past at two depths, fading in from the left.
    let from = w * 0.3;
    let span = (w - from).max(1.);
    let reveal = |x: f32| ((x - from) / (w * 0.2).max(1.)).clamp(0., 1.);
    for i in 0..18 {
        let near = i % 3 == 0;
        let speed = h * if near { 0.55 + hash(i, 2) * 0.3 } else { 0.12 + hash(i, 2) * 0.12 };
        let x = from + (hash(i, 1) * span - t * speed).rem_euclid(span);
        let y = h * (0.08 + hash(i, 3) * 0.84);
        let size = if near { (q * 0.5).max(1.) } else { (q * 0.28).max(0.8) };
        let twinkle = 0.35 + 0.65 * wave(t * (2. + hash(i, 4) * 3.) + i as f32);
        let color = if near && i % 2 == 0 { 0xF9A8D4 } else { 0xE0E7FF };
        p.rect(x, y, size, size, 0., solid(color, twinkle * reveal(x) * if near { 0.9 } else { 0.55 }));
    }
    // Two big twinkling cross stars, clear of the score, the squids and the cannon.
    for i in 0..2 {
        let (x, y) = if i == 0 { ((left - h * 1.6).max(w * 0.4), h * 0.76) } else { (w - r * 0.8 - h * 0.18, h * 0.2) };
        let k = wave(t * (1.3 + i as f32 * 0.4) + i as f32 * 2.).powi(3);
        let (len, thick) = (q * (0.8 + k * 1.2), (q * 0.34).max(0.7));
        let alpha = (0.25 + k * 0.75) * reveal(x);
        p.rect(x - len, y - thick / 2., len * 2., thick, 0., solid(0xFFFFFF, alpha * 0.8));
        p.rect(x - thick / 2., y - len, thick, len * 2., 0., solid(0xFFFFFF, alpha * 0.8));
    }

    // The score, counting up with every hit.
    let qd = (h * 0.025).round().max(1.);
    let digits_w = 5. * 4. * qd;
    let label_w = 3. * 4. * qd + qd * 2.;
    // Rows keep the name on the left; a banner (tall for its width) has its top left free.
    let min_x = if h > w * 0.25 { w * 0.08 } else { w * 0.3 };
    let room = left - h * 0.25 - min_x;
    let show_label = room >= digits_w + label_w;
    if room >= digits_w {
        let total = digits_w + if show_label { label_w } else { 0. };
        let sx = (left - h * 0.25 - total).max(min_x);
        let sy = (h * 0.1).max(r * 0.3);
        let score = 1250 + ((shots as i64).rem_euclid(1900) + if phase >= travel { 1 } else { 0 }) * 50;
        let mut x = sx;
        if show_label {
            for g in ONE_UP {
                glyph(p, g, x, sy, qd, 0xF472B6, 0.9);
                x += 4. * qd;
            }
            x += qd * 2.;
        }
        let shine = mix(0xFDE68A, 0xFFFFFF, flash);
        p.glow_box(x + digits_w / 2., sy + 2.5 * qd, digits_w * 0.6, qd * 3., 0xFACC15, 0.18 + flash * 0.3);
        for k in 0..5 {
            let digit = (score / 10i64.pow(4 - k as u32)).rem_euclid(10) as usize;
            glyph(p, DIGITS[digit], x, sy, qd, shine, 0.95);
            x += 4. * qd;
        }
    }

    // A back row of little squids marching along, dim and far.
    if h >= 52. {
        let q2 = (h * 0.028).round().max(1.);
        // On a banner they keep clear of the avatar in its lower left.
        let clear = if h > w * 0.25 { w * 0.42 } else { w * 0.32 };
        for j in 0..2 {
            let base = left - h * 0.3 - (j as f32 + 1.) * 12. * q2;
            if base - 3. * q2 < clear {
                break;
            }
            let x = base + march(step) * q2;
            shaded(p, &SQUID[frame], x, h * 0.52, q2, 0xC4B5FD, 0x7C3AED, 0.5);
        }
    }

    // The ground and the cannon gliding along it.
    let qs = (h * 0.04).round().max(1.);
    let ground = h - (h * 0.06).max(1.5);
    p.strip(w * 0.36, w, ground, ground + qs * 0.5, r, grad(90., 0xA3E635, 0., 0xA3E635, 0.7));
    let ship_x = home + (t * 1.1).sin() * q * 3.;
    let recoil = if phase < 0.06 { qs * 0.5 } else { 0. };
    let ship_y = ground - 4. * qs + recoil;
    p.glow(ship_x, ship_y + 2. * qs, qs * 6., 0x84CC16, 0.45);
    shaded(p, &CANNON, ship_x - 3.5 * qs + qs * 0.4, ship_y + qs * 0.4, qs, 0x1A2E05, 0x1A2E05, 0.8);
    shaded(p, &CANNON, ship_x - 3.5 * qs, ship_y, qs, 0xECFCCB, 0x4D7C0F, 1.);
    p.rect(ship_x - 3.5 * qs, ship_y + 2. * qs, 7. * qs, (qs * 0.35).max(0.6), 0., solid(0xF7FEE7, 0.7));
    let impact = (iy + 6. * q, target);
    let fired_x = (home + ((shots * period) * 1.1).sin() * q * 3.).clamp(impact.1 - 3.5 * q, impact.1 + 3.5 * q);
    if phase < 0.07 {
        p.glow(ship_x, ship_y, qs * 3.5, 0xFEF9C3, 0.8 * (1. - phase / 0.07));
    }
    if phase < travel {
        let k = phase / travel;
        let head = ship_y - (ship_y - impact.0) * k;
        let len = (q * 2.4).min(ship_y - head + q);
        let thick = (q * 0.45).max(1.);
        p.glow(fired_x, head + len * 0.4, q * 2.2, 0xFDE047, 0.6);
        p.rect(fired_x - thick / 2., head, thick, len, thick / 2., grad(180., 0xFFFFFF, 1., 0xFDE047, 0.5));
    }

    // The invader: an extruded shadow, its body lit from above, glowing eyes.
    let flash_mix = |c: u32| mix(c, 0xFFFFFF, flash * 0.75);
    shaded(p, &INVADER[frame], ix + q * 0.5, iy + q * 0.5, q, 0x155E75, 0x0C1445, 0.95);
    shaded(p, &INVADER[frame], ix, iy, q, flash_mix(0xCFFAFE), flash_mix(0x0891B2), 1.);
    p.rect(ix + 2. * q, iy + 2. * q, 2. * q, (q * 0.3).max(0.6), 0., solid(0xFFFFFF, 0.7));
    let blink = 0.55 + 0.45 * wave(t * 4.);
    for col in [3., 7.] {
        let (ex, ey) = (ix + col * q, iy + 3. * q);
        p.glow(ex + q / 2., ey + q / 2., q * 2.2, 0xF472B6, 0.6 * blink);
        p.rect(ex, ey, q, q, 0., solid(mix(0xF472B6, 0xFFFFFF, 0.35 * blink), 1.));
    }
    // Sparks flying off the hit.
    if phase >= travel {
        let life = ((phase - travel) / 0.32).min(1.);
        if life < 1. {
            for i in 0..8 {
                let a = i as f32 / 8. * TAU + hash(shots as usize + i, 9) * 0.5;
                let dist = h * 0.32 * life.powf(0.6) * (0.7 + hash(i, 10) * 0.5);
                let size = (q * 0.7 * (1. - life * 0.6)).max(0.8);
                let color = [0xFDE047, 0xFFFFFF, 0xF472B6, 0x67E8F9][i % 4];
                let (x, y) = (fired_x + a.cos() * dist, impact.0 + a.sin() * dist * 0.8);
                p.rect(x - size / 2., y - size / 2., size, size, 0., solid(color, 1. - life));
            }
        }
    }
    // A glint on the antenna now and then.
    let life = (t * 0.37 + 0.3).fract();
    if life < 0.3 {
        let k = (life / 0.3 * PI).sin();
        let (gx, gy) = (ix + 2.5 * q, iy + 0.5 * q);
        p.glow(gx, gy, q * 2.5, 0xFFFFFF, k * 0.5);
        p.sparkle(gx, gy, q * 1.8 * k, life * 2., solid(0xFFFFFF, k));
    }

    // CRT scanlines over the art.
    p.scanlines(w * 0.32, r, 0.28);
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let q = (s * 0.055).max(1.2);
    let ring = c + w * 0.95;
    let bezel = ring + q * 0.85;
    // The invader peeks over the top of the ring, a little to the right: its head shows
    // above the bezel, its legs hide behind it, and it bobs a pixel up and down.
    let qi = (s * 0.034).max(0.6);
    let step = (t * 2.).floor();
    let frame = step.rem_euclid(2.) as usize;
    let icx = c + s * 0.1;
    let dx = icx - c;
    let edge = c - (bezel * bezel - dx * dx).max(0.).sqrt();
    let hop = if frame == 0 { qi } else { 0. };
    let (ix, iy) = (icx - 5.5 * qi, edge + qi * 0.6 - 5. * qi - hop);
    let at = (iy + 3. * qi - c).atan2(dx);
    if !front {
        p.glow(c, c, c * 1.55, 0x7C3AED, 0.42);
        p.glow(c, c, c * 1.25, 0x22D3EE, 0.22);
        // The invader goes first, so the bezel hides its legs.
        p.glow(icx, iy + 3. * qi, qi * 7., 0x22D3EE, 0.55);
        shaded(p, &INVADER[frame], ix, iy, qi, 0xCFFAFE, 0x0891B2, 1.);
        p.rect(ix + 2. * qi, iy + 2. * qi, 2. * qi, (qi * 0.3).max(0.5), 0., solid(0xFFFFFF, 0.7));
        let blink = 0.55 + 0.45 * wave(t * 4.);
        for col in [3., 7.] {
            p.glow(ix + (col + 0.5) * qi, iy + 3.5 * qi, qi * 1.8, 0xF472B6, 0.6 * blink);
            p.rect(ix + col * qi, iy + 3. * qi, qi, qi, 0., solid(mix(0xF472B6, 0xFFFFFF, 0.35 * blink), 1.));
        }
        // A dark bezel, then the pixel ring: blocks snapped to a grid, so the circle
        // comes out as a staircase, with two chasing lights running around it.
        p.ring(c, c, bezel, q * 1.7, 0x0B1030, 0.96);
        p.ring(c, c, c + w * 0.28, (w * 0.2).max(0.6), 0x22D3EE, 0.75);
        let n = ((TAU * ring / q).ceil() as usize).clamp(16, 96);
        let mut last = (f32::NAN, f32::NAN);
        let mut first = (f32::NAN, f32::NAN);
        let head = t * 2.6;
        for i in 0..n {
            let a = i as f32 / n as f32 * TAU - FRAC_PI_2;
            let (x, y) = polar(c, c, a, ring);
            let (gx, gy) = (c + ((x - c) / q).round() * q, c + ((y - c) / q).round() * q);
            if (gx, gy) == last || (gx, gy) == first {
                continue;
            }
            if i == 0 {
                first = (gx, gy);
            }
            last = (gx, gy);
            let behind = ((head - a).rem_euclid(PI)) / PI;
            let lit = (-behind * 4.).exp();
            let color = cycle(&NEON, i as f32 / n as f32 + t * 0.05);
            let k = q * 0.86;
            p.rect(
                gx - k / 2.,
                gy - k / 2.,
                k,
                k,
                k * 0.2,
                grad(180., mix(color, 0xFFFFFF, 0.25 + lit * 0.65), 0.75 + lit * 0.25, mix(color, 0x0B1030, 0.3 * (1. - lit)), 0.85),
            );
        }
        // Marquee bulbs just outside, blinking in turns.
        let tick = (t * 2.5).floor() as i64;
        let bulb = (q * 0.62).max(0.9);
        for i in 0..16 {
            let a = i as f32 / 16. * TAU - FRAC_PI_2 + PI / 16.;
            let off = (a - at + PI).rem_euclid(TAU) - PI;
            if off.abs() < 0.5 {
                continue;
            }
            let (x, y) = polar(c, c, a, ring + q * 1.65);
            let on = (i as i64 + tick).rem_euclid(2) == 0;
            let color = NEON[i % 4];
            if on {
                p.glow(x, y, bulb * 2.8, color, 0.6);
            }
            p.rect(x - bulb / 2., y - bulb / 2., bulb, bulb, bulb * 0.5, solid(if on { mix(color, 0xFFFFFF, 0.5) } else { mix(color, 0x0B1030, 0.6) }, 1.));
        }
    } else {
        // Its claws grip the bezel.
        let k = qi * 1.5;
        let y = edge - k * 0.35;
        for x in [ix - qi * 0.2, ix + 11. * qi + qi * 0.2 - k] {
            p.rect(x, y, k, k, k * 0.25, grad(180., 0xCFFAFE, 1., 0x0891B2, 1.));
        }
        // A glint on its antenna now and then.
        let life = (t * 0.45).fract();
        if life < 0.35 {
            let k = (life / 0.35 * PI).sin();
            let (gx, gy) = (ix + 2.5 * qi, iy + 0.5 * qi);
            p.glow(gx, gy, qi * 3., 0xFFFFFF, k * 0.6);
            p.sparkle(gx, gy, qi * 2.2 * k, life * 2., solid(0xFFFFFF, k));
        }
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Pixel stars drifting left at two depths.
    for i in 0..24 {
        let near = i % 4 == 0;
        let x = (w * hash(i, 35) - t * if near { 14. } else { 5. + hash(i, 36) * 4. }).rem_euclid(w);
        let y = h * (0.05 + hash(i, 37) * 0.9);
        let size = if near { 2. } else { 1.3 };
        let color = [0x22D3EE, 0xE0E7FF, 0xF472B6, 0xE0E7FF][i % 4];
        let edge = (x.min(w - x) / radius.max(1.)).clamp(0., 1.);
        p.rect(x, y, size, size, 0., solid(color, (0.12 + wave(t * 2. + i as f32) * 0.3) * edge));
    }
    // A little formation marching on the right, under the banner.
    let qa = (w * 0.0068).round().max(1.);
    let step = (t * 1.5).floor();
    let frame = step.rem_euclid(2.) as usize;
    let cell = 14. * qa;
    let fx = w - radius - 3. * cell + march(step) * qa * 0.7;
    let fy = h * 0.31;
    for row in 0..2 {
        for col in 0..3 {
            let x = fx + col as f32 * cell;
            let y = fy + row as f32 * 11. * qa;
            if row == 0 {
                shaded(p, &SQUID[frame], x + 1.5 * qa, y, qa, 0xC4B5FD, 0x7C3AED, 0.22);
            } else {
                shaded(p, &INVADER[frame], x, y, qa, 0x67E8F9, 0x0891B2, 0.2);
            }
        }
    }
    // Pixel corners like the bezel of a cabinet screen.
    let (inset, arm, k) = (radius * 0.4 + 2., radius + 8., 2.);
    for (sx, sy) in [(0f32, 0f32), (1., 0.), (0., 1.), (1., 1.)] {
        let x = if sx == 0. { inset } else { w - inset - arm };
        let y = if sy == 0. { inset } else { h - inset - k };
        p.rect(x, y, arm, k, 0., solid(0x22D3EE, 0.3));
        let x = if sx == 0. { inset } else { w - inset - k };
        let y = if sy == 0. { inset } else { h - inset - arm };
        p.rect(x, y, k, arm, 0., solid(0x22D3EE, 0.3));
    }
    // Marquee lights chasing along the bottom edge.
    let count = ((w - radius * 2. - arm * 2.) / 14.).floor().clamp(0., 40.) as usize;
    if count >= 2 {
        let head = (t * 7.) as usize % count;
        let x0 = radius + arm;
        let x1 = w - radius - arm;
        for i in 0..count {
            let x = x0 + (x1 - x0) * i as f32 / (count - 1) as f32;
            let lit = 1. - (((i + count - head) % count) as f32 / 4.).min(1.);
            let color = NEON[i % 4];
            if lit > 0.3 {
                p.glow(x, h - inset - 1., 5., color, lit * 0.35);
            }
            p.rect(x - 1., h - inset - 2., 2., 2., 0.5, solid(color, 0.12 + lit * 0.4));
        }
    }
}
