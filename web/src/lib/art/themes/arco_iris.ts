// Arco-íris: a glossy rainbow. The nameplate is a seven-band arc standing on two fluffy
// clouds, with a little golden star sliding over it and a light running along the bands;
// the avatar border is a wavy rainbow ribbon flowing around the photo with clouds
// resting on it; the card has a faint rainbow coming in from its right edge and pastel
// sparkles.

import { Pen, fade, grad, hash, polar, shows, smoothstep, solid, wave, mix, clamp, TAU, PI, FRAC_PI_2 } from '../pen';
import type { Paint, Pt } from '../pen';
import { hsvToRgb } from '../../theme';

/** Outermost band first. */
const BANDS: number[] = [0xef4444, 0xf97316, 0xfacc15, 0x22c55e, 0x0ea5e9, 0x6366f1, 0xa855f7];

/**
 * Puffs of a cloud (x, y, radius), in fractions of its width around the middle of its
 * flat base; back ones first.
 */
const PUFFS: [number, number, number][] = [
  [-0.12, -0.15, 0.22],
  [0.15, -0.19, 0.25],
  [-0.32, -0.05, 0.16],
  [0.35, -0.06, 0.15],
  [0.03, -0.04, 0.2],
];

/** Rust `f32 as usize`: truncates toward zero and saturates negatives to 0. */
const usize = (x: number) => Math.max(0, Math.trunc(x));
/** Rust `f32::fract`. */
const fract = (x: number) => x - Math.trunc(x);

/**
 * A fluffy cloud `s` wide whose flat base is centered at (x, y): a soft lavender
 * outline and shadow, puffs lit from the top and a shine on the biggest one.
 */
function cloud(p: Pen, x: number, y: number, s: number, alpha: number) {
  if (!(s >= 2) || !shows(alpha)) return;
  const edge = Math.max(s * 0.025, 0.6);
  const drop = s * 0.035;
  const base = (p: Pen, grow: number, dy: number, bg: Paint) => {
    p.rect(x - s * 0.46 - grow, y - s * 0.13 - grow + dy, s * 0.92 + grow * 2, s * 0.15 + grow * 2, s * 0.075 + grow, bg);
  };
  base(p, edge, drop, solid(0x6d28d9, alpha * 0.35));
  for (const [u, v, k] of PUFFS) {
    p.circle(x + u * s, y + v * s + drop, k * s + edge, solid(0x6d28d9, alpha * 0.35));
  }
  base(p, 0, 0, grad(180, 0xffffff, alpha, 0xddd6fe, alpha));
  for (const [u, v, k] of PUFFS) {
    p.circle(x + u * s, y + v * s, k * s, grad(180, 0xffffff, alpha, 0xe0e7ff, alpha));
  }
  p.glowBox(x + s * 0.08, y - s * 0.32, s * 0.16, s * 0.07, 0xffffff, alpha * 0.9);
}

/**
 * The seven bands between angles `from` and `to` around (cx, cy), the outer edge at
 * `outer`, each `band` thick, lighter towards the top.
 */
function arcBands(p: Pen, cx: number, cy: number, outer: number, band: number, from: number, to: number, alpha: number) {
  const steps = usize(clamp(Math.ceil((Math.abs(to - from) * outer) / 4), 8, 48));
  BANDS.forEach((color, i) => {
    const r0 = outer - i * band;
    const r1 = Math.max(r0 - band - 0.4, 0);
    const points: Pt[] = [];
    for (let k = 0; k <= steps; k++) {
      const a = from + ((to - from) * k) / steps;
      points.push([cx + r0 * Math.cos(a), cy + r0 * Math.sin(a)]);
    }
    for (let k = steps; k >= 0; k--) {
      const a = from + ((to - from) * k) / steps;
      points.push([cx + r1 * Math.cos(a), cy + r1 * Math.sin(a)]);
    }
    p.poly(points, grad(180, mix(color, 0xffffff, 0.42), alpha, mix(color, 0xffffff, 0.08), alpha));
  });
}

