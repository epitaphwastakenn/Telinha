//! Pôr do sol: a big sun sinking behind layered hills, soft rays fanning across a dusk
//! sky, clouds lit from below, birds flying home and warm motes floating in the air.

use crate::ui::art::{Paint, Pen, bezier, circle_points, css_angle, fade, grad, hash, polar, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A bird `s` wide gliding at (x, y), its wings beating with `flap` (-1..1).
fn bird(p: &mut Pen, x: f32, y: f32, s: f32, flap: f32, color: u32, alpha: f32) {
    if !(s >= 1. && alpha > 0.01) || !x.is_finite() || !y.is_finite() {
        return;
    }
    let lift = flap * s * 0.42;
    let tip_l = (x - s, y - s * 0.1 - lift);
    let tip_r = (x + s, y - s * 0.1 - lift);
    let neck = (x, y - s * 0.04);
    let belly = (x, y + s * 0.1);
    let mut outline = bezier(tip_l, (x - s * 0.62, y - s * 0.26 - lift * 0.7), (x - s * 0.22, y - s * 0.14), neck, 6);
    outline.extend(bezier(neck, (x + s * 0.22, y - s * 0.14), (x + s * 0.62, y - s * 0.26 - lift * 0.7), tip_r, 6).into_iter().skip(1));
    outline.extend(bezier(tip_r, (x + s * 0.58, y - s * 0.12 - lift * 0.6), (x + s * 0.2, y + s * 0.02), belly, 6).into_iter().skip(1));
    outline.extend(bezier(belly, (x - s * 0.2, y + s * 0.02), (x - s * 0.58, y - s * 0.12 - lift * 0.6), tip_l, 6).into_iter().skip(1));
    p.poly(&outline, solid(color, alpha));
}

/// Long lens of cloud from x to x + len around height y, clipped to the rounded area.
fn streak(p: &mut Pen, x: f32, y: f32, len: f32, thick: f32, r: f32, bg: Paint) {
    if !(len > 2. && thick > 0.2) {
        return;
    }
    let (mid, half) = (x + len * 0.5, len * 0.5);
    let shape = move |xx: f32| {
        let u = ((xx - mid) / half).clamp(-1., 1.);
        (1. - u * u).max(0.).sqrt() * (1. - 0.2 * u)
    };
    p.band(x, x + len, r, move |xx| y - thick * 0.6 * shape(xx), move |xx| y + thick * 0.4 * shape(xx), bg);
}

/// Soft rays fanning out from (cx, cy) between angles `from` and `to`, swinging slowly
/// with a shine running across them; each stops at `limit(angle)`.
#[allow(clippy::too_many_arguments)]
fn rays(p: &mut Pen, cx: f32, cy: f32, len: f32, count: usize, from: f32, to: f32, t: f32, color: u32, alpha: f32, limit: impl Fn(f32) -> f32) {
    for i in 0..count {
        let f = (i as f32 + 0.5) / count as f32;
        let a = from + (to - from) * f + (t * 0.12 + i as f32 * 1.7).sin() * 0.025;
        let half = 0.035 + hash(i, 70) * 0.045;
        let reach = (len * (0.6 + 0.4 * hash(i, 71)) * (0.9 + 0.1 * wave(t * 0.5 + i as f32 * 2.))).min(limit(a));
        if !(reach > len * 0.1) {
            continue;
        }
        let shine = 0.35 + 0.65 * wave(t * 0.55 - f * 6.).powi(2);
        let start = len * 0.04;
        p.poly(
            &[polar(cx, cy, a - half * 0.3, start), polar(cx, cy, a + half * 0.3, start), polar(cx, cy, a + half, reach), polar(cx, cy, a - half, reach)],
            grad(css_angle(a.cos(), a.sin()), color, alpha * shine, color, 0.),
        );
    }
}

/// A cypress swaying a little, its foot at (x, base).
fn cypress(p: &mut Pen, x: f32, base: f32, tall: f32, sway: f32, color: u32) {
    p.leaf(x, base, tall, tall * 0.24, -FRAC_PI_2 + sway, solid(color, 1.));
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    let sr = h * 0.4;
    let (sx, sy) = (w - r * 0.4 - h * 1.45, h * 0.68);
    // Dusk sky: violet fading in behind the name, rose and molten orange low by the sun.
    p.plate(r, grad(90., 0x2E1065, 0.22, 0x4C1D95, 0.9));
    p.plate(r, grad(180., 0x1E0B3B, 0.3, 0x1E0B3B, 0.));
    p.glow_box(sx, h * 0.75, w * 0.42, h * 0.5, 0xEA580C, 0.5);
    p.glow_box(sx, h * 0.55, h * 2.6, h * 0.55, 0xFB7185, 0.45);
    p.glow_box(sx, sy, sr * 3.6, sr * 2.6, 0xFDBA74, 0.6 + 0.08 * wave(t * 0.7));
    // Rays fanning up from the sun, stopping at the plate's edges.
    let (left, right) = (w * 0.3, w - r);
    rays(p, sx, sy, h * 2.4, 13, PI + 0.1, TAU - 0.1, t, 0xFFE4B5, 0.4, move |a| {
        let (dx, dy) = (a.cos(), a.sin());
        let mut reach = sy / (-dy).max(0.05);
        if dx > 0.01 {
            reach = reach.min((right - sx) / dx);
        } else if dx < -0.01 {
            reach = reach.min((sx - left) / -dx);
        }
        reach.max(0.)
    });
    // Clouds drifting across, lit gold from below, brightest near the sun.
    for i in 0..4 {
        let lane = [0.15, 0.29, 0.43, 0.53][i];
        let u = (hash(i, 10) + t * (0.006 + hash(i, 11) * 0.005)).rem_euclid(1.);
        let len = h * (1.3 + hash(i, 12) * 1.1);
        let x = w * 0.44 + u * (w * 0.56 + len) - len;
        let y = h * lane;
        let thick = h * (0.075 + hash(i, 13) * 0.05);
        let warm = (1. - ((x + len * 0.5 - sx).abs() / (h * 2.4))).clamp(0., 1.);
        let reveal = (((x + len * 0.5) / w - 0.42) / 0.15).clamp(0., 1.);
        let edge = (u / 0.15).min((1. - u) / 0.15).clamp(0., 1.) * reveal;
        let (top, under) = (mix(0x6B2A7A, 0xC2577F, warm), mix(0xFDBA74, 0xFEF3C7, warm));
        streak(p, x, y, len, thick, r, grad(180., top, 0.5 * edge, under, 0.85 * edge));
        streak(p, x + len * 0.2, y - thick * 0.45, len * 0.45, thick * 0.8, r, grad(180., top, 0.35 * edge, under, 0.6 * edge));
    }
    // The sun: hot and pale at the top, reddening towards the hills.
    p.glow(sx, sy, sr * 2.2, 0xFDE68A, 0.62);
    p.glow(sx, sy - sr * 0.2, sr * 1.45, 0xFFF7D6, 0.55 + 0.1 * wave(t * 1.1));
    p.circle(sx, sy, sr, grad(180., 0xFFF7D6, 1., 0xFB923C, 1.));
    p.circle(sx, sy, sr, grad(180., 0xF472B6, 0., 0xE11D48, 0.4));
    p.glow_box(sx - sr * 0.1, sy - sr * 0.25, sr * 0.7, sr * 0.55, 0xFFFFFF, 0.55);
    p.ring(sx, sy, sr, (sr * 0.07).max(0.6), 0xFFFBEB, 0.45);
    // A thin cloud passing in front of it.
    let veil = (t * 0.02 + 0.3).rem_euclid(1.);
    let vx = sx - sr * 2.5 + veil * sr * 5.;
    streak(p, vx - sr * 0.9, sy - sr * 0.15, sr * 1.8, sr * 0.16, r, grad(180., 0xC2577F, 0.45, 0xFDBA74, 0.7));
    // Layered hills, hazier and pinker into the distance.
    let hx0 = w * 0.3;
    let taper = move |x: f32| ((x - hx0) / (h * 1.3)).clamp(0., 1.);
    let rise = move |x: f32, y: f32| h + 1. + (y - h - 1.) * taper(x);
    let far = move |x: f32| {
        let u = x / h;
        rise(x, h * (0.7 - 0.06 * (u * 1.3 + 0.8).sin() - 0.035 * (u * 3.1 + 2.).sin()))
    };
    let mid = move |x: f32| {
        let u = x / h;
        rise(x, h * (0.8 - 0.06 * (u * 1.7 + 2.4).sin() - 0.03 * (u * 4.3).sin()))
    };
    let near = move |x: f32| {
        let u = x / h;
        rise(x, h * (0.91 - 0.07 * (u * 1.1 + 4.).sin() - 0.025 * (u * 3.7 + 1.).sin()))
    };
    p.band(hx0, w, r, far, move |_| h, grad(180., 0xC0607E, 0.92, 0x7A2E5E, 0.95));
    // The sun catches the far ridge.
    let rim: Vec<_> = (0..=30)
        .map(|i| {
            let x = sx - h * 1.3 + h * 2.6 * i as f32 / 30.;
            (x, far(x))
        })
        .collect();
    let edge = (h * 0.025).max(0.8);
    p.line(&rim[..=15], edge, grad(90., 0xFFEDD5, 0., 0xFFEDD5, 0.85));
    p.line(&rim[15..], edge, grad(90., 0xFFEDD5, 0.85, 0xFFEDD5, 0.));
    p.glow_box(sx, far(sx), h * 1.6, h * 0.16, 0xFFEDD5, 0.5);
    p.glow_box(sx, h * 0.8, h * 2.6, h * 0.14, 0xFDA4AF, 0.32);
    p.band(hx0, w, r, mid, move |_| h, grad(180., 0x7B2560, 0.96, 0x4A1942, 0.97));
    for (k, dx) in [0.9f32, 1.05, 1.18].into_iter().enumerate() {
        let x = sx + h * dx;
        if x > w - r - h * 0.1 {
            continue;
        }
        cypress(p, x, mid(x) + h * 0.03, h * (0.3 - k as f32 * 0.05), (t * 0.8 + k as f32).sin() * 0.03, 0x4A1942);
    }
    p.band(hx0, w, r, near, move |_| h, grad(180., 0x3B0F3A, 0.98, 0x22071F, 0.98));
    // Birds flying home: a little flock and a straggler.
    for i in 0..4 {
        let lap = (t * 0.028 + if i == 3 { 0.55 } else { 0. }).rem_euclid(1.);
        let (ox, oy) = [(0., 0.), (0.32, -0.14), (0.3, 0.13), (0., 0.)][i];
        let x = w - r - lap * (w * 0.6) + ox * h;
        let y = h * (if i == 3 { 0.38 } else { 0.24 } + oy) + (t * 0.7 + i as f32 * 2.).sin() * h * 0.03;
        let fade_edge = (lap / 0.1).min((1. - lap) / 0.12).clamp(0., 1.);
        let flap = (t * 5.5 + i as f32 * 1.9).sin();
        bird(p, x, y, h * (0.1 - if i == 0 { 0. } else { 0.015 }), flap, 0x2E1036, 0.85 * fade_edge);
    }
    // Warm motes rising in the evening air, and a glint on the sun's rim.
    for i in 0..10 {
        let life = (t * (0.05 + hash(i, 30) * 0.05) + hash(i, 31)).rem_euclid(1.);
        let x = w * (0.38 + hash(i, 32) * 0.58) + (life * 5. + i as f32).sin() * h * 0.08;
        let y = h * (0.95 - life * 0.9);
        let a = fade(life) * (0.5 + 0.5 * wave(t * 2. + i as f32));
        p.glow(x, y, h * 0.08, 0xFDBA74, a * 0.45);
        p.circle(x, y, (h * 0.013).max(0.5), solid(0xFFEDD5, a * 0.9));
    }
    let life = (t * 0.3).rem_euclid(1.);
    let shine = (life * PI).sin().powi(3);
    let (gx, gy) = polar(sx, sy, PI * 1.22, sr * 0.96);
    p.glow(gx, gy, h * 0.16, 0xFFFBEB, shine * 0.5);
    p.sparkle(gx, gy, h * 0.13 * shine, life, solid(0xFFFFFF, shine));
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let ring_r = c + w * 0.5;
    if !front {
        p.glow(c, c, c * 1.85, 0xF97316, 0.5 + 0.08 * wave(t * 0.8));
        p.glow(c, c, c * 1.35, 0xFDE68A, 0.5);
        // Rays all round, long and short, warm gold above and rose below, turning slowly
        // with a shine running round them.
        let spin = t * 0.07;
        for i in 0..24 {
            let a = spin + i as f32 / 24. * TAU;
            let long = i % 2 == 0;
            let reach = c + w * if long { 3.7 } else { 2.5 } * (0.92 + 0.08 * wave(t * 1.1 + i as f32 * 1.7));
            let half = if long { 0.09 } else { 0.06 };
            let shine = wave(t * 0.9 - i as f32 / 24. * TAU * 2.).powi(3);
            let color = mix(0xFDE68A, 0xFB7185, (a.sin() + 1.) / 2.);
            let start = c + w * 0.7;
            p.poly(
                &[polar(c, c, a - half, start), polar(c, c, a + half, start), polar(c, c, a, reach)],
                grad(css_angle(a.cos(), a.sin()), mix(color, 0xFFFFFF, 0.25), 0.6 + 0.4 * shine, color, 0.),
            );
        }
        p.ring(c, c, c + w * 1.75, (w * 0.14).max(0.45), 0xFDE68A, 0.4);
        // The ring: gold on top melting into rose below, a sheen gliding round.
        let loop_points = circle_points(c, c, ring_r, 60);
        p.line(&loop_points, w * 1.05, grad(180., 0xFEF3C7, 1., 0xEC4899, 1.));
        p.line(&loop_points, w * 1.05, grad((t * 40.).rem_euclid(360.), 0xFFFFFF, 0.4, 0xFFFFFF, 0.));
        p.ring(c, c, c + w * 0.3, (w * 0.22).max(0.5), 0xFFFBEB, 0.55);
    } else {
        // Two birds gliding by at the upper right.
        for i in 0..2 {
            let a = -0.62 + i as f32 * 0.32 + (t * 0.3 + i as f32).sin() * 0.06;
            let (x, y) = polar(c, c, a, c + w * (2.9 + i as f32 * 0.8));
            let flap = (t * 5. + i as f32 * 2.1).sin();
            p.glow(x, y, s * 0.09, 0xFDBA74, 0.35);
            bird(p, x, y, s * (0.1 - i as f32 * 0.02), flap, 0xFFF1E6, 0.95);
        }
        // A little cloud lit gold from below, drifting over the lower left of the rim.
        let drift = (t * 0.25).sin() * s * 0.025;
        let (x, y) = (c - c * 0.72 + drift, c + c * 0.9);
        for (dx, dy, pr) in [(-0.08, -0.035, 0.065), (0.03, -0.06, 0.085), (0.12, -0.025, 0.055)] {
            p.circle(x + dx * s, y + dy * s, s * pr, grad(180., 0xFFF7ED, 1., 0xFBCFE8, 1.));
        }
        let base = Pen::ellipse_points(x + s * 0.02, y, s * 0.2, s * 0.045, 0., 0., TAU, 24);
        p.poly(&base, grad(180., 0xFBCFE8, 1., 0xFDBA74, 1.));
        p.line(&Pen::ellipse_points(x + s * 0.02, y, s * 0.2, s * 0.045, 0., 0.3, PI - 0.3, 12), (s * 0.014).max(0.5), solid(0xFFF7ED, 0.85));
        p.glow(x + s * 0.01, y - s * 0.09, s * 0.07, 0xFFFFFF, 0.45);
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // The sun just below the bottom edge: a warm glow rising from the horizon.
    p.glow_box(w * 0.7, h * 0.97, w * 0.5, h * 0.16, 0xF97316, 0.17 + 0.04 * wave(t * 0.4));
    p.glow_box(w * 0.88, h * 0.42, w * 0.22, h * 0.2, 0xDB2777, 0.09);
    // Faint rays reaching up from it.
    let (sx, sy) = (w * 0.7, h * 1.05);
    rays(p, sx, sy, h * 0.75, 9, PI + 0.6, TAU - 0.6, t, 0xFDBA74, 0.07, |_| f32::MAX);
    // Hills along the bottom edge, one behind the other.
    let back = move |x: f32| h * (0.9 - 0.035 * (x / w * 5. + 1.).sin() - 0.02 * (x / w * 11.).sin());
    let front = move |x: f32| h * (0.95 - 0.03 * (x / w * 4. + 3.).sin() - 0.015 * (x / w * 13. + 1.).sin());
    p.band(0., w, radius, back, move |_| h, grad(180., 0x7B2560, 0.35, 0x4A1942, 0.45));
    p.band(0., w, radius, front, move |_| h, grad(180., 0x3B0F3A, 0.6, 0x22071F, 0.7));
    // Long clouds drifting along the right side.
    for i in 0..3 {
        let u = (hash(i, 40) + t * (0.004 + hash(i, 41) * 0.004)).rem_euclid(1.);
        let len = w * (0.3 + hash(i, 42) * 0.2);
        let x = u * (w + len) - len;
        let y = h * (0.3 + i as f32 * 0.17);
        let edge = (u / 0.15).min((1. - u) / 0.15).clamp(0., 1.) * ((x + len * 0.5) / w).clamp(0.2, 1.);
        streak(p, x, y, len, 7. + hash(i, 43) * 5., radius, grad(180., 0xC2577F, 0.1 * edge, 0xFDBA74, 0.16 * edge));
    }
    // Birds crossing high up now and then.
    for i in 0..3 {
        let lap = (t * 0.022 + i as f32 * 0.07).rem_euclid(1.);
        let x = w * 1.05 - lap * w * 1.1 + i as f32 * 12.;
        let y = h * 0.34 + (i % 2) as f32 * 8. + (t * 0.6 + i as f32).sin() * 4.;
        let edge = ((x - radius) / 30.).min((w - radius - x) / 30.).clamp(0., 1.);
        bird(p, x, y, 6. - i as f32 * 0.8, (t * 5. + i as f32 * 1.7).sin(), 0x2E1036, 0.35 * edge);
    }
    // Warm motes rising.
    for i in 0..12 {
        let life = (t * (0.04 + hash(i, 44) * 0.04) + hash(i, 45)).rem_euclid(1.);
        let x = radius + (w - radius * 2.) * hash(i, 46) + (life * 6. + i as f32).sin() * 10.;
        let y = h * (1. - life * 1.0);
        let a = fade(life) * 0.4;
        p.glow(x, y, 7., 0xFB923C, a * 0.7);
        p.circle(x, y, 1., solid(0xFFEDD5, a));
    }
}
