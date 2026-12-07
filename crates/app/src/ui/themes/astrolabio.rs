//! Astrolábio: an arcane celestial astrolabe of counter-rotating golden degree rings,
//! glowing astral-cyan octagram chords, tilted 3D armillary orbits and living star-chart
//! constellations over midnight sapphire.

use crate::ui::art::{Pen, cycle, fade, grad, hash, polar, solid, wave};
use crate::ui::theme::mix;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const GOLD: u32 = 0xFDE68A;
const AMBER: u32 = 0xF59E0B;
const CYAN: u32 = 0x67E8F9;
const SKY: u32 = 0x38BDF8;
const VIOLET: u32 = 0xC084FC;
const IVORY: u32 = 0xFFFBEB;

/// Engraved degree ticks around radius `r`, every third tick longer and tipped with a
/// tiny golden bead when large enough.
#[allow(clippy::too_many_arguments)]
fn degree_ticks(p: &mut Pen, cx: f32, cy: f32, r: f32, count: usize, rot: f32, stroke: f32, alpha: f32) {
    if !(r >= 3. && stroke > 0. && alpha > 0.01) {
        return;
    }
    for i in 0..count {
        let major = i % 3 == 0;
        let a = rot + i as f32 / count as f32 * TAU;
        let len = r * if major { 0.13 } else { 0.065 };
        if len < 0.4 {
            continue;
        }
        let p0 = polar(cx, cy, a, r);
        let p1 = polar(cx, cy, a, r + len);
        let col = if major { GOLD } else { mix(GOLD, CYAN, 0.35) };
        p.line(&[p0, p1], stroke * if major { 1.15 } else { 0.75 }, solid(col, alpha * if major { 0.9 } else { 0.5 }));
        if major && r >= 12. {
            let tip = polar(cx, cy, a, r + len + stroke * 1.4);
            p.circle(tip.0, tip.1, (stroke * 1.15).max(0.55), solid(IVORY, alpha * 0.85));
        }
    }
}

/// Two interlocked squares forming an 8-point arcane octagram inside radius `r`, glowing
/// in astral cyan with golden vertex pins.
fn octagram(p: &mut Pen, cx: f32, cy: f32, r: f32, rot: f32, stroke: f32, alpha: f32) {
    if !(r >= 2.5 && stroke > 0. && alpha > 0.01) {
        return;
    }
    for sq in 0..2 {
        let base = rot + sq as f32 * (PI / 4.);
        let pts: Vec<_> = (0..=4)
            .map(|k| polar(cx, cy, base + k as f32 * FRAC_PI_2, r))
            .collect();
        p.neon(&[&pts], stroke, if sq == 0 { SKY } else { CYAN }, alpha * 0.78);
    }
    if r >= 6. {
        for k in 0..8 {
            let (vx, vy) = polar(cx, cy, rot + k as f32 * (PI / 4.), r);
            p.circle(vx, vy, (stroke * 1.35).max(0.6), solid(GOLD, alpha * 0.95));
        }
    }
}

