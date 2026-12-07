// Sakura: cherry blossoms under a spring moon. The nameplate is a blossoming branch
// crossing a big pale moon, a pagoda on the misty hills and petals riding the wind; the
// avatar border is a wreath of blossoming twigs with petals swirling around it; the card
// layer is a branch reaching in from the side and petals drifting down.

import { Pen, bezier, cssAngle, fade, grad, hash, mix, solid, wave, clamp, PI, TAU, FRAC_PI_2 } from '../pen';
import type { Pt } from '../pen';

/** `x as usize`: truncates toward zero and saturates negatives to 0. */
const usize = (x: number) => Math.max(0, Math.trunc(x));

/** A branch along `pts`: dark bark tapering from `w0` to `w1`, moonlit along its top. */
function branch(p: Pen, pts: Pt[], w0: number, w1: number, alpha: number): void {
  p.taper(pts, w0, w1, grad(180, 0x5b2340, alpha, 0x2a0a1c, alpha));
  const lit: Pt[] = pts.map(([x, y]): Pt => [x, y - w1 * 0.3]);
  p.line(lit, Math.max(w1 * 0.4, 0.4), solid(0xfbcfe8, 0.3 * alpha));
}

/**
 * One cherry blossom of radius `r`: five notched petals shading from a pink heart to
 * pale tips, a magenta eye and golden stamens.
 */
function flower(p: Pen, x: number, y: number, r: number, rot: number, tint: number, alpha: number): void {
  if (!(r >= 0.8) || !(alpha > 0.01)) return;
  const tip = mix(0xfff5f8, 0xfbcfe8, tint);
  const heart = mix(0xf472b6, 0xec4899, tint);
  for (let i = 0; i < 5; i++) {
    const a = rot + (i * TAU) / 5;
    p.petal(x, y, r, a, grad(cssAngle(Math.cos(a), Math.sin(a)), heart, alpha, tip, alpha));
  }
  p.circle(x, y, r * 0.3, solid(0xbe185d, alpha * 0.8));
  if (r >= 4.5) {
    for (let i = 0; i < 5; i++) {
      const a = rot + ((i + 0.5) * TAU) / 5;
      p.circle(x + Math.cos(a) * r * 0.36, y + Math.sin(a) * r * 0.36, Math.max(r * 0.075, 0.45), solid(0xfde68a, alpha));
    }
  }
  p.circle(x, y, r * 0.12, solid(0xfef3c7, alpha));
}

/** A closed bud pointing along `rot`. */
function bud(p: Pen, x: number, y: number, len: number, rot: number, alpha: number): void {
  p.petal(x, y, len, rot, grad(cssAngle(Math.cos(rot), Math.sin(rot)), 0xdb2777, alpha, 0xf9a8d4, alpha));
  p.circle(x, y, len * 0.22, solid(0x6b2d3e, alpha));
}

/**
 * A loose petal `len` long tumbling around (x, y): `flip` (-1..1) squashes it as it
 * turns over in the air.
 */
function loosePetal(p: Pen, x: number, y: number, len: number, rot: number, flip: number, color: number, alpha: number): void {
  if (!(len >= 0.8) || !(alpha > 0.01)) return;
  const k = Math.max(Math.abs(flip), 0.18);
  const [sn, cs] = [Math.sin(rot), Math.cos(rot)];
  const at = (u0: number, v0: number): Pt => {
    const [u, v] = [(u0 - 0.5) * len, v0 * len * k];
    return [x + u * cs - v * sn, y + u * sn + v * cs];
  };
  const pts = bezier(at(0, 0), at(0.2, -0.45), at(0.85, -0.42), at(1, -0.1), 7);
  pts.push(at(0.9, 0));
  pts.push(...bezier(at(1, 0.1), at(0.85, 0.42), at(0.2, 0.45), at(0, 0), 7).slice(1));
  p.poly(pts, grad(cssAngle(cs, sn), mix(color, 0xf472b6, 0.4), alpha, color, alpha));
}

/** Where a falling petal is: drifting left with the wind, swaying, tumbling. */
function drift(i: number, t: number, salt: number, speed: number): [number, number, number, number] {
  const life = (t * speed * (0.7 + hash(i, salt) * 0.6) + hash(i, salt + 1)) % 1;
  const sway = Math.sin(life * 5 + i);
  const rot = t * (0.8 + hash(i, salt + 2)) + i;
  const flip = Math.sin(t * (1.5 + hash(i, salt + 3) * 1.5) + i * 2);
  return [life, sway, rot, flip];
}

