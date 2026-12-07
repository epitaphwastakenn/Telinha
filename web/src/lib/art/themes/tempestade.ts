// Tempestade: a stormy night at sea in the nameplate (layered thunderclouds, branching
// lightning that lights up the whole scene, slanting rain and a lighthouse on its rock
// sweeping the dark with its beam); the avatar wears a ring of storm clouds with
// electric arcs crackling around it and a bolt striking at its side; the card flashes
// with distant strikes while rain falls and ripples the puddles at its bottom.

import { Pen, fade, grad, hash, polar, solid, mix, remEuclid, clamp, TAU, PI, FRAC_PI_2 } from '../pen';
import type { Pt } from '../pen';

const NIGHT = 0x0f172a;
const SLATE = 0x1e293b;
const STEEL = 0x334155;
const MIST = 0x64748b;
const RIM = 0x94a3b8;
const FLASH = 0xc7d2fe;
const VOLT = 0xa5b4fc;
const INDIGO = 0x818cf8;
const RAIN = 0xbfdbfe;
const LAMP = 0xfde68a;

/** Rust `f32 as usize`: truncates toward zero and saturates negatives to 0. */
const usize = (x: number) => Math.max(0, Math.trunc(x));
/** Rust `f32::fract`. */
const fract = (x: number) => x - Math.trunc(x);

/**
 * Lightning: each strike flickers three times, every few seconds (0 while dark). Also
 * returns which strike it is, so each one has its own shape and place.
 */
function lightning(t: number, speed: number, offset: number): [number, number] {
  const x = t * speed + offset;
  const c = remEuclid(x, 1);
  const pulse = (at: number, k: number) => (c >= at ? k * Math.exp(-(c - at) / 0.022) : 0);
  return [Math.min(pulse(0, 1) + pulse(0.07, 0.85) + pulse(0.13, 0.45), 1.2), usize(Math.floor(x))];
}

/** Jagged path from (x0, y0) to (x1, y1) in `n` kinks, shaped by `seed`. */
function boltPath(x0: number, y0: number, x1: number, y1: number, n: number, jag: number, seed: number): Pt[] {
  const [dx, dy] = [x1 - x0, y1 - y0];
  const len = Math.max(Math.sqrt(dx * dx + dy * dy), 0.001);
  const [nx, ny] = [-dy / len, dx / len];
  const out: Pt[] = [];
  for (let k = 0; k <= n; k++) {
    const f = k / n;
    const off = k === 0 ? 0 : (hash(seed * 37 + k, 90) - 0.5) * 2 * jag * (1 - f * 0.3);
    out.push([x0 + dx * f + nx * off, y0 + dy * f + ny * off]);
  }
  return out;
}

/** A bolt: a wide violet halo, a pale glow and a white-hot core. */
function drawBolt(p: Pen, points: Pt[], width: number, alpha: number) {
  if (!(alpha > 0.01) || !(width > 0)) return;
  p.line(points, width * 7, solid(INDIGO, alpha * 0.1));
  p.line(points, width * 3, solid(VOLT, alpha * 0.35));
  p.line(points, width * 1.4, solid(0xe0e7ff, alpha * 0.9));
  p.line(points, width * 0.6, solid(0xffffff, alpha));
}

/** A strike from (x0, y0) to (x1, y1) forking `forks` times on its way down. */
function strike(p: Pen, x0: number, y0: number, x1: number, y1: number, width: number, seed: number, forks: number, alpha: number) {
  const len = Math.sqrt((x1 - x0) ** 2 + (y1 - y0) ** 2);
  if (!(len >= 2)) return;
  const main = boltPath(x0, y0, x1, y1, 7, len * 0.09, seed);
  [2, 4].slice(0, forks).forEach((at, k) => {
    const [bx, by] = main[at];
    const side = hash(seed, 91 + k) < 0.5 ? -1 : 1;
    const reach = len * (0.28 + hash(seed, 93 + k) * 0.15);
    const branch = boltPath(bx, by, bx + side * reach * 0.6, by + reach * 0.75, 4, reach * 0.12, seed * 3 + k + 1);
    drawBolt(p, branch, width * 0.55, alpha * 0.7);
  });
  drawBolt(p, main, width, alpha);
}

