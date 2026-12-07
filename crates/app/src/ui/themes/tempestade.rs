//! Tempestade: a stormy night at sea in the nameplate (layered thunderclouds, branching
//! lightning that lights up the whole scene, slanting rain and a lighthouse on its rock
//! sweeping the dark with its beam); the avatar wears a ring of storm clouds with
//! electric arcs crackling around it and a bolt striking at its side; the card flashes
//! with distant strikes while rain falls and ripples the puddles at its bottom.

use crate::ui::art::{Pen, fade, grad, hash, polar, solid};
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const NIGHT: u32 = 0x0F172A;
const SLATE: u32 = 0x1E293B;
const STEEL: u32 = 0x334155;
const MIST: u32 = 0x64748B;
const RIM: u32 = 0x94A3B8;
const FLASH: u32 = 0xC7D2FE;
const VOLT: u32 = 0xA5B4FC;
const INDIGO: u32 = 0x818CF8;
const RAIN: u32 = 0xBFDBFE;
const LAMP: u32 = 0xFDE68A;

/// Lightning: each strike flickers three times, every few seconds (0 while dark). Also
/// returns which strike it is, so each one has its own shape and place.
fn lightning(t: f32, speed: f32, offset: f32) -> (f32, usize) {
    let x = t * speed + offset;
    let c = x.rem_euclid(1.);
    let pulse = |at: f32, k: f32| if c >= at { k * (-(c - at) / 0.022).exp() } else { 0. };
    ((pulse(0., 1.) + pulse(0.07, 0.85) + pulse(0.13, 0.45)).min(1.2), x.floor().max(0.) as usize)
}

/// Jagged path from (x0, y0) to (x1, y1) in `n` kinks, shaped by `seed`.
fn bolt_path(x0: f32, y0: f32, x1: f32, y1: f32, n: usize, jag: f32, seed: usize) -> Vec<(f32, f32)> {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / len, dx / len);
    (0..=n)
        .map(|k| {
            let f = k as f32 / n as f32;
            let off = if k == 0 { 0. } else { (hash(seed.wrapping_mul(37) + k, 90) - 0.5) * 2. * jag * (1. - f * 0.3) };
            (x0 + dx * f + nx * off, y0 + dy * f + ny * off)
        })
        .collect()
}

/// A bolt: a wide violet halo, a pale glow and a white-hot core.
fn draw_bolt(p: &mut Pen, points: &[(f32, f32)], width: f32, alpha: f32) {
    if !(alpha > 0.01) || !(width > 0.) {
        return;
    }
    p.line(points, width * 7., solid(INDIGO, alpha * 0.1));
    p.line(points, width * 3., solid(VOLT, alpha * 0.35));
    p.line(points, width * 1.4, solid(0xE0E7FF, alpha * 0.9));
    p.line(points, width * 0.6, solid(0xFFFFFF, alpha));
}

/// A strike from (x0, y0) to (x1, y1) forking `forks` times on its way down.
fn strike(p: &mut Pen, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, seed: usize, forks: usize, alpha: f32) {
    let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
    if !(len >= 2.) {
        return;
    }
    let main = bolt_path(x0, y0, x1, y1, 7, len * 0.09, seed);
    for (k, at) in [2usize, 4].into_iter().take(forks).enumerate() {
        let (bx, by) = main[at];
        let side = if hash(seed, 91 + k as u32) < 0.5 { -1. } else { 1. };
        let reach = len * (0.28 + hash(seed, 93 + k as u32) * 0.15);
        let branch = bolt_path(bx, by, bx + side * reach * 0.6, by + reach * 0.75, 4, reach * 0.12, seed * 3 + k + 1);
        draw_bolt(p, &branch, width * 0.55, alpha * 0.7);
    }
    draw_bolt(p, &main, width, alpha);
}

