// Corações: a glossy heart pierced by Cupid's arrow beats in the nameplate, sending out
// heart-shaped ripples over a satin ribbon, bokeh and rising hearts; the avatar wears a
// ring of glossy hearts with the heartbeat running around it under a big beating heart;
// the card glows with every beat while hearts and bokeh rise along its sides.

import { Pen, clamp, fade, grad, hash, mix, polar, remEuclid, solid, wave, TAU, PI, FRAC_PI_2 } from '../pen';
import type { Pt } from '../pen';

const WINE = 0x4c0519;
const DEEP = 0x881337;
const CRIMSON = 0xbe123c;
const RED = 0xe11d48;
const ROSE = 0xfb7185;
const PINK = 0xfda4af;
const BLUSH = 0xfecdd3;
const CREAM = 0xfff1f2;

const toDeg = (x: number) => (x * 180) / Math.PI;

/** Rust's f32::signum: 1 for +0, -1 for -0. */
const signum = (x: number) => (Number.isNaN(x) ? NaN : x > 0 || Object.is(x, 0) ? 1 : -1);

/** Lub-dub: two quick beats, then a rest (0 at rest, about 1 on a beat). */
function beat(t: number): number {
  const cyc = remEuclid(t * 0.85, 1);
  return Math.exp(-(((cyc - 0.1) / 0.05) ** 2)) + 0.7 * Math.exp(-(((cyc - 0.27) / 0.05) ** 2));
}

/** Time since beat `k` (0 = lub, 1 = dub) last struck, as a fraction of the cycle. */
function since(t: number, k: number): number {
  return remEuclid(t * 0.85 - [0.1, 0.27][Math.min(k, 1)], 1);
}

/**
 * Point at parameter `a` (0..TAU, clockwise from the dip between the lobes) on a heart
 * `s` wide centered at (cx, cy), turned by `rot`.
 */
function heartAt(cx: number, cy: number, s: number, rot: number, a: number): Pt {
  const [sn, cs] = [Math.sin(a), Math.cos(a)];
  const x = sn * sn * sn * 0.5;
  const y = -(13 * cs - 5 * Math.cos(2 * a) - 2 * Math.cos(3 * a) - Math.cos(4 * a) + 2.5) / 32;
  const [rs, rc] = [Math.sin(rot), Math.cos(rot)];
  return [cx + (x * rc - y * rs) * s, cy + (x * rs + y * rc) * s];
}

function heartOutline(cx: number, cy: number, s: number, rot: number, n: number): Pt[] {
  const out: Pt[] = [];
  for (let i = 0; i < n; i++) out.push(heartAt(cx, cy, s, rot, (i / n) * TAU));
  return out;
}

/** `points` with the first one repeated at the end, for outlines. */
function closed(points: Pt[]): Pt[] {
  const out = points.slice();
  if (out.length > 0) out.push(out[0]);
  return out;
}

/**
 * A glossy heart `s` wide: shaded towards its lower right, a soft light and a gloss on
 * the upper-left lobe, light down its lit edge and a darker outline.
 */
