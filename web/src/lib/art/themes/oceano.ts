// Oceano: rolling waves with a jellyfish, a school of fish and kelp; a ring of water
// with foam and a fish swimming around the avatar; light rippling down the card.

import { Pen, fade, grad, hash, polar, solid, wave, clamp, TAU, PI } from '../pen';
import type { Pt } from '../pen';

/** `x as usize`: truncates toward zero and saturates negatives to 0. */
const usize = (x: number) => Math.max(0, Math.trunc(x));

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Deep water, lighter towards the surface and the art.
  p.rect(0, 0, w, h, r, grad(90, 0x0c4a6e, 0.12, 0x075985, 0.88));
  p.rect(0, 0, w, h, r, grad(180, 0x7dd3fc, 0.16, 0x020617, 0.4));
  // Caustics: light rippling under the surface.
  for (let k = 0; k < 3; k++) {
    const y0 = h * (0.1 + k * 0.1);
    const ripple: Pt[] = [];
    for (let i = 0; i <= 40; i++) {
      const x = w * (0.34 + (0.6 * i) / 40);
      const f = x / h;
      ripple.push([x, y0 + Math.sin(f * (3.1 + k) + t * (1.1 + k * 0.3)) * h * 0.035 + Math.sin(f * 7.3 - t * 1.7) * h * 0.015]);
    }
    p.line(ripple, 0.7, grad(90, 0xe0f2fe, 0, 0xe0f2fe, 0.26 - k * 0.07));
  }
  // Sun rays from the surface.
  for (let i = 0; i < 3; i++) {
    const x = w * (0.52 + i * 0.15) + Math.sin(t * 0.4 + i * 2) * h * 0.2;
    const [top, bottom] = [h * 0.12, h * 0.4];
    const shine = 0.08 + 0.14 * wave(t * 0.7 + i * 1.3);
    p.poly(
      [[x - top, 0], [x + top, 0], [x + bottom + h * 0.3, h], [x - bottom + h * 0.3, h]],
      grad(180, 0xe0f2fe, shine, 0xe0f2fe, 0),
    );
  }
  // A jellyfish drifting in the back.
  const [jx, jy] = [w * 0.6 + Math.sin(t * 0.23) * h * 0.3, h * (0.36 + Math.sin(t * 0.5) * 0.08)];
  p.jelly(jx, jy, h * 0.26, t, 0xf0abfc, 0.6);
  // Rolling waves, back to front, with a little school of fish between them.
  const waves: [number, number, number, number, number][] = [
    [0.4, 0x7dd3fc, 0.45, 0.9, 1],
    [0.56, 0x0ea5e9, 0.62, -0.7, 1.3],
    [0.72, 0x075985, 0.92, 0.55, 1.7],
  ];
  waves.forEach(([level, color, alpha, speed, freq], k) => {
    const phase = t * speed + k * 1.9;
    const top = (x: number) =>
      h * level + Math.sin(((x / h) * 2.4) / freq + phase) * h * 0.07 + Math.sin(((x / h) * 5.3) / freq - phase * 1.4) * h * 0.025;
    p.band(w * 0.26, w, r, top, () => h, grad(90, color, 0, color, alpha));
    const crest: Pt[] = [];
    for (let i = 0; i <= 48; i++) {
      const x = w * (0.42 + (0.56 * i) / 48);
      crest.push([x, top(x)]);
    }
    p.line(crest, 0.9, grad(90, 0xe0f2fe, 0, 0xe0f2fe, 0.55 - k * 0.12));
    // Glints riding the crest.
    for (let g = 0; g < 2; g++) {
      const life = (t * (0.35 + g * 0.1) + k * 0.37 + g * 0.5) % 1;
      const x = w * (0.5 + hash(g + k * 2 + usize(t * 0.35 + k) * 5, 70) * 0.45);
      const shine = Math.sin(life * PI);
      p.sparkle(x, top(x) - 0.5, h * 0.06 * shine, 0, solid(0xffffff, shine * (0.9 - k * 0.2)));
    }
    if (k === 0) {
      for (let i = 0; i < 4; i++) {
        const lap = (t * 0.045 + hash(i, 71) * 0.15) % 1;
        const x = w * (1.02 - lap * 0.62) + (i % 2) * h * 0.25;
        const y = h * (0.5 + hash(i, 72) * 0.12) + Math.sin(t * 2 + i) * h * 0.025;
        const edge = clamp(Math.min(lap / 0.12, (1 - lap) / 0.12), 0, 1);
        p.fish(x, y, h * 0.16, -1, t + i, 0xfdba74, 0xf97316, edge * 0.95);
      }
    }
  });
  // Kelp swaying in front, clear of the rounded corner.
  for (let i = 0; i < 3; i++) {
    const x = w - r - h * (0.2 + i * 0.18);
    p.kelp(x, h + 1, h * (0.55 + hash(i, 73) * 0.3), Math.max(h * 0.035, 0.8), t + i * 0.7, 0x064e3b, 0.85);
  }
  // Bubbles.
  for (let i = 0; i < 8; i++) {
    const life = (t * (0.2 + hash(i, 10) * 0.18) + hash(i, 11)) % 1;
    const x = w * (0.4 + hash(i, 12) * 0.56) + Math.sin(life * 7 + i) * h * 0.06;
    const s = h * (0.05 + hash(i, 13) * 0.06) * (0.6 + life * 0.5);
    const alpha = fade(life);
    p.circle(x, h * (1 - life * 1.05), s, solid(0x67e8f9, alpha * 0.15));
    p.ring(x, h * (1 - life * 1.05), s, 0.8, 0xe0f2fe, alpha * 0.8);
    p.circle(x - s * 0.3, h * (1 - life * 1.05) - s * 0.3, s * 0.25, solid(0xffffff, alpha * 0.8));
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  // Width of the main ring, which hugs the photo from the outside.
  const w = Math.max(s * 0.07, 1.6);
  if (front) {
    oceanFish(p, c, s, w, t, true);
    // Glints on the water.
    for (let i = 0; i < 3; i++) {
      const life = (t * 0.8 + i / 3) % 1;
      const n = usize(t * 0.8 + i / 3) * 3 + i;
      const [x, y] = polar(c, c, hash(n, 74) * TAU, c + w * (1.4 + hash(n, 75) * 0.5));
      const k = Math.sin(life * PI) ** 2;
      p.sparkle(x, y, s * 0.06 * k, 0, solid(0xffffff, k));
    }
    for (let i = 0; i < 5; i++) {
      const life = (t * (0.4 + hash(i, 12) * 0.25) + hash(i, 13)) % 1;
      const x = s * (0.75 + hash(i, 14) * 0.35) + Math.sin(life * 8 + i) * w;
      const y = s * (1.05 - life * 1.35);
      const r = s * (0.05 + hash(i, 15) * 0.06) * (0.6 + life * 0.5);
      const alpha = fade(life);
      p.circle(x, y, r, solid(0x67e8f9, alpha * 0.18));
      p.ring(x, y, r, Math.max(s * 0.014, 0.7), 0xcffafe, alpha * 0.9);
      p.circle(x - r * 0.35, y - r * 0.35, r * 0.28, solid(0xffffff, alpha * 0.85));
    }
  } else {
    p.glow(c, c, c * 1.45, 0x0ea5e9, 0.45);
    // Two layers of water with wavy edges, surf running around the outer one.
    const layers: [number, number, number, number, number, number][] = [
      [1.75, 0.32, 10, 1.6, 0x38bdf8, 0x1e3a8a],
      [1.05, 0.22, 13, -2.2, 0xa5f3fc, 0x0284c7],
    ];
    for (const [reach, amp, lobes, speed, from, to] of layers) {
      const shape: Pt[] = [];
      for (let i = 0; i <= 96; i++) {
        const a = (i / 96) * TAU;
        shape.push(polar(c, c, a, c + w * (reach + amp * Math.sin(a * lobes + t * speed))));
      }
      for (let i = 48; i >= 0; i--) shape.push(polar(c, c, (i / 48) * TAU, c * 0.95));
      p.poly(shape, grad(135, from, 1, to, 1));
    }
    // Foam along the inner crest.
    const foam: Pt[] = [];
    for (let i = 0; i <= 96; i++) {
      const a = (i / 96) * TAU;
      foam.push(polar(c, c, a, c + w * (1.05 + 0.22 * Math.sin(a * 13 - t * 2.2))));
    }
    p.line(foam, Math.max(s * 0.012, 0.5), solid(0xf0f9ff, 0.6));
    for (let i = 0; i < 3; i++) {
      const head = t * 1.2 + (i * TAU) / 3;
      p.trail(c, c, c + w * 1.6, head, 0.8, w * 0.4, 0xf0f9ff, 0.85);
    }
    oceanFish(p, c, s, w, t, false);
  }
}

