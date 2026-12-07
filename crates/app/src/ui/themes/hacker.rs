//! Hacker: a green terminal. The nameplate is code rain behind an emerald padlock inside a
//! targeting HUD that fills up as the "hack" runs until the lock pops open, with CRT
//! scanlines and a glitch now and then; the avatar border is a radar ring with rotating
//! HUD segments, a tick scale and binary digits around it, locked on by corner brackets;
//! the card rains code softly along its sides.

use crate::ui::art::{Pen, grad, hash, polar, smoothstep, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// One code glyph (a few katakana and digit shapes made of one or two strokes) in a
/// cell `gw` x `gh` with its top-left at (x, y).
fn glyph(p: &mut Pen, x: f32, y: f32, gw: f32, gh: f32, id: usize, color: u32, alpha: f32) {
    if !(alpha > 0.01) {
        return;
    }
    let k = (gw * 0.28).max(0.7);
    let bg = solid(color, alpha);
    match id % 7 {
        // 0
        0 => p.frame(x, y, gw, gh, gw * 0.4, k, color, alpha),
        // 1
        1 => {
            p.rect(x + (gw - k) * 0.6, y, k, gh, 0., bg);
            p.rect(x + gw * 0.1, y, (gw - k) * 0.6, k, 0., bg);
        }
        // ア
        2 => {
            p.rect(x, y, gw, k, 0., bg);
            p.rect(x + gw * 0.4, y + gh * 0.35, k, gh * 0.65, 0., bg);
        }
        // ニ
        3 => {
            p.rect(x + gw * 0.1, y + gh * 0.12, gw * 0.8, k, 0., bg);
            p.rect(x, y + gh - k, gw, k, 0., bg);
        }
        // ト
        4 => {
            p.rect(x + gw * 0.2, y, k, gh, 0., bg);
            p.rect(x + gw * 0.2, y + gh * 0.4, gw * 0.8, k, 0., bg);
        }
        // コ
        5 => {
            p.rect(x, y, gw, k, 0., bg);
            p.rect(x + gw - k, y, k, gh, 0., bg);
        }
        // 十
        _ => {
            p.rect(x, y + gh * 0.38, gw, k, 0., bg);
            p.rect(x + (gw - k) * 0.5, y, k, gh, 0., bg);
        }
    }
}

/// Columns of code falling between x0 and x1, glyphs `cell` tall; `alpha_at` scales
/// each column by its position.
fn rain(p: &mut Pen, x0: f32, x1: f32, h: f32, cell: f32, columns: usize, trail: usize, t: f32, salt: u32, head_alpha: f32, alpha_at: impl Fn(f32) -> f32) {
    if columns == 0 || !(x1 > x0) {
        return;
    }
    let gap = (x1 - x0) / columns as f32;
    let (gw, gh) = (cell * 0.62, cell * 0.8);
    for c in 0..columns {
        let x = x0 + (c as f32 + 0.2 + hash(c, salt) * 0.4) * gap;
        let fade_in = alpha_at(x);
        if !(fade_in > 0.01) {
            continue;
        }
        let speed = 0.35 + hash(c, salt + 1) * 0.5;
        // The head enters at the top as the end of the last trail leaves at the bottom.
        let span = h + cell * (trail as f32 + 1.);
        let head = ((t * speed * 0.7 + hash(c, salt + 2) * 3.) % 1.) * span - cell;
        for k in 0..trail {
            let y = head - k as f32 * cell;
            if y < -cell || y > h {
                continue;
            }
            let row = ((y / cell).floor() as i32).rem_euclid(97) as usize;
            let flick = if k == 0 { (t * 7.) as usize } else { (t * 0.8 + hash(c, salt + 3) * 5.) as usize };
            let id = (hash(c * 131 + row * 7 + flick * 3, salt + 4) * 7.) as usize;
            let (color, alpha) = if k == 0 {
                (0xECFCCB, head_alpha)
            } else {
                (if k == 1 { 0x86EFAC } else { 0x22C55E }, head_alpha * 0.75 * (1. - k as f32 / trail as f32))
            };
            if k == 0 {
                p.glow(x + gw / 2., y + gh / 2., cell * 1.3, 0x4ADE80, 0.45 * head_alpha * fade_in);
            }
            if k <= 1 {
                glyph(p, x, y, gw, gh, id, color, alpha * fade_in);
            } else {
                faded_glyph(p, x, y, gw, gh, id, color, alpha * fade_in);
            }
        }
    }
}

/// An older glyph further up a column, reduced to a single stroke.
fn faded_glyph(p: &mut Pen, x: f32, y: f32, gw: f32, gh: f32, id: usize, color: u32, alpha: f32) {
    if !(alpha > 0.01) {
        return;
    }
    let k = (gw * 0.28).max(0.7);
    let bg = solid(color, alpha);
    match id % 7 {
        0 => p.frame(x, y, gw, gh, gw * 0.4, k, color, alpha),
        1 => p.rect(x + (gw - k) * 0.5, y, k, gh, 0., bg),
        2 => p.rect(x, y + gh * 0.45, gw, k, 0., bg),
        3 => p.rect(x + gw * 0.15, y, k, gh, 0., bg),
        4 => p.rect(x + gw * 0.3, y + gh * 0.35, gw * 0.4, gh * 0.3, 0., bg),
        5 => p.rect(x + gw - k, y + gh * 0.4, k, gh * 0.6, 0., bg),
        _ => p.rect(x, y + gh - k, gw, k, 0., bg),
    }
}

/// Emerald padlock centered on (x, y), its body `l` wide; `open` lifts the shackle.
fn padlock(p: &mut Pen, x: f32, y: f32, l: f32, open: f32, glow: f32, glitch: f32) {
    let e = (l * 0.045).max(0.6);
    let (bw, bh) = (l, l * 0.8);
    let top = y - l * 0.1;
    let lift = open * l * 0.24;
    let rs = l * 0.27;
    let ts = l * 0.15;
    let ys = top - l * 0.22 - lift;
    // The shackle: a U from the left leg (long, it stays in the body) to the right one.
    let mut shackle = Vec::with_capacity(18);
    shackle.push((x - rs, top + l * 0.3 - lift));
    for i in 0..=14 {
        let a = PI + i as f32 / 14. * PI;
        shackle.push((x + rs * a.cos(), ys + rs * a.sin()));
    }
    shackle.push((x + rs, top + l * 0.08 - lift));
    p.line(&shackle, ts + e * 2., solid(0x052E16, 1.));
    p.line(&shackle, ts, grad(90., 0xECFDF5, 1., 0x16A34A, 1.));
    let lit: Vec<_> = shackle.iter().take(7).map(|&(sx, sy)| (sx - ts * 0.18, sy)).collect();
    p.line(&lit, ts * 0.28, solid(0xFFFFFF, 0.6));
    // Colour fringes when the screen glitches.
    if glitch > 0. {
        let g = l * 0.12 * glitch;
        p.rect(x - bw / 2. - g, top, bw, bh, l * 0.16, solid(0xF0ABFC, 0.55));
        p.rect(x - bw / 2. + g, top, bw, bh, l * 0.16, solid(0x22D3EE, 0.55));
    }
    // The body: outline, emerald fill, shade on the right, a glassy top and a lit edge.
    p.rect(x - bw / 2. - e, top - e, bw + e * 2., bh + e * 2., l * 0.16 + e, solid(0x052E16, 1.));
    p.rect(x - bw / 2., top, bw, bh, l * 0.16, grad(180., 0x86EFAC, 1., 0x15803D, 1.));
    p.rect(x - bw / 2., top, bw, bh, l * 0.16, grad(90., 0x052E16, 0., 0x052E16, 0.4));
    p.rect(x - bw / 2. + e, top + e, bw - e * 2., bh * 0.2, l * 0.12, grad(180., 0xFFFFFF, 0.5, 0xFFFFFF, 0.));
    p.line(&[(x - bw * 0.4, top + bh * 0.24), (x - bw * 0.4, top + bh * 0.8)], l * 0.05, solid(0xF0FDF4, 0.55));
    p.line(&[(x - bw * 0.3, top + bh * 0.2), (x + bw * 0.38, top + bh * 0.2)], (l * 0.03).max(0.5), solid(0x14532D, 0.55));
    // Keyhole, glowing from inside as the hack runs.
    let ky = top + bh * 0.48;
    p.circle(x, ky, l * 0.1, solid(0x022C22, 1.));
    p.poly(&[(x - l * 0.045, ky), (x + l * 0.045, ky), (x + l * 0.075, ky + l * 0.22), (x - l * 0.075, ky + l * 0.22)], solid(0x022C22, 1.));
    p.glow(x, ky + l * 0.06, l * 0.2, 0x4ADE80, 0.35 + glow * 0.55);
    p.circle(x, ky, l * 0.04, solid(0xBBF7D0, 0.4 + glow * 0.6));
    // Rivets.
    for side in [-1., 1.] {
        let (rx, ry) = (x + side * bw * 0.34, top + bh * 0.8);
        p.circle(rx, ry, l * 0.045, solid(0x14532D, 0.9));
        p.circle(rx - l * 0.012, ry - l * 0.012, l * 0.02, solid(0xF0FDF4, 0.85));
    }
}

/// Screen glitch strength at `t`: a short burst every few seconds.
fn glitching(t: f32, salt: f32) -> f32 {
    let k = (t * 0.23 + salt).fract();
    if k < 0.03 { 1. - (k / 0.03 - 0.5).abs() } else { 0. }
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Black glass with a green phosphor glow rising from the bottom.
    p.rect(0., 0., w, h, r, grad(90., 0x022C22, 0.12, 0x010B06, 0.96));
    p.rect(0., 0., w, h, r, grad(180., 0x000000, 0., 0x14532D, 0.42));
    let (lx, ly) = (w - r * 0.4 - h * 0.95, h * 0.5);
    p.glow_box(lx, ly, h * 1.7, h * 0.85, 0x16A34A, 0.32);

    // Code rain, fading in from the left.
    let cell = (h * 0.13).max(3.5);
    let x1 = w - r * 0.5 - cell * 0.6;
    let gap = cell * 1.35;
    let x0 = (w * 0.33).max(x1 - gap * 16.);
    let columns = ((x1 - x0) / gap).floor().clamp(0., 16.) as usize;
    let fade_to = w * 0.12;
    // Columns behind the HUD's dark lens are skipped.
    let lens = h * 0.36 * 0.75;
    rain(p, x0, x1, h, cell, columns, 6, t, 1, 1., |x| {
        if (x - lx).abs() < lens { 0. } else { ((x - w * 0.31) / fade_to.max(1.)).clamp(0., 1.) }
    });

    // The hack: the HUD ring fills, the lock pops open, then it all starts over.
    let period = 4.6;
    let phase = (t / period).fract();
    let progress = smoothstep(phase / 0.62);
    let open = smoothstep((phase - 0.62) / 0.06) * (1. - smoothstep((phase - 0.9) / 0.06));
    let burst = if phase >= 0.62 { (-(phase - 0.62) / 0.06).exp() } else { 0. };
    let glitch = glitching(t, 0.5);
    let gx = lx + glitch * h * 0.05;

    let hr = h * 0.36;
    p.circle(gx, ly, hr, solid(0x010B06, 0.72));
    p.glow(gx, ly, hr * 1.2, 0x4ADE80, 0.12 + burst * 0.5 + open * 0.15);
    let thin = (h * 0.014).max(0.6);
    p.ring(gx, ly, hr, thin, 0x22C55E, 0.45);
    // Rotating HUD segments.
    for (k, (start, len)) in [(0., 1.2), (2.2, 0.55), (3.3, 1.5), (5.2, 0.4)].into_iter().enumerate() {
        let a = start + t * if k % 2 == 0 { 0.7 } else { -0.45 };
        let rr = hr + h * if k % 2 == 0 { 0.035 } else { 0.06 };
        p.arc(gx, ly, rr, a, a + len, (h * 0.022).max(0.8), solid(mix(0x4ADE80, 0xECFCCB, burst), 0.8));
    }
    // Ticks turning slowly the other way, every fourth longer (the short ones first, so
    // each kind shares a path).
    for long in [false, true] {
        for i in (0..16).filter(|i| (i % 4 == 0) == long) {
            let a = i as f32 / 16. * TAU - t * 0.15;
            let (a0, a1) = (hr + h * 0.085, hr + h * if long { 0.12 } else { 0.1 });
            p.line(&[polar(gx, ly, a, a0), polar(gx, ly, a, a1)], thin, solid(0x86EFAC, if long { 0.8 } else { 0.45 }));
        }
    }
    // Progress around the inside, bright at its head.
    let pr = hr - h * 0.035;
    let done = progress.max(open);
    if done > 0.01 {
        let end = -FRAC_PI_2 + done * TAU;
        p.arc(gx, ly, pr, -FRAC_PI_2, end, (h * 0.03).max(1.), solid(mix(0x22C55E, 0xECFCCB, burst), 0.85));
        let (hx, hy) = polar(gx, ly, end, pr);
        p.glow(hx, hy, h * 0.1, 0xBBF7D0, 0.7 * (1. - open));
    }
    padlock(p, gx, ly + h * 0.05, h * 0.34, open, progress, glitch);
    // A glint on the shackle when it opens.
    if burst > 0.02 {
        let (sx, sy) = (gx - h * 0.09, ly - h * 0.2 - open * h * 0.08);
        p.glow(sx, sy, h * 0.25, 0xECFCCB, burst * 0.7);
        p.sparkle(sx, sy, h * 0.16 * burst, 0.4, solid(0xFFFFFF, burst));
    }

    // CRT scanlines and a sweep line rolling down.
    p.scanlines(w * 0.3, r, 0.3);
    let sy = (t * 0.4).fract() * h * 1.2 - h * 0.1;
    for k in 1..4 {
        let tail = h * 0.04 * k as f32;
        p.strip(w * 0.32, w, sy - tail, sy, r, grad(90., 0x4ADE80, 0., 0x4ADE80, 0.035));
    }
    p.strip(w * 0.32, w, sy - 0.5, sy + 0.5, r, grad(90., 0x4ADE80, 0., 0xBBF7D0, 0.5));
    // Glitch: torn slices in magenta and cyan.
    if glitch > 0. {
        let seed = (t * 0.23 + 0.5).floor() as usize;
        for i in 0..3 {
            let y = h * hash(seed * 3 + i, 40);
            let bh = h * (0.04 + hash(seed * 3 + i, 41) * 0.08);
            let shift = (hash(seed * 3 + i, 42) - 0.5) * h * 0.4;
            let color = if i % 2 == 0 { 0xF0ABFC } else { 0x22D3EE };
            p.strip(w * 0.38 + shift, w, y, y + bh, r, grad(90., color, 0., color, 0.35 * glitch));
        }
    }
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let thin = (s * 0.012).max(0.6);
    if !front {
        p.glow(c, c, c * 1.5, 0x22C55E, 0.34);
        // A dark lens under the HUD.
        p.ring(c, c, c + w * 2.9, w * 2.9, 0x010B06, 0.6);
        // Radar ring hugging the photo, its sweep leaving a fading trail.
        let rr = c + w * 0.5;
        p.ring(c, c, c + w, w, 0x0F3D24, 1.);
        let sweep = t * 2.1;
        p.trail(c, c, rr, sweep, 2.4, w, 0x86EFAC, 0.95);
        let (hx, hy) = polar(c, c, sweep, rr);
        p.glow(hx, hy, w * 1.8, 0xBBF7D0, 0.7);
        p.circle(hx, hy, w * 0.45, solid(0xF0FDF4, 1.));
        // HUD segments turning both ways.
        let r2 = c + w * 1.75;
        for (k, (start, len)) in [(0., 1.1), (1.6, 0.45), (2.4, 1.5), (4.3, 0.3), (4.9, 0.9)].into_iter().enumerate() {
            let a = start + t * 0.55;
            p.arc(c, c, r2, a, a + len, w * if k % 2 == 0 { 0.5 } else { 0.32 }, solid(0x4ADE80, 0.88));
        }
        for i in 0..10 {
            let a = i as f32 / 10. * TAU - t * 0.35;
            p.arc(c, c, c + w * 2.35, a, a + 0.22, thin, solid(0x22C55E, 0.7));
        }
        // A tick scale.
        let r3 = c + w * 2.85;
        p.ring(c, c, r3 + thin * 0.5, thin, 0x22C55E, 0.35);
        for long in [false, true] {
            for i in (0..24).filter(|i| (i % 6 == 0) == long) {
                let a = i as f32 / 24. * TAU - FRAC_PI_2;
                let len = w * if long { 0.7 } else { 0.35 };
                p.line(&[polar(c, c, a, r3), polar(c, c, a, r3 + len)], thin, solid(0x86EFAC, if long { 0.85 } else { 0.45 }));
            }
        }
        // Binary digits flickering in two columns of text around the scale.
        let (gw, gh) = ((s * 0.032).max(0.8), (s * 0.055).max(1.2));
        for i in 0..12 {
            let side = if i < 6 { PI } else { 0. };
            let a = side + (i % 6) as f32 * 0.17 - 0.42;
            let (x, y) = polar(c, c, a, r3 + w * 1.25 + gw);
            let bit = hash(i + (t * 3. + hash(i, 50) * 4.) as usize * 12, 51) > 0.5;
            let alpha = 0.45 + 0.45 * wave(t * 3. + i as f32);
            if bit {
                p.rect(x - thin / 2., y - gh / 2., thin, gh, 0., solid(0xBBF7D0, alpha));
            } else {
                p.frame(x - gw / 2., y - gh / 2., gw, gh, gw * 0.45, thin, 0xBBF7D0, alpha);
            }
        }
    } else {
        // Corner brackets locking on: they close in, hold, blink, and start over.
        let cyc = (t / 3.4).fract();
        let close = smoothstep(cyc / 0.22);
        let blink = if (0.24..0.28).contains(&cyc) || (0.31..0.35).contains(&cyc) { 0.3 } else { 1. };
        let half = c * (1.14 + (1. - close) * 0.28);
        let arm = c * 0.34;
        let width = (s * 0.028).max(1.);
        let alpha = (0.35 + close * 0.6) * blink;
        for (sx, sy) in [(-1f32, -1f32), (1., -1.), (1., 1.), (-1., 1.)] {
            let (x, y) = (c + sx * half, c + sy * half);
            p.line(&[(x - sx * arm, y), (x, y), (x, y - sy * arm)], width, solid(0x4ADE80, alpha));
        }
        // A blinking dot and a readout flickering next to the top right bracket.
        let (x, y) = (c + half + width * 2., c - half);
        let on = wave(t * 5.) > 0.3;
        if on {
            p.glow(c - half, c - half - width * 2.5, width * 3., 0x4ADE80, 0.6);
        }
        p.rect(c - half - width * 0.6, c - half - width * 3.1, width * 1.2, width * 1.2, width * 0.3, solid(0xBBF7D0, if on { 1. } else { 0.3 }));
        for k in 0..3 {
            let len = s * (0.06 + hash(k + (t * 4.) as usize * 3, 52) * 0.1) * close;
            p.rect(x, y + k as f32 * width * 1.8, len, width * 0.8, 0., solid(0x86EFAC, 0.75 * blink));
        }
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Code rain, strongest along the sides so the middle stays calm.
    let columns = ((w / 22.).floor() as usize).clamp(1, 14);
    rain(p, 2., w - 2., h, 7., columns, 6, t * 0.5, 60, 0.5, |x| {
        let off = ((x - w / 2.).abs() / (w / 2.)).clamp(0., 1.);
        0.25 + 0.75 * off * off
    });
    // HUD corners.
    let (inset, arm) = (radius * 0.35 + 3., radius + 6.);
    for (sx, sy) in [(-1f32, -1f32), (1., -1.), (1., 1.), (-1., 1.)] {
        let x = if sx < 0. { inset } else { w - inset };
        let y = if sy < 0. { inset } else { h - inset };
        p.line(&[(x, y - sy * arm), (x, y), (x - sx * arm, y)], 1.3, solid(0x4ADE80, 0.38));
    }
    // A slow scan band and its bright edge.
    let sy = (t * 0.07).fract() * h * 1.3 - h * 0.15;
    p.strip(0., w, sy - h * 0.12, sy, radius, grad(180., 0x22C55E, 0., 0x22C55E, 0.05));
    p.strip(0., w, sy - 0.5, sy + 0.5, radius, grad(90., 0x4ADE80, 0., 0x86EFAC, 0.14));
    // A glitch line now and then.
    let glitch = glitching(t, 0.1);
    if glitch > 0. {
        let seed = (t * 0.23 + 0.1).floor() as usize;
        for i in 0..2 {
            let y = h * (0.1 + hash(seed * 2 + i, 61) * 0.8);
            let color = if i == 0 { 0xF0ABFC } else { 0x22D3EE };
            p.strip(0., w, y, y + 2., radius, grad(90., color, 0., color, 0.22 * glitch));
        }
    }
}