function glossyHeart(p: Pen, cx: number, cy: number, s: number, rot: number, alpha: number): void {
  if (!(s >= 2) || !(alpha > 0.01) || !Number.isFinite(cx) || !Number.isFinite(cy)) return;
  const n = s >= 30 ? 60 : s >= 12 ? 40 : 24;
  const [rs, rc] = [Math.sin(rot), Math.cos(rot)];
  const at = (u: number, v: number): Pt => [cx + (u * rc - v * rs) * s, cy + (u * rs + v * rc) * s];
  const deg = toDeg(rot);
  const edge = Math.max(s * 0.028, 0.5);
  const body = heartOutline(cx, cy, s, rot, n);
  p.poly(body, grad(150 + deg, PINK, alpha, RED, alpha));
  // Shade: a crescent down the right lobe to the tip, darker towards the bottom.
  if (s >= 6) {
    const [ox, oy] = at(-0.08, -0.12);
    const steps = Math.floor(n / 3);
    const [a0, a1] = [0.5, 3.95];
    const shade: Pt[] = [];
    for (let i = 0; i <= steps; i++) {
      shade.push(heartAt(cx, cy, s, rot, a0 + ((a1 - a0) * i) / steps));
    }
    for (let i = steps; i >= 0; i--) {
      const f = i / steps;
      const [x, y] = heartAt(cx, cy, s, rot, a0 + (a1 - a0) * f);
      const k = 1 - 0.34 * Math.sin(f * PI);
      shade.push([ox + (x - ox) * k, oy + (y - oy) * k]);
    }
    p.poly(shade, grad(150 + deg, CRIMSON, 0, DEEP, 0.8 * alpha));
  }
  if (s >= 8) {
    const [gx, gy] = at(-0.2, -0.16);
    p.glow(gx, gy, s * 0.22, BLUSH, 0.4 * alpha);
  }
  // Light down the lit left edge, and reflected light on the right lobe.
  if (s >= 7) {
    const [lx, ly] = at(-0.24, -0.18);
    const rim: Pt[] = [];
    for (let i = 0; i <= 10; i++) {
      const [x, y] = heartAt(cx, cy, s, rot, 4.15 + (1.45 * i) / 10);
      rim.push([lx + (x - lx) * 0.86, ly + (y - ly) * 0.86]);
    }
    p.line(rim, edge * 1.1, solid(0xffffff, 0.5 * alpha));
    const [rx, ry] = at(0.24, -0.2);
    const back: Pt[] = [];
    for (let i = 0; i <= 8; i++) {
      const [x, y] = heartAt(cx, cy, s, rot, 0.75 + (0.9 * i) / 8);
      back.push([rx + (x - rx) * 0.84, ry + (y - ry) * 0.84]);
    }
    p.line(back, edge * 0.9, solid(0xffe4e6, 0.3 * alpha));
  }
  if (s >= 5) {
    const [gx, gy] = at(-0.26, -0.27);
    const gloss = Pen.ellipsePoints(gx, gy, s * 0.11, s * 0.05, rot - 0.8, 0, TAU, 16);
    p.poly(gloss, grad(135 + deg, 0xffffff, 0.92 * alpha, 0xffffff, 0.3 * alpha));
    const [dx, dy] = at(-0.12, -0.37);
    p.circle(dx, dy, s * 0.028, solid(0xffffff, 0.85 * alpha));
  }
  p.line(closed(body), edge, solid(DEEP, 0.9 * alpha));
}

/** A small heart `s` wide with a gradient and a dot of gloss (and an outline if asked). */
function littleHeart(p: Pen, x: number, y: number, s: number, rot: number, light: number, dark: number, alpha: number, outline: boolean): void {
  if (!(s >= 1.5) || !(alpha > 0.01) || !Number.isFinite(x) || !Number.isFinite(y)) return;
  const n = s >= 10 ? 28 : 18;
  const body = heartOutline(x, y, s, rot, n);
  p.poly(body, grad(150 + toDeg(rot), light, alpha, dark, alpha));
  if (outline && s >= 5) {
    p.line(closed(body), Math.max(s * 0.05, 0.5), solid(DEEP, 0.75 * alpha));
  }
  if (s >= 4) {
    const [sn, cs] = [Math.sin(rot), Math.cos(rot)];
    const [u, v] = [-0.22 * s, -0.22 * s];
    p.circle(x + u * cs - v * sn, y + u * sn + v * cs, s * 0.085, solid(0xffffff, 0.8 * alpha));
  }
}

/**
 * Cupid's arrow through a heart `s` wide centered at (cx, cy), its head along `ang`.
 * Drawn before the heart, so only the tail and the head show.
 */
function arrow(p: Pen, cx: number, cy: number, s: number, ang: number, alpha: number): void {
  if (!(s >= 8) || !(alpha > 0.01)) return;
  const [dy, dx] = [Math.sin(ang), Math.cos(ang)];
  const [nx, ny] = [-dy, dx];
  const at = (u: number, v: number): Pt => [cx + (dx * u + nx * v) * s, cy + (dy * u + ny * v) * s];
  const deg = toDeg(ang);
  for (let k = 0; k < 2; k++) {
    const u = -0.66 - k * 0.13;
    for (const side of [-1, 1]) {
      const feather = [at(u + 0.02, 0), at(u - 0.08, side * 0.1), at(u - 0.2, side * 0.1), at(u - 0.11, 0)];
      p.poly(feather, solid(k === 0 ? CREAM : PINK, alpha));
    }
  }
  p.line([at(-0.95, 0), at(0.74, 0)], s * 0.036, solid(0xfbbf24, alpha));
  p.line([at(-0.95, -0.006), at(0.74, -0.006)], s * 0.012, solid(0xfef3c7, 0.8 * alpha));
  const head = [at(0.97, 0), at(0.7, 0.095), at(0.77, 0), at(0.7, -0.095)];
  p.poly(head, grad(deg + 180, 0xfef3c7, alpha, 0xf59e0b, alpha));
  p.line(closed(head), Math.max(s * 0.012, 0.5), solid(0xb45309, 0.85 * alpha));
}

