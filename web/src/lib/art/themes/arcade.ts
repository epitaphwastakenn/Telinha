// Arcade: a little Space Invaders cabinet. The nameplate is a pixel scene where a big
// glossy invader marches in pixel steps while a cannon below takes shots at it (with a
// score counting up); the avatar border is a pixel ring of chasing lights and blinking
// marquee bulbs with the invader peeking over it; the card drifts pixel stars and a
// tiny marching formation.

import { Pen, cycle, grad, hash, polar, solid, wave, mix, remEuclid, clamp, TAU, PI, FRAC_PI_2 } from '../pen';

const INVADER: [string[], string[]] = [
  [
    '..X.....X..',
    '...X...X...',
    '..XXXXXXX..',
    '.XX.XXX.XX.',
    'XXXXXXXXXXX',
    'X.XXXXXXX.X',
    'X.X.....X.X',
    '...XX.XX...',
  ],
  [
    '..X.....X..',
    'X..X...X..X',
    'X.XXXXXXX.X',
    'XXX.XXX.XXX',
    'XXXXXXXXXXX',
    '.XXXXXXXXX.',
    '..X.....X..',
    '.X.......X.',
  ],
];

const SQUID: [string[], string[]] = [
  ['...XX...', '..XXXX..', '.XXXXXX.', 'XX.XX.XX', 'XXXXXXXX', '..X..X..', '.X.XX.X.', 'X.X..X.X'],
  ['...XX...', '..XXXX..', '.XXXXXX.', 'XX.XX.XX', 'XXXXXXXX', '.X.XX.X.', 'X......X', '.X....X.'],
];

const CANNON: string[] = ['...X...', '..XXX..', 'XXXXXXX', 'XXXXXXX'];

type Rect4 = [number, number, number, number];

/** 3x5 pixel digits as rectangles (x, y, w, h) on their grid. */
const DIGITS: Rect4[][] = [
  [[0, 0, 3, 1], [0, 4, 3, 1], [0, 1, 1, 3], [2, 1, 1, 3]],
  [[1, 0, 1, 5], [0, 0, 1, 1], [0, 4, 3, 1]],
  [[0, 0, 3, 1], [2, 1, 1, 1], [0, 2, 3, 1], [0, 3, 1, 1], [0, 4, 3, 1]],
  [[2, 0, 1, 5], [0, 0, 2, 1], [0, 2, 2, 1], [0, 4, 2, 1]],
  [[0, 0, 1, 3], [2, 0, 1, 5], [1, 2, 1, 1]],
  [[0, 0, 3, 1], [0, 1, 1, 1], [0, 2, 3, 1], [2, 3, 1, 1], [0, 4, 3, 1]],
  [[0, 0, 3, 1], [0, 1, 1, 4], [1, 2, 2, 1], [2, 3, 1, 1], [1, 4, 2, 1]],
  [[0, 0, 3, 1], [2, 1, 1, 4]],
  [[0, 0, 1, 5], [2, 0, 1, 5], [1, 0, 1, 1], [1, 2, 1, 1], [1, 4, 1, 1]],
  [[0, 0, 3, 1], [0, 1, 1, 2], [2, 1, 1, 4], [1, 2, 1, 1], [0, 4, 2, 1]],
];

/** "1UP" in the same 3x5 font. */
const ONE_UP: Rect4[][] = [
  [[1, 0, 1, 5], [0, 0, 1, 1], [0, 4, 3, 1]],
  [[0, 0, 1, 5], [2, 0, 1, 5], [1, 4, 1, 1]],
  [[0, 0, 1, 5], [1, 0, 2, 1], [2, 1, 1, 1], [1, 2, 2, 1]],
];

const NEON: number[] = [0x22d3ee, 0xa78bfa, 0xf472b6, 0xfacc15, 0xa3e635];

/** Rust `f32 as usize`: truncates toward zero and saturates negatives to 0. */
const usize = (x: number) => Math.max(0, Math.trunc(x));
/** Rust `f32::fract`. */
const fract = (x: number) => x - Math.trunc(x);

