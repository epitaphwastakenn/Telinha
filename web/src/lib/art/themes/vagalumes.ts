// Vagalumes: fireflies over a meadow at night. The nameplate is a moonlit meadow with a
// glowing mason jar of fireflies in the grass and more of them drawing light trails in
// the air, flashing in waves; the avatar border is a leafy vine with fireflies circling
// it, passing in front and behind; the card layer is grass along the bottom and
// fireflies wandering about.

import { Pen, bezier, clamp, cssAngle, grad, hash, mix, solid, wave, TAU, PI, FRAC_PI_2 } from '../pen';
import type { Paint, Pt } from '../pen';

/** Lazy wandering path of firefly `i`, in -1..1 on both axes. */
function wander(i: number, t: number, salt: number): Pt {
  const [fx, fy] = [0.21 + hash(i, salt) * 0.24, 0.29 + hash(i, salt + 1) * 0.24];
  const [px, py] = [hash(i, salt + 2) * TAU, hash(i, salt + 3) * TAU];
  return [
    Math.sin(t * fx + px) * 0.7 + Math.sin(t * fx * 2.3 + py) * 0.3,
    Math.sin(t * fy + py) * 0.7 + Math.cos(t * fy * 1.7 + px) * 0.3,
  ];
}

/** How lit firefly `i` at `x` is: they flash in waves that roll across the meadow. */
function flash(i: number, x: number, scale: number, t: number): number {
  return wave(t * 1.3 - (x / Math.max(scale, 1)) * 1.4 + hash(i, 9) * 1.2) ** 3;
}

/** A firefly: a soft green halo, a warm glow and its lantern; `lit` 0..1. */
function firefly(p: Pen, x: number, y: number, size: number, lit: number, alpha: number): void {
  if (!(alpha > 0.01)) return;
  p.glow(x, y, size * 9, 0xa3e635, lit * 0.5 * alpha);
  p.glow(x, y, size * 3.5, 0xfef08a, lit * 0.85 * alpha);
  p.circle(x, y, size, solid(mix(0x4d7c0f, 0xfefce8, lit), (0.35 + lit * 0.65) * alpha));
}

/** A light trail through `pts` (oldest first), fading towards its tail. */
function streak(p: Pen, pts: Pt[], width: number, alpha: number): void {
  if (pts.length === 0) return;
  const tail = pts[0];
  const head = pts[pts.length - 1];
  const [dx, dy] = [head[0] - tail[0], head[1] - tail[1]];
  if (!(alpha > 0.01) || dx * dx + dy * dy < 0.5) return;
  p.line(pts, width, grad(cssAngle(dx, dy), 0xd9f99d, 0, 0xecfccb, alpha));
}

/** A blade of grass from (x, base) up to `height`, its tip leaning by `lean`. */
function blade(p: Pen, x: number, base: number, height: number, lean: number, width: number, bg: Paint): void {
  if (!(height > 1)) return;
  const outline = bezier([x - width, base], [x - width * 0.3, base - height * 0.5], [x + lean * 0.4, base - height * 0.85], [x + lean, base - height], 6);
  outline.push(
    ...bezier([x + lean, base - height], [x + lean * 0.4 + width * 0.3, base - height * 0.85], [x + width * 0.5, base - height * 0.5], [x + width, base], 6).slice(1),
  );
  p.poly(outline, bg);
}

/**
 * A mason jar `jh` tall standing at (x, base), full of fireflies: glass with a
 * highlight, a golden lid, twine round its neck and the light they give.
 */