const PETALS: number[] = [0xfff1f5, 0xfbcfe8, 0xf9a8d4];

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Dusk: plum above, a rosy glow near the hills.
  p.rect(0, 0, w, h, r, grad(90, 0x4a1238, 0.08, 0x6d1b4f, 0.85));
  p.rect(0, 0, w, h, r, grad(180, 0x2a0822, 0.3, 0xf472b6, 0.22));
  // The moon, with a soft halo breathing around it.
  const [mx, my, mr] = [w - r - h * 1.5, h * 0.42, h * 0.3];
  const breathe = wave(t * 0.7);
  p.glow(mx, my, mr * 3.6, 0xf472b6, 0.32);
  p.glow(mx, my, mr * 1.9, 0xffe4ef, 0.35 + breathe * 0.1);
  p.ring(mx, my, mr * (1.42 + breathe * 0.06), Math.max(h * 0.012, 0.6), 0xffe4ef, 0.22);
  p.circle(mx, my, mr, grad(160, 0xfffbfd, 1, 0xfbcfe8, 1));
  p.circle(mx + mr * 0.28, my - mr * 0.22, mr * 0.27, solid(0xf9a8d4, 0.22));
  p.circle(mx - mr * 0.32, my + mr * 0.22, mr * 0.19, solid(0xf9a8d4, 0.18));
  p.circle(mx + mr * 0.12, my + mr * 0.5, mr * 0.12, solid(0xf9a8d4, 0.16));
  // Misty hills with a pagoda, a lantern lit in it.
  const hill = (x: number) => h * (0.72 + 0.08 * Math.sin((x / h) * 1.5 + 0.4));
  p.band(w * 0.32, w, r, hill, () => h, grad(90, 0x6b2154, 0, 0x5e1a4c, 0.75));
  const px = mx - h * 1.1;
  if (px > w * 0.4) {
    const ground = hill(px) + h * 0.03;
    const ph = h * 0.44;
    const ink = solid(0x2e0a26, 0.92);
    p.rect(px - ph * 0.1, ground - ph * 0.8, ph * 0.2, ph * 0.8, 0, ink);
    for (let k = 0; k < 3; k++) {
      const y = ground - ph * (0.24 + k * 0.24);
      const half = ph * (0.36 - k * 0.07);
      p.poly(
        [
          [px - half * 1.18, y - ph * 0.055],
          [px - half * 0.9, y + ph * 0.02],
          [px + half * 0.9, y + ph * 0.02],
          [px + half * 1.18, y - ph * 0.055],
          [px + half * 0.42, y - ph * 0.1],
          [px - half * 0.42, y - ph * 0.1],
        ],
        ink,
      );
    }
    p.line([[px, ground - ph * 0.82], [px, ground - ph * 1.04]], Math.max(ph * 0.035, 0.6), ink);
    const glow = 0.7 + wave(t * 1.3) * 0.3;
    p.glow(px, ground - ph * 0.12, ph * 0.22, 0xfbbf24, 0.6 * glow);
    p.rect(px - ph * 0.03, ground - ph * 0.17, ph * 0.06, ph * 0.08, 0, solid(0xfde68a, glow));
  }
  // Cherry trees in bloom far off on the hills.
  for (const dx of [-0.62, 0.5, 1.02, -1.55]) {
    const x = mx + dx * h;
    if (x < w * 0.42 || x > w - r - h * 0.15) continue;
    const ground = hill(x) + h * 0.02;
    const top = ground - h * 0.14;
    const bloom = solid(0xf9a8d4, 0.5);
    p.line([[x, ground], [x, top]], Math.max(h * 0.02, 0.5), solid(0x3a0c30, 0.8));
    p.circle(x - h * 0.065, top + h * 0.02, h * 0.065, bloom);
    p.circle(x + h * 0.065, top + h * 0.025, h * 0.06, bloom);
    p.circle(x, top - h * 0.01, h * 0.08, bloom);
  }
  // Mist drifting along the hills.
  for (let k = 0; k < 3; k++) {
    const x = w * (0.55 + k * 0.16) + Math.sin(t * 0.12 + k * 2) * h * 0.35;
    p.glowBox(x, hill(x) + h * 0.02, h * 1.1, h * 0.09, 0xfbcfe8, 0.12);
  }
  const near = (x: number) => h * (0.86 + 0.05 * Math.sin((x / h) * 1.1 + 2));
  p.band(w * 0.32, w, r, near, () => h, grad(90, 0x3a0c30, 0, 0x2e0a26, 0.92));
  // The branch reaching in from the right, swaying gently.
  const sway = Math.sin(t * 0.6) * h * 0.015;
  const main = bezier([w + h * 0.1, h * 0.3], [w - h * 0.5, h * 0.06], [w - h * 1.3, h * 0.64 + sway], [w - h * 2.45, h * 0.46 + sway], 20);
  const forkA = main[6];
  const twigA = bezier(forkA, [forkA[0] - h * 0.12, forkA[1] - h * 0.1], [forkA[0] - h * 0.35, h * 0.02], [forkA[0] - h * 0.55, h * 0.12 + sway * 0.5], 10);
  const forkB = main[11];
  const twigB = bezier(forkB, [forkB[0] - h * 0.02, forkB[1] + h * 0.12], [forkB[0] - h * 0.08, h * 0.78], [forkB[0] - h * 0.25, h * 0.86 + sway], 10);
  const forkC = main[16];
  const twigC = bezier(forkC, [forkC[0] - h * 0.05, forkC[1] - h * 0.1], [forkC[0] - h * 0.2, h * 0.24], [forkC[0] - h * 0.34, h * 0.16 + sway], 8);
  branch(p, main, h * 0.1, h * 0.03, 1);
  branch(p, twigA, h * 0.045, h * 0.018, 1);
  branch(p, twigB, h * 0.045, h * 0.018, 1);
  branch(p, twigC, h * 0.035, h * 0.015, 1);
  // Buds, then blossoms in full bloom.
  const spin = Math.sin(t * 0.4) * 0.15;
  const buds: [Pt, number][] = [[main[18], -2.2], [twigA[5], -1.9], [twigB[6], 1.2], [main[3], -1.2]];
  for (const [[x, y], rot] of buds) {
    bud(p, x, y, h * 0.1, rot + spin, 1);
  }
  const blossoms: [Pt, number, number][] = [
    [main[20], 0.19, 0.2],
    [main[14], 0.17, 0.6],
    [main[9], 0.16, 0.1],
    [twigA[10], 0.17, 0.4],
    [twigB[10], 0.16, 0.8],
    [twigB[4], 0.12, 0.3],
    [twigC[8], 0.14, 0.5],
    [main[2], 0.13, 0.9],
  ];
  blossoms.forEach(([[x, y], size, tint], k) => {
    const rK = h * size * (1 + Math.sin(t * 1.1 + k) * 0.03);
    p.glow(x, y, rK * 1.6, 0xfbcfe8, 0.22);
    flower(p, x, y, rK, k * 0.9 + spin * (k % 2 === 0 ? 1 : -1), tint, 1);
  });
  // Glints popping on the blossoms.
  for (let k = 0; k < 2; k++) {
    const phase = t * 0.55 + k * 0.5;
    const life = phase % 1;
    const n = (usize(phase) * 2 + k) % blossoms.length;
    const [[x, y], size] = blossoms[(n * 5 + 3) % blossoms.length];
    const glint = Math.sin(life * PI) ** 3;
    p.glow(x - h * size * 0.3, y - h * size * 0.3, h * 0.16, 0xffffff, glint * 0.35);
    p.sparkle(x - h * size * 0.3, y - h * size * 0.3, h * 0.09 * glint, 0.3, solid(0xffffff, glint));
  }
  // A gust now and then: streaks of wind sweeping across.
  const gust = (t * 0.14) % 1;
  if (gust < 0.3) {
    const k = gust / 0.3;
    for (let j = 0; j < 2; j++) {
      const x = w * (1.05 - k * 0.75) - j * h * 0.6;
      const y = h * (0.3 + j * 0.32);
      const len = h * 1.1;
      // Laid out from its start, so the sliding streak comes from the cache.
      const streak: Pt[] = [];
      for (let i = 0; i <= 10; i++) {
        const f = i / 10;
        streak.push([f * len, Math.sin(f * PI * 1.5 + j) * h * 0.05]);
      }
      const alpha = Math.sin(k * PI) * 0.3;
      p.translated(x, y, (p) => p.line(streak, Math.max(h * 0.012, 0.6), grad(90, 0xfff1f5, alpha, 0xfff1f5, 0)));
    }
  }
  // Petals riding the wind.
  for (let i = 0; i < 13; i++) {
    const [life, sway, rot, flip] = drift(i, t, 40, 0.16);
    const x = w * (0.42 + hash(i, 44) * 0.6) - life * h * 1.2 + sway * h * 0.12;
    const y = h * (-0.1 + life * 1.2);
    const edge = clamp((x - w * 0.3) / (w * 0.1), 0, 1);
    loosePetal(p, x, y, h * (0.1 + hash(i, 45) * 0.05), rot, flip, PETALS[i % 3], fade(life) * edge);
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  // Two twigs climbing from the bottom: a long one around the left side up to the
  // top, a shorter one up the right.
  const twig = (left: boolean, f: number): Pt => {
    const [side, reach] = left ? [1, 2.75] : [-1, 1.75];
    const a = FRAC_PI_2 + side * (0.22 + f * reach);
    const rr = c + w * (1.6 + Math.sin(f * 8 + side) * 0.3);
    return [c + Math.cos(a) * rr, c + Math.sin(a) * rr];
  };
  const outward = ([x, y]: Pt) => Math.atan2(y - c, x - c);
  const sway = Math.sin(t * 0.9) * 0.04;
  if (!front) {
    p.glow(c, c, c * 1.5, 0xf472b6, 0.38);
    p.glow(c * 0.5, c * 1.7, c * 0.8, 0xfbcfe8, 0.3);
    // The ring, a shine running around it.
    p.ring(c, c, c + w * 0.95, w * 0.8, 0xf9a8d4, 1);
    p.ring(c, c, c + w * 0.5, Math.max(w * 0.28, 0.5), 0xfff1f5, 0.75);
    p.trail(c, c, c + w * 0.62, t * 0.9, 1.5, w * 0.45, 0xffffff, 0.7);
    // Young leaves, then the twigs and their shoots.
    const leaves: [boolean, number, number][] = [[true, 0.12, 0.7], [true, 0.5, -0.6], [true, 0.8, 0.6], [false, 0.38, -0.7], [false, 0.8, 0.6]];
    for (const [left, f, turn] of leaves) {
      const at = twig(left, f);
      const rot = outward(at) + turn + sway * 2;
      const len = s * 0.15;
      p.leaf(at[0], at[1], len, len * 0.38, rot, grad(cssAngle(Math.cos(rot), Math.sin(rot)), 0x4d7c0f, 1, 0xa3e635, 1));
      p.line([at, [at[0] + Math.cos(rot) * len * 0.75, at[1] + Math.sin(rot) * len * 0.75]], Math.max(s * 0.008, 0.4), solid(0x365314, 0.7));
    }
    for (const left of [true, false]) {
      const pts: Pt[] = [];
      for (let i = 0; i <= 22; i++) pts.push(twig(left, i / 22));
      branch(p, pts, Math.max(s * 0.055, 1.3), Math.max(s * 0.018, 0.5), 1);
      [0.35, 0.66].forEach((f, k) => {
        const [x, y] = twig(left, f);
        const a = outward([x, y]) + (k === 0 ? 0.6 : -0.5) + sway;
        const end: Pt = [x + Math.cos(a) * s * 0.13, y + Math.sin(a) * s * 0.13];
        branch(p, [[x, y], [(x + end[0]) / 2, (y + end[1]) / 2], end], Math.max(s * 0.024, 0.6), Math.max(s * 0.01, 0.4), 1);
        bud(p, end[0], end[1], s * 0.065, a, 1);
      });
    }
    // Petals swirling behind.
    for (let i = 0; i < 4; i++) {
      const life = (t * 0.12 + i / 4) % 1;
      const a = -FRAC_PI_2 + life * TAU * 0.9 + hash(i, 50) * 0.5;
      const rr = c + w * (2.8 + Math.sin(life * 6 + i) * 0.7);
      const flip = Math.sin(t * 2 + i * 1.7);
      loosePetal(p, c + Math.cos(a) * rr, c + Math.sin(a) * rr, s * 0.08, t + i, flip, PETALS[i % 3], fade(life) * 0.9);
    }
  } else {
    // Clusters of blossoms near the rim: a big one low on the left, one at the top,
    // one up the right.
    const spin = Math.sin(t * 0.5) * 0.12;
    const blooms: [boolean, number, number, number][] = [
      [true, 0.0, 0.155, 0.1],
      [true, 0.12, 0.13, 0.5],
      [true, 0.23, 0.1, 0.8],
      [true, 0.87, 0.125, 0.3],
      [true, 0.99, 0.1, 0.7],
      [false, 0.68, 0.115, 0.2],
      [false, 0.92, 0.095, 0.6],
    ];
    const lights: [boolean, number][] = [[true, 0.1], [true, 0.94], [false, 0.82]];
    for (const [left, f] of lights) {
      const [x, y] = twig(left, f);
      p.glow(x, y, s * 0.25, 0xfbcfe8, 0.3);
    }
    blooms.forEach(([left, f, size, tint], k) => {
      const [x, y] = twig(left, f);
      const rr = s * size * (1 + Math.sin(t * 1.2 + k) * 0.04);
      flower(p, x, y, rr, k * 1.3 + (k % 2 === 0 ? spin : -spin), tint, 1);
    });
    const shoots: [boolean, number, number][] = [[true, 0.3, 0.5], [true, 0.78, -0.5], [false, 0.58, 0.4]];
    for (const [left, f, turn] of shoots) {
      const at = twig(left, f);
      bud(p, at[0], at[1], s * 0.07, outward(at) + turn + sway, 1);
    }
    // Two petals swirling past in front, outside the photo.
    for (let i = 0; i < 2; i++) {
      const life = (t * 0.17 + i * 0.5) % 1;
      const a = PI * 0.15 + life * TAU * 0.8 + i * 2;
      const rr = c + w * (2.6 + Math.sin(life * 5 + i) * 0.5);
      const flip = Math.sin(t * 2.3 + i);
      loosePetal(p, c + Math.cos(a) * rr, c + Math.sin(a) * rr, s * 0.085, t * 1.2 + i, flip, PETALS[i], fade(life));
    }
    // A glint on a blossom.
    const phase = t * 0.5;
    const life = phase % 1;
    const [left, f, size] = blooms[(usize(phase) * 3) % blooms.length];
    const [x, y] = twig(left, f);
    const glint = Math.sin(life * PI) ** 3;
    p.glow(x, y, s * 0.12, 0xffffff, glint * 0.35);
    p.sparkle(x - s * size * 0.25, y - s * size * 0.25, s * 0.06 * glint, 0.3, solid(0xffffff, glint));
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // A soft rosy light from the side the branch comes from.
  p.glowBox(w, h * 0.42, w * 0.3, h * 0.2, 0xf472b6, 0.12);
  // A branch reaching in from the right edge, blossoming.
  const size = clamp(Math.min(w, h) * 0.3, 40, 120);
  const y0 = h * 0.42;
  if (y0 > radius + 6 && y0 < h - radius - 6 && w > size * 2) {
    const sway = Math.sin(t * 0.5) * 2;
    const main = bezier([w + 4, y0], [w - size * 0.35, y0 - size * 0.25], [w - size * 0.7, y0 + size * 0.18 + sway], [w - size * 1.05, y0 + sway], 14);
    const fork = main[6];
    const shoot = bezier(fork, [fork[0] - size * 0.05, fork[1] + size * 0.12], [fork[0] - size * 0.15, fork[1] + size * 0.22], [fork[0] - size * 0.28, fork[1] + size * 0.26 + sway], 8);
    branch(p, main, size * 0.06, size * 0.02, 0.4);
    branch(p, shoot, size * 0.03, size * 0.012, 0.4);
    const spin = Math.sin(t * 0.4) * 0.12;
    const flowers: [Pt, number][] = [[main[14], 0.11], [main[9], 0.09], [shoot[8], 0.1], [main[3], 0.08]];
    flowers.forEach(([[x, y], rK], k) => {
      flower(p, x, y, size * rK, k * 1.1 + spin, k * 0.3, 0.42);
    });
    bud(p, shoot[4][0], shoot[4][1], size * 0.05, 1.4 + spin, 0.4);
    bud(p, main[12][0], main[12][1], size * 0.05, -2 + spin, 0.4);
  }
  // Petals drifting down across the card.
  for (let i = 0; i < 16; i++) {
    const [life, sway, rot, flip] = drift(i, t, 60, 0.05);
    const x = w * (0.1 + hash(i, 64) * 1) - life * 60 + sway * 14;
    const y = h * (-0.04 + life * 1.08);
    const edge = clamp(Math.min(x / 18, (w - x) / 18), 0, 1);
    loosePetal(p, x, y, 6 + hash(i, 65) * 3, rot, flip, PETALS[i % 3], fade(life) * 0.5 * edge);
  }
}