/// Lower edge of a cloud layer at `x`: billows about `scale` wide hanging `depth` below
/// `base`, drifting with `drift`.
fn billows(x: f32, base: f32, depth: f32, scale: f32, drift: f32, salt: u32) -> f32 {
    // Two rows of billows of different sizes overlap, so the edge is irregular.
    let (a, m) = billow(x, scale, drift);
    let (b, n) = billow(x, scale * 0.63, drift * 1.3 + 0.37);
    let big = depth * a * (0.65 + hash(m, salt) * 0.55);
    let small = depth * 0.8 * b * (0.45 + hash(n, salt + 7) * 0.65);
    base + big.max(small)
}

/// How far into its billow `x` is (0 at the joins, 1 in the middle) and which billow.
fn billow(x: f32, scale: f32, drift: f32) -> (f32, usize) {
    let v = (x / scale.max(1.) + drift).max(0.);
    let s = v.fract() - 0.5;
    ((1. - 4. * s * s).max(0.).sqrt(), v.floor() as usize)
}

/// Slanting rain over x0..x1: streaks `len` long falling at `speed`, fading in over
/// `ramp` from the left (none when 0). Streaks that would leave x0..x1 are skipped.
fn rain(p: &mut Pen, x0: f32, x1: f32, count: usize, len: f32, width: f32, speed: f32, slant: f32, alpha: f32, ramp: f32, salt: u32, t: f32) {
    let h = p.h;
    if !(x1 - x0 >= 2.) {
        return;
    }
    for i in 0..count {
        let life = (t * speed * (0.85 + hash(i, salt) * 0.3) + hash(i, salt + 1)).rem_euclid(1.);
        let y = -len + life * (h + len * 2.);
        let x = x0 + (x1 - x0 + h * slant) * hash(i, salt + 2) - (y + len) * slant;
        let end = (x - len * slant, y + len);
        if x > x1 || end.0 < x0 {
            continue;
        }
        let a = alpha * if ramp > 0. { ((end.0 - x0) / ramp).clamp(0., 1.) } else { 1. };
        // Laid out from its head, every streak is the same shape and comes from the cache.
        p.translated(x, y, |p| p.line(&[(0., 0.), (-len * slant, len)], width, grad(180., RAIN, 0., RAIN, a)));
    }
}