/**
 * A satin ribbon waving from x0 to x1 around height `y`: its tail tapers to a point on
 * the left and it twists once, showing its darker back.
 */
function ribbon(p: Pen, x0: number, x1: number, y: number, amp: number, half: number, t: number): void {
  if (!(x1 - x0 >= 4) || !(half > 0.2)) return;
  const N = 30;
  const at = (f: number): [number, number, number, number] => {
    const x = x0 + (x1 - x0) * f;
    const yc = y + Math.sin(f * 4.6 - t * 1.1) * amp + Math.sin(f * 1.9 + t * 0.45) * amp * 0.4;
    // Mostly showing its satin front, flipping over now and then.
    const twist = clamp(0.3 + 0.7 * Math.cos(f * 2.8 - t * 0.6 + 0.6), -1, 1);
    const taper = Math.sqrt(clamp(Math.min(f / 0.3, (1 - f) / 0.12), 0, 1));
    return [x, yc, twist, half * taper];
  };
  const points: [number, number, number, number][] = [];
  for (let i = 0; i <= N; i++) points.push(at(i / N));
  for (let i = 0; i < N; i++) {
    const [xa, ya, ta, wa] = points[i];
    const [xb, yb, tb, wb] = points[i + 1];
    const [ha, hb] = [wa * (0.12 + 0.88 * Math.abs(ta)) * signum(ta), wb * (0.12 + 0.88 * Math.abs(tb)) * signum(tb)];
    const facing = (ta + tb) * 0.5;
    const color = facing >= 0 ? mix(CRIMSON, ROSE, Math.sqrt(Math.abs(facing))) : mix(DEEP, 0x9f1239, Math.abs(facing));
    // A hair of overlap hides the seams between pieces.
    const lap = (xb - xa) * 0.2;
    p.poly([[xa - lap, ya - ha], [xb, yb - hb], [xb, yb + hb], [xa - lap, ya + ha]], solid(color, 1));
    if (facing > 0.3) {
      const k = Math.min((facing - 0.3) / 0.7, 1);
      const sheen: Pt[] = [[xa - lap, ya - ha * 0.55], [xb, yb - hb * 0.55], [xb, yb - hb * 0.15], [xa - lap, ya - ha * 0.15]];
      p.poly(sheen, solid(mix(ROSE, CREAM, 0.6), 0.55 * k));
    }
  }
  for (const side of [-1, 1]) {
    const edge: Pt[] = points.map(([x, yc, tw, wd]): Pt => [x, yc + side * wd * (0.12 + 0.88 * Math.abs(tw)) * signum(tw)]);
    p.line(edge, Math.max(half * 0.14, 0.5), solid(DEEP, 0.85));
  }
}