/**
 * Pixel sprite with its top-left at (x, y) and pixels `q` wide, each row tinted from
 * `top` to `bottom` so it reads as lit from above. Runs of pixels merge into one quad.
 */
function shaded(p: Pen, rows: string[], x: number, y: number, q: number, top: number, bottom: number, alpha: number) {
  const last = Math.max(Math.max(rows.length - 1, 0), 1);
  // Opaque rows overlap a hair so no seam shows between them.
  const seam = alpha >= 0.99 ? Math.min(q * 0.12, 0.5) : 0;
  rows.forEach((line, row) => {
    const color = mix(top, bottom, row / last);
    let col = 0;
    while (col < line.length) {
      if (line[col] !== 'X') {
        col += 1;
        continue;
      }
      const start = col;
      while (col < line.length && line[col] === 'X') col += 1;
      p.rect(x + start * q, y + row * q, (col - start) * q, q + seam, 0, solid(color, alpha));
    }
  });
}

/** Pixel glyph (rectangles on a 3x5 grid) with its top-left at (x, y). */
function glyph(p: Pen, rects: Rect4[], x: number, y: number, q: number, color: number, alpha: number) {
  for (const [gx, gy, gw, gh] of rects) {
    p.rect(x + gx * q, y + gy * q, gw * q, gh * q, 0, solid(color, alpha));
  }
}

/**
 * Side step of the marching invaders (in pixels of the sprite) at `step`: six steps
 * one way, six back.
 */
