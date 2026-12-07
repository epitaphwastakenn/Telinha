//! Sakura: cherry blossoms under a spring moon. The nameplate is a blossoming branch
//! crossing a big pale moon, a pagoda on the misty hills and petals riding the wind; the
//! avatar border is a wreath of blossoming twigs with petals swirling around it; the card
//! layer is a branch reaching in from the side and petals drifting down.

use crate::ui::art::{Pen, bezier, css_angle, fade, grad, hash, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A branch along `pts`: dark bark tapering from `w0` to `w1`, moonlit along its top.
fn branch(p: &mut Pen, pts: &[(f32, f32)], w0: f32, w1: f32, alpha: f32) {
    p.taper(pts, w0, w1, grad(180., 0x5B2340, alpha, 0x2A0A1C, alpha));
    let lit: Vec<_> = pts.iter().map(|&(x, y)| (x, y - w1 * 0.3)).collect();
    p.line(&lit, (w1 * 0.4).max(0.4), solid(0xFBCFE8, 0.3 * alpha));
}

/// One cherry blossom of radius `r`: five notched petals shading from a pink heart to
/// pale tips, a magenta eye and golden stamens.
fn flower(p: &mut Pen, x: f32, y: f32, r: f32, rot: f32, tint: f32, alpha: f32) {
    if !(r >= 0.8) || !(alpha > 0.01) {
        return;
    }
    let tip = mix(0xFFF5F8, 0xFBCFE8, tint);
    let heart = mix(0xF472B6, 0xEC4899, tint);
    for i in 0..5 {
        let a = rot + i as f32 * TAU / 5.;
        p.petal(x, y, r, a, grad(css_angle(a.cos(), a.sin()), heart, alpha, tip, alpha));
    }
    p.circle(x, y, r * 0.3, solid(0xBE185D, alpha * 0.8));
    if r >= 4.5 {
        for i in 0..5 {
            let a = rot + (i as f32 + 0.5) * TAU / 5.;
            p.circle(x + a.cos() * r * 0.36, y + a.sin() * r * 0.36, (r * 0.075).max(0.45), solid(0xFDE68A, alpha));
        }
    }
    p.circle(x, y, r * 0.12, solid(0xFEF3C7, alpha));
}

/// A closed bud pointing along `rot`.
fn bud(p: &mut Pen, x: f32, y: f32, len: f32, rot: f32, alpha: f32) {
    p.petal(x, y, len, rot, grad(css_angle(rot.cos(), rot.sin()), 0xDB2777, alpha, 0xF9A8D4, alpha));
    p.circle(x, y, len * 0.22, solid(0x6B2D3E, alpha));
}

/// A loose petal `len` long tumbling around (x, y): `flip` (-1..1) squashes it as it
/// turns over in the air.
fn loose_petal(p: &mut Pen, x: f32, y: f32, len: f32, rot: f32, flip: f32, color: u32, alpha: f32) {
    if !(len >= 0.8) || !(alpha > 0.01) {
        return;
    }
    let k = flip.abs().max(0.18);
    let (sn, cs) = rot.sin_cos();
    let at = |u: f32, v: f32| {
        let (u, v) = ((u - 0.5) * len, v * len * k);
        (x + u * cs - v * sn, y + u * sn + v * cs)
    };
    let mut pts = bezier(at(0., 0.), at(0.2, -0.45), at(0.85, -0.42), at(1., -0.1), 7);
    pts.push(at(0.9, 0.));
    pts.extend(bezier(at(1., 0.1), at(0.85, 0.42), at(0.2, 0.45), at(0., 0.), 7).into_iter().skip(1));
    p.poly(&pts, grad(css_angle(cs, sn), mix(color, 0xF472B6, 0.4), alpha, color, alpha));
}

/// Where a falling petal is: drifting left with the wind, swaying, tumbling.
fn drift(i: usize, t: f32, salt: u32, speed: f32) -> (f32, f32, f32, f32) {
    let life = (t * speed * (0.7 + hash(i, salt) * 0.6) + hash(i, salt + 1)) % 1.;
    let sway = (life * 5. + i as f32).sin();
    let rot = t * (0.8 + hash(i, salt + 2)) + i as f32;
    let flip = (t * (1.5 + hash(i, salt + 3) * 1.5) + i as f32 * 2.).sin();
    (life, sway, rot, flip)
}

const PETALS: [u32; 3] = [0xFFF1F5, 0xFBCFE8, 0xF9A8D4];

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Dusk: plum above, a rosy glow near the hills.
    p.rect(0., 0., w, h, r, grad(90., 0x4A1238, 0.08, 0x6D1B4F, 0.85));
    p.rect(0., 0., w, h, r, grad(180., 0x2A0822, 0.3, 0xF472B6, 0.22));
    // The moon, with a soft halo breathing around it.
    let (mx, my, mr) = (w - r - h * 1.5, h * 0.42, h * 0.3);
    let breathe = wave(t * 0.7);
    p.glow(mx, my, mr * 3.6, 0xF472B6, 0.32);
    p.glow(mx, my, mr * 1.9, 0xFFE4EF, 0.35 + breathe * 0.1);
    p.ring(mx, my, mr * (1.42 + breathe * 0.06), (h * 0.012).max(0.6), 0xFFE4EF, 0.22);
    p.circle(mx, my, mr, grad(160., 0xFFFBFD, 1., 0xFBCFE8, 1.));
    p.circle(mx + mr * 0.28, my - mr * 0.22, mr * 0.27, solid(0xF9A8D4, 0.22));
    p.circle(mx - mr * 0.32, my + mr * 0.22, mr * 0.19, solid(0xF9A8D4, 0.18));
    p.circle(mx + mr * 0.12, my + mr * 0.5, mr * 0.12, solid(0xF9A8D4, 0.16));
    // Misty hills with a pagoda, a lantern lit in it.
    let hill = move |x: f32| h * (0.72 + 0.08 * (x / h * 1.5 + 0.4).sin());
    p.band(w * 0.32, w, r, hill, move |_| h, grad(90., 0x6B2154, 0., 0x5E1A4C, 0.75));
    let px = mx - h * 1.1;
    if px > w * 0.4 {
        let ground = hill(px) + h * 0.03;
        let ph = h * 0.44;
        let ink = solid(0x2E0A26, 0.92);
        p.rect(px - ph * 0.1, ground - ph * 0.8, ph * 0.2, ph * 0.8, 0., ink);
        for k in 0..3 {
            let y = ground - ph * (0.24 + k as f32 * 0.24);
            let half = ph * (0.36 - k as f32 * 0.07);
            p.poly(
                &[
                    (px - half * 1.18, y - ph * 0.055),
                    (px - half * 0.9, y + ph * 0.02),
                    (px + half * 0.9, y + ph * 0.02),
                    (px + half * 1.18, y - ph * 0.055),
                    (px + half * 0.42, y - ph * 0.1),
                    (px - half * 0.42, y - ph * 0.1),
                ],
                ink,
            );
        }
        p.line(&[(px, ground - ph * 0.82), (px, ground - ph * 1.04)], (ph * 0.035).max(0.6), ink);
        let glow = 0.7 + wave(t * 1.3) * 0.3;
        p.glow(px, ground - ph * 0.12, ph * 0.22, 0xFBBF24, 0.6 * glow);
        p.rect(px - ph * 0.03, ground - ph * 0.17, ph * 0.06, ph * 0.08, 0., solid(0xFDE68A, glow));
    }
    // Cherry trees in bloom far off on the hills.
    for dx in [-0.62f32, 0.5, 1.02, -1.55] {
        let x = mx + dx * h;
        if x < w * 0.42 || x > w - r - h * 0.15 {
            continue;
        }
        let ground = hill(x) + h * 0.02;
        let top = ground - h * 0.14;
        let bloom = solid(0xF9A8D4, 0.5);
        p.line(&[(x, ground), (x, top)], (h * 0.02).max(0.5), solid(0x3A0C30, 0.8));
        p.circle(x - h * 0.065, top + h * 0.02, h * 0.065, bloom);
        p.circle(x + h * 0.065, top + h * 0.025, h * 0.06, bloom);
        p.circle(x, top - h * 0.01, h * 0.08, bloom);
    }
    // Mist drifting along the hills.
    for k in 0..3 {
        let x = w * (0.55 + k as f32 * 0.16) + (t * 0.12 + k as f32 * 2.).sin() * h * 0.35;
        p.glow_box(x, hill(x) + h * 0.02, h * 1.1, h * 0.09, 0xFBCFE8, 0.12);
    }
    let near = move |x: f32| h * (0.86 + 0.05 * (x / h * 1.1 + 2.).sin());
    p.band(w * 0.32, w, r, near, move |_| h, grad(90., 0x3A0C30, 0., 0x2E0A26, 0.92));
    // The branch reaching in from the right, swaying gently.
    let sway = (t * 0.6).sin() * h * 0.015;
    let main = bezier((w + h * 0.1, h * 0.3), (w - h * 0.5, h * 0.06), (w - h * 1.3, h * 0.64 + sway), (w - h * 2.45, h * 0.46 + sway), 20);
    let fork_a = main[6];
    let twig_a = bezier(fork_a, (fork_a.0 - h * 0.12, fork_a.1 - h * 0.1), (fork_a.0 - h * 0.35, h * 0.02), (fork_a.0 - h * 0.55, h * 0.12 + sway * 0.5), 10);
    let fork_b = main[11];
    let twig_b = bezier(fork_b, (fork_b.0 - h * 0.02, fork_b.1 + h * 0.12), (fork_b.0 - h * 0.08, h * 0.78), (fork_b.0 - h * 0.25, h * 0.86 + sway), 10);
    let fork_c = main[16];
    let twig_c = bezier(fork_c, (fork_c.0 - h * 0.05, fork_c.1 - h * 0.1), (fork_c.0 - h * 0.2, h * 0.24), (fork_c.0 - h * 0.34, h * 0.16 + sway), 8);
    branch(p, &main, h * 0.1, h * 0.03, 1.);
    branch(p, &twig_a, h * 0.045, h * 0.018, 1.);
    branch(p, &twig_b, h * 0.045, h * 0.018, 1.);
    branch(p, &twig_c, h * 0.035, h * 0.015, 1.);
    // Buds, then blossoms in full bloom.
    let spin = (t * 0.4).sin() * 0.15;
    for ((x, y), rot) in [(main[18], -2.2f32), (twig_a[5], -1.9), (twig_b[6], 1.2), (main[3], -1.2)] {
        bud(p, x, y, h * 0.1, rot + spin, 1.);
    }
    let blossoms = [(main[20], 0.19, 0.2), (main[14], 0.17, 0.6), (main[9], 0.16, 0.1), (twig_a[10], 0.17, 0.4), (twig_b[10], 0.16, 0.8), (twig_b[4], 0.12, 0.3), (twig_c[8], 0.14, 0.5), (main[2], 0.13, 0.9)];
    for (k, &((x, y), size, tint)) in blossoms.iter().enumerate() {
        let r_k = h * size * (1. + (t * 1.1 + k as f32).sin() * 0.03);
        p.glow(x, y, r_k * 1.6, 0xFBCFE8, 0.22);
        flower(p, x, y, r_k, k as f32 * 0.9 + spin * (if k % 2 == 0 { 1. } else { -1. }), tint, 1.);
    }
    // Glints popping on the blossoms.
    for k in 0..2 {
        let phase = t * 0.55 + k as f32 * 0.5;
        let life = phase % 1.;
        let n = (phase as usize * 2 + k) % blossoms.len();
        let ((x, y), size, _) = blossoms[(n * 5 + 3) % blossoms.len()];
        let glint = (life * PI).sin().powi(3);
        p.glow(x - h * size * 0.3, y - h * size * 0.3, h * 0.16, 0xFFFFFF, glint * 0.35);
        p.sparkle(x - h * size * 0.3, y - h * size * 0.3, h * 0.09 * glint, 0.3, solid(0xFFFFFF, glint));
    }
    // A gust now and then: streaks of wind sweeping across.
    let gust = (t * 0.14) % 1.;
    if gust < 0.3 {
        let k = gust / 0.3;
        for j in 0..2 {
            let x = w * (1.05 - k * 0.75) - j as f32 * h * 0.6;
            let y = h * (0.3 + j as f32 * 0.32);
            let len = h * 1.1;
            // Laid out from its start, so the sliding streak comes from the cache.
            let streak: Vec<_> = (0..=10)
                .map(|i| {
                    let f = i as f32 / 10.;
                    (f * len, (f * PI * 1.5 + j as f32).sin() * h * 0.05)
                })
                .collect();
            let alpha = (k * PI).sin() * 0.3;
            p.translated(x, y, |p| p.line(&streak, (h * 0.012).max(0.6), grad(90., 0xFFF1F5, alpha, 0xFFF1F5, 0.)));
        }
    }
    // Petals riding the wind.
    for i in 0..13 {
        let (life, sway, rot, flip) = drift(i, t, 40, 0.16);
        let x = w * (0.42 + hash(i, 44) * 0.6) - life * h * 1.2 + sway * h * 0.12;
        let y = h * (-0.1 + life * 1.2);
        let edge = ((x - w * 0.3) / (w * 0.1)).clamp(0., 1.);
        loose_petal(p, x, y, h * (0.1 + hash(i, 45) * 0.05), rot, flip, PETALS[i % 3], fade(life) * edge);
    }
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    // Two twigs climbing from the bottom: a long one around the left side up to the
    // top, a shorter one up the right.
    let twig = |left: bool, f: f32| {
        let (side, reach) = if left { (1., 2.75) } else { (-1., 1.75) };
        let a = FRAC_PI_2 + side * (0.22 + f * reach);
        let rr = c + w * (1.6 + (f * 8. + side).sin() * 0.3);
        (c + a.cos() * rr, c + a.sin() * rr)
    };
    let outward = |(x, y): (f32, f32)| (y - c).atan2(x - c);
    let sway = (t * 0.9).sin() * 0.04;
    if !front {
        p.glow(c, c, c * 1.5, 0xF472B6, 0.38);
        p.glow(c * 0.5, c * 1.7, c * 0.8, 0xFBCFE8, 0.3);
        // The ring, a shine running around it.
        p.ring(c, c, c + w * 0.95, w * 0.8, 0xF9A8D4, 1.);
        p.ring(c, c, c + w * 0.5, (w * 0.28).max(0.5), 0xFFF1F5, 0.75);
        p.trail(c, c, c + w * 0.62, t * 0.9, 1.5, w * 0.45, 0xFFFFFF, 0.7);
        // Young leaves, then the twigs and their shoots.
        for (left, f, turn) in [(true, 0.12, 0.7), (true, 0.5, -0.6), (true, 0.8, 0.6), (false, 0.38, -0.7), (false, 0.8, 0.6)] {
            let at = twig(left, f);
            let rot = outward(at) + turn + sway * 2.;
            let len = s * 0.15;
            p.leaf(at.0, at.1, len, len * 0.38, rot, grad(css_angle(rot.cos(), rot.sin()), 0x4D7C0F, 1., 0xA3E635, 1.));
            p.line(&[at, (at.0 + rot.cos() * len * 0.75, at.1 + rot.sin() * len * 0.75)], (s * 0.008).max(0.4), solid(0x365314, 0.7));
        }
        for left in [true, false] {
            let pts: Vec<_> = (0..=22).map(|i| twig(left, i as f32 / 22.)).collect();
            branch(p, &pts, (s * 0.055).max(1.3), (s * 0.018).max(0.5), 1.);
            for (k, f) in [0.35f32, 0.66].into_iter().enumerate() {
                let (x, y) = twig(left, f);
                let a = outward((x, y)) + if k == 0 { 0.6 } else { -0.5 } + sway;
                let end = (x + a.cos() * s * 0.13, y + a.sin() * s * 0.13);
                branch(p, &[(x, y), ((x + end.0) / 2., (y + end.1) / 2.), end], (s * 0.024).max(0.6), (s * 0.01).max(0.4), 1.);
                bud(p, end.0, end.1, s * 0.065, a, 1.);
            }
        }
        // Petals swirling behind.
        for i in 0..4 {
            let life = (t * 0.12 + i as f32 / 4.) % 1.;
            let a = -FRAC_PI_2 + life * TAU * 0.9 + hash(i, 50) * 0.5;
            let rr = c + w * (2.8 + (life * 6. + i as f32).sin() * 0.7);
            let flip = (t * 2. + i as f32 * 1.7).sin();
            loose_petal(p, c + a.cos() * rr, c + a.sin() * rr, s * 0.08, t + i as f32, flip, PETALS[i % 3], fade(life) * 0.9);
        }
    } else {
        // Clusters of blossoms near the rim: a big one low on the left, one at the top,
        // one up the right.
        let spin = (t * 0.5).sin() * 0.12;
        let blooms = [
            (true, 0.0, 0.155, 0.1),
            (true, 0.12, 0.13, 0.5),
            (true, 0.23, 0.1, 0.8),
            (true, 0.87, 0.125, 0.3),
            (true, 0.99, 0.1, 0.7),
            (false, 0.68, 0.115, 0.2),
            (false, 0.92, 0.095, 0.6),
        ];
        for (left, f) in [(true, 0.1), (true, 0.94), (false, 0.82)] {
            let (x, y) = twig(left, f);
            p.glow(x, y, s * 0.25, 0xFBCFE8, 0.3);
        }
        for (k, &(left, f, size, tint)) in blooms.iter().enumerate() {
            let (x, y) = twig(left, f);
            let rr = s * size * (1. + (t * 1.2 + k as f32).sin() * 0.04);
            flower(p, x, y, rr, k as f32 * 1.3 + if k % 2 == 0 { spin } else { -spin }, tint, 1.);
        }
        for (left, f, turn) in [(true, 0.3, 0.5), (true, 0.78, -0.5), (false, 0.58, 0.4)] {
            let at = twig(left, f);
            bud(p, at.0, at.1, s * 0.07, outward(at) + turn + sway, 1.);
        }
        // Two petals swirling past in front, outside the photo.
        for i in 0..2 {
            let life = (t * 0.17 + i as f32 * 0.5) % 1.;
            let a = PI * 0.15 + life * TAU * 0.8 + i as f32 * 2.;
            let rr = c + w * (2.6 + (life * 5. + i as f32).sin() * 0.5);
            let flip = (t * 2.3 + i as f32).sin();
            loose_petal(p, c + a.cos() * rr, c + a.sin() * rr, s * 0.085, t * 1.2 + i as f32, flip, PETALS[i], fade(life));
        }
        // A glint on a blossom.
        let phase = t * 0.5;
        let life = phase % 1.;
        let (left, f, size, _) = blooms[(phase as usize * 3) % blooms.len()];
        let (x, y) = twig(left, f);
        let glint = (life * PI).sin().powi(3);
        p.glow(x, y, s * 0.12, 0xFFFFFF, glint * 0.35);
        p.sparkle(x - s * size * 0.25, y - s * size * 0.25, s * 0.06 * glint, 0.3, solid(0xFFFFFF, glint));
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // A soft rosy light from the side the branch comes from.
    p.glow_box(w, h * 0.42, w * 0.3, h * 0.2, 0xF472B6, 0.12);
    // A branch reaching in from the right edge, blossoming.
    let size = (w.min(h) * 0.3).clamp(40., 120.);
    let y0 = h * 0.42;
    if y0 > radius + 6. && y0 < h - radius - 6. && w > size * 2. {
        let sway = (t * 0.5).sin() * 2.;
        let main = bezier((w + 4., y0), (w - size * 0.35, y0 - size * 0.25), (w - size * 0.7, y0 + size * 0.18 + sway), (w - size * 1.05, y0 + sway), 14);
        let fork = main[6];
        let shoot = bezier(fork, (fork.0 - size * 0.05, fork.1 + size * 0.12), (fork.0 - size * 0.15, fork.1 + size * 0.22), (fork.0 - size * 0.28, fork.1 + size * 0.26 + sway), 8);
        branch(p, &main, size * 0.06, size * 0.02, 0.4);
        branch(p, &shoot, size * 0.03, size * 0.012, 0.4);
        let spin = (t * 0.4).sin() * 0.12;
        for (k, ((x, y), r_k)) in [(main[14], 0.11f32), (main[9], 0.09), (shoot[8], 0.1), (main[3], 0.08)].into_iter().enumerate() {
            flower(p, x, y, size * r_k, k as f32 * 1.1 + spin, k as f32 * 0.3, 0.42);
        }
        bud(p, shoot[4].0, shoot[4].1, size * 0.05, 1.4 + spin, 0.4);
        bud(p, main[12].0, main[12].1, size * 0.05, -2. + spin, 0.4);
    }
    // Petals drifting down across the card.
    for i in 0..16 {
        let (life, sway, rot, flip) = drift(i, t, 60, 0.05);
        let x = w * (0.1 + hash(i, 64) * 1.) - life * 60. + sway * 14.;
        let y = h * (-0.04 + life * 1.08);
        let edge = (x / 18.).min((w - x) / 18.).clamp(0., 1.);
        loose_petal(p, x, y, 6. + hash(i, 65) * 3., rot, flip, PETALS[i % 3], fade(life) * 0.5 * edge);
    }
}