/** Hearts rising through the plate: small pale ones far away, glossy ones near. */
function rising(p: Pen, r: number, t: number, near: boolean, limit: number): void {
  const [w, h] = [p.w, p.h];
  const [count, salt] = near ? [4, 40] : [6, 50];
  for (let i = 0; i < count; i++) {
    const life = remEuclid(t * (0.1 + hash(i, salt) * 0.08) + hash(i, salt + 1), 1);
    const s = h * (near ? 0.19 + hash(i, salt + 2) * 0.08 : 0.1 + hash(i, salt + 2) * 0.07);
    const span = near ? Math.max(limit - w * 0.46, 0) : w * 0.52;
    const x = Math.min(w * 0.44 + hash(i, salt + 3) * span + Math.sin(life * 5 + i) * h * 0.1, w - r - s * 0.6);
    const y = h * (1.15 - life * 1.35);
    const rot = Math.sin(life * 4 + i) * 0.3;
    const a = fade(life);
    if (near) {
      p.glow(x, y, s * 1.3, ROSE, a * 0.45);
      littleHeart(p, x, y, s, rot, PINK, RED, a * 0.95, true);
    } else {
      littleHeart(p, x, y, s, rot, BLUSH, ROSE, a * 0.5, false);
    }
  }
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  p.rect(0, 0, w, h, r, grad(90, DEEP, 0.1, 0x9f1239, 0.88));
  p.rect(0, 0, w, h, r, grad(180, ROSE, 0.14, WINE, 0.42));
  const b = beat(t);
  const [hx, hy] = [w - r - h * 0.95, h * 0.5 + Math.sin(t * 1.1) * h * 0.025];
  const size = h * 0.74 * (1 + b * 0.08);
  // Bokeh: discs of out-of-focus light drifting about.
  for (let i = 0; i < 6; i++) {
    const rad = h * (0.08 + hash(i, 1) * 0.1);
    const x = Math.min(w * (0.42 + hash(i, 2) * 0.56) + Math.sin(t * (0.05 + hash(i, 3) * 0.06) + i * 1.3) * h * 0.3, w - r - rad);
    const y = h * (0.22 + hash(i, 4) * 0.56) + Math.cos(t * 0.11 + i * 2) * h * 0.08;
    const a = 0.06 + 0.06 * wave(t * 0.6 + i * 1.7);
    const color = [PINK, 0xf9a8d4, BLUSH][i % 3];
    p.circle(x, y, rad, solid(color, a));
  }
  // Warm light behind the heart, swelling with each beat.
  p.glow(hx, hy, h * 1.3, RED, 0.38 + b * 0.15);
  p.glow(hx, hy - h * 0.04, h * 0.75, ROSE, 0.4 + b * 0.35);
  rising(p, r, t, false, w);
  ribbon(p, w * 0.4, w - r * 0.6, h * 0.7, h * 0.09, h * 0.085, t);
  // Heart-shaped ripples sent out by each beat.
  for (let k = 0; k < 2; k++) {
    const age = since(t, k) / 0.75;
    if (age < 1) {
      const ring = heartOutline(hx, hy, size * (1.05 + age * 0.7), -0.1, 40);
      const alpha = (1 - age) ** 2 * [0.6, 0.38][k];
      p.line(closed(ring), Math.max(h * 0.035 * (1 - age), 0.5), solid(BLUSH, alpha));
    }
  }
  // Laid out around its middle: between beats the heart only bobs, and comes from the cache.
  p.translated(hx, hy, (p) => {
    arrow(p, 0, 0, size, -0.42, 1);
    glossyHeart(p, 0, 0, size, -0.1, 1);
  });
  // Glints popping on the lobes.
  const [rs, rc] = [Math.sin(-0.1), Math.cos(-0.1)];
  for (let k = 0; k < 2; k++) {
    const life = remEuclid(t * 0.55 + k * 0.5, 1);
    const [u, v] = [[-0.3, -0.27], [0.23, -0.33]][k];
    const [x, y] = [hx + (u * rc - v * rs) * size, hy + (u * rs + v * rc) * size];
    const shine = Math.sin(life * PI) ** 3;
    p.glow(x, y, h * 0.18, 0xffffff, shine * 0.4);
    p.sparkle(x, y, h * 0.13 * shine, life, solid(0xffffff, shine));
  }
  rising(p, r, t, true, hx - size * 0.6);
  p.sparkles(4, 0.42, w - r, [0.18, 0.64], 70, t, 0xffffff, PINK);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const b = beat(t);
  // The big heart sits on the upper left of the ring.
  const hero = -FRAC_PI_2 - 0.78;
  if (!front) {
    p.glow(c, c, c * 1.5, ROSE, 0.3 + b * 0.25);
    // A ring of light thrown out by each beat.
    const age = since(t, 0) / 0.6;
    if (age < 1) {
      p.ring(c, c, c + w * (1.2 + age * 3), Math.max(w * 0.4 * (1 - age), 0.4), BLUSH, (1 - age) ** 2 * 0.6);
    }
    // The band under the hearts.
    p.ring(c, c, c + w * 1.05, w * 1.05, 0x9f1239, 1);
    p.ring(c, c, c + w * 0.7, w * 0.35, ROSE, 0.85);
    p.ring(c, c, c + w * 0.32, Math.max(w * 0.16, 0.4), CREAM, 0.75);
    p.ring(c, c, c + w * 1.12, Math.max(w * 0.14, 0.4), DEEP, 0.9);
    // Glossy hearts all around, the heartbeat running from the big heart down both sides.
    const n = s >= 70 ? 16 : s >= 36 ? 13 : 10;
    for (let i = 0; i < n; i++) {
      const a = hero + ((i + 0.5) / n) * TAU;
      const along = remEuclid(a - hero, TAU) / PI;
      const d = along > 1 ? 2 - along : along;
      const bi = beat(t - d * 0.22);
      const size = w * 2.15 * (1 + bi * 0.2);
      const [x, y] = polar(c, c, a, c + w * 1.1);
      if (bi > 0.05) {
        p.glow(x, y, size * 1.3, ROSE, Math.min(bi * 0.6, 0.6));
      }
      const light = mix(PINK, CREAM, Math.min(bi, 1) * 0.5);
      littleHeart(p, x, y, size, a + FRAC_PI_2, light, RED, 1, true);
    }
  } else {
    const size = s * 0.3 * (1 + b * 0.1);
    const [x, y] = polar(c, c, hero, c + w * 0.9);
    p.glow(x, y, size * 1.15, ROSE, 0.35 + b * 0.35);
    if (s >= 50) {
      arrow(p, x, y, size, -0.55, 1);
    }
    glossyHeart(p, x, y, size, -0.32, 1);
    const life = remEuclid(t * 0.5, 1);
    const shine = Math.sin(life * PI) ** 3;
    const [gx, gy] = [x - size * 0.2, y - size * 0.24];
    p.glow(gx, gy, s * 0.08, 0xffffff, shine * 0.5);
    p.sparkle(gx, gy, s * 0.07 * shine, life, solid(0xffffff, shine));
    // Little hearts floating up beside the photo.
    for (let i = 0; i < 4; i++) {
      const life = remEuclid(t * (0.32 + hash(i, 23) * 0.12) + hash(i, 24), 1);
      const side = i % 2 === 0 ? 1 : -1;
      const x = c + side * (c + w * (1.2 + hash(i, 25) * 0.8)) + Math.sin(life * 8 + i) * w * 0.6;
      const y = s * (1.05 - life * 0.9);
      const size = s * (0.1 + hash(i, 26) * 0.05);
      const a = fade(life);
      p.glow(x, y, size, ROSE, a * 0.4);
      littleHeart(p, x, y, size, side * 0.25, i % 3 === 0 ? CREAM : PINK, RED, a, false);
    }
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const b = beat(t);
  // The whole card warms up with each heartbeat.
  p.glowBox(w * 0.5, h, w * 0.65, h * 0.2, RED, 0.08 + b * 0.08);
  p.glowBox(w * 0.5, 0, w * 0.6, h * 0.14, ROSE, 0.05 + b * 0.06);
  // Bokeh discs.
  for (let i = 0; i < 7; i++) {
    const rad = 8 + hash(i, 60) * 14;
    const x = clamp(w * hash(i, 61) + Math.sin(t * (0.04 + hash(i, 62) * 0.04) + i) * 24, radius + rad, Math.max(w - radius - rad, radius + rad));
    const y = h * (0.1 + hash(i, 63) * 0.85) + Math.cos(t * 0.09 + i * 2) * 14;
    const a = 0.03 + 0.03 * wave(t * 0.5 + i * 1.9);
    const color = [PINK, 0xf9a8d4, BLUSH][i % 3];
    p.circle(x, y, rad, solid(color, a));
  }
  // Hearts rising, mostly along the sides.
  for (let i = 0; i < 14; i++) {
    const life = remEuclid(t * (0.05 + hash(i, 64) * 0.05) + hash(i, 65), 1);
    const s = 7 + hash(i, 66) * 9;
    const u = hash(i, 67);
    const fx = u < 0.42 ? (u / 0.42) * 0.2 : u > 0.58 ? 0.8 + ((u - 0.58) / 0.42) * 0.2 : 0.2 + ((u - 0.42) / 0.16) * 0.6;
    const middle = fx >= 0.2 && fx < 0.8;
    const x = clamp(w * fx + Math.sin(life * 5 + i) * 10, radius + s, Math.max(w - radius - s, radius + s));
    const y = h * (1.02 - life * 1.06);
    const a = fade(life) * (middle ? 0.18 : 0.42);
    const rot = Math.sin(life * 4 + i) * 0.3;
    if (!middle) {
      p.glow(x, y, s * 1.3, ROSE, a * 0.5);
    }
    littleHeart(p, x, y, s, rot, PINK, RED, a, false);
  }
  // Twinkles.
  for (let i = 0; i < 4; i++) {
    const phase = (t * 0.3 + i / 4) % 1;
    const life = Math.sin(phase * PI);
    const n = Math.max(0, Math.trunc(t * 0.3 + i / 4)) * 4 + i;
    let fx = hash(n, 68);
    fx = fx < 0.5 ? 0.04 + fx * 0.3 : 0.66 + (fx - 0.5) * 0.6;
    const [x, y] = [w * fx, h * (0.1 + hash(n, 69) * 0.85)];
    p.glow(x, y, 12, PINK, life * 0.3);
    p.sparkle(x, y, 4.5 * life, 0, solid(0xffffff, life * 0.6));
  }
}