/**
 * Lower edge of a cloud layer at `x`: billows about `scale` wide hanging `depth` below
 * `base`, drifting with `drift`.
 */
function billows(x: number, base: number, depth: number, scale: number, drift: number, salt: number): number {
  // Two rows of billows of different sizes overlap, so the edge is irregular.
  const [a, m] = billow(x, scale, drift);
  const [b, n] = billow(x, scale * 0.63, drift * 1.3 + 0.37);
  const big = depth * a * (0.65 + hash(m, salt) * 0.55);
  const small = depth * 0.8 * b * (0.45 + hash(n, salt + 7) * 0.65);
  return base + Math.max(big, small);
}

/** How far into its billow `x` is (0 at the joins, 1 in the middle) and which billow. */
function billow(x: number, scale: number, drift: number): [number, number] {
  const v = Math.max(x / Math.max(scale, 1) + drift, 0);
  const s = fract(v) - 0.5;
  return [Math.sqrt(Math.max(1 - 4 * s * s, 0)), usize(Math.floor(v))];
}

/**
 * Slanting rain over x0..x1: streaks `len` long falling at `speed`, fading in over
 * `ramp` from the left (none when 0). Streaks that would leave x0..x1 are skipped.
 */
function rain(p: Pen, x0: number, x1: number, count: number, len: number, width: number, speed: number, slant: number, alpha: number, ramp: number, salt: number, t: number) {
  const h = p.h;
  if (!(x1 - x0 >= 2)) return;
  for (let i = 0; i < count; i++) {
    const life = remEuclid(t * speed * (0.85 + hash(i, salt) * 0.3) + hash(i, salt + 1), 1);
    const y = -len + life * (h + len * 2);
    const x = x0 + (x1 - x0 + h * slant) * hash(i, salt + 2) - (y + len) * slant;
    const end: Pt = [x - len * slant, y + len];
    if (x > x1 || end[0] < x0) continue;
    const a = alpha * (ramp > 0 ? clamp((end[0] - x0) / ramp, 0, 1) : 1);
    // Laid out from its head, every streak is the same shape and comes from the cache.
    p.translated(x, y, (p) => p.line([[0, 0], [-len * slant, len]], width, grad(180, RAIN, 0, RAIN, a)));
  }
}

/**
 * Lighthouse whose tower is `hgt` tall standing at (x, base); dark at night and in its
 * true colors in a flash (`lit`). Returns the lamp's position.
 */