/// Complete astrolabe mechanism centered at `(cx, cy)` with outer radius `r`.
fn astrolabe_seal(p: &mut Pen, cx: f32, cy: f32, r: f32, t: f32, alpha: f32) {
    if !(r >= 3. && alpha > 0.01) {
        return;
    }
    let pulse = wave(t * 1.2);
    let thin = (r * 0.038).max(0.55);

    // Ambient celestial aura
    p.glow(cx, cy, r * 2.1, SKY, alpha * (0.28 + pulse * 0.08));
    p.glow(cx, cy, r * 1.35, AMBER, alpha * (0.24 + pulse * 0.08));

    // Outer segmented arcs turning clockwise
    for k in 0..4 {
        let a0 = t * 0.16 + k as f32 * FRAC_PI_2 + 0.16;
        p.arc(cx, cy, r * 1.18, a0, a0 + 1.05, thin * 0.95, solid(GOLD, alpha * 0.68));
    }

    // Main brass rim + counter-rotating degree ticks
    p.ring(cx, cy, r, thin * 1.35, GOLD, alpha * 0.92);
    p.ring(cx, cy, r * 0.84, thin * 0.75, CYAN, alpha * 0.48);
    degree_ticks(p, cx, cy, r, 24, -t * 0.11, thin * 0.85, alpha * 0.85);

    // Glowing inscribed octagram
    octagram(p, cx, cy, r * 0.78, t * 0.14, thin * 0.85, alpha);

    // Inner eccentric ecliptic circle (signature feature of real astrolabes!)
    let ecl_a = -t * 0.24;
    let (ex, ey) = polar(cx, cy, ecl_a, r * 0.16);
    p.ring(ex, ey, r * 0.46, thin * 0.9, GOLD, alpha * 0.75);

    // Sweeping golden alidade pointer rule across the center
    let rule_a = t * 0.29 + 0.6;
    let (dx, dy) = (rule_a.cos(), rule_a.sin());
    let (nx, ny) = (-dy, dx);
    let rw = (thin * 1.45).max(0.7);
    let reach = r * 0.94;
    p.poly(
        &[
            (cx - dx * reach, cy - dy * reach),
            (cx + nx * rw, cy + ny * rw),
            (cx + dx * reach, cy + dy * reach),
            (cx - nx * rw, cy - ny * rw),
        ],
        grad(90., IVORY, alpha * 0.95, AMBER, alpha * 0.85),
    );

    // Radiant astral core
    p.glow(cx, cy, r * 0.42, IVORY, alpha * 0.75);
    p.sparkle(cx, cy, (r * 0.28 * (0.85 + 0.2 * pulse)).max(0.5), t * 0.2, solid(IVORY, alpha));
    p.circle(cx, cy, (r * 0.08).max(0.45), solid(0xFFFFFF, alpha));
}

/// Faceted diamond rune gem at `(x, y)` aligned along angle `a`.
fn cardinal_gem(p: &mut Pen, x: f32, y: f32, r: f32, a: f32, color: u32, alpha: f32) {
    if !(r >= 0.6 && alpha > 0.01) {
        return;
    }
    let (s, c) = a.sin_cos();
    let at = |u: f32, v: f32| (x + u * c - v * s, y + u * s + v * c);
    p.glow(x, y, r * 2.2, color, alpha * 0.55);
    p.poly(
        &[at(r * 1.25, 0.), at(0., r * 0.72), at(-r * 0.95, 0.), at(0., -r * 0.72)],
        grad(135., IVORY, alpha, color, alpha * 0.95),
    );
    p.poly(
        &[at(r * 1.25, 0.), at(0., r * 0.72), at(0., 0.)],
        solid(0xFFFFFF, alpha * 0.35),
    );
}