function jar(p: Pen, x: number, base: number, jh: number, t: number): void {
  const jw = jh * 0.7;
  const pulse = wave(t * 1.6) * 0.6 + wave(t * 2.7 + 1) * 0.4;
  const bodyTop = base - jh * 0.8;
  const rad = jw * 0.28;
  // The light it throws.
  p.glow(x, base - jh * 0.42, jh * 1.7, 0x84cc16, 0.32 + pulse * 0.15);
  p.glow(x, base - jh * 0.4, jh * 0.9, 0xfef08a, 0.3 + pulse * 0.2);
  p.glowBox(x, base, jw * 1.5, jh * 0.14, 0xd9f99d, 0.3 + pulse * 0.15);
  // Glass, and the light inside it.
  p.rect(x - jw / 2, bodyTop, jw, jh * 0.8, rad, grad(90, 0xecfccb, 0.26, 0x6ee7b7, 0.1));
  p.glowBox(x, base - jh * 0.38, jw * 0.48, jh * 0.36, 0xfde68a, 0.65 + pulse * 0.35);
  p.glowBox(x, base - jh * 0.36, jw * 0.26, jh * 0.2, 0xfffbeb, 0.35 + pulse * 0.3);
  const size = Math.max(jh * 0.04, 0.7);
  for (let k = 0; k < 5; k++) {
    const [u, v] = wander(k, t * 1.6, 70);
    const fx = x + u * jw * 0.3;
    const fy = base - jh * (0.4 + v * 0.26);
    const lit = wave(t * (2 + hash(k, 71)) + k * 1.3) ** 2;
    p.glow(fx, fy, size * 4, 0xfef9c3, 0.8 * lit);
    p.circle(fx, fy, size, solid(mix(0xa3e635, 0xffffff, lit), 0.6 + lit * 0.4));
  }
  const edge = Math.max(jh * 0.028, 0.6);
  // The neck.
  const neckW = jw * 0.7;
  const neckTop = base - jh * 0.9;
  p.rect(x - neckW / 2, neckTop, neckW, jh * 0.14, jh * 0.03, solid(0xecfccb, 0.14));
  p.frame(x - neckW / 2, neckTop, neckW, jh * 0.14, jh * 0.03, edge, 0xd9f99d, 0.5);
  p.frame(x - jw / 2, bodyTop, jw, jh * 0.8, rad, edge, 0xd9f99d, 0.6);
  // Highlights down the glass.
  p.line([[x - jw * 0.32, bodyTop + jh * 0.12], [x - jw * 0.33, base - jh * 0.14]], Math.max(jh * 0.05, 0.8), grad(180, 0xffffff, 0.6, 0xffffff, 0.15));
  p.line([[x + jw * 0.3, bodyTop + jh * 0.14], [x + jw * 0.31, bodyTop + jh * 0.28]], Math.max(jh * 0.03, 0.6), solid(0xffffff, 0.35));
  const life = (t * 0.45) % 1;
  const glint = Math.sin(life * PI) ** 4;
  p.sparkle(x - jw * 0.32, bodyTop + jh * (0.15 + life * 0.45), jh * 0.12 * glint, 0, solid(0xffffff, glint));
  // Twine with a little bow.
  const ty = neckTop + jh * 0.09;
  p.line([[x - neckW * 0.52, ty], [x + neckW * 0.52, ty + jh * 0.01]], Math.max(jh * 0.03, 0.6), solid(0xd6b48a, 0.95));
  if (jh >= 18) {
    const [bx, by] = [x + neckW * 0.2, ty];
    p.line([[bx, by], [bx - jh * 0.07, by - jh * 0.05], [bx - jh * 0.08, by + jh * 0.02], [bx, by]], Math.max(jh * 0.022, 0.5), solid(0xd6b48a, 0.95));
    p.line([[bx, by], [bx + jh * 0.07, by - jh * 0.05], [bx + jh * 0.08, by + jh * 0.02], [bx, by]], Math.max(jh * 0.022, 0.5), solid(0xd6b48a, 0.95));
    p.line([[bx, by], [bx - jh * 0.02, by + jh * 0.09]], Math.max(jh * 0.018, 0.5), solid(0xd6b48a, 0.9));
  }
  // The lid: a golden band with ridges and a shine.
  const [lidW, lidH] = [jw * 0.8, jh * 0.13];
  const lidTop = neckTop - lidH * 0.7;
  p.rect(x - lidW / 2, lidTop, lidW, lidH, lidH * 0.25, grad(180, 0xfde68a, 1, 0xa16207, 1));
  p.line([[x - lidW * 0.44, lidTop + lidH * 0.55], [x + lidW * 0.44, lidTop + lidH * 0.55]], Math.max(lidH * 0.12, 0.4), solid(0x713f12, 0.55));
  p.line([[x - lidW * 0.4, lidTop + lidH * 0.22], [x - lidW * 0.05, lidTop + lidH * 0.22]], Math.max(lidH * 0.14, 0.4), solid(0xfffbeb, 0.75));
  p.frame(x - lidW / 2, lidTop, lidW, lidH, lidH * 0.25, Math.max(edge * 0.8, 0.5), 0x713f12, 0.8);
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Night over the meadow: deep blue above, green near the grass.
  p.rect(0, 0, w, h, r, grad(90, 0x04221a, 0.1, 0x0a2530, 0.92));
  p.rect(0, 0, w, h, r, grad(180, 0x0b1a3a, 0.32, 0x14532d, 0.2));
  // Stars.
  for (let i = 0; i < 14; i++) {
    const x = w * (0.4 + hash(i, 1) * 0.58);
    const y = h * (0.06 + hash(i, 2) * 0.5);
    const twinkle = wave(t * (1 + hash(i, 3) * 2.5) + i * 1.7) ** 2;
    p.circle(x, y, 0.45 + hash(i, 4) * 0.6, solid(0xecfccb, (0.15 + twinkle * 0.6) * clamp((x / w - 0.38) / 0.1, 0, 1)));
  }
  // A big moon with a halo.
  const [mx, my, mr] = [w - r - h * 1.85, h * 0.32, h * 0.2];
  p.glow(mx, my, mr * 4, 0x65a30d, 0.22);
  p.glow(mx, my, mr * 2, 0xfef9c3, 0.3 + wave(t * 0.5) * 0.08);
  p.ring(mx, my, mr * 1.5, Math.max(h * 0.01, 0.5), 0xfef9c3, 0.15);
  p.circle(mx, my, mr, grad(150, 0xfefce8, 1, 0xe7f5b5, 1));
  p.circle(mx + mr * 0.3, my - mr * 0.15, mr * 0.25, solid(0xa3b18a, 0.25));
  p.circle(mx - mr * 0.25, my + mr * 0.3, mr * 0.18, solid(0xa3b18a, 0.2));
  p.circle(mx - mr * 0.35, my - mr * 0.35, mr * 0.12, solid(0xa3b18a, 0.18));
  // Rolling hills.
  const far = (x: number) => h * (0.62 + 0.08 * Math.sin((x / h) * 0.9 + 1));
  p.band(w * 0.32, w, r, far, () => h, grad(90, 0x0f3d2a, 0, 0x0d3324, 0.9));
  const near = (x: number) => h * (0.78 + 0.05 * Math.sin((x / h) * 1.4 + 2.5));
  p.band(w * 0.32, w, r, near, () => h, grad(90, 0x062016, 0, 0x072619, 0.96));
  const [jx, jb, jh] = [w - r - h * 0.7, h * 0.97, h * 0.66];
  // Grass behind the jar.
  const from = w * 0.38;
  const n = 26;
  for (let i = 0; i < n; i++) {
    const x = from + ((w - r - 3 - from) * (i + hash(i, 30) * 0.8)) / n;
    const height = h * (0.2 + hash(i, 31) * 0.36) * clamp((x - from) / (h * 0.8), 0, 1);
    const lean = Math.sin(t * 1.3 + (x / h) * 1.5) * h * 0.05 + (hash(i, 32) - 0.5) * h * 0.2;
    blade(p, x, h + 1, height, lean, h * (0.03 + hash(i, 33) * 0.02), grad(0, 0x022c22, 1, 0x166534, 1));
  }
  // Fireflies drawing light trails in the air.
  const size = Math.max(h * 0.032, 0.9);
  for (let i = 0; i < 13; i++) {
    const x0 = w * (0.44 + hash(i, 10) * 0.54);
    const y0 = h * (0.22 + hash(i, 11) * 0.5);
    const at = (tt: number): Pt => {
      const [u, v] = wander(i, tt, 12);
      return [x0 + u * h * 0.45, y0 + v * h * 0.18];
    };
    const trail: Pt[] = [];
    for (let k = 6; k >= 0; k--) trail.push(at(t - k * 0.16));
    const [x, y] = trail[6];
    const lit = 0.2 + 0.8 * flash(i, x, h * 2, t);
    const edge = clamp((x - w * 0.36) / (w * 0.1), 0, 1) * clamp((w - r - x) / (h * 0.15), 0, 1);
    streak(p, trail, size * 1.1, (0.2 + lit * 0.5) * edge);
    firefly(p, x, y, size, lit, edge);
  }
  // The jar of fireflies, a few blades of grass in front of it.
  jar(p, jx, jb, jh, t);
  for (let k = 0; k < 6; k++) {
    const x = jx + (k - 2.5) * jh * 0.17;
    const lean = Math.sin(t * 1.3 + (x / h) * 1.5) * h * 0.04 + (k - 2.5) * h * 0.03;
    blade(p, x, h + 1, h * (0.16 + hash(k, 34) * 0.14), lean, h * 0.03, grad(0, 0x022c22, 1, 0x15803d, 1));
  }
  // A wildflower or two catching the moonlight.
  [0.2, 0.55].forEach((fx, k) => {
    const x = jx - h * (1.1 + fx * 1.2);
    if (x < w * 0.45) return;
    const top = h * (0.5 + k * 0.1);
    const bend = Math.sin(t * 1.2 + k) * h * 0.03;
    const stem = bezier([x, h + 1], [x, h * 0.8], [x + bend * 0.5, top + h * 0.15], [x + bend, top], 8);
    p.line(stem, Math.max(h * 0.018, 0.5), solid(0x166534, 1));
    const [hx, hy] = stem[8];
    for (let j = 0; j < 5; j++) {
      const a = (j / 5) * TAU + k;
      p.circle(hx + Math.cos(a) * h * 0.035, hy + Math.sin(a) * h * 0.035, h * 0.028, solid(0xf0fdf4, 0.85));
    }
    p.circle(hx, hy, h * 0.022, solid(0xfde047, 1));
  });
}

