// Brasas: a campfire at night. The nameplate is a crackling fire on crossed logs ringed
// by stones, throwing embers and heat haze into the dark; the avatar border is a ring of
// living flames fed by two logs; the card layer is a low fire glowing along its bottom
// with embers drifting up.

import { Pen, cssAngle, fade, grad, hash, mix, solid, wave, clamp, TAU, PI, FRAC_PI_2 } from '../pen';
import type { Paint, Pt } from '../pen';

/** `x as usize`: truncates toward zero and saturates negatives to 0. */
const usize = (x: number) => Math.max(0, Math.trunc(x));

/** Fire flicker: an irregular 0..1 that never sits still. */
function flicker(t: number, salt: number): number {
  return wave(t * 7.3 + salt) * 0.45 + wave(t * 12.9 + salt * 2.3) * 0.3 + wave(t * 2.7 + salt * 0.7) * 0.25;
}

/** Now and then the fire flares up for a moment (0 most of the time, up to 1). */
function flare(t: number): number {
  const c = (t * 0.16) % 1;
  return Math.exp(-((c - 0.5) ** 2) / 0.0035);
}

type Tongue = [number, number, number];

// (x offset, lean, length) per tongue, in fractions of `s`.
const OUTER: Tongue[] = [[-0.32, -0.5, 0.46], [-0.2, -0.24, 0.72], [-0.06, -0.06, 0.94], [0.07, 0.08, 1], [0.2, 0.26, 0.7], [0.32, 0.5, 0.44]];
const MIDDLE: Tongue[] = [[-0.22, -0.32, 0.54], [-0.1, -0.12, 0.78], [0.02, 0.02, 0.86], [0.13, 0.16, 0.72], [0.24, 0.34, 0.5]];
const INNER: Tongue[] = [[-0.13, -0.18, 0.5], [-0.03, -0.04, 0.66], [0.07, 0.08, 0.6], [0.15, 0.2, 0.42]];
const CORE: Tongue[] = [[-0.06, -0.08, 0.34], [0.02, 0.02, 0.42], [0.08, 0.1, 0.3]];

/**
 * Layered fire `s` tall rising from (cx, base): dark red outer tongues, then orange,
 * amber and a pale hot core, every tongue swaying and flickering on its own.
 */
function fire(p: Pen, cx: number, base: number, s: number, t: number, boost: number): void {
  const layers: [Tongue[], number, number, number, number][] = [
    [OUTER, 0.3, 0xb91c1c, 0xf97316, 0.25],
    [MIDDLE, 0.26, 0xea580c, 0xfbbf24, 0.35],
    [INNER, 0.2, 0xfbbf24, 0xfef08a, 0.45],
    [CORE, 0.13, 0xffffff, 0xfef9c3, 0.55],
  ];
  layers.forEach(([tongues, width, from, to, tip], k) => {
    tongues.forEach(([dx, lean, len], i) => {
      const salt = i * 1.9 + k * 3.1;
      const f = flicker(t, salt);
      const sway = Math.sin(t * 2.4 + salt) * 0.15 + Math.sin(t * 5.3 + salt * 1.3) * 0.05 + lean;
      const norm = Math.sqrt(1 + sway * sway);
      const length = s * len * (0.78 + f * 0.32) * (1 + boost * 0.25);
      const wide = s * width * (0.9 + f * 0.15);
      p.flame(cx + dx * s, base, sway / norm, -1 / norm, length, wide, grad(0, from, 1, to, tip));
    });
  });
  // Wisps of flame breaking off the top and vanishing.
  for (let k = 0; k < 3; k++) {
    const phase = t * 1.25 + k / 3;
    const life = phase % 1;
    const n = usize(phase) * 3 + k;
    const x = cx + (hash(n, 3) - 0.5) * s * 0.36 + Math.sin(life * 4 + k) * s * 0.04;
    const y = base - s * (0.5 + life * 0.55);
    const size = s * 0.2 * (1 - life);
    p.flame(x, y + size * 0.4, 0, -1, size, size * 0.5, grad(0, 0xf97316, fade(life) * 0.9, 0xfde047, 0));
  }
}