pub fn nameplate(p: &mut Pen, r: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    if !(w >= 4. && h >= 4.) {
        return;
    }
    // Deep sapphire-indigo velvet backdrop warming toward the astrolabe on the right.
    // Darkest channels stay >= 0x13 to prevent GPU gradient compositing seams over blurred windows.
    p.plate(r, grad(90., 0x151D42, 0.22, 0x1B143A, 0.96));
    let cx = w - r * 0.35 - h * 1.18;
    let cy = h * 0.5;
    let sr = h * 0.31;

    let aura_x = (cx - h * 2.2).max(0.);
    if w > aura_x + 1. {
        p.rect(aura_x, 0., w - aura_x, h, r, grad(90., 0x1E3A8A, 0., 0x311042, 0.42));
    }

    // Living star-chart constellation lines across the middle-right
    let nodes: [(f32, f32); 6] = [
        (0.36, 0.28),
        (0.45, 0.68),
        (0.54, 0.34),
        (0.63, 0.74),
        (0.69, 0.24),
        (0.76, 0.58),
    ];
    let screen_nodes: Vec<(f32, f32)> = nodes
        .iter()
        .map(|&(fx, fy)| {
            let drift = (t * 0.45 + fx * 9.).sin() * h * 0.025;
            (w * fx, (h * fy + drift).clamp(2., (h - 2.).max(2.)))
        })
        .collect();
    for (i, pair) in [(0, 1), (1, 2), (2, 3), (2, 4), (4, 5), (3, 5)].into_iter().enumerate() {
        let (a, b) = (screen_nodes[pair.0], screen_nodes[pair.1]);
        let shimmer = 0.14 + 0.22 * wave(t * 1.1 - i as f32 * 0.8).powi(2);
        p.line(&[a, b], (h * 0.014).max(0.55), solid(CYAN, shimmer));
    }
    for (i, &(nx, ny)) in screen_nodes.iter().enumerate() {
        let inset = p.inset(nx, r);
        if ny <= inset + 1. || ny >= h - inset - 1. {
            continue;
        }
        let tw = wave(t * (1.3 + i as f32 * 0.25) + i as f32 * 1.7).powi(2);
        let col = if i % 2 == 0 { GOLD } else { CYAN };
        p.glow(nx, ny, h * 0.09, col, 0.22 + tw * 0.3);
        p.circle(nx, ny, (h * 0.022).max(0.7) * (0.8 + tw * 0.4), solid(IVORY, 0.55 + tw * 0.45));
    }

    // Far halves of two tilted 3D armillary orbits behind the astrolabe
    let orbits = [(0.42f32, 0.85f32, CYAN), (-0.38, -0.65, GOLD)];
    if sr >= 4. {
        for (tilt, _, col) in orbits {
            let path = Pen::ellipse_points(cx, cy, sr * 1.75, sr * 0.52, tilt, PI, TAU, 24);
            p.line(&path, (h * 0.016).max(0.6), solid(col, 0.28));
        }
    }

    // Main rotating astrolabe seal
    astrolabe_seal(p, cx, cy, sr, t, 0.95);

    // Near halves of the 3D armillary orbits + orbiting celestial pearls
    if sr >= 4. {
        for (tilt, speed, col) in orbits {
            let (rx, ry) = (sr * 1.75, sr * 0.52);
            let path = Pen::ellipse_points(cx, cy, rx, ry, tilt, 0., PI, 24);
            p.line(&path, (h * 0.018).max(0.65), solid(col, 0.55));
            let a = (t * speed).rem_euclid(TAU);
            let (px_o, py_o) = Pen::ellipse_point(cx, cy, rx, ry, tilt, a);
            let inset = p.inset(px_o, r);
            if py_o > inset + 1. && py_o < h - inset - 1. {
                let pr = (h * 0.036).max(0.9);
                p.glow(px_o, py_o, pr * 2.8, col, 0.75);
                p.circle(px_o, py_o, pr, solid(IVORY, 0.95));
            }
        }
    }

    // Subtle drifting astral sparks
    for i in 0..9 {
        let life = (t * (0.18 + hash(i, 41) * 0.12) + hash(i, 42)) % 1.;
        let x = w * (0.32 + hash(i, 43) * 0.64);
        let y = h * (0.88 - life * 0.76);
        let inset = p.inset(x, r);
        if y <= inset + 1. || y >= h - inset - 1. {
            continue;
        }
        let a = fade(life) * 0.75;
        let col = if i % 3 == 0 { VIOLET } else if i % 2 == 0 { GOLD } else { CYAN };
        p.glow(x, y, h * 0.07, col, a * 0.5);
        p.circle(x, y, (h * 0.013).max(0.5), solid(IVORY, a));
    }
}