/** Fireflies circling an avatar on tilted orbits: (tilt, speed, phase). */
const ORBITS: [number, number, number][] = [[0.35, 0.8, 0], [-0.55, -0.65, 2.1], [1.25, 0.55, 4.2]];

function orbiters(p: Pen, front: boolean, c: number, s: number, w: number, t: number): void {
  const size = Math.max(s * 0.028, 0.9);
  ORBITS.forEach(([tilt, speed, phase], i) => {
    const [rx, ry] = [c + w * (2.2 + i * 0.35), (c + w * 2.2) * 0.86];
    const a = t * speed + phase;
    if (Math.sin(a) > 0 !== front) return;
    const back = 1.1 * Math.sign(speed);
    const trail = Pen.ellipsePoints(c, c, rx, ry, tilt, a - back, a, 12);
    const [x, y] = trail[12];
    const lit = wave(t * (1.3 + i * 0.4) + i * 2) ** 2;
    streak(p, trail, size * 1.2, 0.3 + lit * 0.5);
    firefly(p, x, y, size, 0.35 + lit * 0.65, 1);
    if (front && lit > 0.85) {
      const k = (lit - 0.85) / 0.15;
      p.sparkle(x, y, size * 4.5 * k, t, solid(0xffffff, k));
    }
  });
}

