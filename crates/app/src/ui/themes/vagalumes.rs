//! Vagalumes: fireflies over a meadow at night. The nameplate is a moonlit meadow with a
//! glowing mason jar of fireflies in the grass and more of them drawing light trails in
//! the air, flashing in waves; the avatar border is a leafy vine with fireflies circling
//! it, passing in front and behind; the card layer is grass along the bottom and
//! fireflies wandering about.

use crate::ui::art::{Paint, Pen, bezier, css_angle, grad, hash, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Lazy wandering path of firefly `i`, in -1..1 on both axes.
fn wander(i: usize, t: f32, salt: u32) -> (f32, f32) {
    let (fx, fy) = (0.21 + hash(i, salt) * 0.24, 0.29 + hash(i, salt + 1) * 0.24);
    let (px, py) = (hash(i, salt + 2) * TAU, hash(i, salt + 3) * TAU);
    (
        (t * fx + px).sin() * 0.7 + (t * fx * 2.3 + py).sin() * 0.3,
        (t * fy + py).sin() * 0.7 + (t * fy * 1.7 + px).cos() * 0.3,
    )
}

/// How lit firefly `i` at `x` is: they flash in waves that roll across the meadow.
fn flash(i: usize, x: f32, scale: f32, t: f32) -> f32 {
    wave(t * 1.3 - x / scale.max(1.) * 1.4 + hash(i, 9) * 1.2).powi(3)
}

/// A firefly: a soft green halo, a warm glow and its lantern; `lit` 0..1.
fn firefly(p: &mut Pen, x: f32, y: f32, size: f32, lit: f32, alpha: f32) {
    if !(alpha > 0.01) {
        return;
    }
    p.glow(x, y, size * 9., 0xA3E635, lit * 0.5 * alpha);
    p.glow(x, y, size * 3.5, 0xFEF08A, lit * 0.85 * alpha);
    p.circle(x, y, size, solid(mix(0x4D7C0F, 0xFEFCE8, lit), (0.35 + lit * 0.65) * alpha));
}

/// A light trail through `pts` (oldest first), fading towards its tail.
fn streak(p: &mut Pen, pts: &[(f32, f32)], width: f32, alpha: f32) {
    let (Some(&tail), Some(&head)) = (pts.first(), pts.last()) else { return };
    let (dx, dy) = (head.0 - tail.0, head.1 - tail.1);
    if !(alpha > 0.01) || dx * dx + dy * dy < 0.5 {
        return;
    }
    p.line(pts, width, grad(css_angle(dx, dy), 0xD9F99D, 0., 0xECFCCB, alpha));
}

/// A blade of grass from (x, base) up to `height`, its tip leaning by `lean`.
fn blade(p: &mut Pen, x: f32, base: f32, height: f32, lean: f32, width: f32, bg: Paint) {
    if !(height > 1.) {
        return;
    }
    let mut outline = bezier((x - width, base), (x - width * 0.3, base - height * 0.5), (x + lean * 0.4, base - height * 0.85), (x + lean, base - height), 6);
    outline.extend(bezier((x + lean, base - height), (x + lean * 0.4 + width * 0.3, base - height * 0.85), (x + width * 0.5, base - height * 0.5), (x + width, base), 6).into_iter().skip(1));
    p.poly(&outline, bg);
}

/// A mason jar `jh` tall standing at (x, base), full of fireflies: glass with a
/// highlight, a golden lid, twine round its neck and the light they give.
fn jar(p: &mut Pen, x: f32, base: f32, jh: f32, t: f32) {
    let jw = jh * 0.7;
    let pulse = wave(t * 1.6) * 0.6 + wave(t * 2.7 + 1.) * 0.4;
    let body_top = base - jh * 0.8;
    let rad = jw * 0.28;
    // The light it throws.
    p.glow(x, base - jh * 0.42, jh * 1.7, 0x84CC16, 0.32 + pulse * 0.15);
    p.glow(x, base - jh * 0.4, jh * 0.9, 0xFEF08A, 0.3 + pulse * 0.2);
    p.glow_box(x, base, jw * 1.5, jh * 0.14, 0xD9F99D, 0.3 + pulse * 0.15);
    // Glass, and the light inside it.
    p.rect(x - jw / 2., body_top, jw, jh * 0.8, rad, grad(90., 0xECFCCB, 0.26, 0x6EE7B7, 0.1));
    p.glow_box(x, base - jh * 0.38, jw * 0.48, jh * 0.36, 0xFDE68A, 0.65 + pulse * 0.35);
    p.glow_box(x, base - jh * 0.36, jw * 0.26, jh * 0.2, 0xFFFBEB, 0.35 + pulse * 0.3);
    let size = (jh * 0.04).max(0.7);
    for k in 0..5 {
        let (u, v) = wander(k, t * 1.6, 70);
        let fx = x + u * jw * 0.3;
        let fy = base - jh * (0.4 + v * 0.26);
        let lit = wave(t * (2. + hash(k, 71)) + k as f32 * 1.3).powi(2);
        p.glow(fx, fy, size * 4., 0xFEF9C3, 0.8 * lit);
        p.circle(fx, fy, size, solid(mix(0xA3E635, 0xFFFFFF, lit), 0.6 + lit * 0.4));
    }
    let edge = (jh * 0.028).max(0.6);
    // The neck.
    let neck_w = jw * 0.7;
    let neck_top = base - jh * 0.9;
    p.rect(x - neck_w / 2., neck_top, neck_w, jh * 0.14, jh * 0.03, solid(0xECFCCB, 0.14));
    p.frame(x - neck_w / 2., neck_top, neck_w, jh * 0.14, jh * 0.03, edge, 0xD9F99D, 0.5);
    p.frame(x - jw / 2., body_top, jw, jh * 0.8, rad, edge, 0xD9F99D, 0.6);
    // Highlights down the glass.
    p.line(&[(x - jw * 0.32, body_top + jh * 0.12), (x - jw * 0.33, base - jh * 0.14)], (jh * 0.05).max(0.8), grad(180., 0xFFFFFF, 0.6, 0xFFFFFF, 0.15));
    p.line(&[(x + jw * 0.3, body_top + jh * 0.14), (x + jw * 0.31, body_top + jh * 0.28)], (jh * 0.03).max(0.6), solid(0xFFFFFF, 0.35));
    let life = (t * 0.45) % 1.;
    let glint = (life * PI).sin().powi(4);
    p.sparkle(x - jw * 0.32, body_top + jh * (0.15 + life * 0.45), jh * 0.12 * glint, 0., solid(0xFFFFFF, glint));
    // Twine with a little bow.
    let ty = neck_top + jh * 0.09;
    p.line(&[(x - neck_w * 0.52, ty), (x + neck_w * 0.52, ty + jh * 0.01)], (jh * 0.03).max(0.6), solid(0xD6B48A, 0.95));
    if jh >= 18. {
        let (bx, by) = (x + neck_w * 0.2, ty);
        p.line(&[(bx, by), (bx - jh * 0.07, by - jh * 0.05), (bx - jh * 0.08, by + jh * 0.02), (bx, by)], (jh * 0.022).max(0.5), solid(0xD6B48A, 0.95));
        p.line(&[(bx, by), (bx + jh * 0.07, by - jh * 0.05), (bx + jh * 0.08, by + jh * 0.02), (bx, by)], (jh * 0.022).max(0.5), solid(0xD6B48A, 0.95));
        p.line(&[(bx, by), (bx - jh * 0.02, by + jh * 0.09)], (jh * 0.018).max(0.5), solid(0xD6B48A, 0.9));
    }
    // The lid: a golden band with ridges and a shine.
    let (lid_w, lid_h) = (jw * 0.8, jh * 0.13);
    let lid_top = neck_top - lid_h * 0.7;
    p.rect(x - lid_w / 2., lid_top, lid_w, lid_h, lid_h * 0.25, grad(180., 0xFDE68A, 1., 0xA16207, 1.));
    p.line(&[(x - lid_w * 0.44, lid_top + lid_h * 0.55), (x + lid_w * 0.44, lid_top + lid_h * 0.55)], (lid_h * 0.12).max(0.4), solid(0x713F12, 0.55));
    p.line(&[(x - lid_w * 0.4, lid_top + lid_h * 0.22), (x - lid_w * 0.05, lid_top + lid_h * 0.22)], (lid_h * 0.14).max(0.4), solid(0xFFFBEB, 0.75));
    p.frame(x - lid_w / 2., lid_top, lid_w, lid_h, lid_h * 0.25, (edge * 0.8).max(0.5), 0x713F12, 0.8);
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Night over the meadow: deep blue above, green near the grass.
    p.rect(0., 0., w, h, r, grad(90., 0x04221A, 0.1, 0x0A2530, 0.92));
    p.rect(0., 0., w, h, r, grad(180., 0x0B1A3A, 0.32, 0x14532D, 0.2));
    // Stars.
    for i in 0..14 {
        let x = w * (0.4 + hash(i, 1) * 0.58);
        let y = h * (0.06 + hash(i, 2) * 0.5);
        let twinkle = wave(t * (1. + hash(i, 3) * 2.5) + i as f32 * 1.7).powi(2);
        p.circle(x, y, 0.45 + hash(i, 4) * 0.6, solid(0xECFCCB, (0.15 + twinkle * 0.6) * ((x / w - 0.38) / 0.1).clamp(0., 1.)));
    }
    // A big moon with a halo.
    let (mx, my, mr) = (w - r - h * 1.85, h * 0.32, h * 0.2);
    p.glow(mx, my, mr * 4., 0x65A30D, 0.22);
    p.glow(mx, my, mr * 2., 0xFEF9C3, 0.3 + wave(t * 0.5) * 0.08);
    p.ring(mx, my, mr * 1.5, (h * 0.01).max(0.5), 0xFEF9C3, 0.15);
    p.circle(mx, my, mr, grad(150., 0xFEFCE8, 1., 0xE7F5B5, 1.));
    p.circle(mx + mr * 0.3, my - mr * 0.15, mr * 0.25, solid(0xA3B18A, 0.25));
    p.circle(mx - mr * 0.25, my + mr * 0.3, mr * 0.18, solid(0xA3B18A, 0.2));
    p.circle(mx - mr * 0.35, my - mr * 0.35, mr * 0.12, solid(0xA3B18A, 0.18));
    // Rolling hills.
    let far = move |x: f32| h * (0.62 + 0.08 * (x / h * 0.9 + 1.).sin());
    p.band(w * 0.32, w, r, far, move |_| h, grad(90., 0x0F3D2A, 0., 0x0D3324, 0.9));
    let near = move |x: f32| h * (0.78 + 0.05 * (x / h * 1.4 + 2.5).sin());
    p.band(w * 0.32, w, r, near, move |_| h, grad(90., 0x062016, 0., 0x072619, 0.96));
    let (jx, jb, jh) = (w - r - h * 0.7, h * 0.97, h * 0.66);
    // Grass behind the jar.
    let from = w * 0.38;
    let n = 26;
    for i in 0..n {
        let x = from + (w - r - 3. - from) * (i as f32 + hash(i, 30) * 0.8) / n as f32;
        let height = h * (0.2 + hash(i, 31) * 0.36) * ((x - from) / (h * 0.8)).clamp(0., 1.);
        let lean = (t * 1.3 + x / h * 1.5).sin() * h * 0.05 + (hash(i, 32) - 0.5) * h * 0.2;
        blade(p, x, h + 1., height, lean, h * (0.03 + hash(i, 33) * 0.02), grad(0., 0x022C22, 1., 0x166534, 1.));
    }
    // Fireflies drawing light trails in the air.
    let size = (h * 0.032).max(0.9);
    for i in 0..13 {
        let x0 = w * (0.44 + hash(i, 10) * 0.54);
        let y0 = h * (0.22 + hash(i, 11) * 0.5);
        let at = |tt: f32| {
            let (u, v) = wander(i, tt, 12);
            (x0 + u * h * 0.45, y0 + v * h * 0.18)
        };
        let trail: Vec<_> = (0..7).rev().map(|k| at(t - k as f32 * 0.16)).collect();
        let (x, y) = trail[6];
        let lit = 0.2 + 0.8 * flash(i, x, h * 2., t);
        let edge = ((x - w * 0.36) / (w * 0.1)).clamp(0., 1.) * ((w - r - x) / (h * 0.15)).clamp(0., 1.);
        streak(p, &trail, size * 1.1, (0.2 + lit * 0.5) * edge);
        firefly(p, x, y, size, lit, edge);
    }
    // The jar of fireflies, a few blades of grass in front of it.
    jar(p, jx, jb, jh, t);
    for k in 0..6 {
        let x = jx + (k as f32 - 2.5) * jh * 0.17;
        let lean = (t * 1.3 + x / h * 1.5).sin() * h * 0.04 + (k as f32 - 2.5) * h * 0.03;
        blade(p, x, h + 1., h * (0.16 + hash(k, 34) * 0.14), lean, h * 0.03, grad(0., 0x022C22, 1., 0x15803D, 1.));
    }
    // A wildflower or two catching the moonlight.
    for (k, fx) in [0.2f32, 0.55].into_iter().enumerate() {
        let x = jx - h * (1.1 + fx * 1.2);
        if x < w * 0.45 {
            continue;
        }
        let top = h * (0.5 + k as f32 * 0.1);
        let bend = (t * 1.2 + k as f32).sin() * h * 0.03;
        let stem = bezier((x, h + 1.), (x, h * 0.8), (x + bend * 0.5, top + h * 0.15), (x + bend, top), 8);
        p.line(&stem, (h * 0.018).max(0.5), solid(0x166534, 1.));
        let (hx, hy) = stem[8];
        for j in 0..5 {
            let a = j as f32 / 5. * TAU + k as f32;
            p.circle(hx + a.cos() * h * 0.035, hy + a.sin() * h * 0.035, h * 0.028, solid(0xF0FDF4, 0.85));
        }
        p.circle(hx, hy, h * 0.022, solid(0xFDE047, 1.));
    }
}

/// Fireflies circling an avatar on tilted orbits: (tilt, speed, phase).
const ORBITS: [(f32, f32, f32); 3] = [(0.35, 0.8, 0.), (-0.55, -0.65, 2.1), (1.25, 0.55, 4.2)];

fn orbiters(p: &mut Pen, front: bool, c: f32, s: f32, w: f32, t: f32) {
    let size = (s * 0.028).max(0.9);
    for (i, &(tilt, speed, phase)) in ORBITS.iter().enumerate() {
        let (rx, ry) = (c + w * (2.2 + i as f32 * 0.35), (c + w * 2.2) * 0.86);
        let a = t * speed + phase;
        if (a.sin() > 0.) != front {
            continue;
        }
        let back = 1.1 * speed.signum();
        let trail = Pen::ellipse_points(c, c, rx, ry, tilt, a - back, a, 12);
        let (x, y) = trail[12];
        let lit = wave(t * (1.3 + i as f32 * 0.4) + i as f32 * 2.).powi(2);
        streak(p, &trail, size * 1.2, 0.3 + lit * 0.5);
        firefly(p, x, y, size, 0.35 + lit * 0.65, 1.);
        if front && lit > 0.85 {
            let k = (lit - 0.85) / 0.15;
            p.sparkle(x, y, size * 4.5 * k, t, solid(0xFFFFFF, k));
        }
    }
}

/// How far the vine strays from the ring at angle `a`.
fn vine_r(c: f32, w: f32, a: f32) -> f32 {
    c + w * (1. + 0.15 * (a * 3. + 0.5).sin() + 0.08 * (a * 7. + 1.3).sin())
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let pulse = wave(t * 1.3);
    let fine = (s * 0.009).max(0.4);
    if !front {
        p.glow(c, c, c * 1.55, 0x166534, 0.5);
        p.glow(c, c, c * 1.25, 0xA3E635, 0.12 + pulse * 0.1);
        orbiters(p, false, c, s, w, t);
        // A mossy ring with a vine winding around it, a tendril twisting along.
        p.ring(c, c, c + w * 0.9, w * 0.9, 0x14532D, 1.);
        let vine: Vec<_> = (0..=80)
            .map(|i| {
                let a = i as f32 / 80. * TAU;
                (c + a.cos() * vine_r(c, w, a), c + a.sin() * vine_r(c, w, a))
            })
            .collect();
        p.line(&vine, (w * 0.55).max(0.9), solid(0x166534, 1.));
        let lit: Vec<_> = vine.iter().map(|&(x, y)| (x - w * 0.08, y - w * 0.1)).collect();
        p.line(&lit, (w * 0.18).max(0.4), solid(0x4ADE80, 0.6));
        let tendril: Vec<_> = (0..=64)
            .map(|i| {
                let a = i as f32 / 64. * TAU * 0.8 + 2.2;
                let rr = c + w * (0.95 + 0.5 * (a * 4. + t * 0.4).sin());
                (c + a.cos() * rr, c + a.sin() * rr)
            })
            .collect();
        p.line(&tendril, (w * 0.2).max(0.45), solid(0x86EFAC, 0.75));
        // Little curls springing off the vine.
        for (k, a0) in [-2.3f32, -0.5, 1.2].into_iter().enumerate() {
            let rr = vine_r(c, w, a0);
            let (ox, oy) = (c + a0.cos() * (rr + s * 0.06), c + a0.sin() * (rr + s * 0.06));
            let dir = if k % 2 == 0 { 1. } else { -1. };
            let wobble = (t * 0.8 + k as f32).sin() * 0.15;
            let curl: Vec<_> = (0..=12)
                .map(|j| {
                    let f = j as f32 / 12.;
                    let turn = a0 + PI + (f * 5. + wobble * f) * dir;
                    let reach = s * 0.06 * (1. - f * 0.75);
                    (ox + turn.cos() * reach, oy + turn.sin() * reach)
                })
                .collect();
            p.line(&curl, fine * 1.4, solid(0x86EFAC, 0.8));
        }
        // Leaves along the vine, lit on one side, each with its vein.
        for i in 0..9 {
            let a = i as f32 / 9. * TAU + 0.3;
            let rr = vine_r(c, w, a);
            let (x, y) = (c + a.cos() * rr, c + a.sin() * rr);
            let tilt = if i % 2 == 0 { 0.6 } else { -0.6 };
            let rot = a + tilt + (t * 1.1 + i as f32).sin() * 0.12;
            let len = s * (0.17 + hash(i, 40) * 0.06);
            p.leaf(x, y, len, len * 0.36, rot, grad(css_angle(-rot.sin(), rot.cos()), 0xBBF7D0, 1., 0x15803D, 1.));
            p.line(&[(x, y), (x + rot.cos() * len * 0.82, y + rot.sin() * len * 0.82)], fine, solid(0x14532D, 0.75));
        }
        // Glowing buds tucked between the leaves.
        for i in 0..5 {
            let a = i as f32 / 5. * TAU + 0.95;
            let rr = vine_r(c, w, a) + w * 0.25;
            let (x, y) = (c + a.cos() * rr, c + a.sin() * rr);
            let lit = wave(t * 1.1 + i as f32 * 1.3);
            p.glow(x, y, s * 0.07, 0xD9F99D, 0.3 + lit * 0.45);
            p.circle(x, y, (s * 0.02).max(0.6), solid(0xF7FEE7, 0.6 + lit * 0.4));
        }
    } else {
        orbiters(p, true, c, s, w, t);
        // A sprig with two leaves resting on the lower rim, a firefly on it.
        let (x, y) = (c - c * 0.66, c + c * 0.8);
        let sway = (t * 1.2).sin() * 0.1;
        p.leaf(x, y, s * 0.19, s * 0.07, 2.4 + sway, grad(225., 0xBBF7D0, 1., 0x15803D, 1.));
        p.leaf(x, y, s * 0.15, s * 0.055, 1.45 - sway, grad(180., 0x86EFAC, 1., 0x166534, 1.));
        p.circle(x, y, (s * 0.022).max(0.6), solid(0x14532D, 1.));
        let lit = flash(7, 0., 1., t);
        firefly(p, x - s * 0.09, y + s * 0.06, (s * 0.026).max(0.8), 0.3 + lit * 0.7, 1.);
        // Wandering ones, outside the photo.
        for i in 0..2 {
            let (u, v) = wander(i, t, 50);
            let a = -FRAC_PI_2 + (i as f32 - 0.5) * 1.6 + u * 0.4;
            let rr = c + w * (3. + v * 0.8);
            firefly(p, c + a.cos() * rr, c + a.sin() * rr, (s * 0.022).max(0.7), flash(i + 3, 0., 1., t), 1.);
        }
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Moonlit mist low over the grass.
    p.glow_box(w * 0.5, h - 10., w * 0.55, 30., 0x15803D, 0.25);
    // Grass along the bottom, clear of the rounded corners.
    let span = w - radius * 2. - 8.;
    if span > 10. {
        let n = ((span / 7.) as usize).clamp(1, 60);
        for i in 0..n {
            let x = radius + 4. + span * (i as f32 + hash(i, 80) * 0.6) / n as f32;
            let height = 8. + hash(i, 81) * 20. + (x / w * 7.).sin().abs() * 8.;
            let lean = (t * 1.1 + x * 0.03).sin() * 3. + (hash(i, 82) - 0.5) * 10.;
            blade(p, x, h + 1., height, lean, 2. + hash(i, 83) * 1.5, grad(0., 0x052E16, 0.7, 0x166534, 0.35));
        }
    }
    // Fireflies wandering about with their trails.
    for i in 0..14 {
        let x0 = w * (0.06 + hash(i, 84) * 0.88);
        let y0 = h * (0.3 + hash(i, 85) * 0.62);
        let at = |tt: f32| {
            let (u, v) = wander(i, tt * 0.7, 86);
            (x0 + u * 26., y0 + v * 16.)
        };
        let trail: Vec<_> = (0..6).rev().map(|k| at(t - k as f32 * 0.2)).collect();
        let (x, y) = trail[5];
        let lit = 0.15 + 0.85 * flash(i, x, 160., t * 0.8);
        let edge = (x / 16.).min((w - x) / 16.).clamp(0., 1.);
        streak(p, &trail, 1.2, (0.08 + lit * 0.22) * edge);
        firefly(p, x, y, 1.2, lit, 0.7 * edge);
    }
}
