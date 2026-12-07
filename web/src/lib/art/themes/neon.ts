// Neon: a synthwave sunset with wireframe mountains, a palm tree and a glowing grid;
// neon tubes around the avatar with a spark running on them; the card's edge a tube too.

import { Pen, bezier, fade, grad, hash, mix, polar, solid, wave, TAU, PI, FRAC_PI_2 } from '../pen';
import type { Pt } from '../pen';

/** `x as usize`: truncates toward zero and saturates negatives to 0. */
const usize = (x: number) => Math.max(0, Math.trunc(x));

/** The theme's accent, which the card's grid is drawn in. */
const ACCENT = 0xf0abfc;

/** Twinkling dots, brighter towards the right. */
function stars(p: Pen, count: number, from: number, salt: number, t: number, color: number): void {
  const [w, h] = [p.w, p.h];
  for (let i = 0; i < count; i++) {
    const x = w * (from + hash(i, salt) * (0.98 - from));
    const y = h * (0.08 + hash(i, salt + 1) * 0.84);
    const twinkle = wave(t * (1 + hash(i, salt + 2) * 2.5) + i * 1.7) ** 2;
    const size = 0.45 + hash(i, salt + 3) * 0.75;
    p.circle(x, y, size, solid(color, (0.2 + twinkle * 0.7) * (x / w) ** 0.7));
  }
}