pub fn decoration(p: &mut Pen, front: bool, s: f32, t: f32) {
    if !(s >= 4.) {
        return;
    }
    let c = s / 2.;
    let w = (s * 0.068).max(1.5);
    let ring_r = c + w * 0.55;
    let orbits = [(0.48f32, 0.95f32, CYAN), (-0.48, -0.75, GOLD)];

    if !front {
        let pulse = wave(t * 1.15);
        p.glow(c, c, c * 1.55, SKY, 0.3 + pulse * 0.08);
        p.glow(c, c, c * 1.32, AMBER, 0.25 + pulse * 0.07);

        // Counter-rotating outer degree ticks & arcane broken arcs
        let outer = ring_r + w * 1.25;
        degree_ticks(p, c, c, outer, 18, -t * 0.14, (s * 0.014).max(0.55), 0.85);
        for k in 0..4 {
            let a0 = t * 0.22 + k as f32 * FRAC_PI_2 + 0.22;
            p.arc(c, c, outer + w * 0.95, a0, a0 + 0.95, (s * 0.015).max(0.6), solid(CYAN, 0.65));
        }

        // Main celestial brass-and-cyan conic bezel
        p.conic_ring(c, c, ring_r, w * 0.95, |u| {
            (cycle(&[GOLD, SKY, IVORY, VIOLET, GOLD, CYAN], u + t * 0.12), 0.96)
        });
        p.ring(c, c, c + (w * 0.18).max(0.5), (w * 0.24).max(0.55), IVORY, 0.75);

        // Far half of the 3D armillary rings + back-half orbiting comets
        for (tilt, speed, col) in orbits {
            let (rx, ry) = (c * 1.4, c * 0.44);
            let back_arc = Pen::ellipse_points(c, c, rx, ry, tilt, PI, TAU, 26);
            p.line(&back_arc, (s * 0.015).max(0.6), solid(col, 0.36));
            let a = (t * speed).rem_euclid(TAU);
            if a >= PI {
                let tail = Pen::ellipse_points(c, c, rx, ry, tilt, a - 0.75 * speed.signum(), a, 10);
                p.line(&tail, (s * 0.026).max(0.75), grad(90., col, 0., col, 0.55));
                let (ox, oy) = Pen::ellipse_point(c, c, rx, ry, tilt, a);
                let pr = (s * 0.048).max(0.8);
                p.glow(ox, oy, pr * 2.2, col, 0.7);
                p.circle(ox, oy, pr, solid(IVORY, 0.95));
            }
        }
    } else {
        // Near half of the 3D armillary rings sweeping over the avatar + front comets
        for (tilt, speed, col) in orbits {
            let (rx, ry) = (c * 1.4, c * 0.44);
            let front_arc = Pen::ellipse_points(c, c, rx, ry, tilt, 0., PI, 26);
            p.line(&front_arc, (s * 0.017).max(0.65), solid(col, 0.62));
            let a = (t * speed).rem_euclid(TAU);
            if a < PI {
                let tail = Pen::ellipse_points(c, c, rx, ry, tilt, a - 0.85 * speed.signum(), a, 12);
                p.line(&tail, (s * 0.03).max(0.8), grad(90., col, 0., col, 0.72));
                let (ox, oy) = Pen::ellipse_point(c, c, rx, ry, tilt, a);
                let pr = (s * 0.056).max(0.9);
                p.glow(ox, oy, pr * 2.5, col, 0.85);
                p.circle(ox, oy, pr, grad(145., 0xFFFFFF, 1., col, 1.));
            }
        }

        // Four diagonal compass gems framing the avatar with alternating glints
        for k in 0..4 {
            let a = PI / 4. + k as f32 * FRAC_PI_2 + (t * 0.35).sin() * 0.04;
            let (gx, gy) = polar(c, c, a, ring_r + w * 0.35);
            let col = if k % 2 == 0 { GOLD } else { CYAN };
            cardinal_gem(p, gx, gy, (s * 0.055).max(0.75), a, col, 0.95);
            let glint = wave(t * 1.8 + k as f32 * 1.6).powi(4);
            if glint > 0.15 {
                p.sparkle(gx, gy, (s * 0.075 * glint).max(0.4), t * 0.4, solid(0xFFFFFF, glint));
            }
        }
    }
}

