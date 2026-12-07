//! Galáxia: a ringed planet and its moon floating in front of a slowly turning spiral
//! galaxy, among glowing nebulae, twinkling stars, drifting dust and the odd shooting star.

use crate::ui::art::{Paint, Pen, bezier, circle_points, css_angle, grad, hash, polar, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{PI, TAU};

/// How open the planet's rings look (minor / major axis).
const OPEN: f32 = 0.3;

/// Bright star with four thin diffraction spikes.
fn spike_star(p: &mut Pen, x: f32, y: f32, len: f32, color: u32, alpha: f32) {
    if !(len >= 0.6 && alpha > 0.01) {
        return;
    }
    let th = (len * 0.09).max(0.35);
    let light = mix(color, 0xFFFFFF, 0.55);
    p.glow(x, y, len * 1.2, color, alpha * 0.45);
    p.poly(&[(x - len, y), (x, y - th), (x + len, y), (x, y + th)], solid(light, alpha * 0.85));
    p.poly(&[(x, y - len), (x + th, y), (x, y + len), (x - th, y)], solid(light, alpha * 0.85));
    p.circle(x, y, th * 1.4, solid(0xFFFFFF, alpha));
}

/// A shooting star `k` (0..1) of the way along its streak from (x0, y0), heading along
/// the unit direction (dx, dy).
#[allow(clippy::too_many_arguments)]
fn meteor(p: &mut Pen, x0: f32, y0: f32, dx: f32, dy: f32, dist: f32, len: f32, width: f32, k: f32, alpha: f32) {
    let (hx, hy) = (x0 + dx * dist * k, y0 + dy * dist * k);
    let tail = len * (k * 4.).min(1.);
    let a = alpha * (1. - k).max(0.).powf(0.6) * (k * 10.).min(1.);
    if !(a > 0.01 && tail > 0.5) {
        return;
    }
    let (nx, ny) = (-dy * width * 0.5, dx * width * 0.5);
    p.poly(
        &[(hx + nx, hy + ny), (hx - dx * tail, hy - dy * tail), (hx - nx, hy - ny)],
        grad(css_angle(-dx, -dy), 0xFFFFFF, a, 0xC4B5FD, 0.),
    );
    p.glow(hx, hy, width * 4.5, 0xE0E7FF, a * 0.7);
    p.circle(hx, hy, width * 0.6, solid(0xFFFFFF, a));
}

/// Spiral galaxy seen at a slant: a glowing core and two arms of stars winding out to
/// `radius`, turning slowly.
#[allow(clippy::too_many_arguments)]
fn spiral_galaxy(p: &mut Pen, cx: f32, cy: f32, radius: f32, tilt: f32, t: f32, alpha: f32, salt: u32) {
    if !(radius >= 3. && alpha > 0.01) {
        return;
    }
    let (sn, cs) = tilt.sin_cos();
    let spin = t * 0.08;
    let place = |a: f32, rr: f32| {
        let (x, y) = (rr * a.cos(), rr * a.sin() * 0.46);
        (cx + x * cs - y * sn, cy + x * sn + y * cs)
    };
    p.glow_box(cx, cy, radius * 1.25, radius * 0.6, 0x6D28D9, alpha * 0.4);
    for arm in 0..2 {
        let a0 = spin + arm as f32 * PI;
        let points: Vec<_> = (0..=20)
            .map(|i| {
                let u = i as f32 / 20.;
                place(a0 + u * 4., radius * (0.1 + 0.9 * u))
            })
            .collect();
        let tint = if arm == 0 { 0x93C5FD } else { 0xD8B4FE };
        // A wide lane of faint light with a brighter one inside, both thinning out.
        p.ribbon(&points, |u| (radius * (0.34 - 0.32 * u)).max(0.08), solid(tint, alpha * 0.13));
        p.ribbon(&points, |u| (radius * (0.12 - 0.11 * u)).max(0.08), solid(mix(tint, 0xFFFFFF, 0.45), alpha * 0.36));
        // Knots of young stars along the arm.
        for k in 0..6 {
            let n = k + arm * 6;
            let (x, y) = points[4 + k * 3];
            let jitter = (hash(n, salt) - 0.5) * radius * 0.14;
            let twinkle = wave(t * (1.2 + hash(n, salt + 1) * 2.) + n as f32 * 1.9).powi(2);
            let color = if k % 3 == 1 { 0xFBCFE8 } else { 0xEFF6FF };
            p.circle(x + jitter, y - jitter * 0.4, radius * 0.025 + 0.3, solid(color, alpha * (0.35 + twinkle * 0.65)));
        }
    }
    // The core.
    p.glow_box(cx, cy, radius * 0.6, radius * 0.34, 0xFBCFE8, alpha * 0.85);
    p.glow(cx, cy, radius * 0.28, 0xFFFFFF, alpha * 0.95);
    p.circle(cx, cy, radius * 0.05 + 0.35, solid(0xFFFFFF, alpha));
}

/// Half of a flat ring around (x, y) between radii `inner` and `outer`, tilted by `tilt`:
/// the near half (in front of the planet) or the far one.
#[allow(clippy::too_many_arguments)]
fn ring_half(p: &mut Pen, x: f32, y: f32, inner: f32, outer: f32, tilt: f32, near: bool, bg: Paint) {
    let (from, to) = if near { (0., PI) } else { (PI, TAU) };
    let mut points = Pen::ellipse_points(x, y, outer, outer * OPEN, tilt, from, to, 22);
    points.extend(Pen::ellipse_points(x, y, inner, inner * OPEN, tilt, to, from, 22));
    p.poly(&points, bg);
}

/// The planet's two rings (the far or the near half), lit from the left.
fn rings(p: &mut Pen, x: f32, y: f32, r: f32, tilt: f32, near: bool, alpha: f32) {
    let lit = 90. + tilt.to_degrees();
    let k = alpha * if near { 1. } else { 0.72 };
    ring_half(p, x, y, r * 1.64, r * 2.2, tilt, near, grad(lit, 0xFFF1F2, 0.95 * k, 0xC084FC, 0.75 * k));
    ring_half(p, x, y, r * 1.24, r * 1.54, tilt, near, grad(lit, 0xA5F3FC, 0.85 * k, 0x6366F1, 0.6 * k));
    if near && r >= 3. {
        let edge = Pen::ellipse_points(x, y, r * 2.2, r * 2.2 * OPEN, tilt, 0.2, PI - 0.2, 20);
        p.line(&edge, (r * 0.05).max(0.5), solid(0xFFFFFF, k * 0.5));
    }
}

/// The planet's globe at (x, y): banded, lit from the upper left, with a storm drifting
/// across as it turns.
#[allow(clippy::too_many_arguments)]
fn globe(p: &mut Pen, x: f32, y: f32, r: f32, tilt: f32, t: f32, alpha: f32, detail: bool) {
    p.circle(x, y, r, grad(150., 0xFCE7F3, alpha, 0x7C3AED, alpha));
    if detail {
        let (sn, cs) = tilt.sin_cos();
        let (sb, cb) = (OPEN, (1. - OPEN * OPEN).sqrt());
        let place = |u: f32, v: f32| (x + u * cs - v * sn, y + u * sn + v * cs);
        // The near half of the circle of latitude `lat`.
        let latitude = |lat: f32, from: f32, to: f32| -> Vec<(f32, f32)> {
            (0..=12)
                .map(|i| {
                    let a = from + (to - from) * i as f32 / 12.;
                    place(r * lat.cos() * a.cos(), -r * lat.sin() * cb + r * lat.cos() * sb * a.sin())
                })
                .collect()
        };
        for (north, south, color, a) in [
            (0.66, 0.48, 0xFDF2F8, 0.32),
            (0.24, 0.07, 0xC026D3, 0.24),
            (-0.18, -0.36, 0x6D28D9, 0.3),
            (-0.58, -0.76, 0x4C1D95, 0.32),
        ] {
            let mut band = latitude(north, 0., PI);
            band.extend(latitude(south, PI, 0.));
            p.poly(&band, solid(color, alpha * a));
        }
        // A storm turning with the planet (longitude 0 faces us).
        let lon = (t * 0.32).rem_euclid(TAU) - PI;
        let face = lon.cos();
        if face > 0.12 {
            let lat: f32 = -0.27;
            let u = r * lat.cos() * lon.sin();
            let v = -r * lat.sin() * cb + r * lat.cos() * face * sb;
            let (sx, sy) = place(u, v);
            let spot = Pen::ellipse_points(sx, sy, r * 0.17 * face, r * 0.075, tilt, 0., TAU, 14);
            p.poly(&spot, solid(0xF9A8D4, alpha * 0.6 * face));
        }
    }
    // Shade away from the light, light along the lit rim, then the outline.
    p.circle(x, y, r, grad(125., 0x1E1B4B, 0., 0x1E0B3B, alpha * 0.62));
    if detail {
        p.arc(x, y, r * 0.86, PI * 1.02, PI * 1.42, r * 0.11, solid(0xFFF1F2, alpha * 0.55));
    }
    p.ring(x, y, r, (r * 0.05).max(0.5), 0x2E1065, alpha * 0.6);
    p.glow_box(x - r * 0.36, y - r * 0.4, r * 0.42, r * 0.3, 0xFFFFFF, alpha * 0.42);
    p.circle(x - r * 0.42, y - r * 0.44, (r * 0.085).max(0.3), solid(0xFFFFFF, alpha * 0.8));
}

/// A small cratered moon, lit from the upper left.
fn moon(p: &mut Pen, x: f32, y: f32, r: f32, alpha: f32) {
    p.glow(x, y, r * 2.6, 0xC4B5FD, alpha * 0.3);
    p.circle(x, y, r, grad(135., 0xF5F3FF, alpha, 0x9488C4, alpha));
    if r >= 2. {
        p.circle(x + r * 0.22, y + r * 0.12, r * 0.26, solid(0x6D5FA0, alpha * 0.45));
        p.circle(x - r * 0.32, y + r * 0.38, r * 0.15, solid(0x6D5FA0, alpha * 0.4));
        p.circle(x - r * 0.1, y - r * 0.42, r * 0.11, solid(0x6D5FA0, alpha * 0.35));
    }
    p.circle(x, y, r, grad(120., 0x000000, 0., 0x1E1B4B, alpha * 0.55));
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Deep space, fading in behind the name.
    p.plate(r, grad(90., 0x0B0820, 0.22, 0x1B0B3F, 0.95));
    p.plate(r, grad(180., 0x312E81, 0.14, 0x020617, 0.32));
    let drift = (t * 0.11).sin();
    let (gx, gy) = ((w - h * 2.55).max(w * 0.52), h * 0.54);
    // Nebula: clouds of glowing gas and a couple of wisps.
    p.glow_box(gx + drift * h * 0.15, gy, h * 1.9, h * 0.75, 0x6D28D9, 0.44);
    p.glow_box(w - h * 0.5, h * 0.15, h * 1.3, h * 0.6, 0x0E7490, 0.38);
    p.glow_box(gx + h * 1.2 - drift * h * 0.2, h * 0.98, h * 1.5, h * 0.55, 0xBE185D, 0.36);
    for (k, (color, alpha)) in [(0xE879F9, 0.075), (0x67E8F9, 0.06)].into_iter().enumerate() {
        let lift = k as f32 * 0.32 + drift * 0.05;
        let wisp = bezier(
            (gx - h * 1.1, h * (0.92 - lift)),
            (gx - h * 0.1, h * (0.12 - lift * 0.5)),
            (w - h * 1.7, h * (1.05 - lift)),
            (w - r - h * 0.2, h * (0.3 + lift * 0.4)),
            24,
        );
        // Layered so the wisp is soft at its edges.
        for f in [1., 0.62, 0.3] {
            p.ribbon(&wisp, |u| (h * 0.42 * f * (u * PI).sin()).max(0.08), solid(color, alpha * 0.5));
        }
    }
    // Stars, brighter towards the art.
    for i in 0..30 {
        let x = w * (0.24 + hash(i, 1) * 0.74);
        let y = h * (0.06 + hash(i, 2) * 0.88);
        let inset = p.inset(x, r);
        if y < inset + 1. || y > h - inset - 1. {
            continue;
        }
        let twinkle = wave(t * (0.8 + hash(i, 3) * 2.2) + i as f32 * 1.7).powi(3);
        let reveal = ((x / w - 0.22) / 0.2).clamp(0., 1.);
        let color = [0xFFFFFF, 0xDBEAFE, 0xFBCFE8][i % 3];
        p.circle(x, y, 0.4 + hash(i, 4) * 0.6 + twinkle * 0.3, solid(color, (0.22 + twinkle * 0.72) * reveal));
    }
    // Cosmic dust drifting by.
    for i in 0..9 {
        let u = (hash(i, 5) - t * (0.004 + hash(i, 6) * 0.006)).rem_euclid(1.);
        let x = w * (0.32 + u * 0.64);
        let y = h * (0.12 + hash(i, 7) * 0.76) + (t * 0.4 + i as f32).sin() * h * 0.03;
        let edge = (u / 0.12).min((1. - u) / 0.12).clamp(0., 1.);
        let a = (0.25 + 0.4 * wave(t * 1.1 + i as f32 * 2.3)) * edge;
        p.glow(x, y, h * 0.07, 0xC4B5FD, a * 0.45);
        p.circle(x, y, (h * 0.01).max(0.5), solid(0xEDE9FE, a));
    }
    spiral_galaxy(p, gx, gy, h * 0.6, -0.28, t, 0.95, 20);
    // Bright stars with spikes, twinkling slowly.
    for (i, (x, y)) in [(gx + h * 0.78, h * 0.2), (w - h * 1.75, h * 0.85), (gx - h * 0.9, h * 0.66)].into_iter().enumerate() {
        let k = wave(t * (0.9 + i as f32 * 0.35) + i as f32 * 2.1);
        spike_star(p, x, y, h * (0.07 + 0.07 * k), [0xE0E7FF, 0xFBCFE8, 0xA5F3FC][i], 0.45 + 0.55 * k);
    }
    // A shooting star now and then, far behind the planet.
    let shot = t * 0.16 + 0.3;
    let k = shot.fract() / 0.2;
    if k < 1. {
        let n = shot.floor() as usize;
        let (x0, y0) = (w * (0.66 + hash(n, 9) * 0.26), h * (0.04 + hash(n, 10) * 0.2));
        meteor(p, x0, y0, -0.92, 0.39, h * 1.7, h * 1.15, (h * 0.045).max(1.), k, 0.95);
    }
    // The ringed planet, bobbing gently, its moon going round it.
    let pr = h * 0.26;
    let (px, py) = (w - r * 0.45 - h * 0.9, h * 0.5 + (t * 0.7).sin() * h * 0.035);
    let tilt = -0.3 + (t * 0.25).sin() * 0.025;
    p.glow(px, py, pr * 3.4, 0x7C3AED, 0.45);
    p.glow(px, py, pr * 1.9, 0xF0ABFC, 0.3 + 0.08 * wave(t * 0.8));
    let m = t * 0.42;
    let (mx, my) = Pen::ellipse_point(px, py, pr * 2.8, pr * 2.8 * 0.4, tilt, m);
    let moon_near = m.sin() > 0.;
    let mr = pr * 0.2 * (0.9 + 0.12 * m.sin());
    if !moon_near {
        moon(p, mx, my, mr, 0.85);
    }
    rings(p, px, py, pr, tilt, false, 1.);
    globe(p, px, py, pr, tilt, t, 1., true);
    rings(p, px, py, pr, tilt, true, 1.);
    if moon_near {
        moon(p, mx, my, mr, 1.);
    }
    // Glints on the ring's tip and the planet's lit rim.
    for k in 0..2 {
        let life = (t * 0.37 + k as f32 * 0.5).rem_euclid(1.);
        let shine = (life * PI).sin().powi(3);
        let (x, y) = if k == 0 {
            Pen::ellipse_point(px, py, pr * 2.2, pr * 2.2 * OPEN, tilt, PI * 0.96)
        } else {
            polar(px, py, PI * 1.27, pr * 0.93)
        };
        p.glow(x, y, h * 0.16, 0xF5D0FE, shine * 0.5);
        p.sparkle(x, y, h * 0.12 * shine, life * 0.8, solid(0xFFFFFF, shine));
    }
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let ring_r = c + w * 0.5;
    // The little ringed planet: farther (smaller, behind) on the upper half of its orbit,
    // nearer (bigger, in front) on the lower half.
    let a = t * 0.3 + 2.4;
    let orbit = c + w * 2.5;
    let (ox, oy) = polar(c, c, a, orbit);
    let depth = a.sin();
    let pr = s * 0.085 * (0.85 + 0.2 * depth);
    let planet = |p: &mut Pen| {
        let tilt = -0.38;
        p.glow(ox, oy, pr * 2.6, 0xA78BFA, 0.45);
        rings(p, ox, oy, pr, tilt, false, 1.);
        globe(p, ox, oy, pr, tilt, t, 1., pr >= 4.5);
        rings(p, ox, oy, pr, tilt, true, 1.);
    };
    if !front {
        p.glow(c, c, c * 1.55, 0x3B0764, 0.6);
        for (i, color) in [0x9333EA, 0xDB2777, 0x0891B2].into_iter().enumerate() {
            let (x, y) = polar(c, c, t * 0.3 + i as f32 * TAU / 3., c * 0.85);
            p.glow(x, y, c * 1.05, color, 0.45);
        }
        // Spiral arms swirling out of the ring, as if the avatar were the galaxy's core.
        let spin = t * 0.2;
        for arm in 0..3 {
            let a0 = spin + arm as f32 * TAU / 3.;
            let points: Vec<_> = (0..=16)
                .map(|i| {
                    let u = i as f32 / 16.;
                    polar(c, c, a0 + u * 2.4, c + w * (0.4 + 3.6 * u))
                })
                .collect();
            let (root, tip) = (points[0], points[16]);
            let dir = css_angle(tip.0 - root.0, tip.1 - root.1);
            let tint = [0xC084FC, 0x67E8F9, 0xF0ABFC][arm];
            p.ribbon(&points, |u| (w * (3.4 - 3.3 * u)).max(0.08), grad(dir, tint, 0.36, 0x4C1D95, 0.04));
            p.ribbon(&points, |u| (w * (1.3 - 1.25 * u)).max(0.08), grad(dir, 0xFAF5FF, 0.9, tint, 0.15));
            for k in 0..5 {
                let n = k + arm * 5;
                let (x, y) = points[2 + k * 3];
                let twinkle = wave(t * (1.5 + hash(n, 11) * 2.) + n as f32 * 1.3).powi(2);
                p.circle(x, y, (s * 0.011).max(0.45) * (0.8 + twinkle * 0.6), solid(0xFFFFFF, 0.35 + twinkle * 0.6));
            }
        }
        // Distant stars.
        for i in 0..10 {
            let (x, y) = polar(c, c, hash(i, 14) * TAU + t * 0.03, c + w * (1.4 + hash(i, 15) * 2.8));
            let twinkle = wave(t * (1.2 + hash(i, 16) * 2.) + i as f32 * 1.9).powi(2);
            p.circle(x, y, (s * 0.01).max(0.45) * (0.7 + hash(i, 17) * 0.6), solid(0xFFFFFF, 0.25 + twinkle * 0.65));
        }
        // Now and then a shooting star crosses above the avatar.
        let shot = t * 0.13 + 0.45;
        let k = shot.fract() / 0.16;
        if k < 1. {
            let n = shot.floor() as usize;
            let x0 = c + s * (0.15 + hash(n, 18) * 0.25);
            meteor(p, x0, -s * 0.36, -0.85, 0.53, s * 0.6, s * 0.35, (s * 0.022).max(0.8), k, 0.9);
        }
        // The planet's orbit, and the planet itself when it is on the far side.
        p.ring(c, c, orbit + 0.3, (s * 0.006).max(0.45), 0xC4B5FD, 0.2);
        if depth <= 0. {
            planet(p);
        }
        // The ring hugging the photo: cyan and violet turning, a pink sheen over them.
        let loop_points = circle_points(c, c, ring_r, 60);
        let turn = (t * 24.).rem_euclid(360.);
        p.line(&loop_points, w, grad(turn, 0x22D3EE, 1., 0x6D28D9, 1.));
        p.line(&loop_points, w, grad(turn + 150., 0xF0ABFC, 0.9, 0x312E81, 0.));
        p.ring(c, c, c + w * 0.32, (w * 0.22).max(0.5), 0xFFFFFF, 0.32);
        p.ring(c, c, c + w * 1.08, (w * 0.12).max(0.4), 0xE9D5FF, 0.45);
    } else {
        if depth > 0. {
            planet(p);
        }
        // Stars flaring up here and there around the rim.
        for i in 0..2 {
            let cyc = t * 0.42 + i as f32 * 0.5;
            let n = cyc.floor() as usize * 2 + i;
            let (x, y) = polar(c, c, hash(n, 12) * TAU, c + w * (1.7 + hash(n, 13) * 1.5));
            let k = (cyc.fract() * PI).sin().powi(2);
            spike_star(p, x, y, s * 0.08 * k, 0xE9D5FF, k);
        }
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let drift = (t * 0.07).sin();
    // Nebulae glowing faintly away from the text.
    p.glow_box(w * (0.86 + drift * 0.03), h * 0.46, w * 0.26, h * 0.2, 0x7C3AED, 0.15);
    p.glow_box(w * (0.22 - drift * 0.03), h * 0.82, w * 0.28, h * 0.13, 0xBE185D, 0.1);
    p.glow_box(w * 0.68, h * 0.92, w * 0.24, h * 0.07, 0x0E7490, 0.11);
    let wisp = bezier((w * 0.55, h * 1.02), (w * 0.95, h * 0.8), (w * 0.7, h * 0.45), (w * 1.02, h * 0.2), 20);
    p.ribbon(&wisp, |u| (w * 0.16 * (u * PI).sin()).max(0.08), solid(0xC084FC, 0.035));
    // A field of stars.
    for i in 0..44 {
        let (x, y) = (w * hash(i, 1), h * hash(i, 2));
        let inset = p.inset(x, radius);
        if y < inset + 1. || y > h - inset - 1. {
            continue;
        }
        let twinkle = wave(t * (0.7 + hash(i, 3) * 2.) + i as f32 * 1.7).powi(3);
        let color = [0xFFFFFF, 0xDBEAFE, 0xFBCFE8][i % 3];
        p.circle(x, y, 0.45 + hash(i, 4) * 0.7, solid(color, 0.1 + twinkle * 0.42));
    }
    // A distant galaxy turning on the empty right side.
    let size = (w.min(h) * 0.13).clamp(6., 56.);
    spiral_galaxy(p, w * 0.8, h * 0.47, size, -0.45, t, 0.38, 30);
    for (i, (x, y)) in [(w * 0.93, h * 0.3), (w * 0.08, h * 0.6), (w * 0.62, h * 0.97)].into_iter().enumerate() {
        let k = wave(t * (0.6 + i as f32 * 0.25) + i as f32 * 2.);
        if y > h - p.inset(x, radius) - 4. {
            continue;
        }
        spike_star(p, x, y, 3. + 4. * k, [0xE0E7FF, 0xFBCFE8, 0xA5F3FC][i], 0.18 + 0.3 * k);
    }
    // A shooting star across the upper right now and then.
    let shot = t * 0.11 + 0.6;
    let k = shot.fract() / 0.14;
    if k < 1. {
        let n = shot.floor() as usize;
        let (x0, y0) = (w * (0.7 + hash(n, 31) * 0.2), h * (0.28 + hash(n, 32) * 0.15));
        meteor(p, x0, y0, -0.9, 0.44, w * 0.4, w * 0.22, 1.6, k, 0.45);
    }
    // Dust drifting through.
    for i in 0..10 {
        let u = (hash(i, 33) + t * (0.004 + hash(i, 34) * 0.005)).rem_euclid(1.);
        let x = radius + (w - radius * 2.) * u;
        let y = h * (0.15 + hash(i, 35) * 0.75) + (t * 0.3 + i as f32).sin() * 6.;
        let edge = (u / 0.1).min((1. - u) / 0.1).clamp(0., 1.);
        let a = (0.12 + 0.2 * wave(t * 0.9 + i as f32 * 2.3)) * edge;
        p.glow(x, y, 5., 0xC4B5FD, a * 0.6);
        p.circle(x, y, 0.7, solid(0xEDE9FE, a * 1.4));
    }
}