function lighthouse(p: Pen, x: number, base: number, hgt: number, lit: number): Pt {
  const night = (c: number) => mix(mix(c, NIGHT, 0.6), c, Math.min(lit, 1));
  const [bw, tw] = [hgt * 0.3, hgt * 0.18];
  const top = base - hgt;
  const half = (y: number) => {
    const f = clamp((base - y) / Math.max(hgt, 0.1), 0, 1);
    return (bw + (tw - bw) * f) * 0.5;
  };
  p.poly([[x - bw * 0.5, base], [x - tw * 0.5, top], [x + tw * 0.5, top], [x + bw * 0.5, base]], grad(90, night(0xf1f5f9), 1, night(0x94a3b8), 1));
  for (const [f0, f1] of [[0.14, 0.32], [0.5, 0.68]]) {
    const [y0, y1] = [base - hgt * f0, base - hgt * f1];
    p.poly([[x - half(y0), y0], [x - half(y1), y1], [x + half(y1), y1], [x + half(y0), y0]], grad(90, night(0xef4444), 1, night(0x991b1b), 1));
  }
  // The side away from the lamp light.
  p.poly([[x + bw * 0.1, base], [x + tw * 0.08, top], [x + tw * 0.5, top], [x + bw * 0.5, base]], solid(NIGHT, 0.3));
  if (hgt >= 18) {
    p.rect(x - bw * 0.11, base - hgt * 0.12, bw * 0.22, hgt * 0.12, bw * 0.1, solid(0x0b1220, 0.9));
    p.rect(x - tw * 0.1, base - hgt * 0.84, tw * 0.2, hgt * 0.07, 0, solid(LAMP, 0.75));
  }
  // Gallery, lamp room and roof.
  const edge = Math.max(hgt * 0.014, 0.5);
  const gallery = top - hgt * 0.035;
  p.rect(x - tw * 0.82, gallery, tw * 1.64, hgt * 0.045, hgt * 0.01, solid(night(0x334155), 1));
  p.line([[x - tw * 0.82, gallery - hgt * 0.045], [x + tw * 0.82, gallery - hgt * 0.045]], edge, solid(night(0x475569), 1));
  for (const k of [-0.8, 0, 0.8]) {
    p.line([[x + tw * k, gallery - hgt * 0.045], [x + tw * k, gallery]], edge, solid(night(0x475569), 1));
  }
  const room = hgt * 0.15;
  const roomTop = gallery - room;
  p.rect(x - tw * 0.38, roomTop, tw * 0.76, room, 0, solid(night(0x1f2937), 1));
  p.rect(x - tw * 0.28, roomTop + room * 0.14, tw * 0.56, room * 0.78, 0, grad(180, 0xfffbeb, 1, LAMP, 1));
  p.poly([[x - tw * 0.5, roomTop + edge * 0.5], [x, roomTop - hgt * 0.12], [x + tw * 0.5, roomTop + edge * 0.5]], grad(90, night(0xb91c1c), 1, night(0x7f1d1d), 1));
  p.circle(x, roomTop - hgt * 0.13, hgt * 0.02, solid(night(0x334155), 1));
  return [x, roomTop + room * 0.5];
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const [fl, seed] = lightning(t, 0.28, 0);
  const lit = (color: number, k: number) => mix(color, FLASH, Math.min(fl, 1) * k);
  p.rect(0, 0, w, h, r, grad(90, NIGHT, 0.15, SLATE, 0.95));
  p.rect(0, 0, w, h, r, grad(180, 0x020617, 0.3, STEEL, 0.25));
  // The sky lights up with each strike.
  p.rect(0, 0, w, h, r, grad(90, FLASH, 0, FLASH, fl * 0.4));
  // Sheet lightning flickering inside the clouds between strikes.
  const tick = usize(t * 2.3);
  if (hash(tick, 52) > 0.5) {
    const x = w * (0.5 + hash(tick, 53) * 0.4);
    p.glowBox(x, h * 0.18, h * 0.9, h * 0.3, FLASH, (1 - fract(t * 2.3)) * 0.35);
  }
  rain(p, w * 0.34, w - r, 14, h * 0.16, 0.7, 1.5, 0.28, 0.32, w * 0.1, 30, t);
  // Thunderclouds, back to front: dark and heavy, a silver lining on every billow
  // and their bellies lit from inside by the flashes.
  const lx = w - r - h * 0.62;
  const horizon = h * 0.8;
  const layers: [number, number, number, number, number, number][] = [
    [0.1, 0.26, 0.5, 0.03, 0x2e3a55, 0.7],
    [0.04, 0.2, 0.42, 0.045, 0x232c44, 0.5],
    [-0.02, 0.16, 0.34, 0.06, 0x171e30, 0.35],
  ];
  layers.forEach(([base, depth, scale, speed, color, light], k) => {
    const drift = t * speed + k * 0.37;
    const sc = h * scale;
    const bottom = (x: number) => billows(x, h * base, h * depth, sc, drift, 60 + k);
    if (k === 2) {
      // The strike comes down from behind the front clouds.
      if (fl > 0.04) {
        const bx = w * 0.44 + Math.max(lx - h * 0.7 - w * 0.44, 0) * hash(seed, 54);
        p.glow(bx, h * 0.5, h * 0.9, VOLT, fl * 0.5);
        strike(p, bx, h * 0.18, bx - h * 0.15 + hash(seed, 55) * h * 0.3, horizon, Math.max(h * 0.03, 0.9), seed, 2, Math.min(fl, 1));
      }
    }
    // Opaque over the art, fading out quickly towards the name.
    const solidFrom = w * 0.48;
    p.band(w * 0.32, solidFrom + 1, r, () => 0, bottom, grad(90, lit(color, light), 0, lit(color, light), 0.98));
    p.band(solidFrom, w, r, () => 0, bottom, solid(lit(color, light), 0.98));
    // Each billow is rounded by a soft light in its belly, brighter in a flash.
    const from = w * 0.42;
    const first = Math.floor(from / Math.max(sc, 1) + drift);
    for (let m = 0; m < 16; m++) {
      const x = (first + m + 0.5 - drift) * sc;
      if (x > w - r - sc * 0.5) break;
      if (x < from) continue;
      const y = billows(x, h * base, h * depth, sc, drift, 60 + k);
      const fadeIn = clamp((x - from) / (w * 0.15), 0, 1);
      p.glowBox(x - sc * 0.08, y - h * depth * 0.45, sc * 0.36, h * depth * 0.38, lit(0x52608a, 0.9), (0.28 + fl * 0.35) * fadeIn);
    }
    const rim: Pt[] = [];
    for (let i = 0; i <= 72; i++) {
      const x = w * 0.42 + ((w * 0.58 - r) * i) / 72;
      rim.push([x, bottom(x) - 0.5]);
    }
    p.line(rim, Math.max(h * 0.016, 0.8), grad(90, lit(0x8494b8, 0.8), 0, lit(0x8494b8, 0.8), 0.45 + fl * 0.5));
  });
  // A rough sea.
  p.strip(w * 0.32, w, horizon, h, r, grad(90, 0x0b1324, 0, lit(0x1b2a44, 0.3), 0.96));
  p.strip(w * 0.36, w, horizon - 0.5, horizon + 0.6, r, grad(90, RIM, 0, lit(RIM, 0.6), 0.5));
  for (let k = 0; k < 3; k++) {
    const y0 = horizon + (h - horizon) * (0.18 + k * 0.3);
    const swell: Pt[] = [];
    for (let i = 0; i <= 30; i++) {
      const x = w * 0.38 + ((w * 0.62 - r) * i) / 30;
      swell.push([x, y0 + Math.sin((x / h) * (3.1 - k * 0.6) - t * (1.4 + k * 0.3)) * h * 0.02]);
    }
    p.line(swell, 0.8, grad(90, RIM, 0, lit(RIM, 0.6), 0.45 - k * 0.1));
  }
  // The rock, with spray bursting up against it.
  const rock = (x: number) => {
    const d = (x - lx) / (h * 0.5);
    const jag = (Math.sin(x * 0.7) * 0.5 + Math.sin(x * 1.9 + 1) * 0.3) * h * 0.012;
    return horizon + h * 0.05 - Math.max(1 - d * d, 0) * h * 0.1 + jag;
  };
  // Whitecaps breaking here and there.
  for (let i = 0; i < 5; i++) {
    const run = t * (0.35 + hash(i, 56) * 0.2) + hash(i, 57);
    const life = remEuclid(run, 1);
    const n = usize(Math.max(run, 0)) * 5 + i;
    const x = w * 0.42 + Math.max(lx - h * 0.4 - w * 0.42, 0) * hash(n, 58) - life * h * 0.15;
    const y = horizon + (h - horizon) * (0.2 + hash(n, 59) * 0.55);
    const len = h * (0.08 + hash(n, 61) * 0.08) * (0.5 + Math.sin(life * PI) * 0.5);
    const crest: Pt[] = [[x - len, y + h * 0.008], [x - len * 0.3, y - h * 0.012], [x + len * 0.4, y - h * 0.006], [x + len, y + h * 0.01]];
    p.line(crest, Math.max(h * 0.016, 0.6), solid(lit(0xe2e8f0, 0.3), fade(life) * 0.55));
  }
  p.band(lx - h * 0.55, w, r, rock, () => h, grad(180, lit(0x1e293b, 0.3), 1, 0x0b1220, 1));
  const ridge: Pt[] = [];
  for (let i = 0; i <= 24; i++) {
    const x = lx - h * 0.5 + (Math.max(w - r - (lx - h * 0.5), 0) * i) / 24;
    ridge.push([x, rock(x) + 0.4]);
  }
  p.line(ridge, Math.max(h * 0.015, 0.6), solid(lit(0x475569, 0.6), 0.7));
  // The lighthouse and its sweeping beam.
  const [ax, ay] = lighthouse(p, lx, rock(lx) + h * 0.01, h * 0.5, fl);
  const spin = t * 0.75;
  const [dir, toward] = [Math.sin(spin), Math.cos(spin)];
  const reach = Math.abs(dir) ** 0.6;
  if (reach > 0.05) {
    const len = (dir < 0 ? ax - w * 0.32 : w - ax) * reach;
    if (len > 2) {
      const [x0, x1] = dir < 0 ? [ax - len, ax] : [ax, ax + len];
      const d = (x: number) => clamp(Math.abs(x - ax) / len, 0, 1);
      const angle = dir < 0 ? 270 : 90;
      const spread = h * 0.16;
      p.band(x0, x1, r, (x) => ay - h * 0.03 - spread * 1.6 * d(x), (x) => ay + h * 0.03 + spread * 1.1 * d(x), grad(angle, LAMP, 0.16 * reach, LAMP, 0));
      p.band(x0, x1, r, (x) => ay - h * 0.015 - spread * d(x), (x) => ay + h * 0.015 + spread * 0.6 * d(x), grad(angle, 0xfffbeb, 0.55 * reach, 0xfffbeb, 0));
    }
  }
  const flare = clamp((toward - 0.6) / 0.4, 0, 1) ** 2;
  p.glow(ax, ay, h * (0.22 + flare * 0.35), LAMP, 0.5 + flare * 0.4);
  if (flare > 0.02) {
    p.sparkle(ax, ay, h * 0.15 * flare, 0, solid(0xffffff, flare));
  }
  p.glowBox(ax - h * 0.2, horizon + h * 0.06, h * 0.35, h * 0.05, LAMP, 0.12 + flare * 0.25);
  rain(p, w * 0.34, w - r, 12, h * 0.26, 1, 2.1, 0.3, 0.5, w * 0.12, 40, t);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const [fl, seed] = lightning(t, 0.27, 0.4);
  const lit = (color: number, k: number) => mix(color, FLASH, Math.min(fl, 1) * k);
  if (!front) {
    p.glow(c, c, c * 1.5, 0x6366f1, 0.25 + fl * 0.45);
    for (let i = 0; i < 8; i++) {
      const life = remEuclid(t * 1.5 + hash(i, 28), 1);
      const x = s * (hash(i, 29) * 1.5 - 0.15) - life * s * 0.2;
      const y = s * (-0.3 + life * 1.5);
      p.translated(x, y, (p) => p.line([[0, 0], [-s * 0.04, s * 0.14]], Math.max(s * 0.012, 0.5), grad(180, RAIN, 0, RAIN, 0.55)));
    }
    // A ring of storm clouds, lit from above, swelling slowly.
    p.ring(c, c, c + w * 1.3, w * 1.3, lit(0x1a2238, 0.3), 1);
    const n = s >= 60 ? 13 : 10;
    for (let row = 0; row < 2; row++) {
      for (let i = 0; i < n; i++) {
        const turn = row === 0 ? 0.04 : -0.03;
        const a = ((i + row * 0.5) / n) * TAU + t * turn;
        const swell = 1 + 0.07 * Math.sin(t * 0.8 + i * 1.7 + row);
        // Heavier over the top, thinner underneath.
        const weight = 0.75 + 0.5 * Math.max(-Math.sin(a), 0);
        const puff = w * (1.45 + hash(i, 10 + row) * 0.6) * (row === 0 ? 1 : 0.78) * swell * weight;
        const [x, y] = polar(c, c, a, c + w * (row === 0 ? 1.6 : 1.05));
        // One mass lit from above: puffs over the top are lighter.
        const up = -Math.sin(a) * 0.5 + 0.5;
        const base = row === 0 ? mix(0x161d30, 0x4a5980, up) : mix(0x222b45, 0x5e6e96, up);
        p.circle(x, y, puff, grad(180, lit(mix(base, 0xa5b4d8, 0.12), 0.6), 1, lit(mix(base, 0x0b1020, 0.2), 0.4), 1));
        if (row === 0 && s >= 30 && up > 0.6) {
          // Light catching the top of the upper billows.
          p.circle(x - puff * 0.2, y - puff * 0.32, puff * 0.48, solid(lit(0x8b9bc0, 0.6), (0.28 * (up - 0.6)) / 0.4));
        }
      }
    }
    // A dark edge with a charged line hugging the photo.
    p.ring(c, c, c + w * 0.4, w * 0.4, lit(NIGHT, 0.2), 1);
    p.ring(c, c, c + w * 0.55, w * 0.5, INDIGO, 0.12 + fl * 0.2);
    p.ring(c, c, c + w * 0.24, Math.max(w * 0.16, 0.5), VOLT, 0.5 + fl * 0.45);
    // Electric arcs crackling around the ring.
    const tick = usize(t * 14);
    for (let k = 0; k < 3; k++) {
      const rate = 0.45 + k * 0.13;
      const run = t * rate + k * 0.37;
      const life = remEuclid(run, 1);
      const on = life < 0.5 ? Math.sin((life / 0.5) * PI) : 0;
      const a = Math.min(Math.max(on, Math.min(fl, 1)) * (0.6 + 0.4 * hash(tick + k * 7, 72)), 1);
      if (a < 0.03) continue;
      const a0 = hash(usize(Math.max(run, 0)) * 3 + k, 70) * TAU;
      const span = 0.6 + hash(usize(Math.max(run, 0)) * 3 + k, 73) * 0.5;
      const arc: Pt[] = [];
      for (let j = 0; j <= 9; j++) {
        const f = j / 9;
        const jitter = (hash(tick * 11 + j + k * 101, 71) - 0.5) * w * 1.5 * Math.sin(f * PI);
        arc.push(polar(c, c, a0 + span * f, c + w * 0.95 + jitter));
      }
      const [hx, hy] = arc[4];
      p.glow(hx, hy, w * 2.4, INDIGO, 0.35 * a);
      p.line(arc, w * 1.4, solid(INDIGO, 0.18 * a));
      p.line(arc, w * 0.6, solid(VOLT, 0.6 * a));
      p.line(arc, Math.max(w * 0.2, 0.6), solid(0xffffff, a));
    }
  } else {
    // A thundercloud over the upper right of the rim, lit from above...
    const bob = Math.sin(t * 0.5) * s * 0.015;
    const [x, y] = [c + c * 0.62 + bob, c - c * 0.88];
    const k = s * 0.5;
    // ...striking down past the side of the photo.
    if (fl > 0.04) {
      const [x0, y0] = [x + k * 0.12, y + k * 0.1];
      p.glow(s * 1.1, s * 0.45, s * 0.35, VOLT, fl * 0.6);
      strike(p, x0, y0, s * 1.24, s * 0.86, Math.max(s * 0.022, 0.7), seed, 1, Math.min(fl, 1));
    }
    p.glow(x, y, k * 0.6, VOLT, 0.15 + fl * 0.3);
    p.rect(x - k * 0.5, y - k * 0.1, k, k * 0.26, k * 0.13, grad(180, lit(0x56668c, 0.6), 1, lit(0x1a2238, 0.4), 1));
    const puffs: [number, number, number, number][] = [
      [-0.17, -0.07, 0.19, 0x7383a8],
      [0.1, -0.15, 0.25, 0x67779e],
      [0.33, -0.01, 0.14, 0x56668c],
    ];
    for (const [u, v, rr, top] of puffs) {
      p.circle(x + u * k, y + v * k, rr * k, grad(180, lit(top, 0.6), 1, lit(0x2a3550, 0.4), 1));
    }
    if (k >= 16) {
      const rim: Pt[] = [];
      for (let i = 0; i <= 10; i++) rim.push([x - k * 0.42 + (k * 0.84 * i) / 10, y + k * 0.16]);
      p.line(rim, Math.max(k * 0.025, 0.5), solid(lit(RIM, 0.8), 0.5 + fl * 0.4));
    }
    // Sparks jumping on the rim now and then.
    const tick = usize(t * 12);
    for (let i = 0; i < 2; i++) {
      const life = remEuclid(t * 0.8 + i * 0.5, 1);
      if (life > 0.3) continue;
      const n = usize(t * 0.8 + i * 0.5) * 2 + i;
      const a = FRAC_PI_2 + (hash(n, 74) - 0.5) * 2.4 + (i === 0 ? 0 : PI);
      const zig: Pt[] = [];
      for (let j = 0; j <= 4; j++) {
        const f = j / 4;
        const jitter = (hash(tick * 5 + j + i * 31, 75) - 0.5) * w * 1.2;
        zig.push(polar(c, c, a + (f - 0.5) * 0.35, c + w * 0.3 + jitter));
      }
      const alpha = Math.sin((life / 0.3) * PI);
      p.line(zig, w * 0.5, solid(VOLT, 0.5 * alpha));
      p.line(zig, Math.max(w * 0.16, 0.5), solid(0xffffff, alpha));
    }
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const [fl, seed] = lightning(t, 0.21, 0.13);
  const lit = (color: number, k: number) => mix(color, FLASH, Math.min(fl, 1) * k);
  // The whole card lights up with each strike.
  p.rect(0, 0, w, h, radius, grad(180, FLASH, fl * 0.14, FLASH, fl * 0.04));
  // Heavy clouds hanging from the top.
  const drift = t * 0.012;
  const clouds = (x: number) => billows(x, 0, 28, 72, drift, 77);
  p.band(0, w, radius, () => 0, clouds, grad(180, lit(SLATE, 0.3), 0.55, lit(STEEL, 0.5), 0.4));
  // A distant bolt down one side of the card.
  if (fl > 0.05) {
    const left = hash(seed, 80) < 0.5;
    let x = left ? w * (0.05 + hash(seed, 81) * 0.12) : w * (0.83 + hash(seed, 81) * 0.12);
    x = clamp(x, radius, Math.max(w - radius, radius));
    const end: Pt = [x + (hash(seed, 82) - 0.5) * 40, h * (0.38 + hash(seed, 83) * 0.25)];
    const path = boltPath(x, 14, end[0], end[1], 9, 10, seed);
    drawBolt(p, path, 0.9, Math.min(fl, 1) * 0.35);
  }
  // Rain at two depths.
  const [lo, hi] = [radius, Math.max(w - radius, radius)];
  rain(p, lo, hi, 22, 12, 0.7, 0.38, 0.22, 0.14, 0, 90, t);
  rain(p, lo, hi, 10, 22, 0.9, 0.62, 0.26, 0.2, 0, 95, t);
  // Mist along the bottom, and puddles rippling.
  p.glowBox(w * 0.3, h, w * 0.4, 22, MIST, 0.12);
  p.glowBox(w * 0.75, h, w * 0.35, 18, MIST, 0.1);
  for (let i = 0; i < 5; i++) {
    const run = t * (0.55 + hash(i, 84) * 0.25) + hash(i, 85);
    const life = remEuclid(run, 1);
    const n = usize(Math.max(run, 0)) * 5 + i;
    const x = lo + 12 + Math.max(hi - lo - 24, 0) * hash(n, 86);
    const y = h - radius * 0.6 - 4 - hash(n, 87) * 14;
    const rx = 2 + life * 13;
    const ring = Pen.ellipsePoints(x, y, rx, rx * 0.28, 0, 0, TAU, 18);
    p.line(ring, 0.8, solid(RAIN, (1 - life) ** 2 * 0.3));
    if (life < 0.5) {
      const inner = Pen.ellipsePoints(x, y, rx * 0.5, rx * 0.14, 0, 0, TAU, 12);
      p.line(inner, 0.6, solid(RAIN, (1 - life * 2) * 0.25));
    }
  }
  // Faint electric glints in the clouds.
  const tick = usize(t * 1.7);
  if (hash(tick, 88) > 0.6) {
    const x = lo + (hi - lo) * hash(tick, 89);
    p.glowBox(x, 14, 50, 16, FLASH, (1 - fract(t * 1.7)) * 0.18);
  }
}
