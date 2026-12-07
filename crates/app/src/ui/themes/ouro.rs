//! Ouro: a jeweled crown sending out turning beams of light over gold; a laurel wreath
//! and the crown on the avatar; golden sparks rising through the card.

use crate::ui::art::{Pen, cycle, fade, grad, hash, polar, solid, wave};
use std::f32::consts::{FRAC_PI_2, PI};

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    p.rect(0., 0., w, h, r, grad(90., 0x1C1917, 0.12, 0x451A03, 0.9));
    p.rect(0., 0., w, h, r, grad(90., 0xD97706, 0., 0xF59E0B, 0.35));
    // The crown and the beams that come out of it, turning slowly with a shine running
    // around them.
    let bob = (t * 1.2).sin() * h * 0.03;
    let (kx, ky) = (w - r - h * 0.9, h * 0.8 + bob);
    let size = h * 0.62;
    let heart = (kx, ky - size * 0.42);
    p.glow(heart.0, heart.1, h * 1.2, 0xF59E0B, 0.35);
    p.beams(heart.0, heart.1, h * 1.15, 18, t, 0xFDE68A, 0.85);
    p.glow(heart.0, heart.1, h * 0.55, 0xFDE68A, 0.55 + wave(t * 1.5) * 0.15);
    // A shine sweeping across.
    let sweep = ((t * 0.3) % 1.7 - 0.35) * w;
    let skew = h * 0.5;
    p.poly(&[(sweep, 0.), (sweep + h * 0.35, 0.), (sweep + h * 0.35 - skew, h), (sweep - skew, h)], grad(90., 0xFFFBEB, 0., 0xFFFBEB, 0.28));
    p.crown(kx, ky, size, -0.08, grad(180., 0xFEF3C7, 1., 0xD97706, 1.), 0xF43F5E);
    // Glints on the crown's points.
    for k in 0..3 {
        let life = (t * 0.7 + k as f32 / 3.) % 1.;
        let tip = [(-0.5, -0.7), (0., -0.88), (0.5, -0.7)][k];
        let (x, y) = (kx + tip.0 * size, ky + tip.1 * size);
        let shine = (life * PI).sin().powi(3);
        p.sparkle(x, y, h * 0.12 * shine, life, solid(0xFFFFFF, shine));
    }
    p.sparkles(6, 0.42, f32::INFINITY, (0.15, 0.65), 60, t, 0xFFFBEB, 0xFBBF24);
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    let c = s / 2.;
    // Width of the main ring, which hugs the photo from the outside.
    let w = (s * 0.07).max(1.6);
    let ring_r = c + w * 0.5;
    if front {
        let bob = (t * 1.3).sin() * s * 0.015;
        let base = s * 0.08 + bob;
        let size = s * 0.46;
        // Beams fanning out from behind the crown.
        p.beams(c, base - size * 0.42, s * 0.42, 14, t, 0xFDE68A, 0.7);
        p.glow(c, base - s * 0.1, s * 0.3, 0xFBBF24, 0.55);
        p.crown(c, base, size, -0.1, grad(180., 0xFEF3C7, 1., 0xD97706, 1.), 0xF43F5E);
        let life = (t * 0.6) % 1.;
        let (x, y) = polar(c, c, -FRAC_PI_2 + 0.9 + life * 2.5, c + w * 0.5);
        let k = (life * PI).sin();
        p.glow(x, y, s * 0.09, 0xFFFBEB, k * 0.7);
        p.sparkle(x, y, s * 0.07 * k, 0., solid(0xFFFFFF, k));
    } else {
        p.glow(c, c, c * 1.45, 0xFBBF24, 0.4);
        p.conic_ring(c, c, ring_r, w * 1.05, |u| (cycle(&[0xFEF3C7, 0xF59E0B, 0xB45309, 0xFDE68A], u - t * 0.25), 1.));
        // Laurel wreath climbing both sides from the bottom.
        for side in [-1f32, 1.] {
            let stem: Vec<_> = (0..=20)
                .map(|i| polar(c, c, FRAC_PI_2 + side * (0.35 + i as f32 / 20. * 2.2), c + w * 1.7))
                .collect();
            p.line(&stem, (s * 0.018).max(0.6), solid(0xB45309, 1.));
            for k in 0..7 {
                let a = FRAC_PI_2 + side * (0.45 + k as f32 * 0.3);
                let along = a + side * FRAC_PI_2;
                let (x, y) = polar(c, c, a, c + w * 1.7);
                for out in [-1., 1.] {
                    let rot = along + out * 0.55 * side;
                    let len = s * (0.15 - k as f32 * 0.008);
                    p.leaf(x, y, len, len * 0.36, rot, grad(135., 0xFEF3C7, 1., 0xD97706, 1.));
                }
            }
        }
    }
}

pub fn ambience(p: &mut Pen, _radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    for i in 0..9 {
        let life = (t * (0.07 + hash(i, 23) * 0.06) + hash(i, 24)) % 1.;
        let x = w * (0.05 + hash(i, 25) * 0.9) + (life * 5. + i as f32).sin() * 8.;
        let y = h * (1.05 - life * 1.1);
        let alpha = fade(life);
        p.glow(x, y, 9., 0xFBBF24, alpha * 0.4);
        p.sparkle(x, y, 3. + hash(i, 26) * 3., life * 2., solid(0xFEF3C7, alpha * 0.7));
    }
}