/** A light fading out both ways from angle `at` along a circle. */
function shine(p: Pen, cx: number, cy: number, r: number, at: number, len: number, width: number, alpha: number) {
  p.trail(cx, cy, r, at, len, width, 0xffffff, alpha);
  p.trail(cx, cy, r, at, -len, width, 0xffffff, alpha);
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const hue = (t * 24) % 360;
  // Twilight sky, deepening to the right, with a warm blush low down.
  p.rect(0, 0, w, h, r, grad(90, 0x1f1646, 0.1, 0x3b1d78, 0.82));
  p.rect(0, 0, w, h, r, grad(180, 0x0c4a6e, 0, 0xdb2777, 0.26));

  const outer = h * 0.98;
  const band = h * 0.062;
  const mid = outer - band * 3.5;
  const [cx, cy] = [w - r * 0.4 - h * 1.2, h * 1.16];
  p.glowBox(cx, cy - outer * 0.62, outer * 1.25, outer * 0.62, hsvToRgb(hue, 0.45, 1), 0.3);
  p.glowBox(cx, cy - outer * 0.75, outer * 0.8, outer * 0.35, 0xffffff, 0.12);

  // Tiny stars twinkling in the dusk.
  const from = w * 0.34;
  for (let i = 0; i < 12; i++) {
    const x = from + (w - from - r) * hash(i, 1);
    const y = h * (0.06 + hash(i, 2) * 0.55);
    const twinkle = wave(t * (1.2 + hash(i, 3) * 2) + i * 1.9) ** 2;
    const reveal = clamp((x - from) / Math.max(w * 0.15, 1), 0, 1);
    p.circle(x, y, 0.45 + hash(i, 4) * 0.6, solid(0xffffff, (0.15 + twinkle * 0.7) * reveal));
  }
  // Little clouds drifting far behind.
  for (let i = 0; i < 2; i++) {
    const lap = (t * 0.018 + hash(i, 5)) % 1;
    const x = from + (w - from + h) * lap - h * 0.5;
    const y = h * (0.3 + i * 0.22);
    const alpha = 0.16 * fade(lap) * clamp((x - from) / Math.max(h * 0.5, 1), 0, 1);
    const s = h * (0.38 - i * 0.08);
    p.rect(x - s * 0.5, y - s * 0.1, s, s * 0.2, s * 0.1, solid(0xe0e7ff, alpha));
    p.circle(x - s * 0.12, y - s * 0.1, s * 0.2, solid(0xe0e7ff, alpha));
    p.circle(x + s * 0.15, y - s * 0.06, s * 0.15, solid(0xe0e7ff, alpha));
  }

  // The rainbow: seven glossy bands, a bright rim, a darker inner edge and a shine on
  // its shoulder.
  arcBands(p, cx, cy, outer, band, PI, TAU, 0.95);
  const rim = Math.max(band * 0.22, 0.6);
  p.arc(cx, cy, outer - rim * 0.4, PI, TAU, rim, solid(0xffffff, 0.5));
  p.arc(cx, cy, outer - band * 7 + rim * 0.3, PI, TAU, rim, solid(0x4c1d95, 0.45));
  shine(p, cx, cy, outer - band * 1.2, PI * 1.3, 0.32, band * 0.7, 0.4);
  // A light running along the bands behind the star that slides over them.
  const period = 5.2;
  const ride = fract(t / period) / 0.55;
  if (ride < 1) {
    const ease = smoothstep(ride);
    const a = PI + 0.32 + ease * (PI - 0.64);
    const show = clamp(Math.min(ride / 0.12, (1 - ride) / 0.12), 0, 1);
    p.trail(cx, cy, mid, a, 0.55, band * 6.5, 0xffffff, 0.32 * show);
    const [gx, gy] = [cx + Math.cos(a) * mid, cy + Math.sin(a) * mid];
    p.glow(gx, gy, band * 4, 0xffffff, 0.35 * show);
    // The star, with sparkles dropping off behind it.
    const sr = h * 0.11;
    const [sx, sy] = [cx + Math.cos(a) * (outer + sr * 0.55), cy + Math.sin(a) * (outer + sr * 0.55)];
    for (let k = 1; k < 4; k++) {
      const back = a - k * 0.09;
      const fall = k * h * 0.035;
      const [x, y] = [cx + Math.cos(back) * (outer + sr * 0.3), cy + Math.sin(back) * (outer + sr * 0.3) + fall];
      const size = sr * (0.55 - k * 0.12);
      p.sparkle(x, y, size, t * 2 + k, solid(hsvToRgb(hue + k * 70, 0.35, 1), show * (1 - k * 0.25)));
    }
    p.glow(sx, sy, sr * 2.6, 0xfde68a, 0.55 * show);
    const spin = a + FRAC_PI_2;
    p.star(sx, sy, sr * 1.18, 0.5, 5, spin, solid(0xb45309, 0.9 * show));
    p.star(sx, sy, sr, 0.5, 5, spin, grad(180, 0xfef9c3, show, 0xf59e0b, show));
    p.circle(sx - sr * 0.22, sy - sr * 0.25, sr * 0.16, solid(0xffffff, 0.85 * show));
  }
  // Glints popping on the bands.
  for (let i = 0; i < 2; i++) {
    const cyc = t * 0.55 + i * 0.5;
    const life = fract(cyc);
    const n = usize(Math.floor(cyc)) * 2 + i;
    const a = PI + 0.35 + hash(n, 6) * (PI - 0.7);
    const rr = outer - band * (0.5 + hash(n, 7) * 6);
    const k = Math.sin(life * PI) ** 2;
    const [x, y] = [cx + Math.cos(a) * rr, cy + Math.sin(a) * rr];
    p.sparkle(x, y, band * 1.6 * k, 0, solid(0xffffff, k));
  }

  // Clouds at its feet, bobbing gently.
  const bob = (k: number) => Math.sin(t * 1.1 + k) * h * 0.015;
  cloud(p, cx - mid - h * 0.04, h * 0.95 + bob(0), h * 0.78, 1);
  cloud(p, cx + mid + h * 0.06, h * 0.92 + bob(2), h * 0.64, 1);

  // Pastel sparkles coming and going around it.
  for (let i = 0; i < 4; i++) {
    const cyc = t * (0.42 + hash(i, 8) * 0.2) + hash(i, 9) * 3;
    const phase = cyc % 2;
    if (phase >= 1) continue;
    const life = Math.sin(phase * PI);
    const n = usize(Math.floor(cyc)) * 4 + i;
    const x = w * (0.42 + hash(n, 10) * 0.54) - r * 0.5;
    const y = h * (0.12 + hash(n, 11) * 0.5);
    const color = hsvToRgb(hue + i * 90, 0.45, 1);
    const s = h * (0.07 + hash(i, 12) * 0.05) * life;
    p.glow(x, y, s * 2.6, color, life * 0.5);
    p.sparkle(x, y, s, phase * 0.5, solid(mix(color, 0xffffff, 0.6), life));
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const band = w * 0.27;
  const inner = c - w * 0.05;
  const outer = inner + band * 7;
  // The ribbon ripples more towards its outer edge.
  const flow = (a: number, k: number) => Math.sin(a * 5 - t * 1.7) * w * 0.3 * k + Math.sin(a * 3 + t * 1.1) * w * 0.12 * k;
  if (!front) {
    const hue = (t * 40) % 360;
    p.glow(c, c, c * 1.6, hsvToRgb(hue, 0.55, 1), 0.42);
    p.glow(c, c, c * 1.3, hsvToRgb(hue + 180, 0.4, 1), 0.2);
    const steps = usize(clamp(Math.ceil((TAU * outer) / 4), 24, 72));
    BANDS.forEach((color, i) => {
      const [k0, k1] = [(7 - i) / 7, (6 - i) / 7];
      const [r0, r1] = [inner + band * (7 - i), inner + band * (6 - i) - 0.35];
      const points: Pt[] = [];
      for (let j = 0; j <= steps; j++) {
        const a = (j / steps) * TAU;
        points.push(polar(c, c, a, r0 + flow(a, k0)));
      }
      for (let j = steps; j >= 0; j--) {
        const a = (j / steps) * TAU;
        points.push(polar(c, c, a, Math.max(r1 + flow(a, k1), 0)));
      }
      p.poly(points, grad(160, mix(color, 0xffffff, 0.42), 1, mix(color, 0xffffff, 0.05), 1));
      if (i === 0) {
        // A glossy rim along the outer edge.
        const rim = points.slice(0, steps + 1);
        p.line(rim, Math.max(w * 0.12, 0.5), solid(0xffffff, 0.45));
      }
    });
    // Gloss on the top left, a shade on the lower right, and a sheen flowing round.
    shine(p, c, c, inner + band * 5, PI * 1.22, 0.5, band * 2, 0.5);
    p.trail(c, c, inner + band * 3.5, PI * 0.25, 0.7, band * 6, 0x1e1b4b, 0.12);
    p.trail(c, c, inner + band * 3.5, PI * 0.25, -0.7, band * 6, 0x1e1b4b, 0.12);
    const head = t * 1.3;
    p.trail(c, c, inner + band * 3.5, head, 1.3, band * 5.5, 0xffffff, 0.3);
    p.ring(c, c, inner + 0.5, Math.max(w * 0.12, 0.5), 0x4c1d95, 0.55);
    // Tiny stars twinkling around it.
    for (let i = 0; i < 6; i++) {
      const a = hash(i, 20) * TAU + t * 0.08;
      const [x, y] = polar(c, c, a, outer + w * (0.9 + hash(i, 21) * 1.4));
      const twinkle = wave(t * (1.5 + hash(i, 22) * 2) + i * 1.3) ** 2;
      p.circle(x, y, Math.max(s * 0.012, 0.5) * (0.7 + hash(i, 23) * 0.6), solid(0xffffff, 0.25 + twinkle * 0.7));
    }
  } else {
    // Two clouds resting on the ribbon, bobbing.
    const bob = (k: number) => Math.sin(t * 1.2 + k) * s * 0.012;
    let [x, y] = polar(c, c, PI * 0.76, outer - w * 0.3);
    cloud(p, x - s * 0.02, y + s * 0.08 + bob(0), s * 0.46, 1);
    [x, y] = polar(c, c, -PI * 0.22, outer + w * 0.1);
    cloud(p, x + s * 0.02, y + s * 0.05 + bob(1.7), s * 0.34, 1);
    // A sparkle popping somewhere on the ribbon.
    const cyc = t * 0.7;
    const life = fract(cyc);
    const n = usize(Math.floor(cyc));
    const a = -FRAC_PI_2 + (hash(n, 24) - 0.5) * 2.6;
    [x, y] = polar(c, c, a, inner + band * (2 + hash(n, 25) * 4));
    const k = Math.sin(life * PI) ** 2;
    p.glow(x, y, s * 0.1, 0xffffff, k * 0.6);
    p.sparkle(x, y, s * 0.075 * k, 0, solid(0xffffff, k));
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const hue = (t * 18) % 360;
  for (let i = 0; i < 3; i++) {
    const a = t * (0.1 + i * 0.04) + i * 2.1;
    const color = hsvToRgb(hue + i * 120, 0.6, 1);
    p.glowBox(w * (0.5 + Math.cos(a) * 0.35), h * (0.5 + Math.sin(a) * 0.32), w * 0.32, h * 0.14, color, 0.13);
  }
  // A faint rainbow coming in from the right edge, beside the name, a light running
  // along it now and then and a cloud at its foot.
  const [ax, ay, ar] = [w * 0.98, h * 0.66, w * 0.3];
  const band = ar * 0.05;
  arcBands(p, ax, ay, ar, band, PI, PI * 1.56, 0.17);
  const lap = fract(t * 0.11);
  if (lap < 0.35) {
    const k = lap / 0.35;
    const show = clamp(Math.min(k / 0.2, (1 - k) / 0.2), 0, 1);
    p.trail(ax, ay, ar - band * 3.5, PI * 1.02 + k * PI * 0.5, 0.45, band * 6, 0xffffff, 0.16 * show);
  }
  // A misty cloud at its foot.
  const [fx, fy] = [ax - ar + band * 3.5, ay - band * 0.6 + Math.sin(t * 0.9) * 1.5];
  const mist: [number, number, number, number][] = [
    [-0.55, 0.12, 0.55, 0.32],
    [0.5, 0.08, 0.6, 0.32],
    [0, -0.22, 0.75, 0.42],
    [0, 0.2, 0.65, 0.3],
  ];
  for (const [u, v, k, a] of mist) {
    p.glowBox(fx + u * band * 4, fy + v * band * 4, band * 4 * k, band * 3 * k, 0xf5f3ff, a);
  }
  // Pastel sparkles rising slowly and tiny twinkles.
  for (let i = 0; i < 9; i++) {
    const life = (t * (0.05 + hash(i, 32) * 0.05) + hash(i, 33)) % 1;
    const x = w * (0.04 + hash(i, 34) * 0.92) + Math.sin(life * 5 + i) * 10;
    const y = h * (1.02 - life * 1.04);
    const alpha = fade(life) * clamp(Math.min(x, w - x) / Math.max(radius, 1), 0, 1);
    const color = hsvToRgb(hue + i * 40, 0.45, 1);
    p.glow(x, y, 8, color, alpha * 0.4);
    p.sparkle(x, y, 2.5 + hash(i, 35) * 2.5, life * 3, solid(mix(color, 0xffffff, 0.5), alpha * 0.7));
  }
  for (let i = 0; i < 16; i++) {
    const [x, y] = [radius + (w - radius * 2) * hash(i, 36), radius + (h - radius * 2) * hash(i, 37)];
    const twinkle = wave(t * (0.8 + hash(i, 38) * 2) + i * 1.7) ** 2;
    p.circle(x, y, 0.5 + hash(i, 39) * 0.6, solid(hsvToRgb(hue + i * 25, 0.25, 1), 0.08 + twinkle * 0.3));
  }
}