/// Lighthouse whose tower is `hgt` tall standing at (x, base); dark at night and in its
/// true colors in a flash (`lit`). Returns the lamp's position.
fn lighthouse(p: &mut Pen, x: f32, base: f32, hgt: f32, lit: f32) -> (f32, f32) {
    let night = |c: u32| mix(mix(c, NIGHT, 0.6), c, lit.min(1.));
    let (bw, tw) = (hgt * 0.3, hgt * 0.18);
    let top = base - hgt;
    let half = |y: f32| {
        let f = ((base - y) / hgt.max(0.1)).clamp(0., 1.);
        (bw + (tw - bw) * f) * 0.5
    };
    p.poly(&[(x - bw * 0.5, base), (x - tw * 0.5, top), (x + tw * 0.5, top), (x + bw * 0.5, base)], grad(90., night(0xF1F5F9), 1., night(0x94A3B8), 1.));
    for (f0, f1) in [(0.14, 0.32), (0.5, 0.68)] {
        let (y0, y1) = (base - hgt * f0, base - hgt * f1);
        p.poly(&[(x - half(y0), y0), (x - half(y1), y1), (x + half(y1), y1), (x + half(y0), y0)], grad(90., night(0xEF4444), 1., night(0x991B1B), 1.));
    }
    // The side away from the lamp light.
    p.poly(&[(x + bw * 0.1, base), (x + tw * 0.08, top), (x + tw * 0.5, top), (x + bw * 0.5, base)], solid(NIGHT, 0.3));
    if hgt >= 18. {
        p.rect(x - bw * 0.11, base - hgt * 0.12, bw * 0.22, hgt * 0.12, bw * 0.1, solid(0x0B1220, 0.9));
        p.rect(x - tw * 0.1, base - hgt * 0.84, tw * 0.2, hgt * 0.07, 0., solid(LAMP, 0.75));
    }
    // Gallery, lamp room and roof.
    let edge = (hgt * 0.014).max(0.5);
    let gallery = top - hgt * 0.035;
    p.rect(x - tw * 0.82, gallery, tw * 1.64, hgt * 0.045, hgt * 0.01, solid(night(0x334155), 1.));
    p.line(&[(x - tw * 0.82, gallery - hgt * 0.045), (x + tw * 0.82, gallery - hgt * 0.045)], edge, solid(night(0x475569), 1.));
    for k in [-0.8f32, 0., 0.8] {
        p.line(&[(x + tw * k, gallery - hgt * 0.045), (x + tw * k, gallery)], edge, solid(night(0x475569), 1.));
    }
    let room = hgt * 0.15;
    let room_top = gallery - room;
    p.rect(x - tw * 0.38, room_top, tw * 0.76, room, 0., solid(night(0x1F2937), 1.));
    p.rect(x - tw * 0.28, room_top + room * 0.14, tw * 0.56, room * 0.78, 0., grad(180., 0xFFFBEB, 1., LAMP, 1.));
    p.poly(&[(x - tw * 0.5, room_top + edge * 0.5), (x, room_top - hgt * 0.12), (x + tw * 0.5, room_top + edge * 0.5)], grad(90., night(0xB91C1C), 1., night(0x7F1D1D), 1.));
    p.circle(x, room_top - hgt * 0.13, hgt * 0.02, solid(night(0x334155), 1.));
    (x, room_top + room * 0.5)
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let (fl, seed) = lightning(t, 0.28, 0.);
    let lit = |color: u32, k: f32| mix(color, FLASH, fl.min(1.) * k);
    p.rect(0., 0., w, h, r, grad(90., NIGHT, 0.15, SLATE, 0.95));
    p.rect(0., 0., w, h, r, grad(180., 0x020617, 0.3, STEEL, 0.25));
    // The sky lights up with each strike.
    p.rect(0., 0., w, h, r, grad(90., FLASH, 0., FLASH, fl * 0.4));
    // Sheet lightning flickering inside the clouds between strikes.
    let tick = (t * 2.3) as usize;
    if hash(tick, 52) > 0.5 {
        let x = w * (0.5 + hash(tick, 53) * 0.4);
        p.glow_box(x, h * 0.18, h * 0.9, h * 0.3, FLASH, (1. - (t * 2.3).fract()) * 0.35);
    }
    rain(p, w * 0.34, w - r, 14, h * 0.16, 0.7, 1.5, 0.28, 0.32, w * 0.1, 30, t);
    // Thunderclouds, back to front: dark and heavy, a silver lining on every billow
    // and their bellies lit from inside by the flashes.
    let lx = w - r - h * 0.62;
    let horizon = h * 0.8;
    let layers = [(0.1, 0.26, 0.5, 0.03, 0x2E3A55, 0.7), (0.04, 0.2, 0.42, 0.045, 0x232C44, 0.5), (-0.02, 0.16, 0.34, 0.06, 0x171E30, 0.35)];
    for (k, &(base, depth, scale, speed, color, light)) in layers.iter().enumerate() {
        let drift = t * speed + k as f32 * 0.37;
        let sc = h * scale;
        let bottom = move |x: f32| billows(x, h * base, h * depth, sc, drift, 60 + k as u32);
        if k == 2 {
            // The strike comes down from behind the front clouds.
            if fl > 0.04 {
                let bx = w * 0.44 + (lx - h * 0.7 - w * 0.44).max(0.) * hash(seed, 54);
                p.glow(bx, h * 0.5, h * 0.9, VOLT, fl * 0.5);
                strike(p, bx, h * 0.18, bx - h * 0.15 + hash(seed, 55) * h * 0.3, horizon, (h * 0.03).max(0.9), seed, 2, fl.min(1.));
            }
        }
        // Opaque over the art, fading out quickly towards the name.
        let solid_from = w * 0.48;
        p.band(w * 0.32, solid_from + 1., r, move |_| 0., bottom, grad(90., lit(color, light), 0., lit(color, light), 0.98));
        p.band(solid_from, w, r, move |_| 0., bottom, solid(lit(color, light), 0.98));
        // Each billow is rounded by a soft light in its belly, brighter in a flash.
        let from = w * 0.42;
        let first = (from / sc.max(1.) + drift).floor();
        for m in 0..16 {
            let x = (first + m as f32 + 0.5 - drift) * sc;
            if x > w - r - sc * 0.5 {
                break;
            }
            if x < from {
                continue;
            }
            let y = billows(x, h * base, h * depth, sc, drift, 60 + k as u32);
            let fade_in = ((x - from) / (w * 0.15)).clamp(0., 1.);
            p.glow_box(x - sc * 0.08, y - h * depth * 0.45, sc * 0.36, h * depth * 0.38, lit(0x52608A, 0.9), (0.28 + fl * 0.35) * fade_in);
        }
        let rim: Vec<_> = (0..=72)
            .map(|i| {
                let x = w * 0.42 + (w * 0.58 - r) * i as f32 / 72.;
                (x, bottom(x) - 0.5)
            })
            .collect();
        p.line(&rim, (h * 0.016).max(0.8), grad(90., lit(0x8494B8, 0.8), 0., lit(0x8494B8, 0.8), 0.45 + fl * 0.5));
    }
    // A rough sea.
    p.strip(w * 0.32, w, horizon, h, r, grad(90., 0x0B1324, 0., lit(0x1B2A44, 0.3), 0.96));
    p.strip(w * 0.36, w, horizon - 0.5, horizon + 0.6, r, grad(90., RIM, 0., lit(RIM, 0.6), 0.5));
    for k in 0..3 {
        let y0 = horizon + (h - horizon) * (0.18 + k as f32 * 0.3);
        let swell: Vec<_> = (0..=30)
            .map(|i| {
                let x = w * 0.38 + (w * 0.62 - r) * i as f32 / 30.;
                (x, y0 + (x / h * (3.1 - k as f32 * 0.6) - t * (1.4 + k as f32 * 0.3)).sin() * h * 0.02)
            })
            .collect();
        p.line(&swell, 0.8, grad(90., RIM, 0., lit(RIM, 0.6), 0.45 - k as f32 * 0.1));
    }
    // The rock, with spray bursting up against it.
    let rock = move |x: f32| {
        let d = (x - lx) / (h * 0.5);
        let jag = ((x * 0.7).sin() * 0.5 + (x * 1.9 + 1.).sin() * 0.3) * h * 0.012;
        horizon + h * 0.05 - (1. - d * d).max(0.) * h * 0.1 + jag
    };
    // Whitecaps breaking here and there.
    for i in 0..5 {
        let run = t * (0.35 + hash(i, 56) * 0.2) + hash(i, 57);
        let life = run.rem_euclid(1.);
        let n = run.max(0.) as usize * 5 + i;
        let x = w * 0.42 + (lx - h * 0.4 - w * 0.42).max(0.) * hash(n, 58) - life * h * 0.15;
        let y = horizon + (h - horizon) * (0.2 + hash(n, 59) * 0.55);
        let len = h * (0.08 + hash(n, 61) * 0.08) * (0.5 + (life * PI).sin() * 0.5);
        let crest = [(x - len, y + h * 0.008), (x - len * 0.3, y - h * 0.012), (x + len * 0.4, y - h * 0.006), (x + len, y + h * 0.01)];
        p.line(&crest, (h * 0.016).max(0.6), solid(lit(0xE2E8F0, 0.3), fade(life) * 0.55));
    }
    p.band(lx - h * 0.55, w, r, rock, move |_| h, grad(180., lit(0x1E293B, 0.3), 1., 0x0B1220, 1.));
    let ridge: Vec<_> = (0..=24)
        .map(|i| {
            let x = lx - h * 0.5 + ((w - r) - (lx - h * 0.5)).max(0.) * i as f32 / 24.;
            (x, rock(x) + 0.4)
        })
        .collect();
    p.line(&ridge, (h * 0.015).max(0.6), solid(lit(0x475569, 0.6), 0.7));
    // The lighthouse and its sweeping beam.
    let (ax, ay) = lighthouse(p, lx, rock(lx) + h * 0.01, h * 0.5, fl);
    let spin = t * 0.75;
    let (dir, toward) = (spin.sin(), spin.cos());
    let reach = dir.abs().powf(0.6);
    if reach > 0.05 {
        let len = if dir < 0. { ax - w * 0.32 } else { w - ax } * reach;
        if len > 2. {
            let (x0, x1) = if dir < 0. { (ax - len, ax) } else { (ax, ax + len) };
            let d = move |x: f32| ((x - ax).abs() / len).clamp(0., 1.);
            let angle = if dir < 0. { 270. } else { 90. };
            let spread = h * 0.16;
            p.band(x0, x1, r, move |x| ay - h * 0.03 - spread * 1.6 * d(x), move |x| ay + h * 0.03 + spread * 1.1 * d(x), grad(angle, LAMP, 0.16 * reach, LAMP, 0.));
            p.band(x0, x1, r, move |x| ay - h * 0.015 - spread * d(x), move |x| ay + h * 0.015 + spread * 0.6 * d(x), grad(angle, 0xFFFBEB, 0.55 * reach, 0xFFFBEB, 0.));
        }
    }
    let flare = ((toward - 0.6) / 0.4).clamp(0., 1.).powi(2);
    p.glow(ax, ay, h * (0.22 + flare * 0.35), LAMP, 0.5 + flare * 0.4);
    if flare > 0.02 {
        p.sparkle(ax, ay, h * 0.15 * flare, 0., solid(0xFFFFFF, flare));
    }
    p.glow_box(ax - h * 0.2, horizon + h * 0.06, h * 0.35, h * 0.05, LAMP, 0.12 + flare * 0.25);
    rain(p, w * 0.34, w - r, 12, h * 0.26, 1., 2.1, 0.3, 0.5, w * 0.12, 40, t);
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let (fl, seed) = lightning(t, 0.27, 0.4);
    let lit = |color: u32, k: f32| mix(color, FLASH, fl.min(1.) * k);
    if !front {
        p.glow(c, c, c * 1.5, 0x6366F1, 0.25 + fl * 0.45);
        for i in 0..8 {
            let life = (t * 1.5 + hash(i, 28)).rem_euclid(1.);
            let x = s * (hash(i, 29) * 1.5 - 0.15) - life * s * 0.2;
            let y = s * (-0.3 + life * 1.5);
            p.translated(x, y, |p| p.line(&[(0., 0.), (-s * 0.04, s * 0.14)], (s * 0.012).max(0.5), grad(180., RAIN, 0., RAIN, 0.55)));
        }
        // A ring of storm clouds, lit from above, swelling slowly.
        p.ring(c, c, c + w * 1.3, w * 1.3, lit(0x1A2238, 0.3), 1.);
        let n = if s >= 60. { 13 } else { 10 };
        for row in 0..2 {
            for i in 0..n {
                let turn = if row == 0 { 0.04 } else { -0.03 };
                let a = (i as f32 + row as f32 * 0.5) / n as f32 * TAU + t * turn;
                let swell = 1. + 0.07 * (t * 0.8 + i as f32 * 1.7 + row as f32).sin();
                // Heavier over the top, thinner underneath.
                let weight = 0.75 + 0.5 * (-a.sin()).max(0.);
                let puff = w * (1.45 + hash(i, 10 + row) * 0.6) * if row == 0 { 1. } else { 0.78 } * swell * weight;
                let (x, y) = polar(c, c, a, c + w * if row == 0 { 1.6 } else { 1.05 });
                // One mass lit from above: puffs over the top are lighter.
                let up = (-a.sin()) * 0.5 + 0.5;
                let base = if row == 0 { mix(0x161D30, 0x4A5980, up) } else { mix(0x222B45, 0x5E6E96, up) };
                p.circle(x, y, puff, grad(180., lit(mix(base, 0xA5B4D8, 0.12), 0.6), 1., lit(mix(base, 0x0B1020, 0.2), 0.4), 1.));
                if row == 0 && s >= 30. && up > 0.6 {
                    // Light catching the top of the upper billows.
                    p.circle(x - puff * 0.2, y - puff * 0.32, puff * 0.48, solid(lit(0x8B9BC0, 0.6), 0.28 * (up - 0.6) / 0.4));
                }
            }
        }
        // A dark edge with a charged line hugging the photo.
        p.ring(c, c, c + w * 0.4, w * 0.4, lit(NIGHT, 0.2), 1.);
        p.ring(c, c, c + w * 0.55, w * 0.5, INDIGO, 0.12 + fl * 0.2);
        p.ring(c, c, c + w * 0.24, (w * 0.16).max(0.5), VOLT, 0.5 + fl * 0.45);
        // Electric arcs crackling around the ring.
        let tick = (t * 14.) as usize;
        for k in 0..3 {
            let rate = 0.45 + k as f32 * 0.13;
            let run = t * rate + k as f32 * 0.37;
            let life = run.rem_euclid(1.);
            let on = if life < 0.5 { (life / 0.5 * PI).sin() } else { 0. };
            let a = (on.max(fl.min(1.)) * (0.6 + 0.4 * hash(tick + k * 7, 72))).min(1.);
            if a < 0.03 {
                continue;
            }
            let a0 = hash(run.max(0.) as usize * 3 + k, 70) * TAU;
            let span = 0.6 + hash(run.max(0.) as usize * 3 + k, 73) * 0.5;
            let arc: Vec<_> = (0..=9)
                .map(|j| {
                    let f = j as f32 / 9.;
                    let jitter = (hash(tick * 11 + j + k * 101, 71) - 0.5) * w * 1.5 * (f * PI).sin();
                    polar(c, c, a0 + span * f, c + w * 0.95 + jitter)
                })
                .collect();
            let (hx, hy) = arc[4];
            p.glow(hx, hy, w * 2.4, INDIGO, 0.35 * a);
            p.line(&arc, w * 1.4, solid(INDIGO, 0.18 * a));
            p.line(&arc, w * 0.6, solid(VOLT, 0.6 * a));
            p.line(&arc, (w * 0.2).max(0.6), solid(0xFFFFFF, a));
        }
    } else {
        // A thundercloud over the upper right of the rim, lit from above...
        let bob = (t * 0.5).sin() * s * 0.015;
        let (x, y) = (c + c * 0.62 + bob, c - c * 0.88);
        let k = s * 0.5;
        // ...striking down past the side of the photo.
        if fl > 0.04 {
            let (x0, y0) = (x + k * 0.12, y + k * 0.1);
            p.glow(s * 1.1, s * 0.45, s * 0.35, VOLT, fl * 0.6);
            strike(p, x0, y0, s * 1.24, s * 0.86, (s * 0.022).max(0.7), seed, 1, fl.min(1.));
        }
        p.glow(x, y, k * 0.6, VOLT, 0.15 + fl * 0.3);
        p.rect(x - k * 0.5, y - k * 0.1, k, k * 0.26, k * 0.13, grad(180., lit(0x56668C, 0.6), 1., lit(0x1A2238, 0.4), 1.));
        for (u, v, rr, top) in [(-0.17, -0.07, 0.19, 0x7383A8), (0.1, -0.15, 0.25, 0x67779E), (0.33, -0.01, 0.14, 0x56668C)] {
            p.circle(x + u * k, y + v * k, rr * k, grad(180., lit(top, 0.6), 1., lit(0x2A3550, 0.4), 1.));
        }
        if k >= 16. {
            let rim: Vec<_> = (0..=10).map(|i| (x - k * 0.42 + k * 0.84 * i as f32 / 10., y + k * 0.16)).collect();
            p.line(&rim, (k * 0.025).max(0.5), solid(lit(RIM, 0.8), 0.5 + fl * 0.4));
        }
        // Sparks jumping on the rim now and then.
        let tick = (t * 12.) as usize;
        for i in 0..2 {
            let life = (t * 0.8 + i as f32 * 0.5).rem_euclid(1.);
            if life > 0.3 {
                continue;
            }
            let n = (t * 0.8 + i as f32 * 0.5) as usize * 2 + i;
            let a = FRAC_PI_2 + (hash(n, 74) - 0.5) * 2.4 + if i == 0 { 0. } else { PI };
            let zig: Vec<_> = (0..=4)
                .map(|j| {
                    let f = j as f32 / 4.;
                    let jitter = (hash(tick * 5 + j + i * 31, 75) - 0.5) * w * 1.2;
                    polar(c, c, a + (f - 0.5) * 0.35, c + w * 0.3 + jitter)
                })
                .collect();
            let alpha = (life / 0.3 * PI).sin();
            p.line(&zig, w * 0.5, solid(VOLT, 0.5 * alpha));
            p.line(&zig, (w * 0.16).max(0.5), solid(0xFFFFFF, alpha));
        }
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let (fl, seed) = lightning(t, 0.21, 0.13);
    let lit = |color: u32, k: f32| mix(color, FLASH, fl.min(1.) * k);
    // The whole card lights up with each strike.
    p.rect(0., 0., w, h, radius, grad(180., FLASH, fl * 0.14, FLASH, fl * 0.04));
    // Heavy clouds hanging from the top.
    let drift = t * 0.012;
    let clouds = move |x: f32| billows(x, 0., 28., 72., drift, 77);
    p.band(0., w, radius, move |_| 0., clouds, grad(180., lit(SLATE, 0.3), 0.55, lit(STEEL, 0.5), 0.4));
    // A distant bolt down one side of the card.
    if fl > 0.05 {
        let left = hash(seed, 80) < 0.5;
        let x = if left { w * (0.05 + hash(seed, 81) * 0.12) } else { w * (0.83 + hash(seed, 81) * 0.12) };
        let x = x.clamp(radius, (w - radius).max(radius));
        let end = (x + (hash(seed, 82) - 0.5) * 40., h * (0.38 + hash(seed, 83) * 0.25));
        let path = bolt_path(x, 14., end.0, end.1, 9, 10., seed);
        draw_bolt(p, &path, 0.9, fl.min(1.) * 0.35);
    }
    // Rain at two depths.
    let (lo, hi) = (radius, (w - radius).max(radius));
    rain(p, lo, hi, 22, 12., 0.7, 0.38, 0.22, 0.14, 0., 90, t);
    rain(p, lo, hi, 10, 22., 0.9, 0.62, 0.26, 0.2, 0., 95, t);
    // Mist along the bottom, and puddles rippling.
    p.glow_box(w * 0.3, h, w * 0.4, 22., MIST, 0.12);
    p.glow_box(w * 0.75, h, w * 0.35, 18., MIST, 0.1);
    for i in 0..5 {
        let run = t * (0.55 + hash(i, 84) * 0.25) + hash(i, 85);
        let life = run.rem_euclid(1.);
        let n = run.max(0.) as usize * 5 + i;
        let x = lo + 12. + (hi - lo - 24.).max(0.) * hash(n, 86);
        let y = h - radius * 0.6 - 4. - hash(n, 87) * 14.;
        let rx = 2. + life * 13.;
        let ring = Pen::ellipse_points(x, y, rx, rx * 0.28, 0., 0., TAU, 18);
        p.line(&ring, 0.8, solid(RAIN, (1. - life).powi(2) * 0.3));
        if life < 0.5 {
            let inner = Pen::ellipse_points(x, y, rx * 0.5, rx * 0.14, 0., 0., TAU, 12);
            p.line(&inner, 0.6, solid(RAIN, (1. - life * 2.) * 0.25));
        }
    }
    // Faint electric glints in the clouds.
    let tick = (t * 1.7) as usize;
    if hash(tick, 88) > 0.6 {
        let x = lo + (hi - lo) * hash(tick, 89);
        p.glow_box(x, 14., 50., 16., FLASH, (1. - (t * 1.7).fract()) * 0.18);
    }
}
