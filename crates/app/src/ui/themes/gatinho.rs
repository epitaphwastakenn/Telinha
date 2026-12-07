//! Gatinho: a little black cat under the moon. The nameplate is the cat sitting on a
//! rooftop ledge in front of a big moon, blinking and swishing its tail, with a ball of
//! yarn, paw prints and hearts; the avatar border gives the photo cat ears, a tail,
//! whiskers and two paws holding on; the card layer has paw prints walking by and hearts
//! floating up.

use crate::ui::art::{Pen, bezier, fade, grad, hash, solid, wave};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// 0 with the eyes open, up to 1 when shut: a quick blink every few seconds, now and
/// then a double one.
fn blink(t: f32, salt: f32) -> f32 {
    let c = (t * 0.26 + salt) % 1.;
    let one = |at: f32| if (at..at + 0.035).contains(&c) { ((c - at) / 0.035 * PI).sin() } else { 0. };
    one(0.) + if ((t * 0.26 + salt) as usize) % 3 == 1 { one(0.06) } else { 0. }
}

/// The cat's ear flick: a quick turn now and then.
fn flick(t: f32) -> f32 {
    let c = (t * 0.21 + 0.4) % 1.;
    if c < 0.05 { (c / 0.05 * PI).sin() } else { 0. }
}