function march(step: number): number {
  const k = remEuclid(step, 12);
  return (k < 6 ? k : 12 - k) - 3;
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Deep space, darker on the left where the name sits, with a purple haze low down.
  p.rect(0, 0, w, h, r, grad(90, 0x020617, 0.2, 0x1e1b4b, 0.96));
  p.rect(0, 0, w, h, r, grad(180, 0x312e81, 0, 0x86198f, 0.3));

  const q = Math.max(Math.round(h * 0.06), 1);
  const step = Math.floor(t * 3);
  const frame = usize(remEuclid(step, 2));
  const home = w - r * 0.5 - h * 1.05;
  const ix = home - 5.5 * q + march(step) * q;
  const iy = Math.max(h * 0.34 - 4 * q, 1);
  const left = home - 8.5 * q;

  // Shots: the cannon fires, the laser climbs, the invader flashes and sparks fly.
  const period = 1.9;
  const shots = Math.floor(t / period);
  const phase = fract(t / period);
  const travel = 0.16;
  const hitAt = (shots + travel) * period;
  const target = home + march(Math.floor(hitAt * 3)) * q;
  const flash = phase >= travel ? Math.exp(-(phase - travel) / 0.045) : 0;

  p.glowBox(w * 0.82, h * 1.05, w * 0.3, h * 0.45, 0xc026d3, 0.32);
  p.glow(home, iy + 4 * q, h * 0.95, 0x0891b2, 0.32 + flash * 0.2);
  p.glow(home, iy + 4 * q, h * 0.5, 0x22d3ee, 0.3 + flash * 0.35);

  // Pixel stars streaming past at two depths, fading in from the left.
  const from = w * 0.3;
  const span = Math.max(w - from, 1);
  const reveal = (x: number) => clamp((x - from) / Math.max(w * 0.2, 1), 0, 1);
  for (let i = 0; i < 18; i++) {
    const near = i % 3 === 0;
    const speed = h * (near ? 0.55 + hash(i, 2) * 0.3 : 0.12 + hash(i, 2) * 0.12);
    const x = from + remEuclid(hash(i, 1) * span - t * speed, span);
    const y = h * (0.08 + hash(i, 3) * 0.84);
    const size = near ? Math.max(q * 0.5, 1) : Math.max(q * 0.28, 0.8);
    const twinkle = 0.35 + 0.65 * wave(t * (2 + hash(i, 4) * 3) + i);
    const color = near && i % 2 === 0 ? 0xf9a8d4 : 0xe0e7ff;
    p.rect(x, y, size, size, 0, solid(color, twinkle * reveal(x) * (near ? 0.9 : 0.55)));
  }
  // Two big twinkling cross stars, clear of the score, the squids and the cannon.
  for (let i = 0; i < 2; i++) {
    const [x, y] = i === 0 ? [Math.max(left - h * 1.6, w * 0.4), h * 0.76] : [w - r * 0.8 - h * 0.18, h * 0.2];
    const k = wave(t * (1.3 + i * 0.4) + i * 2) ** 3;
    const [len, thick] = [q * (0.8 + k * 1.2), Math.max(q * 0.34, 0.7)];
    const alpha = (0.25 + k * 0.75) * reveal(x);
    p.rect(x - len, y - thick / 2, len * 2, thick, 0, solid(0xffffff, alpha * 0.8));
    p.rect(x - thick / 2, y - len, thick, len * 2, 0, solid(0xffffff, alpha * 0.8));
  }

  // The score, counting up with every hit.
  const qd = Math.max(Math.round(h * 0.025), 1);
  const digitsW = 5 * 4 * qd;
  const labelW = 3 * 4 * qd + qd * 2;
  // Rows keep the name on the left; a banner (tall for its width) has its top left free.
  const minX = h > w * 0.25 ? w * 0.08 : w * 0.3;
  const room = left - h * 0.25 - minX;
  const showLabel = room >= digitsW + labelW;
  if (room >= digitsW) {
    const total = digitsW + (showLabel ? labelW : 0);
    const sx = Math.max(left - h * 0.25 - total, minX);
    const sy = Math.max(h * 0.1, r * 0.3);
    const score = 1250 + (remEuclid(Math.trunc(shots), 1900) + (phase >= travel ? 1 : 0)) * 50;
    let x = sx;
    if (showLabel) {
      for (const g of ONE_UP) {
        glyph(p, g, x, sy, qd, 0xf472b6, 0.9);
        x += 4 * qd;
      }
      x += qd * 2;
    }
    const shine = mix(0xfde68a, 0xffffff, flash);
    p.glowBox(x + digitsW / 2, sy + 2.5 * qd, digitsW * 0.6, qd * 3, 0xfacc15, 0.18 + flash * 0.3);
    for (let k = 0; k < 5; k++) {
      const digit = remEuclid(Math.floor(score / 10 ** (4 - k)), 10);
      glyph(p, DIGITS[digit], x, sy, qd, shine, 0.95);
      x += 4 * qd;
    }
  }

  // A back row of little squids marching along, dim and far.
  if (h >= 52) {
    const q2 = Math.max(Math.round(h * 0.028), 1);
    // On a banner they keep clear of the avatar in its lower left.
    const clear = h > w * 0.25 ? w * 0.42 : w * 0.32;
    for (let j = 0; j < 2; j++) {
      const base = left - h * 0.3 - (j + 1) * 12 * q2;
      if (base - 3 * q2 < clear) break;
      const x = base + march(step) * q2;
      shaded(p, SQUID[frame], x, h * 0.52, q2, 0xc4b5fd, 0x7c3aed, 0.5);
    }
  }

  // The ground and the cannon gliding along it.
  const qs = Math.max(Math.round(h * 0.04), 1);
  const ground = h - Math.max(h * 0.06, 1.5);
  p.strip(w * 0.36, w, ground, ground + qs * 0.5, r, grad(90, 0xa3e635, 0, 0xa3e635, 0.7));
  const shipX = home + Math.sin(t * 1.1) * q * 3;
  const recoil = phase < 0.06 ? qs * 0.5 : 0;
  const shipY = ground - 4 * qs + recoil;
  p.glow(shipX, shipY + 2 * qs, qs * 6, 0x84cc16, 0.45);
  shaded(p, CANNON, shipX - 3.5 * qs + qs * 0.4, shipY + qs * 0.4, qs, 0x1a2e05, 0x1a2e05, 0.8);
  shaded(p, CANNON, shipX - 3.5 * qs, shipY, qs, 0xecfccb, 0x4d7c0f, 1);
  p.rect(shipX - 3.5 * qs, shipY + 2 * qs, 7 * qs, Math.max(qs * 0.35, 0.6), 0, solid(0xf7fee7, 0.7));
  const impact: [number, number] = [iy + 6 * q, target];
  const firedX = clamp(home + Math.sin(shots * period * 1.1) * q * 3, impact[1] - 3.5 * q, impact[1] + 3.5 * q);
  if (phase < 0.07) {
    p.glow(shipX, shipY, qs * 3.5, 0xfef9c3, 0.8 * (1 - phase / 0.07));
  }
  if (phase < travel) {
    const k = phase / travel;
    const head = shipY - (shipY - impact[0]) * k;
    const len = Math.min(q * 2.4, shipY - head + q);
    const thick = Math.max(q * 0.45, 1);
    p.glow(firedX, head + len * 0.4, q * 2.2, 0xfde047, 0.6);
    p.rect(firedX - thick / 2, head, thick, len, thick / 2, grad(180, 0xffffff, 1, 0xfde047, 0.5));
  }

  // The invader: an extruded shadow, its body lit from above, glowing eyes.
  const flashMix = (c: number) => mix(c, 0xffffff, flash * 0.75);
  shaded(p, INVADER[frame], ix + q * 0.5, iy + q * 0.5, q, 0x155e75, 0x0c1445, 0.95);
  shaded(p, INVADER[frame], ix, iy, q, flashMix(0xcffafe), flashMix(0x0891b2), 1);
  p.rect(ix + 2 * q, iy + 2 * q, 2 * q, Math.max(q * 0.3, 0.6), 0, solid(0xffffff, 0.7));
  const blink = 0.55 + 0.45 * wave(t * 4);
  for (const col of [3, 7]) {
    const [ex, ey] = [ix + col * q, iy + 3 * q];
    p.glow(ex + q / 2, ey + q / 2, q * 2.2, 0xf472b6, 0.6 * blink);
    p.rect(ex, ey, q, q, 0, solid(mix(0xf472b6, 0xffffff, 0.35 * blink), 1));
  }
  // Sparks flying off the hit.
  if (phase >= travel) {
    const life = Math.min((phase - travel) / 0.32, 1);
    if (life < 1) {
      for (let i = 0; i < 8; i++) {
        const a = (i / 8) * TAU + hash(usize(shots) + i, 9) * 0.5;
        const dist = h * 0.32 * life ** 0.6 * (0.7 + hash(i, 10) * 0.5);
        const size = Math.max(q * 0.7 * (1 - life * 0.6), 0.8);
        const color = [0xfde047, 0xffffff, 0xf472b6, 0x67e8f9][i % 4];
        const [x, y] = [firedX + Math.cos(a) * dist, impact[0] + Math.sin(a) * dist * 0.8];
        p.rect(x - size / 2, y - size / 2, size, size, 0, solid(color, 1 - life));
      }
    }
  }
  // A glint on the antenna now and then.
  const life = fract(t * 0.37 + 0.3);
  if (life < 0.3) {
    const k = Math.sin((life / 0.3) * PI);
    const [gx, gy] = [ix + 2.5 * q, iy + 0.5 * q];
    p.glow(gx, gy, q * 2.5, 0xffffff, k * 0.5);
    p.sparkle(gx, gy, q * 1.8 * k, life * 2, solid(0xffffff, k));
  }

  // CRT scanlines over the art.
  p.scanlines(w * 0.32, r, 0.28);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const q = Math.max(s * 0.055, 1.2);
  const ring = c + w * 0.95;
  const bezel = ring + q * 0.85;
  // The invader peeks over the top of the ring, a little to the right: its head shows
  // above the bezel, its legs hide behind it, and it bobs a pixel up and down.
  const qi = Math.max(s * 0.034, 0.6);
  const step = Math.floor(t * 2);
  const frame = usize(remEuclid(step, 2));
  const icx = c + s * 0.1;
  const dx = icx - c;
  const edge = c - Math.sqrt(Math.max(bezel * bezel - dx * dx, 0));
  const hop = frame === 0 ? qi : 0;
  const [ix, iy] = [icx - 5.5 * qi, edge + qi * 0.6 - 5 * qi - hop];
  const at = Math.atan2(iy + 3 * qi - c, dx);
  if (!front) {
    p.glow(c, c, c * 1.55, 0x7c3aed, 0.42);
    p.glow(c, c, c * 1.25, 0x22d3ee, 0.22);
    // The invader goes first, so the bezel hides its legs.
    p.glow(icx, iy + 3 * qi, qi * 7, 0x22d3ee, 0.55);
    shaded(p, INVADER[frame], ix, iy, qi, 0xcffafe, 0x0891b2, 1);
    p.rect(ix + 2 * qi, iy + 2 * qi, 2 * qi, Math.max(qi * 0.3, 0.5), 0, solid(0xffffff, 0.7));
    const blink = 0.55 + 0.45 * wave(t * 4);
    for (const col of [3, 7]) {
      p.glow(ix + (col + 0.5) * qi, iy + 3.5 * qi, qi * 1.8, 0xf472b6, 0.6 * blink);
      p.rect(ix + col * qi, iy + 3 * qi, qi, qi, 0, solid(mix(0xf472b6, 0xffffff, 0.35 * blink), 1));
    }
    // A dark bezel, then the pixel ring: blocks snapped to a grid, so the circle
    // comes out as a staircase, with two chasing lights running around it.
    p.ring(c, c, bezel, q * 1.7, 0x0b1030, 0.96);
    p.ring(c, c, c + w * 0.28, Math.max(w * 0.2, 0.6), 0x22d3ee, 0.75);
    const n = clamp(Math.ceil((TAU * ring) / q), 16, 96);
    let last: [number, number] = [NaN, NaN];
    let first: [number, number] = [NaN, NaN];
    const head = t * 2.6;
    for (let i = 0; i < n; i++) {
      const a = (i / n) * TAU - FRAC_PI_2;
      const [x, y] = polar(c, c, a, ring);
      const [gx, gy] = [c + Math.round((x - c) / q) * q, c + Math.round((y - c) / q) * q];
      if ((gx === last[0] && gy === last[1]) || (gx === first[0] && gy === first[1])) continue;
      if (i === 0) first = [gx, gy];
      last = [gx, gy];
      const behind = remEuclid(head - a, PI) / PI;
      const lit = Math.exp(-behind * 4);
      const color = cycle(NEON, i / n + t * 0.05);
      const k = q * 0.86;
      p.rect(
        gx - k / 2,
        gy - k / 2,
        k,
        k,
        k * 0.2,
        grad(180, mix(color, 0xffffff, 0.25 + lit * 0.65), 0.75 + lit * 0.25, mix(color, 0x0b1030, 0.3 * (1 - lit)), 0.85),
      );
    }
    // Marquee bulbs just outside, blinking in turns.
    const tick = Math.trunc(Math.floor(t * 2.5));
    const bulb = Math.max(q * 0.62, 0.9);
    for (let i = 0; i < 16; i++) {
      const a = (i / 16) * TAU - FRAC_PI_2 + PI / 16;
      const off = remEuclid(a - at + PI, TAU) - PI;
      if (Math.abs(off) < 0.5) continue;
      const [x, y] = polar(c, c, a, ring + q * 1.65);
      const on = remEuclid(i + tick, 2) === 0;
      const color = NEON[i % 4];
      if (on) {
        p.glow(x, y, bulb * 2.8, color, 0.6);
      }
      p.rect(x - bulb / 2, y - bulb / 2, bulb, bulb, bulb * 0.5, solid(on ? mix(color, 0xffffff, 0.5) : mix(color, 0x0b1030, 0.6), 1));
    }
  } else {
    // Its claws grip the bezel.
    const k = qi * 1.5;
    const y = edge - k * 0.35;
    for (const x of [ix - qi * 0.2, ix + 11 * qi + qi * 0.2 - k]) {
      p.rect(x, y, k, k, k * 0.25, grad(180, 0xcffafe, 1, 0x0891b2, 1));
    }
    // A glint on its antenna now and then.
    const life = fract(t * 0.45);
    if (life < 0.35) {
      const k = Math.sin((life / 0.35) * PI);
      const [gx, gy] = [ix + 2.5 * qi, iy + 0.5 * qi];
      p.glow(gx, gy, qi * 3, 0xffffff, k * 0.6);
      p.sparkle(gx, gy, qi * 2.2 * k, life * 2, solid(0xffffff, k));
    }
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Pixel stars drifting left at two depths.
  for (let i = 0; i < 24; i++) {
    const near = i % 4 === 0;
    const x = remEuclid(w * hash(i, 35) - t * (near ? 14 : 5 + hash(i, 36) * 4), w);
    const y = h * (0.05 + hash(i, 37) * 0.9);
    const size = near ? 2 : 1.3;
    const color = [0x22d3ee, 0xe0e7ff, 0xf472b6, 0xe0e7ff][i % 4];
    const edge = clamp(Math.min(x, w - x) / Math.max(radius, 1), 0, 1);
    p.rect(x, y, size, size, 0, solid(color, (0.12 + wave(t * 2 + i) * 0.3) * edge));
  }
  // A little formation marching on the right, under the banner.
  const qa = Math.max(Math.round(w * 0.0068), 1);
  const step = Math.floor(t * 1.5);
  const frame = usize(remEuclid(step, 2));
  const cell = 14 * qa;
  const fx = w - radius - 3 * cell + march(step) * qa * 0.7;
  const fy = h * 0.31;
  for (let row = 0; row < 2; row++) {
    for (let col = 0; col < 3; col++) {
      const x = fx + col * cell;
      const y = fy + row * 11 * qa;
      if (row === 0) {
        shaded(p, SQUID[frame], x + 1.5 * qa, y, qa, 0xc4b5fd, 0x7c3aed, 0.22);
      } else {
        shaded(p, INVADER[frame], x, y, qa, 0x67e8f9, 0x0891b2, 0.2);
      }
    }
  }
  // Pixel corners like the bezel of a cabinet screen.
  const [inset, arm, k] = [radius * 0.4 + 2, radius + 8, 2];
  for (const [sx, sy] of [[0, 0], [1, 0], [0, 1], [1, 1]]) {
    let x = sx === 0 ? inset : w - inset - arm;
    let y = sy === 0 ? inset : h - inset - k;
    p.rect(x, y, arm, k, 0, solid(0x22d3ee, 0.3));
    x = sx === 0 ? inset : w - inset - k;
    y = sy === 0 ? inset : h - inset - arm;
    p.rect(x, y, k, arm, 0, solid(0x22d3ee, 0.3));
  }
  // Marquee lights chasing along the bottom edge.
  const count = usize(clamp(Math.floor((w - radius * 2 - arm * 2) / 14), 0, 40));
  if (count >= 2) {
    const head = usize(t * 7) % count;
    const x0 = radius + arm;
    const x1 = w - radius - arm;
    for (let i = 0; i < count; i++) {
      const x = x0 + ((x1 - x0) * i) / (count - 1);
      const lit = 1 - Math.min(((i + count - head) % count) / 4, 1);
      const color = NEON[i % 4];
      if (lit > 0.3) {
        p.glow(x, h - inset - 1, 5, color, lit * 0.35);
      }
      p.rect(x - 1, h - inset - 2, 2, 2, 0.5, solid(color, 0.12 + lit * 0.4));
    }
  }
}