/** Neon sign flicker: mostly lit, with a quick double blink every few seconds. */
function signFlicker(t: number, salt: number): number {
  const cycle = (t * 0.23 + salt) % 1;
  return (cycle >= 0 && cycle < 0.018) || (cycle >= 0.03 && cycle < 0.042) ? 0.25 : 1;
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const beat = wave(t * 2.2);
  const flicker = signFlicker(t, 0.3);
  p.rect(0, 0, w, h, r, grad(90, 0x1e1b4b, 0.12, 0x2e1065, 0.92));
  stars(p, 12, 0.4, 80, t, 0xfbcfe8);
  const horizon = h * 0.64;
  const [sx, sr] = [w - h * 1.15, h * 0.42];
  const cy = horizon - sr * 0.15;
  p.glow(sx, cy, sr * 2.8, 0xec4899, 0.45 + beat * 0.2);
  // Sun cut in slices that thin out towards the horizon.
  const top = cy - sr;
  const slices: [number, number][] = [[0, 0.52], [0.56, 0.68], [0.73, 0.82], [0.88, 0.95], [1.02, 1.08]];
  for (const [a, b] of slices) {
    const [y0, y1] = [top + a * sr, Math.min(top + b * sr, horizon)];
    if (y1 <= y0) continue;
    const half = (y: number) => Math.sqrt(Math.max(sr * sr - (y - cy) ** 2, 0));
    const points: Pt[] = [];
    for (let i = 0; i <= 8; i++) {
      const y = y0 + ((y1 - y0) * i) / 8;
      points.push([sx + half(y), y]);
    }
    for (let i = 8; i >= 0; i--) {
      const y = y0 + ((y1 - y0) * i) / 8;
      points.push([sx - half(y), y]);
    }
    const [c0, c1] = [mix(0xfde047, 0xf472b6, a / 1.1), mix(0xfde047, 0xf472b6, b / 1.1)];
    p.poly(points, grad(180, c0, 1, c1, 1));
  }
  // Wireframe mountains in front of the sun, on both sides.
  {
    const [x0, x1] = [w * 0.38, sx - sr * 0.4];
    if (x1 > x0 + 4) {
      const ridge: Pt[] = [];
      for (let i = 0; i <= 8; i++) {
        const f = i / 8;
        const lift = i % 2 === 1 ? 0.3 * (0.6 + hash(i, 81) * 0.6) : 0.075 * hash(i, 82);
        ridge.push([x0 + (x1 - x0) * f, horizon - h * lift * Math.max(Math.sin(f * PI), 0.2)]);
      }
      p.poly([...ridge, [x1, horizon], [x0, horizon]], grad(180, 0x1e1b4b, 0.95, 0x2e1065, 0.95));
      p.neon([ridge], 0.7, 0x22d3ee, 0.55 * flicker);
    }
  }
  // And low ones on the far side, behind the palm.
  {
    const [x0, x1] = [sx + sr * 0.35, w - r];
    if (x1 > x0 + h * 0.3) {
      const ridge: Pt[] = [];
      for (let i = 0; i <= 4; i++) {
        const f = i / 4;
        ridge.push([x0 + (x1 - x0) * f, horizon - h * (i % 2 === 1 ? 0.12 + hash(i, 83) * 0.06 : 0.03)]);
      }
      p.poly([...ridge, [x1, horizon], [x0, horizon]], solid(0x1e1b4b, 0.96));
      p.neon([ridge], 0.7, 0xf472b6, 0.6 * flicker);
    }
  }
  // Neon floor.
  p.strip(w * 0.34, w, horizon, h, r, grad(90, 0x3b0764, 0, 0x1e1b4b, 0.95));
  const [vx, spread] = [sx, h * 1.3];
  for (let i = -6; i <= 6; i++) {
    const bottomX = vx + i * spread * 0.55;
    if (bottomX < w * 0.3) continue;
    const fromX = vx + i * h * 0.12;
    p.line([[fromX, horizon], [bottomX, h + 2]], 0.9, grad(180, 0xf0abfc, 0.15, 0xf0abfc, 0.75));
  }
  for (let j = 0; j < 5; j++) {
    const f = (j + ((t * 0.9) % 1)) / 5;
    const y = horizon + (h - horizon) * f * f;
    p.strip(w * 0.36, w, y - 0.45, y + 0.45, r, grad(90, 0xf0abfc, 0, 0xf0abfc, 0.25 + f * 0.6));
  }
  p.glowBox(w * 0.78, horizon, w * 0.25, h * 0.1, 0x22d3ee, (0.5 + beat * 0.3) * flicker);
  p.strip(w * 0.34, w, horizon - 1.4, horizon + 1.4, r, grad(90, 0x22d3ee, 0, 0x22d3ee, 0.35 * flicker));
  p.strip(w * 0.34, w, horizon - 0.6, horizon + 0.6, r, grad(90, 0x67e8f9, 0, 0xcffafe, flicker));
  // A palm tree against the sky, at the right.
  const [px, base] = [w - r - h * 0.42, h + 1];
  const sway = Math.sin(t * 0.8) * h * 0.02;
  const trunk = bezier([px, base], [px - h * 0.02, h * 0.6], [px + h * 0.12, h * 0.35], [px + h * 0.08 + sway, h * 0.16], 10);
  p.line(trunk, Math.max(h * 0.07, 1), solid(0x0f0524, 0.95));
  const [tx, ty] = trunk[10];
  [-2.7, -2.15, -1.6, -1.05, -0.45, 0.15].forEach((a0, k) => {
    const a = a0 + Math.sin(t * 1.1 + k) * 0.06;
    p.leaf(tx, ty, h * (0.36 + (k % 2) * 0.06), h * 0.07, a, solid(0x0f0524, 0.95));
  });
  p.neon([trunk], 0.5, 0xf472b6, 0.35 * flicker);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  // Width of the main ring, which hugs the photo from the outside.
  const w = Math.max(s * 0.07, 1.6);
  if (front) {
    const tick = usize(t * 2.5);
    const life = t * 2.5 - Math.trunc(t * 2.5);
    if (life < 0.5) {
      const [x, y] = polar(c, c, hash(tick, 19) * TAU, c + w * 1.55);
      const k = Math.sin(life * 2 * PI);
      p.glow(x, y, s * 0.12, 0xff2e97, k * 0.8);
      p.sparkle(x, y, s * 0.07 * k, 0.4, solid(0xffffff, k));
    }
    // Sparks falling off the tube now and then.
    for (let i = 0; i < 3; i++) {
      const life = (t * 0.9 + i / 3) % 1;
      const n = usize(t * 0.9 + i / 3) * 3 + i;
      const a = FRAC_PI_2 + (hash(n, 76) - 0.5) * 1.6;
      const [x0, y0] = polar(c, c, a, c + w * 1.55);
      const [x, y] = [x0 + (hash(n, 77) - 0.5) * s * 0.2 * life, y0 + life * life * s * 0.35];
      p.circle(x, y, Math.max(s * 0.012, 0.5), solid(0xffe4f2, fade(life)));
    }
  } else {
    const beat = wave(t * 2.4);
    const flicker = signFlicker(t, 0.6);
    p.glow(c, c, c * 1.6, 0xff2e97, (0.35 + beat * 0.3) * flicker);
    // Two tubes: a pink one hugging the photo and a thin cyan one outside it.
    const tubes: [number, number, number, number][] = [
      [c + w * 1.15, w * 0.8, 0xff2e97, flicker],
      [c + w * 2.3, w * 0.35, 0x22d3ee, 0.9],
    ];
    for (const [radius, width, color, alpha] of tubes) {
      p.ring(c, c, radius + width * 2, width * 4, color, alpha * 0.08);
      p.ring(c, c, radius + width * 0.9, width * 1.8, color, alpha * 0.2);
      p.ring(c, c, radius + width * 0.5, width, color, alpha);
      p.ring(c, c, radius + width * 0.2, width * 0.4, mix(color, 0xffffff, 0.75), alpha);
    }
    // Dashes turning around the cyan tube (far enough apart to share paths).
    const dashes: Pt[][] = [];
    for (let i = 0; i < 6; i++) {
      const a = (i / 6) * TAU - t * 0.6;
      const dash: Pt[] = [];
      for (let k = 0; k < 9; k++) dash.push(polar(c, c, a + k * 0.05, c + w * 3));
      dashes.push(dash);
    }
    p.neon(dashes, w * 0.32, 0x22d3ee, 0.85);
    // A spark running around the pink tube.
    const head = t * 2.2;
    p.trail(c, c, c + w * 1.55, head, 1.4, w * 0.5, 0xffe4f2, 0.9 * flicker);
    const [x, y] = polar(c, c, head, c + w * 1.55);
    p.glow(x, y, s * 0.1, 0xff2e97, 0.8 * flicker);
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const accent = ACCENT;
  const flicker = signFlicker(t, 0.1);
  const horizon = h * 0.72;
  const vx = w * 0.5;
  // A sun setting behind the grid and stars above it.
  p.glowBox(vx, horizon, w * 0.35, h * 0.12, 0xec4899, 0.22);
  for (let i = 0; i < 18; i++) {
    const [x, y] = [radius + (w - radius * 2) * hash(i, 46), h * 0.6 * hash(i, 47)];
    const twinkle = wave(t * (0.8 + hash(i, 48) * 2) + i * 1.7) ** 2;
    p.circle(x, y, 0.5 + hash(i, 49) * 0.6, solid(0xfbcfe8, 0.1 + twinkle * 0.3));
  }
  for (let i = -7; i <= 7; i++) {
    // Each line runs from the horizon towards the viewer, cut before the
    // rounded corners.
    const [ax, bx] = [vx + i * 6, vx + i * 60];
    const [lo, hi] = [radius, w - radius];
    const reach = bx < lo ? (lo - ax) / (bx - ax) : bx > hi ? (hi - ax) / (bx - ax) : 1;
    const end: Pt = [ax + (bx - ax) * reach, horizon + (h - 2 - horizon) * reach];
    p.line([[ax, horizon], end], 0.8, grad(180, accent, 0, accent, 0.3 * Math.max(reach, 0.3)));
  }
  for (let j = 0; j < 6; j++) {
    const f = (j + ((t * 0.5) % 1)) / 6;
    const y = horizon + (h - horizon) * f * f;
    p.strip(0, w, y - 0.4, y + 0.4, radius, solid(accent, 0.28 * f));
  }
  p.strip(0, w, horizon - 1.5, horizon + 1.5, radius, grad(90, 0x22d3ee, 0, 0x22d3ee, 0.25 * flicker));
  p.strip(0, w, horizon - 0.5, horizon + 0.5, radius, solid(0xcffafe, 0.5 * flicker));
  // The card's edge is a neon tube too.
  const edges: [number, number, number][] = [[0, 5, 0.06], [1, 2.5, 0.14], [1.5, 1.2, 0.45]];
  for (const [inset, width, alpha] of edges) {
    p.frame(inset, inset, w - inset * 2, h - inset * 2, radius - inset, width, 0xff2e97, alpha * flicker);
  }
}