pub fn ambience(p: &mut Pen, radius: f32, t: f32) {
    let (w, h) = (p.w, p.h);
    if !(w >= 8. && h >= 8.) {
        return;
    }

    // Subtle upper constellation web
    let chart: [(f32, f32); 5] = [(0.16, 0.18), (0.34, 0.12), (0.52, 0.24), (0.74, 0.15), (0.64, 0.34)];
    let pts: Vec<(f32, f32)> = chart.iter().map(|&(u, v)| (w * u, h * v)).collect();
    for (i, &(a_i, b_i)) in [(0, 1), (1, 2), (2, 3), (2, 4), (3, 4)].iter().enumerate() {
        let pulse = 0.06 + 0.1 * wave(t * 0.8 + i as f32 * 1.1).powi(2);
        p.line(&[pts[a_i], pts[b_i]], 0.8, solid(CYAN, pulse));
    }
    for (i, &(x, y)) in pts.iter().enumerate() {
        let inset = p.inset(x, radius);
        if y <= inset + 1. || y >= h - inset - 1. {
            continue;
        }
        let tw = wave(t * (1.0 + i as f32 * 0.3) + i as f32 * 2.1).powi(2);
        p.glow(x, y, 6., if i % 2 == 0 { GOLD } else { SKY }, 0.12 + tw * 0.18);
        p.circle(x, y, 0.9 + tw * 0.5, solid(IVORY, 0.25 + tw * 0.45));
    }

    // Giant delicate partial astrolabe dial anchored past the lower-right corner
    let dial_r = (w.min(h) * 0.44).max(6.);
    let (cx, cy) = (w * 0.92, h * 0.88);
    p.glow_box(cx - dial_r * 0.35, cy - dial_r * 0.35, dial_r * 0.9, dial_r * 0.7, SKY, 0.12);
    p.glow_box(cx - dial_r * 0.2, cy - dial_r * 0.2, dial_r * 0.6, dial_r * 0.5, AMBER, 0.1);

    // Concentric astrolabe arcs inside the card's lower-right quadrant
    p.arc(cx, cy, dial_r, PI * 0.96, PI * 1.54, 1.1, solid(GOLD, 0.22));
    p.arc(cx, cy, dial_r * 0.82, PI * 0.98, PI * 1.52, 0.8, solid(CYAN, 0.18));
    p.arc(cx, cy, dial_r * 0.58, PI * 0.98, PI * 1.52, 0.9, solid(VIOLET, 0.16));

    // Slowly rotating degree ticks clipped cleanly inside rounded card bounds
    for i in 0..16 {
        let a = PI * 0.95 + (i as f32 / 16. * PI * 0.62 + t * 0.03).rem_euclid(PI * 0.62);
        let major = i % 3 == 0;
        let len = dial_r * if major { 0.09 } else { 0.045 };
        let p0 = polar(cx, cy, a, dial_r);
        let p1 = polar(cx, cy, a, dial_r + len);
        let inset0 = p.inset(p0.0, radius);
        let inset1 = p.inset(p1.0, radius);
        if p0.0 > radius && p0.0 < w - radius && p1.0 > radius && p1.0 < w - radius
            && p0.1 > inset0 + 1. && p0.1 < h - inset0 - 1.
            && p1.1 > inset1 + 1. && p1.1 < h - inset1 - 1.
        {
            p.line(&[p0, p1], if major { 1.1 } else { 0.75 }, solid(GOLD, if major { 0.28 } else { 0.15 }));
        }
    }

    // Drifting golden and cyan arcane dust motes
    for i in 0..14 {
        let u = (hash(i, 61) + t * (0.005 + hash(i, 62) * 0.005)).rem_euclid(1.);
        let x = radius + (w - radius * 2.).max(0.) * hash(i, 63);
        let y = h * (0.92 - u * 0.82);
        let inset = p.inset(x, radius);
        if x <= inset + 1. || x >= w - inset - 1. || y <= inset + 1. || y >= h - inset - 1. {
            continue;
        }
        let edge = (u / 0.14).min((1. - u) / 0.14).clamp(0., 1.);
        let a = (0.12 + 0.22 * wave(t * 1.2 + i as f32 * 1.9)) * edge;
        let col = if i % 2 == 0 { GOLD } else { CYAN };
        p.glow(x, y, 5.5, col, a * 0.45);
        p.circle(x, y, 0.8, solid(IVORY, a * 1.3));
    }
}
