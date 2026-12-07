//! Aurora: curtains of northern lights rippling over snowy peaks under the stars, with
//! ice crystals glittering in the cold air.

use crate::ui::art::{Pen, circle_points, css_angle, fade, grad, hash, polar, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{PI, TAU};

/// One curtain of light. Heights are fractions of `unit`, measured down from `top`.
struct Curtain {
    top: f32,
    unit: f32,
    /// Where the hem hangs, how much it ripples and how far the rays reach up.
    level: f32,
    amp: f32,
    reach: f32,
    /// Color at the hem and towards the crown (where it fades out).
    hem: u32,
    crown: u32,
    alpha: f32,
    speed: f32,
    phase: f32,
}

impl Curtain {
    fn hem_at(&self, x: f32, t: f32) -> f32 {
        let ph = t * self.speed + self.phase;
        let u = x / self.unit;
        self.top + self.unit * (self.level + (u * 1.2 + ph).sin() * self.amp + (u * 3.1 - ph * 1.3).sin() * self.amp * 0.32)
    }

    /// The curtain from x0 to x1: thin rays that shimmer and stretch, bright at the hem
    /// and fading upwards, with a brighter fold travelling along. `r` keeps the rays
    /// inside the area's rounded top corners.
    fn paint(&self, p: &mut Pen, x0: f32, x1: f32, r: f32, t: f32, pieces: usize, fine: usize) {
        let span = x1 - x0;
        if !(span > 4. && self.unit > 1.) {
            return;
        }
        let step = (span / pieces.max(1) as f32).max(self.unit * 0.055).max(2.5);
        let ph = t * self.speed + self.phase;
        let fold = x0 + (t * 0.07 + self.phase * 0.13).rem_euclid(1.) * (span + self.unit * 3.) - self.unit * 1.5;
        let mut x = x0;
        let mut i = 0usize;
        while x < x1 - 0.5 && i < 400 {
            let x2 = (x + step).min(x1);
            let xm = (x + x2) * 0.5;
            let grow = ((xm - x0) / (self.unit * 1.5)).clamp(0., 1.);
            let shimmer = wave(xm / self.unit * 7.3 + ph * 2.4 + hash(i, 3) * 2.) * 0.55 + wave(xm / self.unit * 1.9 - ph * 1.1) * 0.45;
            let bright = (-((xm - fold) / (self.unit * 0.8)).powi(2)).exp();
            let (b1, b2) = (self.hem_at(x, t), self.hem_at(x2, t));
            let reach = self.unit * self.reach * (0.4 + 0.6 * shimmer) * (0.55 + 0.45 * grow);
            let top = (b1.min(b2) - reach).max(p.inset(xm, r) + 0.5);
            let alpha = self.alpha * (0.3 + 0.7 * shimmer + 0.5 * bright).min(1.) * grow;
            if alpha > 0.01 && top < b1.min(b2) - 0.5 {
                // Narrower at the top, so the rays part like real ones.
                let q = (x2 - x) * (0.18 + 0.2 * hash(i, 4));
                p.poly(&[(x, b1), (x2, b2), (xm + q, top), (xm - q, top)], grad(0., self.hem, alpha, self.crown, 0.));
            }
            x = x2;
            i += 1;
        }
        // Fine bright streaks sliding along the curtain.
        let hot = mix(self.hem, 0xFFFFFF, 0.45);
        for j in 0..fine {
            let u = (hash(j, 7) + t * 0.012 * (hash(j, 8) - 0.5)).rem_euclid(1.);
            let x = x0 + span * u;
            let grow = ((x - x0) / (self.unit * 1.5)).clamp(0., 1.) * ((x1 - x) / (self.unit * 0.3)).clamp(0., 1.);
            let pulse = wave(t * (0.7 + hash(j, 9)) + j as f32 * 2.3);
            let b = self.hem_at(x, t);
            let top = (b - self.unit * self.reach * (0.5 + 0.5 * pulse)).max(p.inset(x, r) + 0.5);
            let alpha = self.alpha * grow * (0.35 + 0.65 * pulse);
            if alpha > 0.01 && top < b - 1. {
                p.line(&[(x, b), (x, top)], (self.unit * 0.014).max(0.5), grad(0., hot, alpha, self.crown, 0.));
            }
        }
    }

    /// The bright, rippling hem: a soft glow and a hot thread of light.
    fn paint_hem(&self, p: &mut Pen, x0: f32, x1: f32, t: f32) {
        if !(x1 - x0 > 4.) {
            return;
        }
        let points: Vec<_> = (0..=40)
            .map(|i| {
                let x = x0 + (x1 - x0) * i as f32 / 40.;
                (x, self.hem_at(x, t))
            })
            .collect();
        p.line(&points, self.unit * 0.1, grad(90., self.hem, 0., self.hem, self.alpha * 0.26));
        let hot = mix(self.hem, 0xFFFFFF, 0.55);
        p.line(&points, (self.unit * 0.022).max(0.8), grad(90., hot, 0., hot, self.alpha * 0.95));
    }
}

/// Jagged mountain range: (height 0..1 at x, height where its snow starts, whether x is on
/// the lit left side of its peak).
fn range(x: f32, width: f32, salt: u32) -> (f32, f32, bool) {
    let v = (x / width.max(1.)).max(0.);
    let cell = v.floor();
    let f = v - cell;
    let i = cell as usize;
    let peak = 0.45 + hash(i, salt) * 0.55;
    let apex = 0.3 + hash(i, salt + 1) * 0.4;
    let rise = if f < apex { f / apex } else { (1. - f) / (1. - apex) };
    let jag = (v * 9.7 + hash(i, salt + 2) * 6.).sin() * 0.06 * rise;
    let valley = 0.22;
    let height = valley + (peak - valley) * (rise + jag).clamp(0., 1.);
    (height, valley + (peak - valley) * 0.58, f < apex)
}

/// Pine tree silhouette `tall` high standing at (x, base).
fn pine(p: &mut Pen, x: f32, base: f32, tall: f32, color: u32, alpha: f32) {
    let k = tall;
    let points = [
        (0., -1.),
        (0.16, -0.68),
        (0.08, -0.68),
        (0.27, -0.36),
        (0.12, -0.37),
        (0.36, 0.),
        (0.04, 0.),
        (0.04, 0.12),
        (-0.04, 0.12),
        (-0.04, 0.),
        (-0.36, 0.),
        (-0.12, -0.37),
        (-0.27, -0.36),
        (-0.08, -0.68),
        (-0.16, -0.68),
    ]
    .map(|(u, v)| (x + u * k, base + v * k));
    p.poly(&points, solid(color, alpha));
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Polar night, a little teal low in the sky where the lights glow.
    p.plate(r, grad(90., 0x061A2E, 0.2, 0x07142F, 0.95));
    p.glow_box(w * 0.74, h * 0.72, w * 0.34, h * 0.5, 0x0D9488, 0.3);
    for i in 0..22 {
        let x = w * (0.26 + hash(i, 1) * 0.72);
        let y = h * (0.05 + hash(i, 2) * 0.55);
        if y < p.inset(x, r) + 1. {
            continue;
        }
        let twinkle = wave(t * (0.9 + hash(i, 3) * 2.) + i as f32 * 1.7).powi(3);
        let reveal = ((x / w - 0.24) / 0.2).clamp(0., 1.);
        p.circle(x, y, 0.4 + hash(i, 4) * 0.55 + twinkle * 0.3, solid(0xE0F2FE, (0.2 + twinkle * 0.7) * reveal));
    }
    let x0 = w * 0.33;
    let back = Curtain { top: 0., unit: h, level: 0.4, amp: 0.07, reach: 0.4, hem: 0xA78BFA, crown: 0xF472B6, alpha: 0.5, speed: 0.22, phase: 1.7 };
    let front = Curtain { top: 0., unit: h, level: 0.6, amp: 0.1, reach: 0.56, hem: 0x4ADE80, crown: 0x22D3EE, alpha: 0.75, speed: 0.3, phase: 0. };
    p.glow_box(w * 0.75, h * 0.52, w * 0.28, h * 0.3, 0x10B981, 0.26 + 0.1 * wave(t * 0.5));
    back.paint(p, x0 + h * 0.5, w, r, t, 30, 6);
    back.paint_hem(p, x0 + h * 0.5, w - 1., t);
    front.paint(p, x0, w, r, t, 50, 12);
    front.paint_hem(p, x0, w - 1., t);
    // Snowy peaks, their snow catching the green light on the lit side.
    let mx0 = w * 0.36;
    let taper = move |x: f32| ((x - mx0) / (h * 1.1)).clamp(0., 1.);
    let width = h * 0.95;
    let lift = move |height: f32, x: f32| h * (1.03 - taper(x) * (0.05 + 0.55 * height));
    let ridge = move |x: f32| lift(range(x, width, 41).0, x);
    let snow = move |x: f32, lit: bool| {
        let (height, line, left) = range(x, width, 41);
        let top = lift(height, x);
        if height <= line || left != lit {
            return top;
        }
        (lift(line, x) + (x / h * 9.).sin() * h * 0.02).max(top)
    };
    p.band(mx0, w, r, ridge, move |_| h, grad(180., 0x1E3A5F, 0.98, 0x0B1A2E, 0.98));
    p.band(mx0, w, r, ridge, move |x| snow(x, true), grad(180., 0xF8FAFC, 0.95, 0xA7F3D0, 0.75));
    p.band(mx0, w, r, ridge, move |x| snow(x, false), grad(180., 0xBFDBFE, 0.7, 0x475569, 0.55));
    let rim: Vec<_> = (0..=60)
        .map(|i| {
            let x = mx0 + (w - r * 0.5 - mx0) * i as f32 / 60.;
            (x, ridge(x))
        })
        .collect();
    p.line(&rim, (h * 0.012).max(0.6), grad(90., 0x6EE7B7, 0., 0xA7F3D0, 0.5));
    // Dark foothills with pines in front.
    let near = move |x: f32| {
        let u = x / h;
        h * (1.04 - taper(x - h * 0.4) * (0.12 + 0.05 * (u * 2.3).sin() + 0.03 * (u * 5.1).sin()))
    };
    p.band(mx0, w, r, near, move |_| h, solid(0x020617, 0.97));
    for i in 0..9 {
        let x = w - r - h * (0.25 + i as f32 * 0.23 + hash(i, 50) * 0.1);
        if x < w * 0.52 {
            break;
        }
        pine(p, x, near(x) + h * 0.03, h * (0.13 + hash(i, 51) * 0.1), 0x020617, 1.);
    }
    // Ice crystals glittering as they drift down.
    for i in 0..4 {
        let cyc = t * 0.3 + hash(i, 60);
        let life = cyc.fract();
        let n = cyc.floor() as usize * 4 + i;
        let x = w * (0.45 + hash(n, 61) * 0.48);
        let y = h * (0.12 + hash(n, 62) * 0.45) + life * h * 0.15;
        let k = (life * PI).sin().powi(2);
        p.glow(x, y, h * 0.12, 0x99F6E4, k * 0.4);
        p.sparkle(x, y, h * 0.075 * k, life * 0.6, solid(0xF0FDFA, k * 0.95));
    }
    for i in 0..8 {
        let life = (t * (0.08 + hash(i, 63) * 0.06) + hash(i, 64)).rem_euclid(1.);
        let x = w * (0.4 + hash(i, 65) * 0.56) + (life * 5. + i as f32).sin() * h * 0.08;
        p.circle(x, h * (0.05 + life * 0.9), (h * 0.012).max(0.5), solid(0xF0F9FF, fade(life) * 0.75));
    }
}

/// Ribbons of aurora wound around the avatar: a bright rippling hem with crisp rays rising
/// off it over a faint wash of light, the rays sliding along as they shimmer. The part of each loop that comes towards us (the
/// lower side) is drawn in front of the ring.
fn ribbons(p: &mut Pen, c: f32, w: f32, t: f32, front: bool) {
    const N: usize = 30;
    for k in 0..2 {
        let dir = if k == 0 { 1. } else { -1. };
        let start = t * 0.28 * dir + k as f32 * 2.9;
        let span = 3.8;
        let (hem, crown) = if k == 0 { (0x4ADE80, 0x22D3EE) } else { (0xC084FC, 0xF472B6) };
        let hot = mix(hem, 0xFFFFFF, 0.55);
        // (angle, hem radius, height of the light, fade at the ends) at fraction u.
        let sample = |u: f32| {
            let a = start + span * u;
            let env = (u * PI).sin().max(0.).powf(0.6);
            let base = c + w * (1.3 + 0.35 * (a * 2.5 + t * 0.8 * dir + k as f32 * 1.7).sin());
            let shimmer = wave(a * 7. + t * 1.9 * dir) * 0.5 + wave(a * 2.3 - t * 0.7) * 0.5;
            (a, base, w * (1.6 + 1.6 * shimmer) * env, env)
        };
        let lean = 0.12 * dir;
        let mut i = 0;
        while i < N {
            let j = (i + 4).min(N);
            let (am, _, _, env) = sample((i + j) as f32 * 0.5 / N as f32);
            if (am.sin() > 0.25) == front && env > 0.02 {
                let thread: Vec<_> = (i..=j)
                    .map(|q| {
                        let (a, base, _, _) = sample(q as f32 / N as f32);
                        polar(c, c, a, base)
                    })
                    .collect();
                let mut body = thread.clone();
                body.extend((i..=j).rev().map(|q| {
                    let (a, base, len, _) = sample(q as f32 / N as f32);
                    polar(c, c, a + lean, base + len.max(0.3))
                }));
                p.poly(&body, grad(css_angle(am.cos(), am.sin()), hem, 0.4 * env, crown, 0.));
                p.line(&thread, (w * 0.55).max(1.), solid(hem, 0.35 * env));
                p.line(&thread, (w * 0.2).max(0.55), solid(hot, env));
            }
            i = j;
        }
        const RAYS: usize = 22;
        for f in 0..RAYS {
            let u = ((f as f32 + 0.5) / RAYS as f32 + t * 0.012 * dir).rem_euclid(1.);
            let (a, base, len, env) = sample(u);
            if (a.sin() > 0.25) != front || env < 0.05 {
                continue;
            }
            let pulse = wave(t * (1.1 + hash(f + k * RAYS, 10)) + f as f32 * 2.);
            let tip = polar(c, c, a + lean * 1.1, base + len * (0.75 + 0.45 * pulse));
            let color = if f % 3 == 0 { hot } else { hem };
            p.line(&[polar(c, c, a, base), tip], (w * 0.2).max(0.5), grad(css_angle(a.cos(), a.sin()), color, env * (0.45 + 0.55 * pulse), crown, 0.));
        }
    }
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let ring_r = c + w * 0.5;
    if !front {
        p.glow(c, c, c * 1.55, 0x064E3B, 0.55);
        for (i, color) in [0x10B981, 0x22D3EE, 0x8B5CF6].into_iter().enumerate() {
            let (x, y) = polar(c, c, t * 0.35 + i as f32 * TAU / 3., c * 0.85);
            p.glow(x, y, c * 1.1, color, 0.4);
        }
        for i in 0..9 {
            let (x, y) = polar(c, c, hash(i, 14) * TAU, c + w * (1.6 + hash(i, 15) * 2.6));
            let twinkle = wave(t * (1.2 + hash(i, 16) * 2.) + i as f32 * 1.9).powi(2);
            p.circle(x, y, (s * 0.01).max(0.45), solid(0xE0F2FE, 0.25 + twinkle * 0.6));
        }
        ribbons(p, c, w, t, false);
        // The ring: green and teal turning, with violet washing over.
        let loop_points = circle_points(c, c, ring_r, 60);
        let turn = (t * 30.).rem_euclid(360.);
        p.line(&loop_points, w, grad(turn, 0x34D399, 1., 0x0E7490, 1.));
        p.line(&loop_points, w, grad(turn + 150., 0xC084FC, 0.9, 0xC084FC, 0.));
        p.ring(c, c, c + w * 0.3, (w * 0.2).max(0.5), 0xF0FDFA, 0.38);
    } else {
        ribbons(p, c, w, t, true);
        // Ice crystals glinting near the rim.
        for i in 0..2 {
            let cyc = t * 0.5 + i as f32 * 0.5;
            let n = cyc.floor() as usize * 2 + i;
            let (x, y) = polar(c, c, hash(n, 6) * TAU, c + w * (2. + hash(n, 7) * 1.2));
            let k = (cyc.fract() * PI).sin().powi(2);
            p.glow(x, y, s * 0.1, 0x99F6E4, k * 0.5);
            p.sparkle(x, y, s * 0.065 * k, 0.3, solid(0xF0FDFA, k));
        }
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Stars, thinning out downwards.
    for i in 0..26 {
        let (x, y) = (w * hash(i, 1), h * hash(i, 2) * hash(i, 5).max(0.3));
        if y < p.inset(x, radius) + 1. {
            continue;
        }
        let twinkle = wave(t * (0.7 + hash(i, 3) * 2.) + i as f32 * 1.7).powi(3);
        p.circle(x, y, 0.45 + hash(i, 4) * 0.6, solid(0xE0F2FE, 0.1 + twinkle * 0.4));
    }
    // Two wide, faint curtains drifting across the middle of the card.
    let unit = h * 0.3;
    let back = Curtain { top: h * 0.1, unit, level: 0.75, amp: 0.12, reach: 0.7, hem: 0xA78BFA, crown: 0xF472B6, alpha: 0.12, speed: 0.15, phase: 2.2 };
    let front = Curtain { top: h * 0.18, unit, level: 0.95, amp: 0.15, reach: 0.85, hem: 0x34D399, crown: 0x22D3EE, alpha: 0.16, speed: 0.2, phase: 0.4 };
    p.glow_box(w * 0.78, h * 0.42, w * 0.25, h * 0.12, 0x10B981, 0.08 + 0.04 * wave(t * 0.4));
    back.paint(p, w * 0.5, w - radius, radius, t, 24, 4);
    front.paint(p, w * 0.38, w - radius, radius, t, 32, 8);
    front.paint_hem(p, w * 0.38, w - radius, t);
    // Snowy mountains low along the bottom edge.
    let width = (w * 0.22).max(8.);
    let ridge = move |x: f32| h * (1.01 - 0.11 * range(x + w * 0.3, width, 47).0);
    p.band(0., w, radius, ridge, move |_| h, grad(180., 0x1E3A5F, 0.5, 0x0B1A2E, 0.6));
    let snow = move |x: f32| {
        let (height, line, left) = range(x + w * 0.3, width, 47);
        let top = h * (1.01 - 0.11 * height);
        if height <= line || !left {
            return top;
        }
        (h * (1.01 - 0.11 * line)).max(top)
    };
    p.band(0., w, radius, ridge, snow, grad(180., 0xF8FAFC, 0.32, 0xA7F3D0, 0.18));
    // Snow and glittering ice drifting down.
    for i in 0..14 {
        let life = (t * (0.035 + hash(i, 20) * 0.04) + hash(i, 21)).rem_euclid(1.);
        let x = radius + (w - radius * 2.) * hash(i, 22) + (life * 6. + i as f32).sin() * 8.;
        p.circle(x, h * (0.02 + life * 0.9), 0.6 + hash(i, 23) * 0.7, solid(0xF0F9FF, fade(life) * 0.4));
    }
    for i in 0..3 {
        let cyc = t * 0.2 + i as f32 / 3.;
        let n = cyc.floor() as usize * 3 + i;
        let (x, y) = (w * (0.1 + hash(n, 24) * 0.8), h * (0.25 + hash(n, 25) * 0.55));
        let k = (cyc.fract() * PI).sin().powi(2);
        p.glow(x, y, 10., 0x99F6E4, k * 0.25);
        p.sparkle(x, y, 4. * k, 0.3, solid(0xF0FDFA, k * 0.6));
    }
}