/**
 * A little fish circling the avatar: in front of it on the lower half of its loop,
 * behind it on the upper half.
 */
function oceanFish(p: Pen, c: number, s: number, w: number, t: number, front: boolean): void {
  const a = t * 0.7;
  const near = Math.sin(a) > 0;
  if (near !== front) return;
  const [x, y] = [c + Math.cos(a) * (c + w * 2.2), c + Math.sin(a) * (c + w * 0.9) * 0.55 + s * 0.12];
  const depth = 0.75 + Math.sin(a) * 0.25;
  // Swimming counterclockwise as seen from the front: left on the near side.
  const dir = near ? -1 : 1;
  p.fish(x, y, s * 0.2 * depth, dir, t, 0xfdba74, 0xf97316, near ? 1 : 0.75);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Light rippling down from the surface.
  for (let k = 0; k < 3; k++) {
    const y0 = h * (0.04 + k * 0.035);
    const ripple: Pt[] = [];
    for (let i = 0; i <= 48; i++) {
      const x = radius + ((w - radius * 2) * i) / 48;
      const f = x / 40;
      ripple.push([x, y0 + Math.sin(f * (1.3 + k * 0.4) + t * (0.9 + k * 0.25)) * 5 + Math.sin(f * 3.1 - t * 1.4) * 2]);
    }
    p.line(ripple, 0.8, solid(0xe0f2fe, 0.1 - k * 0.025));
  }
  for (let i = 0; i < 3; i++) {
    const x = w * (0.2 + i * 0.3) + Math.sin(t * 0.25 + i * 2) * w * 0.08;
    const shine = 0.05 + 0.06 * wave(t * 0.5 + i * 1.7);
    const [top, bottom] = [w * 0.05, w * 0.16];
    p.poly(
      [[x - top, 0], [x + top, 0], [x + bottom + w * 0.15, h * 0.75], [x - bottom + w * 0.15, h * 0.75]],
      grad(180, 0xe0f2fe, shine, 0xe0f2fe, 0),
    );
  }
  // Fish passing by now and then, far in the back.
  for (let i = 0; i < 3; i++) {
    const lap = (t * (0.025 + hash(i, 41) * 0.015) + hash(i, 42)) % 1;
    const dir = i % 2 === 0 ? 1 : -1;
    const x = dir > 0 ? -20 + lap * (w + 40) : w + 20 - lap * (w + 40);
    const y = h * (0.3 + hash(i, 43) * 0.45) + Math.sin(t * 1.3 + i) * 4;
    const edge = clamp(Math.min((x - radius) / 30, (w - radius - x) / 30), 0, 1);
    p.fish(x, y, 11 + hash(i, 44) * 5, dir, t + i, 0x7dd3fc, 0x38bdf8, edge * 0.22);
  }
  // Kelp in the lower corners.
  for (let i = 0; i < 4; i++) {
    const x = i < 2 ? radius + 4 + i * 9 : w - radius - 4 - (i - 2) * 9;
    p.kelp(x, h - radius * 0.6, h * (0.16 + hash(i, 45) * 0.1), 1.6, t + i, 0x0d9488, 0.2);
  }
  for (let i = 0; i < 12; i++) {
    const life = (t * (0.05 + hash(i, 10) * 0.05) + hash(i, 11)) % 1;
    const x = w * hash(i, 12) + Math.sin(life * 7 + i) * 8;
    const r = 2.5 + hash(i, 13) * 4.5;
    const y = h * (1.05 - life * 1.1);
    p.ring(x, y, r, 0.9, 0xe0f2fe, fade(life) * 0.4);
    p.circle(x - r * 0.35, y - r * 0.35, r * 0.25, solid(0xffffff, fade(life) * 0.35));
  }
}