/// A black cat sitting, seen from the front, `k` tall from its base at (x, base) to its
/// ear tips: moonlit rim, big green-gold eyes that blink, a pink nose, whiskers, a collar
/// with a bell, front paws and a swishing tail.
fn cat(p: &mut Pen, x: f32, base: f32, k: f32, t: f32) {
    let at = |u: f32, v: f32| (x + u * k, base + v * k);
    let fine = (k * 0.016).max(0.5);
    let rim = 0xF5D0FE;
    // The tail, behind the body, curling up and swishing.
    let swish = (t * 1.5).sin();
    let curl = (t * 0.9).sin();
    let tail = bezier(at(0.18, -0.06), at(0.56, -0.02), at(0.62 + swish * 0.05, -0.32), at(0.46 + swish * 0.14, -0.44 - curl * 0.05), 16);
    p.taper(&tail, k * 0.1, k * 0.065, grad(180., 0x2B1D45, 1., 0x150C24, 1.));
    let (tx, ty) = tail[16];
    p.circle(tx, ty, k * 0.033, solid(0x2B1D45, 1.));
    let tail_rim: Vec<_> = tail[6..].iter().map(|&(px, py)| (px - k * 0.02, py - k * 0.012)).collect();
    p.line(&tail_rim, fine, solid(rim, 0.4));
    // Body: a soft pear.
    let mut body = bezier(at(-0.27, 0.), at(-0.36, -0.2), at(-0.27, -0.44), at(-0.12, -0.53), 10);
    body.extend(bezier(at(0.12, -0.53), at(0.27, -0.44), at(0.36, -0.2), at(0.27, 0.), 10));
    p.poly(&body, grad(180., 0x34245A, 1., 0x130A22, 1.));
    let shade: Vec<_> = body[11..].iter().copied().chain([at(0.04, 0.), at(0.04, -0.53)]).collect();
    p.poly(&shade, solid(0x000000, 0.18));
    p.line(&body[1..10], fine, solid(rim, 0.45));
    // Ears, behind the head.
    let twitch = flick(t);
    let (hx, hy) = at(0., -0.63);
    for side in [-1f32, 1.] {
        let turn = if side > 0. { twitch * 0.06 } else { 0. };
        let tip = at(side * (0.21 + turn), -0.99 + turn * 0.5);
        let outer = at(side * 0.25, -0.66);
        let inner = at(side * 0.03, -0.8);
        let mut ear = bezier(outer, at(side * 0.25, -0.8), at(side * 0.22, -0.92), tip, 5);
        ear.extend(bezier(tip, at(side * 0.16, -0.92), at(side * 0.08, -0.84), inner, 5).into_iter().skip(1));
        ear.push((hx, hy));
        p.poly(&ear, grad(180., 0x3B2A62, 1., 0x1E1433, 1.));
        let mid = |a: (f32, f32), b: (f32, f32), f: f32| (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
        let heart = ((outer.0 + inner.0 + tip.0) / 3., (outer.1 + inner.1 + tip.1) / 3. + k * 0.02);
        let pink = [mid(heart, outer, 0.55), mid(heart, tip, 0.72), mid(heart, inner, 0.55), mid(heart, (hx, hy), 0.2)];
        p.poly(&pink, grad(180., 0xF9A8D4, 0.95, 0xDB2777, 0.8));
        p.line(&ear[1..6], fine, solid(rim, 0.6));
    }
    // Head, with chubby cheeks.
    let (rx, ry) = (k * 0.25, k * 0.2);
    let head: Vec<_> = (0..36)
        .map(|i| {
            let a = i as f32 / 36. * TAU;
            let cheek = 1. + 0.12 * a.sin().max(0.).powi(2);
            (hx + a.cos() * rx * cheek, hy + a.sin() * ry)
        })
        .collect();
    p.poly(&head, grad(180., 0x3B2A62, 1., 0x1A1030, 1.));
    let crown: Vec<_> = head[19..34].to_vec();
    p.line(&crown, fine * 1.2, solid(rim, 0.6));
    // Blush.
    for side in [-1f32, 1.] {
        let (bx, by) = at(side * 0.15, -0.565);
        p.glow_box(bx, by, k * 0.06, k * 0.035, 0xF472B6, 0.55);
    }
    // Eyes that look around and blink.
    let shut = blink(t, 0.);
    let open = 1. - shut;
    let look = (t * 0.45).sin() * 0.3 + (t * 1.1).sin() * 0.1;
    for side in [-1f32, 1.] {
        let (ex, ey) = at(side * 0.1, -0.645);
        let (erx, ery) = (k * 0.062, k * 0.07);
        if open > 0.3 {
            p.glow(ex, ey, k * 0.12, 0xD9F99D, 0.3);
            let eye = Pen::ellipse_points(ex, ey, erx, ery * open, 0., 0., TAU, 18);
            p.poly(&eye, grad(180., 0xFEF08A, 1., 0x84CC16, 1.));
            let pupil = Pen::ellipse_points(ex + look * erx * 0.45, ey, erx * 0.3, ery * 0.82 * open, 0., 0., TAU, 12);
            p.poly(&pupil, solid(0x120A1E, 1.));
            p.circle(ex - erx * 0.32 + look * erx * 0.2, ey - ery * 0.38 * open, erx * 0.3, solid(0xFFFFFF, 0.95));
            p.circle(ex + erx * 0.3, ey + ery * 0.35 * open, erx * 0.14, solid(0xFFFFFF, 0.6));
        } else {
            let lid = bezier((ex - erx, ey), (ex - erx * 0.5, ey + ery * 0.7), (ex + erx * 0.5, ey + ery * 0.7), (ex + erx, ey), 8);
            p.line(&lid, (k * 0.022).max(0.6), solid(0xFEF08A, 0.95));
        }
    }
    // Nose and mouth.
    let (nx, ny) = at(0., -0.585);
    let nose = k * 0.032;
    p.poly(&[(nx - nose, ny - nose * 0.55), (nx + nose, ny - nose * 0.55), (nx, ny + nose * 0.5)], solid(0xF9A8D4, 1.));
    if k >= 26. {
        p.line(&[at(-0.055, -0.55), at(-0.028, -0.535), at(0., -0.555), at(0.028, -0.535), at(0.055, -0.55)], fine * 0.9, solid(0xF5D0FE, 0.75));
    }
    // Whiskers.
    if k >= 18. {
        let twitch = (t * 2.1).sin() * 0.008;
        for side in [-1f32, 1.] {
            for j in 0..2 {
                let dy = j as f32 * 0.045;
                let whisker = bezier(at(side * 0.14, -0.575 + dy), at(side * 0.26, -0.59 + dy), at(side * 0.36, -0.6 + dy * 1.6), at(side * 0.45, -0.6 + dy * 2.4 + twitch), 6);
                p.line(&whisker, fine * 0.8, solid(0xF5D0FE, 0.6));
            }
        }
    }
    // A pink collar with a golden bell that catches the light.
    let collar = bezier(at(-0.16, -0.5), at(-0.08, -0.44), at(0.08, -0.44), at(0.16, -0.5), 10);
    p.line(&collar, k * 0.04, solid(0xEC4899, 1.));
    p.line(&collar[2..9], fine, solid(0xFBCFE8, 0.6));
    let (bx, by) = at(0., -0.425);
    let br = k * 0.042;
    p.glow(bx, by, br * 2.5, 0xFBBF24, 0.35);
    p.circle(bx, by, br, grad(160., 0xFEF3C7, 1., 0xD97706, 1.));
    p.line(&[(bx, by + br * 0.15), (bx, by + br * 0.8)], fine, solid(0x78350F, 0.8));
    p.circle(bx - br * 0.35, by - br * 0.35, br * 0.3, solid(0xFFFFFF, 0.9));
    let life = (t * 0.4) % 1.;
    let glint = (life * PI).sin().powi(4);
    p.sparkle(bx - br * 0.3, by - br * 0.4, k * 0.07 * glint, 0.4, solid(0xFFFFFF, glint));
    // Front paws.
    for side in [-1f32, 1.] {
        let (px, py) = at(side * 0.1, -0.035);
        p.rect(px - k * 0.075, py - k * 0.045, k * 0.15, k * 0.09, k * 0.045, grad(180., 0x4A3878, 1., 0x231637, 1.));
        if k >= 30. {
            for toe in [-0.025f32, 0.025] {
                p.line(&[(px + toe * k, py + k * 0.01), (px + toe * k, py + k * 0.04)], fine * 0.8, solid(0x0F0818, 0.7));
            }
        }
    }
}

/// Fluffy cloud centered at (x, y), `s` wide.
fn cloud(p: &mut Pen, x: f32, y: f32, s: f32, color: u32, alpha: f32) {
    if !(alpha > 0.01) {
        return;
    }
    p.rect(x - s * 0.5, y - s * 0.08, s, s * 0.22, s * 0.11, solid(color, alpha));
    p.circle(x - s * 0.18, y - s * 0.06, s * 0.17, solid(color, alpha));
    p.circle(x + s * 0.08, y - s * 0.13, s * 0.22, solid(color, alpha));
    p.circle(x + s * 0.3, y - s * 0.02, s * 0.13, solid(color, alpha));
}

/// A ball of pink yarn of radius `r`, wound strands turning with `roll`.
fn yarn(p: &mut Pen, x: f32, y: f32, r: f32, roll: f32) {
    p.circle(x, y, r, grad(150., 0xFBCFE8, 1., 0xDB2777, 1.));
    for k in 0..3 {
        let a = roll + k as f32 * PI / 3.;
        let strand = Pen::ellipse_points(x, y, r * 0.9, r * 0.42, a, 0., PI, 12);
        p.line(&strand, (r * 0.09).max(0.5), solid(0x9D174D, 0.45));
    }
    p.ring(x, y, r, (r * 0.08).max(0.5), 0x831843, 0.6);
    p.circle(x - r * 0.35, y - r * 0.38, r * 0.22, solid(0xFFFFFF, 0.5));
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Twilight in lilac and pink.
    p.rect(0., 0., w, h, r, grad(90., 0x2A1845, 0.08, 0x5B2A86, 0.82));
    p.rect(0., 0., w, h, r, grad(180., 0x1A0F33, 0.3, 0xF0ABFC, 0.16));
    // Stars and a twinkle or two.
    for i in 0..10 {
        let x = w * (0.4 + hash(i, 1) * 0.58);
        let y = h * (0.08 + hash(i, 2) * 0.6);
        let twinkle = wave(t * (1. + hash(i, 3) * 2.) + i as f32 * 1.7).powi(2);
        p.circle(x, y, 0.45 + hash(i, 4) * 0.6, solid(0xFDF4FF, (0.2 + twinkle * 0.6) * ((x / w - 0.38) / 0.1).clamp(0., 1.)));
    }
    let base = h * 0.9;
    let k = h * 0.8;
    let cx = w - r - h * 0.85;
    // A big moon behind the cat.
    let (mx, my, mr) = (cx + h * 0.1, h * 0.42, h * 0.37);
    p.glow(mx, my, mr * 3., 0xE879F9, 0.3);
    p.glow(mx, my, mr * 1.7, 0xFDF4FF, 0.35 + wave(t * 0.6) * 0.08);
    p.circle(mx, my, mr, grad(160., 0xFFF7FD, 1., 0xF5D0FE, 1.));
    p.circle(mx + mr * 0.42, my - mr * 0.3, mr * 0.16, solid(0xE9D5FF, 0.5));
    p.circle(mx - mr * 0.5, my + mr * 0.15, mr * 0.12, solid(0xE9D5FF, 0.45));
    p.circle(mx + mr * 0.5, my + mr * 0.4, mr * 0.1, solid(0xE9D5FF, 0.4));
    // Fluffy clouds drifting past the moon.
    for k in 0..2 {
        let lap = (t * 0.018 + k as f32 * 0.5) % 1.;
        let x = w * (1.05 - lap * 0.65);
        let y = h * (0.2 + k as f32 * 0.16);
        let s = h * (0.55 - k as f32 * 0.12);
        let alpha = 0.2 * ((lap / 0.15).min((1. - lap) / 0.15)).clamp(0., 1.) * ((x - s * 0.5 - w * 0.38) / (w * 0.1)).clamp(0., 1.);
        if x + s * 0.5 < w - r {
            cloud(p, x, y, s, 0xF5D0FE, alpha);
        }
    }
    // A shooting star now and then.
    let shot = (t * 0.13) % 1.;
    if shot < 0.12 {
        let k = shot / 0.12;
        let (hx, hy) = (w * (0.86 - k * 0.32), h * (0.1 + k * 0.32));
        let len = h * 0.9 * (k * 3.).min(1.);
        let (dx, dy) = (0.95, -0.32);
        let fadeout = 1. - k;
        p.poly(&[(hx - dy * 0.8, hy + dx * 0.8), (hx + dx * len, hy + dy * len), (hx + dy * 0.8, hy - dx * 0.8)], grad(70., 0xFFFFFF, fadeout, 0xF5D0FE, 0.));
        p.glow(hx, hy, h * 0.1, 0xFFFFFF, fadeout * 0.8);
    }
    // Paw prints walking in towards the cat.
    let step = (t * 1.2) % 8.;
    for i in 0..5 {
        let x = cx - h * (2.3 - i as f32 * 0.32);
        if x < w * 0.42 {
            continue;
        }
        let y = h * if i % 2 == 0 { 0.74 } else { 0.56 };
        let age = (step - i as f32).rem_euclid(8.);
        let alpha = if age < 5. { (1. - age / 5.) * 0.55 } else { 0. };
        p.paw(x, y, h * 0.2, FRAC_PI_2 + if i % 2 == 0 { 0.15 } else { -0.15 }, 0xFBCFE8, alpha);
    }
    // The ledge it sits on.
    p.strip(w * 0.36, w, base, h, r, grad(90., 0x1C0F30, 0., 0x1C0F30, 0.95));
    p.strip(w * 0.36, w, base - 0.5, base + 0.8, r, grad(90., 0xF5D0FE, 0., 0xF5D0FE, 0.55));
    // A ball of yarn rolling to and fro, its loose thread trailing off.
    let yr = k * 0.15;
    let roll = (t * 0.7).sin();
    let (yx, yy) = (cx - k * 0.8 + roll * k * 0.08, base - yr);
    let thread = bezier((yx - yr * 0.5, yy + yr * 0.85), (yx - yr * 2., base + 0.3), (yx - yr * 3., base - yr * 0.9), (yx - yr * 4.6, base - yr * 0.3), 12);
    p.line(&thread, (yr * 0.1).max(0.5), solid(0xF9A8D4, 0.85));
    yarn(p, yx, yy, yr, roll * k * 0.08 / yr.max(0.1));
    cat(p, cx, base, k, t);
    // Hearts floating up now and then.
    for i in 0..2 {
        let phase = t * 0.32 + i as f32 * 0.5;
        let life = phase % 1.;
        let n = phase as usize * 2 + i;
        let x = cx + (hash(n, 5) - 0.5) * k * 0.9 + (life * 5.).sin() * k * 0.05;
        let y = base - k * (0.75 + life * 0.5);
        let size = k * (0.16 + hash(n, 6) * 0.06) * (0.6 + life * 0.5);
        p.glow(x, y, size * 1.2, 0xF472B6, fade(life) * 0.35);
        p.heart(x, y, size, (life * 4. + i as f32).sin() * 0.25, grad(160., 0xFBCFE8, fade(life), 0xF472B6, fade(life)));
    }
    // A twinkle.
    let phase = t * 0.5;
    let life = phase % 1.;
    let (sx, sy) = (w * (0.45 + hash(phase as usize, 7) * 0.4), h * (0.15 + hash(phase as usize, 8) * 0.35));
    let glint = (life * PI).sin().powi(3);
    p.glow(sx, sy, h * 0.15, 0xF0ABFC, glint * 0.4);
    p.sparkle(sx, sy, h * 0.08 * glint, life, solid(0xFFFFFF, glint));
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    let w = (s * 0.07).max(1.6);
    let polar = |a: f32, rr: f32| (c + a.cos() * rr, c + a.sin() * rr);
    let fine = (s * 0.014).max(0.5);
    if !front {
        p.glow(c, c, c * 1.45, 0xE879F9, 0.38);
        // The tail, curling up the right side and swishing.
        let swish = (t * 1.5).sin();
        let tail = bezier(polar(1.05, c * 0.92), polar(0.55, c * 1.8), polar(-0.15 + swish * 0.1, c * 1.85), polar(-0.52 + swish * 0.16, c * (1.5 + swish * 0.05)), 16);
        p.taper(&tail, s * 0.12, s * 0.085, grad(180., 0xE9D5FF, 1., 0x8B5CF6, 1.));
        let (tx, ty) = tail[16];
        p.circle(tx, ty, s * 0.043, solid(0xF5F3FF, 1.));
        p.line(&tail[7..], fine, solid(0xFFFFFF, 0.45));
        // Two ears with pink insides and tufts of fur; one flicks now and then.
        let twitch = flick(t);
        for (side, mid) in [(-1f32, -2.2f32), (1., -0.94)] {
            let turn = if side > 0. { twitch * 0.16 } else { (t * 0.8).sin() * 0.02 };
            let tip = polar(mid + turn, c * 1.66);
            let (l, r) = (polar(mid - 0.4, c * 0.86), polar(mid + 0.4, c * 0.86));
            let bulge = |a: (f32, f32), b: (f32, f32), out: f32| {
                let (mx, my) = ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
                let (dx, dy) = (mx - c, my - c);
                let d = (dx * dx + dy * dy).sqrt().max(0.001);
                (mx + dx / d * out, my + dy / d * out)
            };
            let mut ear = bezier(l, bulge(l, tip, s * 0.04), tip, tip, 6);
            ear.extend(bezier(tip, tip, bulge(r, tip, s * 0.04), r, 6).into_iter().skip(1));
            p.poly(&ear, grad(180., 0xF5F3FF, 1., 0xA78BFA, 1.));
            let inner_tip = polar(mid + turn * 0.9, c * 1.5);
            let (il, ir) = (polar(mid - 0.25, c * 0.98), polar(mid + 0.25, c * 0.98));
            p.poly(&[il, inner_tip, ir], grad(180., 0xFBCFE8, 1., 0xF472B6, 1.));
            let mut edge = ear.clone();
            edge.push(ear[0]);
            p.line(&edge, fine, solid(0x7C3AED, 0.75));
            for j in 0..3 {
                let a = mid - 0.12 + j as f32 * 0.12;
                p.line(&[polar(a, c * 1.02), polar(a + turn * 0.5 + (j as f32 - 1.) * 0.06, c * 1.22)], fine * 0.8, solid(0xFFFFFF, 0.8));
            }
        }
        // The ring, a shine running around it.
        p.ring(c, c, c + w * 1.1, w * 1.05, 0xC4B5FD, 1.);
        p.ring(c, c, c + w * 0.5, (w * 0.3).max(0.5), 0xFBCFE8, 0.8);
        p.trail(c, c, c + w * 0.6, t * 1.1, 1.4, w * 0.5, 0xFFFFFF, 0.7);
    } else {
        // Whiskers out to the sides.
        let twitch = (t * 1.9).sin() * s * 0.012;
        for side in [-1f32, 1.] {
            for j in 0..3 {
                let y = c + s * (0.08 + j as f32 * 0.07);
                let x0 = c + side * c * 0.98;
                let fan = (j as f32 - 1.) * s * 0.05;
                let whisker = bezier((x0, y), (x0 + side * s * 0.1, y - s * 0.012), (x0 + side * s * 0.2, y + fan * 0.5), (x0 + side * s * 0.3, y + fan + twitch), 8);
                p.line(&whisker, (s * 0.016).max(0.6), solid(0xFFFFFF, 0.92));
            }
        }
        // Two paws holding on to the bottom of the ring, toe beans showing.
        let knead = (t * 2.2).sin();
        for (i, a) in [FRAC_PI_2 + 0.5, FRAC_PI_2 - 0.5].into_iter().enumerate() {
            let press = if i == 0 { knead.max(0.) } else { (-knead).max(0.) } * s * 0.012;
            let (x, y) = polar(a, c + w * 0.5);
            let (pw, ph) = (s * 0.19, s * 0.15);
            let y = y - press;
            p.rect(x - pw / 2., y - ph / 2., pw, ph, ph * 0.48, grad(180., 0xFFFFFF, 1., 0xE9D5FF, 1.));
            p.frame(x - pw / 2., y - ph / 2., pw, ph, ph * 0.48, fine, 0x8B5CF6, 0.7);
            p.paw(x, y + ph * 0.06, s * 0.13, 0., 0xF472B6, 0.95);
        }
        // A heart popping up by an ear now and then.
        let phase = t * 0.35;
        let life = phase % 1.;
        let side = if (phase as usize) % 2 == 0 { 1. } else { -1. };
        let (x, y) = polar(-FRAC_PI_2 + side * 1.05, c * 1.25);
        let rise = life * s * 0.25;
        let size = s * 0.13 * (0.6 + life * 0.5);
        let (hx, hy) = (x + side * life * s * 0.06, y - rise);
        p.glow(hx, hy, size * 1.1, 0xF472B6, fade(life) * 0.45);
        p.heart(hx, hy, size * 1.2, side * 0.25, solid(0xFFFFFF, fade(life)));
        p.heart(hx, hy, size, side * 0.25, grad(160., 0xFBCFE8, fade(life), 0xEC4899, fade(life)));
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    // Paw prints walking up the card and fading behind.
    let step = (t * 0.9) % 12.;
    for i in 0..9 {
        let f = i as f32 / 8.;
        let x = w * (0.12 + f * 0.76) + if i % 2 == 0 { -7. } else { 7. };
        let y = h * (0.94 - f * 0.18) - (f * PI).sin() * h * 0.06;
        if x < radius || x > w - radius {
            continue;
        }
        let age = (step - i as f32).rem_euclid(12.);
        let alpha = if age < 6. { (1. - age / 6.) * 0.2 } else { 0. };
        p.paw(x, y, 12., FRAC_PI_2 - 0.2 + if i % 2 == 0 { 0.12 } else { -0.12 }, 0xFBCFE8, alpha);
    }
    // Hearts floating up.
    for i in 0..8 {
        let life = (t * (0.05 + hash(i, 20) * 0.05) + hash(i, 21)) % 1.;
        let x = w * (0.05 + hash(i, 22) * 0.9) + (life * 5. + i as f32).sin() * 10.;
        let y = h * (1.05 - life * 1.1);
        let size = 8. + hash(i, 23) * 6.;
        p.heart(x, y, size, (life * 4. + i as f32).sin() * 0.3, solid(if i % 2 == 0 { 0xF9A8D4 } else { 0xF0ABFC }, fade(life) * 0.3));
    }
    // Twinkles.
    for i in 0..4 {
        let phase = t * 0.3 + i as f32 / 4.;
        let life = phase % 1.;
        let n = phase as usize * 4 + i;
        let (x, y) = (w * (0.08 + hash(n, 24) * 0.84), h * (0.3 + hash(n, 25) * 0.65));
        let glint = (life * PI).sin().powi(3);
        p.glow(x, y, 10., 0xF0ABFC, glint * 0.3);
        p.sparkle(x, y, 4. * glint, life, solid(0xFFFFFF, glint * 0.55));
    }
}