/**
 * A log from `a` to `b`, `thick` across, lit from above by the fire, with its cut end
 * (showing the rings) at `a` and embers glowing in its cracks.
 */
function log(p: Pen, a: Pt, b: Pt, thick: number, lit: number): void {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const len = Math.sqrt(dx * dx + dy * dy);
  if (!(len > 1 && thick > 0.5)) return;
  const [ux, uy] = [dx / len, dy / len];
  // The side facing up.
  const [nx, ny] = ux > 0 ? [uy, -ux] : [-uy, ux];
  const half = thick / 2;
  const at = (u: number, v: number): Pt => [a[0] + ux * u + nx * v, a[1] + uy * u + ny * v];
  const body: Pt[] = [at(0, half), at(len, half)];
  for (let i = 1; i < 6; i++) {
    const k = (i / 6) * PI;
    body.push(at(len + Math.sin(k) * half * 0.45, half * Math.cos(k)));
  }
  body.push(at(len, -half));
  body.push(at(0, -half));
  p.poly(body, grad(cssAngle(-nx, -ny), 0xa0603a, 1, 0x2a160c, 1));
  const fine = Math.max(thick * 0.07, 0.45);
  // Bark.
  p.line([at(len * 0.18, half * 0.3), at(len * 0.62, half * 0.22)], fine, solid(0x2a140a, 0.75));
  p.line([at(len * 0.36, -half * 0.35), at(len * 0.9, -half * 0.28)], fine, solid(0x2a140a, 0.75));
  // Firelight along the top.
  p.line([at(len * 0.1, half * 0.7), at(len * 0.97, half * 0.62)], thick * 0.16, solid(0xfdba74, 0.4 + lit * 0.4));
  // An ember crack.
  const [gx, gy] = at(len * 0.66, -half * 0.05);
  p.glow(gx, gy, thick * 1.1, 0xf97316, 0.3 + lit * 0.4);
  p.line([at(len * 0.58, half * 0.15), at(len * 0.65, -half * 0.25), at(len * 0.73, half * 0.05)], fine * 1.5, solid(0xfde68a, 0.55 + lit * 0.45));
  const rim: Pt[] = [...body, body[0]];
  p.line(rim, fine, solid(0x1a0904, 0.9));
  // The cut end, turned towards us, its rings showing.
  const tilt = Math.atan2(uy, ux);
  const cap = Pen.ellipsePoints(a[0], a[1], half * 0.55, half * 1.02, tilt, 0, TAU, 18);
  p.poly(cap, grad(cssAngle(-nx, -ny), 0xfcd9a6, 1, 0xb9783f, 1));
  const ring = Pen.ellipsePoints(a[0], a[1], half * 0.32, half * 0.6, tilt, 0, TAU, 14);
  p.line(ring, fine * 0.9, solid(0x9a5b2a, 0.75));
  p.circle(a[0], a[1], Math.max(half * 0.14, 0.4), solid(0x7c4a1e, 0.8));
  const edge: Pt[] = [...cap, cap[0]];
  p.line(edge, fine, solid(0x4a2412, 0.95));
}

/** A rounded stone, its top warmed by the fire. */
function stone(p: Pen, x: number, y: number, rx: number, ry: number, lit: number): void {
  p.rect(x - rx, y - ry, rx * 2, ry * 2, ry, grad(180, mix(0x78716c, 0xfb923c, 0.25 + lit * 0.2), 1, 0x1c1917, 1));
  p.rect(x - rx * 0.55, y - ry * 0.85, rx * 1.1, ry * 0.45, ry * 0.22, solid(0xfed7aa, 0.12 + lit * 0.12));
}

/** An ember: a hot core in a soft glow, cooling from yellow to red as it rises. */
function ember(p: Pen, x: number, y: number, size: number, life: number, alpha: number): void {
  const a = fade(life) * alpha;
  if (a <= 0.01) return;
  p.glow(x, y, size * 4.5, 0xf97316, a * 0.5);
  p.circle(x, y, size, solid(mix(0xfef08a, 0xf97316, life), a));
}