/** How far the vine strays from the ring at angle `a`. */
function vineR(c: number, w: number, a: number): number {
  return c + w * (1 + 0.15 * Math.sin(a * 3 + 0.5) + 0.08 * Math.sin(a * 7 + 1.3));
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const pulse = wave(t * 1.3);
  const fine = Math.max(s * 0.009, 0.4);
  if (!front) {
    p.glow(c, c, c * 1.55, 0x166534, 0.5);
    p.glow(c, c, c * 1.25, 0xa3e635, 0.12 + pulse * 0.1);
    orbiters(p, false, c, s, w, t);
    // A mossy ring with a vine winding around it, a tendril twisting along.
    p.ring(c, c, c + w * 0.9, w * 0.9, 0x14532d, 1);
    const vine: Pt[] = [];
    for (let i = 0; i <= 80; i++) {
      const a = (i / 80) * TAU;
      vine.push([c + Math.cos(a) * vineR(c, w, a), c + Math.sin(a) * vineR(c, w, a)]);
    }
    p.line(vine, Math.max(w * 0.55, 0.9), solid(0x166534, 1));
    const lit: Pt[] = vine.map(([x, y]): Pt => [x - w * 0.08, y - w * 0.1]);
    p.line(lit, Math.max(w * 0.18, 0.4), solid(0x4ade80, 0.6));
    const tendril: Pt[] = [];
    for (let i = 0; i <= 64; i++) {
      const a = (i / 64) * TAU * 0.8 + 2.2;
      const rr = c + w * (0.95 + 0.5 * Math.sin(a * 4 + t * 0.4));
      tendril.push([c + Math.cos(a) * rr, c + Math.sin(a) * rr]);
    }
    p.line(tendril, Math.max(w * 0.2, 0.45), solid(0x86efac, 0.75));
    // Little curls springing off the vine.
    [-2.3, -0.5, 1.2].forEach((a0, k) => {
      const rr = vineR(c, w, a0);
      const [ox, oy] = [c + Math.cos(a0) * (rr + s * 0.06), c + Math.sin(a0) * (rr + s * 0.06)];
      const dir = k % 2 === 0 ? 1 : -1;
      const wobble = Math.sin(t * 0.8 + k) * 0.15;
      const curl: Pt[] = [];
      for (let j = 0; j <= 12; j++) {
        const f = j / 12;
        const turn = a0 + PI + (f * 5 + wobble * f) * dir;
        const reach = s * 0.06 * (1 - f * 0.75);
        curl.push([ox + Math.cos(turn) * reach, oy + Math.sin(turn) * reach]);
      }
      p.line(curl, fine * 1.4, solid(0x86efac, 0.8));
    });
    // Leaves along the vine, lit on one side, each with its vein.
    for (let i = 0; i < 9; i++) {
      const a = (i / 9) * TAU + 0.3;
      const rr = vineR(c, w, a);
      const [x, y] = [c + Math.cos(a) * rr, c + Math.sin(a) * rr];
      const tilt = i % 2 === 0 ? 0.6 : -0.6;
      const rot = a + tilt + Math.sin(t * 1.1 + i) * 0.12;
      const len = s * (0.17 + hash(i, 40) * 0.06);
      p.leaf(x, y, len, len * 0.36, rot, grad(cssAngle(-Math.sin(rot), Math.cos(rot)), 0xbbf7d0, 1, 0x15803d, 1));
      p.line([[x, y], [x + Math.cos(rot) * len * 0.82, y + Math.sin(rot) * len * 0.82]], fine, solid(0x14532d, 0.75));
    }
    // Glowing buds tucked between the leaves.
    for (let i = 0; i < 5; i++) {
      const a = (i / 5) * TAU + 0.95;
      const rr = vineR(c, w, a) + w * 0.25;
      const [x, y] = [c + Math.cos(a) * rr, c + Math.sin(a) * rr];
      const bud = wave(t * 1.1 + i * 1.3);
      p.glow(x, y, s * 0.07, 0xd9f99d, 0.3 + bud * 0.45);
      p.circle(x, y, Math.max(s * 0.02, 0.6), solid(0xf7fee7, 0.6 + bud * 0.4));
    }
  } else {
    orbiters(p, true, c, s, w, t);
    // A sprig with two leaves resting on the lower rim, a firefly on it.
    const [x, y] = [c - c * 0.66, c + c * 0.8];
    const sway = Math.sin(t * 1.2) * 0.1;
    p.leaf(x, y, s * 0.19, s * 0.07, 2.4 + sway, grad(225, 0xbbf7d0, 1, 0x15803d, 1));
    p.leaf(x, y, s * 0.15, s * 0.055, 1.45 - sway, grad(180, 0x86efac, 1, 0x166534, 1));
    p.circle(x, y, Math.max(s * 0.022, 0.6), solid(0x14532d, 1));
    const lit = flash(7, 0, 1, t);
    firefly(p, x - s * 0.09, y + s * 0.06, Math.max(s * 0.026, 0.8), 0.3 + lit * 0.7, 1);
    // Wandering ones, outside the photo.
    for (let i = 0; i < 2; i++) {
      const [u, v] = wander(i, t, 50);
      const a = -FRAC_PI_2 + (i - 0.5) * 1.6 + u * 0.4;
      const rr = c + w * (3 + v * 0.8);
      firefly(p, c + Math.cos(a) * rr, c + Math.sin(a) * rr, Math.max(s * 0.022, 0.7), flash(i + 3, 0, 1, t), 1);
    }
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Moonlit mist low over the grass.
  p.glowBox(w * 0.5, h - 10, w * 0.55, 30, 0x15803d, 0.25);
  // Grass along the bottom, clear of the rounded corners.
  const span = w - radius * 2 - 8;
  if (span > 10) {
    const n = clamp(Math.max(0, Math.trunc(span / 7)), 1, 60);
    for (let i = 0; i < n; i++) {
      const x = radius + 4 + (span * (i + hash(i, 80) * 0.6)) / n;
      const height = 8 + hash(i, 81) * 20 + Math.abs(Math.sin((x / w) * 7)) * 8;
      const lean = Math.sin(t * 1.1 + x * 0.03) * 3 + (hash(i, 82) - 0.5) * 10;
      blade(p, x, h + 1, height, lean, 2 + hash(i, 83) * 1.5, grad(0, 0x052e16, 0.7, 0x166534, 0.35));
    }
  }
  // Fireflies wandering about with their trails.
  for (let i = 0; i < 14; i++) {
    const x0 = w * (0.06 + hash(i, 84) * 0.88);
    const y0 = h * (0.3 + hash(i, 85) * 0.62);
    const at = (tt: number): Pt => {
      const [u, v] = wander(i, tt * 0.7, 86);
      return [x0 + u * 26, y0 + v * 16];
    };
    const trail: Pt[] = [];
    for (let k = 5; k >= 0; k--) trail.push(at(t - k * 0.2));
    const [x, y] = trail[5];
    const lit = 0.15 + 0.85 * flash(i, x, 160, t * 0.8);
    const edge = clamp(Math.min(x / 16, (w - x) / 16), 0, 1);
    streak(p, trail, 1.2, (0.08 + lit * 0.22) * edge);
    firefly(p, x, y, 1.2, lit, 0.7 * edge);
  }
}