/**
 * A pine standing in the dark at (x, base), `tall` high, its side facing the fire
 * (`toward` -1 left, 1 right) catching the light.
 */
function pine(p: Pen, x: number, base: number, tall: number, toward: number, lit: number): void {
  const ink: Paint = solid(0x14060a, 0.96);
  p.rect(x - tall * 0.025, base - tall * 0.16, tall * 0.05, tall * 0.18, 0, ink);
  for (let k = 0; k < 4; k++) {
    const f = k / 4;
    const y = base - tall * (0.1 + f * 0.6);
    const half = tall * 0.24 * (1 - f * 0.62);
    const top = y - tall * 0.34;
    p.poly([[x - half, y], [x - half * 0.25, y - tall * 0.04], [x, top], [x + half * 0.25, y - tall * 0.04], [x + half, y]], ink);
    const edge: Pt[] = [[x, top + tall * 0.02], [x + toward * half * 0.95, y - tall * 0.01]];
    p.line(edge, Math.max(tall * 0.018, 0.5), solid(0xf97316, (0.18 + lit * 0.14) * (1 - f * 0.4)));
  }
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const fl = flicker(t, 0);
  const boost = flare(t);
  // Night, warmed from the right by the fire.
  p.rect(0, 0, w, h, r, grad(90, 0x1f0707, 0.1, 0x2a0b06, 0.92));
  p.rect(0, 0, w, h, r, grad(180, 0x0a0310, 0.4, 0x7c2d12, 0.3));
  const s = h * 0.92;
  const cx = w - r - s * 0.86;
  const base = h * 0.86;
  // Stars, dimmer near the fire.
  for (let i = 0; i < 10; i++) {
    const x = w * (0.4 + hash(i, 1) * 0.58);
    const y = h * (0.05 + hash(i, 2) * 0.42);
    const nearFire = Math.min(Math.abs(x - cx) / (s * 0.7), 1);
    const twinkle = wave(t * (1 + hash(i, 3) * 2) + i * 1.7) ** 2;
    p.circle(x, y, 0.45 + hash(i, 4) * 0.6, solid(0xffedd5, (0.15 + twinkle * 0.55) * nearFire * clamp((x / w - 0.38) / 0.1, 0, 1)));
  }
  // Pines in the dark around the camp.
  const pines: [number, number, number][] = [[-1.05, 0.95, 1], [-0.78, 0.7, 1], [0.62, 0.78, -1]];
  for (const [dx, tall, toward] of pines) {
    const x = cx + dx * s;
    if (x > w * 0.42) pine(p, x, base + s * 0.08, h * tall, toward, fl);
  }
  // Firelight: a wide warm wash, then the hot heart of the fire.
  p.glowBox(cx, base - s * 0.3, s * 2.4, s * 1.1, 0xc2410c, 0.42 + fl * 0.1 + boost * 0.15);
  p.glow(cx, base - s * 0.36, s * 0.95, 0xf97316, 0.42 + fl * 0.14 + boost * 0.2);
  // Smoke curling up and drifting off.
  for (let k = 0; k < 3; k++) {
    const life = (t * 0.12 + k / 3) % 1;
    const x = cx - life * s * 1.2 + Math.sin(life * 6 + k) * s * 0.08;
    const y = base - s * (0.95 + life * 0.35);
    p.glowBox(x, y, s * (0.25 + life * 0.35), s * (0.12 + life * 0.1), 0xa8a29e, fade(life) * 0.1);
  }
  // The ground, darker away from the fire.
  const ground = (x: number) => base + s * 0.06 + Math.sin((x / h) * 1.3) * h * 0.015;
  p.band(0, w, r, ground, () => h, grad(180, 0x0c0302, 0.2, 0x0c0302, 0.85));
  p.glowBox(cx, base + s * 0.1, s * 1.6, s * 0.2, 0xea580c, 0.45 + fl * 0.15);
  // Embers glowing on the ground.
  for (let i = 0; i < 5; i++) {
    const x = cx + (hash(i, 12) - 0.5) * s * 1.9;
    const y = base + s * (0.1 + hash(i, 13) * 0.05);
    const pulse = wave(t * (1.5 + hash(i, 14)) + i * 2);
    p.glow(x, y, s * 0.06, 0xf97316, 0.3 + pulse * 0.3);
    p.circle(x, y, Math.max(s * 0.012, 0.5), solid(0xfdba74, 0.4 + pulse * 0.6));
  }
  // Heat haze rippling above the flames.
  for (let k = 0; k < 3; k++) {
    const life = (t * 0.45 + k / 3) % 1;
    const y = base - s * (0.88 + life * 0.5);
    const haze: Pt[] = [];
    for (let i = 0; i <= 12; i++) {
      const f = i / 12;
      haze.push([cx + (f - 0.5) * s * (0.45 + life * 0.3), y + Math.sin(f * 9 + t * 6 + k * 2) * s * 0.025]);
    }
    p.line(haze, Math.max(s * 0.014, 0.5), solid(0xfed7aa, fade(life) * 0.16));
  }
  fire(p, cx, base - s * 0.03, s, t, boost);
  p.glow(cx, base - s * 0.2, s * 0.4, 0xfde68a, 0.3 + fl * 0.15 + boost * 0.2);
  // Glowing coals under the logs.
  for (let i = 0; i < 5; i++) {
    const x = cx + (i - 2) * s * 0.07;
    const pulse = wave(t * 2.3 + i * 1.7);
    p.circle(x, base + s * 0.02 - (2 - Math.abs(i - 2)) * s * 0.012, s * 0.042, solid(mix(0xdc2626, 0xfde68a, pulse), 1));
  }
  // Two logs crossed under the fire, with small flames licking over them.
  const th = s * 0.14;
  log(p, [cx - s * 0.5, base + s * 0.06], [cx + s * 0.36, base - s * 0.08], th, fl);
  log(p, [cx + s * 0.52, base + s * 0.08], [cx - s * 0.34, base - s * 0.06], th, fl);
  [-0.07, 0.08].forEach((dx, k) => {
    const f = flicker(t, 5 + k * 2);
    const sway = Math.sin(t * 3 + k * 2) * 0.2;
    const norm = Math.sqrt(1 + sway * sway);
    p.flame(cx + dx * s, base - s * 0.03, sway / norm, -1 / norm, s * (0.22 + f * 0.1), s * 0.11, grad(0, 0xf97316, 1, 0xfef08a, 0.3));
  });
  // Stones around the fire.
  const stones: [number, number, number, number][] = [[-0.72, 0.13, 0.11, 0.07], [-0.6, 0.17, 0.08, 0.06], [0.64, 0.17, 0.08, 0.06], [0.75, 0.12, 0.08, 0.065]];
  for (const [dx, dy, rx, ry] of stones) {
    stone(p, cx + dx * s, base + dy * s, rx * s, ry * s, fl);
  }
  // Embers rising and drifting off with the breeze.
  const grain = clamp(h / 44, 0.8, 1.8);
  for (let i = 0; i < 18; i++) {
    const speed = 0.2 + hash(i, 5) * 0.3;
    const life = (t * speed + hash(i, 6)) % 1;
    const x = cx + (hash(i, 7) - 0.5) * s * 0.55 + Math.sin(life * 5 + i) * s * 0.1 - life * life * s * (0.4 + hash(i, 8) * 1.6);
    const y = base - s * 0.3 - life * (base - s * 0.15);
    const edge = clamp((x - w * 0.3) / (w * 0.12), 0, 1);
    ember(p, x, y, (0.6 + hash(i, 9) * 0.8) * grain, life, edge);
  }
  // Sparks popping out of the fire.
  for (let k = 0; k < 3; k++) {
    const phase = t * 0.85 + k / 3;
    const life = phase % 1;
    const n = usize(phase) * 3 + k;
    const [x, y] = [cx + (hash(n, 10) - 0.5) * s * 0.7, base - s * (0.4 + hash(n, 11) * 0.55)];
    const glint = Math.sin(life * PI) ** 3;
    p.glow(x, y, s * 0.18, 0xfdba74, glint * 0.5);
    p.sparkle(x, y, s * 0.08 * glint, life, solid(0xfffbeb, glint));
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const fl = flicker(t, 0);
  const boost = flare(t);
  const ringR = c + w * 1.1;
  if (!front) {
    p.glow(c, c * 0.75, c * 1.75, 0xea580c, 0.4 + fl * 0.12 + boost * 0.15);
    p.glow(c, c, c * 1.3, 0xdc2626, 0.3);
    // Living flames all around but the bottom, where the logs feed them: three
    // layers, tallest on top, with a surge running around the ring.
    const baseR = c + w * 0.55;
    const layers: [number, number, number, number, number, number, number][] = [
      [15, 0, 0.24, 1, 0xb91c1c, 0xf97316, 0.15],
      [15, 0.5, 0.18, 0.78, 0xea580c, 0xfbbf24, 0.3],
      [11, 0.25, 0.12, 0.52, 0xfbbf24, 0xfef9c3, 0.45],
    ];
    layers.forEach(([n, offset, width, reach, from, to, tip], k) => {
      for (let i = 0; i < n; i++) {
        const a = ((i + offset) / n) * TAU - FRAC_PI_2;
        const down = Math.sin(a);
        if (down > 0.6) continue;
        const salt = i * 2.3 + k * 1.1;
        const f = flicker(t, salt);
        const surge = wave(t * 3 - a * 2);
        const [bx, by] = [c + Math.cos(a) * baseR, c + Math.sin(a) * baseR];
        const sway = Math.sin(t * 2.2 + salt) * 0.25;
        const [ox, oy] = [Math.cos(a) + sway * 0.4, Math.sin(a) - 1.25];
        const norm = Math.max(Math.sqrt(ox * ox + oy * oy), 0.001);
        const up = 0.45 + 0.55 * Math.max(-down, 0);
        const len = s * (0.16 + f * 0.1 + surge * 0.06) * up * reach * (1 + boost * 0.3) + w;
        p.flame(bx, by, ox / norm, oy / norm, len, s * width, grad(0, from, 1, to, tip));
      }
    });
    // The ring: glowing charcoal with heat running around it.
    p.ring(c, c, ringR, w * 1.3, 0x7c2d12, 1);
    p.ring(c, c, ringR - w * 0.2, w * 0.75, 0xf97316, 0.8 + fl * 0.2);
    p.ring(c, c, ringR - w * 0.4, Math.max(w * 0.3, 0.6), 0xfef08a, 0.45 + fl * 0.35);
    for (let k = 0; k < 2; k++) {
      const head = t * 1.4 + k * PI;
      p.trail(c, c, ringR - w * 0.55, head, 1.6, w * 0.55, 0xfffbeb, 0.75);
    }
  } else {
    // Two logs crossed under the ring, small flames licking up from them.
    const [lx, ly] = [c, s + w * 0.35];
    const th = Math.max(s * 0.085, 1.4);
    [-0.06, 0.05, 0].forEach((dx, k) => {
      const f = flicker(t, 3 + k * 1.7);
      const sway = Math.sin(t * 2.8 + k * 2) * 0.25 + dx * 3;
      const norm = Math.sqrt(1 + sway * sway);
      const [from, to] = k === 2 ? [0xfde047, 0xfffbeb] : [0xea580c, 0xfde047];
      const size = k === 2 ? 0.62 : 1;
      p.flame(lx + dx * s, ly - th * 0.2, sway / norm, -1 / norm, s * (0.13 + f * 0.06) * size, s * 0.1 * size, grad(0, from, 0.95, to, 0.1));
    });
    log(p, [lx - s * 0.34, ly + s * 0.035], [lx + s * 0.24, ly - s * 0.045], th, fl);
    log(p, [lx + s * 0.34, ly + s * 0.035], [lx - s * 0.24, ly - s * 0.045], th, fl);
    // Embers flying off the flames, outside the photo.
    for (let i = 0; i < 7; i++) {
      const life = (t * (0.4 + hash(i, 20) * 0.3) + hash(i, 21)) % 1;
      const a = -FRAC_PI_2 + (hash(i, 22) - 0.5) * 2.6;
      const rr = c + w * 1.5 + life * s * 0.35;
      const x = c + Math.cos(a) * rr + Math.sin(life * 7 + i) * w * 0.6;
      const y = c + Math.sin(a) * rr - life * s * 0.15;
      ember(p, x, y, Math.max(s * 0.014, 0.55), life, 1);
    }
    // A spark flashing at a flame tip.
    const phase = t * 0.7;
    const life = phase % 1;
    const a = -FRAC_PI_2 + (hash(usize(phase), 23) - 0.5) * 2.2;
    const [x, y] = [c + Math.cos(a) * (c + w * 3), c + Math.sin(a) * (c + w * 3)];
    const glint = Math.sin(life * PI) ** 3;
    p.glow(x, y, s * 0.12, 0xfdba74, glint * 0.6);
    p.sparkle(x, y, s * 0.07 * glint, life, solid(0xfffbeb, glint));
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const fl = flicker(t, 0);
  // A bed of fire glowing along the bottom.
  p.glowBox(w * 0.5, h + 4, w * 0.6, 36, 0xea580c, 0.26 + fl * 0.08);
  p.glowBox(w * 0.3, h, w * 0.25, 18, 0xfbbf24, 0.12 + fl * 0.06);
  // Low flames licking up from the bottom edge, clear of the rounded corners.
  const span = w - radius * 2 - 24;
  if (span > 20) {
    const n = Math.min(Math.max(usize(span / 22), 1), 40);
    for (let layer = 0; layer < 2; layer++) {
      for (let i = 0; i < n; i++) {
        const f = (i + 0.5 + layer * 0.5) / n;
        if (f > 1) continue;
        const x = radius + 12 + span * f;
        const salt = i * 1.7 + layer * 5;
        const flick = flicker(t * 0.8, salt);
        const sway = Math.sin(t * 1.9 + salt) * 0.2;
        const norm = Math.sqrt(1 + sway * sway);
        const len = (12 + hash(i, 30 + layer) * 20 + flick * 10) * (layer === 0 ? 1 : 0.6);
        const [from, to, alpha] = layer === 0 ? [0xdc2626, 0xf97316, 0.2] : [0xf97316, 0xfde047, 0.16];
        p.flame(x, h + 3, sway / norm, -1 / norm, len, layer === 0 ? 20 : 13, grad(0, from, alpha, to, 0));
      }
    }
  }
  // Heat shimmer over the flames.
  for (let k = 0; k < 2; k++) {
    const life = (t * 0.3 + k * 0.5) % 1;
    const y = h - 30 - life * 50;
    const x0 = radius + w * (0.15 + k * 0.4);
    const haze: Pt[] = [];
    for (let i = 0; i <= 14; i++) {
      const f = i / 14;
      haze.push([x0 + f * w * 0.3, y + Math.sin(f * 11 + t * 4 + k) * 2.5]);
    }
    p.line(haze, 1, solid(0xfed7aa, fade(life) * 0.1));
  }
  // Embers drifting up through the card.
  for (let i = 0; i < 20; i++) {
    const life = (t * (0.06 + hash(i, 31) * 0.08) + hash(i, 32)) % 1;
    const x = w * hash(i, 33) + Math.sin(life * 6 + i) * 12 + life * 20;
    const y = h * (1.02 - life * 1.06);
    const edge = clamp(Math.min(x / 20, (w - x) / 20), 0, 1);
    ember(p, x, y, 0.8 + hash(i, 34) * 0.7, life, 0.55 * edge);
  }
  // A spark or two winking in the dark.
  for (let k = 0; k < 2; k++) {
    const phase = t * 0.3 + k * 0.5;
    const life = phase % 1;
    const n = usize(phase) * 2 + k;
    const [x, y] = [w * (0.1 + hash(n, 35) * 0.8), h * (0.35 + hash(n, 36) * 0.5)];
    const glint = Math.sin(life * PI) ** 3;
    p.glow(x, y, 10, 0xf97316, glint * 0.3);
    p.sparkle(x, y, 3.5 * glint, life, solid(0xffedd5, glint * 0.6));
  }
}
