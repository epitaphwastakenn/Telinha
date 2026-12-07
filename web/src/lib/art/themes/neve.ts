// Neve: a winter night in the nameplate (a log cabin with firelight in its window and
// smoke from the chimney among snow-laden pines, a haloed moon and snow falling at three
// depths, with crystal flakes drifting in front); the avatar wears a frosted ice ring
// with dripping icicles, a snow cap and a big crystalline snowflake; the card has snow
// falling, frost ferns creeping from its lower corners and a glinting drift.

import { Pen, bezier, clamp, cycle, fade, grad, hash, mix, polar, remEuclid, solid, wave, TAU, PI, FRAC_PI_2 } from '../pen';
import type { Pt } from '../pen';

const SNOW = 0xf8fafc;
const SNOW_SHADE = 0xc7ddf5;
const ICE = 0xbae6fd;
const FROST = 0xe0f2fe;
const SKY_BLUE = 0x93c5fd;
const PINE = 0x0f3d3a;
const WARM = 0xfbbf24;
const EMBER = 0xf59e0b;

const toDeg = (x: number) => (x * 180) / Math.PI;
const toRad = (x: number) => (x * Math.PI) / 180;

/**
 * Crystalline snowflake of radius `r`: six arms with branches, a jewel near each tip
 * and a hexagonal plate in the middle (simpler when small).
 */
function crystal(p: Pen, x: number, y: number, r: number, rot: number, alpha: number): void {
  if (!(r >= 1) || !(alpha > 0.01) || !Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(rot)) return;
  if (r < 4.5) {
    p.snowflake(x, y, r, rot, Math.max(r * 0.16, 0.5), 0xffffff, alpha);
    return;
  }
  const lw = Math.max(r * 0.07, 0.55);
  const fine = r >= 9;
  const arm = (i: number): [number, number, number, (d: number, v: number) => Pt] => {
    const a = rot + (i * TAU) / 6;
    const [sn, cs] = [Math.sin(a), Math.cos(a)];
    return [a, sn, cs, (d: number, v: number): Pt => [x + cs * d - sn * v, y + sn * d + cs * v]];
  };
  // The arms, then all the branches, then all the jewels: those keep clear of the other
  // arms, so drawing the arms first changes nothing, and each kind shares one path.
  for (let i = 0; i < 6; i++) {
    const [a, , , at] = arm(i);
    p.poly(
      [at(r * 0.1, 0), at(r * 0.45, r * 0.075), at(r, 0), at(r * 0.45, -r * 0.075)],
      grad(toDeg(a) + 90, 0xffffff, alpha, ICE, alpha),
    );
  }
  for (let i = 0; i < 6; i++) {
    const [a, , , at] = arm(i);
    const branches: [number, number][] = fine ? [[0.36, 0.32], [0.62, 0.22]] : [[0.45, 0.3]];
    for (const [d, len] of branches) {
      const [bx, by] = at(r * d, 0);
      for (const side of [-1, 1]) {
        const b = a + side * 1.0;
        p.line([[bx, by], [bx + Math.cos(b) * r * len, by + Math.sin(b) * r * len]], lw, solid(0xf0f9ff, alpha));
      }
    }
  }
  if (fine) {
    for (let i = 0; i < 6; i++) {
      const [, sn, cs, at] = arm(i);
      const [tx, ty] = at(r * 0.82, 0);
      const d = r * 0.07;
      p.poly(
        [[tx + cs * d * 1.4, ty + sn * d * 1.4], [tx - sn * d, ty + cs * d], [tx - cs * d * 1.4, ty - sn * d * 1.4], [tx + sn * d, ty - cs * d]],
        solid(0xffffff, alpha),
      );
    }
  }
  const hex: Pt[] = [];
  for (let i = 0; i < 6; i++) {
    const a = rot + PI / 6 + (i * TAU) / 6;
    hex.push([x + Math.cos(a) * r * 0.2, y + Math.sin(a) * r * 0.2]);
  }
  p.poly(hex, grad(135, 0xffffff, alpha, SKY_BLUE, alpha));
  if (fine) {
    const rim = hex.slice();
    rim.push(hex[0]);
    p.line(rim, lw * 0.8, solid(0xffffff, 0.9 * alpha));
  }
}

/**
 * Pine `height` tall standing at (x, base): three tiers with drooping hems, laden with
 * snow when `snowy`.
 */
function pine(p: Pen, x: number, base: number, height: number, body: number, alpha: number, snowy: boolean): void {
  if (!(height >= 3) || !(alpha > 0.01) || !Number.isFinite(x) || !Number.isFinite(base)) return;
  const th = height * 0.38;
  const trunk = height * 0.12;
  if (snowy) {
    p.rect(x - height * 0.035, base - trunk - 1, height * 0.07, trunk + 1.5, 0, solid(0x1c1410, alpha));
  }
  const lit = mix(body, 0x3f7a6e, 0.45);
  for (let k = 0; k < 3; k++) {
    const kf = k;
    const bottom = base - trunk - kf * height * 0.25;
    const apex = bottom - th;
    const half = height * (0.38 - kf * 0.09);
    const right = bezier([x, apex], [x + half * 0.22, apex + th * 0.45], [x + half * 0.62, bottom - th * 0.18], [x + half, bottom], 8);
    const hem = bezier([x + half, bottom], [x + half * 0.45, bottom - th * 0.24], [x - half * 0.45, bottom - th * 0.24], [x - half, bottom], 6);
    const left = bezier([x - half, bottom], [x - half * 0.62, bottom - th * 0.18], [x - half * 0.22, apex + th * 0.45], [x, apex], 8);
    const tier = right.slice();
    tier.push(...hem.slice(1));
    tier.push(...left.slice(1));
    p.poly(tier, grad(100, lit, alpha, body, alpha));
    if (snowy) {
      // Snow on the top of the tier and along its branches, hanging in lumps.
      const [[x0, y0], [x1, y1]] = [right[3], left[5]];
      const cap: Pt[] = right.slice(0, 4);
      [0.07, 0.0, 0.09, 0.01].forEach((drop, j) => {
        const f = (j + 1) / 5;
        cap.push([x0 + (x1 - x0) * f, y0 + (y1 - y0) * f + th * drop]);
      });
      cap.push(...left.slice(5));
      p.poly(cap, grad(180, 0xffffff, alpha, SNOW_SHADE, alpha));
    }
  }
}

/**
 * Log cabin `s` wide standing at (x, ground): firelight in its window, a snowed-in
 * gable roof with icicles and smoke curling from the chimney.
 */
function cabin(p: Pen, x: number, ground: number, s: number, t: number): void {
  if (!(s >= 6) || !Number.isFinite(x) || !Number.isFinite(ground)) return;
  const wall = s * 0.46;
  const [l, r] = [x - s * 0.5, x + s * 0.5];
  const top = ground - wall;
  const peak = top - s * 0.4;
  const eave = s * 0.12;
  const flicker = fire(t);
  // Chimney (behind the roof) and its smoke drifting away.
  const [chx, chw] = [x + s * 0.2, s * 0.11];
  const chTop = peak + s * 0.03;
  p.rect(chx, chTop, chw, top - chTop, 0, grad(90, 0x6b4a3a, 1, 0x3f2a20, 1));
  for (let i = 0; i < 4; i++) {
    const life = remEuclid(t * 0.2 + i / 4, 1);
    const sx = chx + chw * 0.5 + life * s * 0.5 + Math.sin(life * 6 + i) * s * 0.05;
    const sy = chTop - life * s * 0.7;
    p.glow(sx, sy, s * (0.08 + life * 0.16), 0xcbd5e1, fade(life) * 0.32);
  }
  // Walls of logs.
  p.rect(l, top, s, wall + s * 0.06, 0, grad(90, 0x7c4a2a, 1, 0x4a2c1a, 1));
  if (s >= 14) {
    for (let k = 1; k < 4; k++) {
      p.rect(l, top + (wall * k) / 4, s, Math.max(s * 0.018, 0.5), 0, solid(0x2a170d, 0.5));
    }
  }
  // The window, glowing with firelight.
  const [wx, wy, ww, wh] = [x - s * 0.36, top + wall * 0.26, s * 0.26, wall * 0.42];
  p.glow(wx + ww * 0.5, wy + wh * 0.5, s * 0.5, WARM, 0.55 * flicker);
  p.rect(wx, wy, ww, wh, s * 0.015, grad(180, 0xfef3c7, 1, mix(EMBER, WARM, flicker), 1));
  const bar = Math.max(s * 0.025, 0.5);
  p.rect(wx + ww * 0.5 - bar * 0.5, wy, bar, wh, 0, solid(0x3b2314, 0.9));
  p.rect(wx, wy + wh * 0.5 - bar * 0.5, ww, bar, 0, solid(0x3b2314, 0.9));
  p.rect(wx - s * 0.03, wy + wh - s * 0.01, ww + s * 0.06, s * 0.045, s * 0.022, solid(SNOW, 1));
  // Door, with a little warm light leaking around it.
  const [dx, dw] = [x + s * 0.08, s * 0.22];
  p.rect(dx - s * 0.01, top + wall * 0.3 - s * 0.01, dw + s * 0.02, wall * 0.7 + s * 0.07, s * 0.02, solid(EMBER, 0.35 * flicker));
  p.rect(dx, top + wall * 0.3, dw, wall * 0.7 + s * 0.06, s * 0.02, grad(90, 0x4a2c1a, 1, 0x2a170d, 1));
  if (s >= 16) {
    p.circle(dx + dw * 0.78, top + wall * 0.66, s * 0.017, solid(WARM, 0.95));
  }
  // Gable roof under a thick blanket of snow, icicles along its eaves.
  p.poly([[l - eave, top + s * 0.03], [x, peak], [r + eave, top + s * 0.03]], solid(0x3b2418, 1));
  const snow: Pt[] = [
    [l - eave - s * 0.04, top + s * 0.035],
    [x - s * 0.06, peak - s * 0.075],
    [x + s * 0.06, peak - s * 0.075],
    [r + eave + s * 0.04, top + s * 0.035],
    [r + eave - s * 0.02, top + s * 0.085],
    [x, peak + s * 0.075],
    [l - eave + s * 0.02, top + s * 0.085],
  ];
  p.poly(snow, grad(180, 0xffffff, 1, SNOW_SHADE, 1));
  p.rect(chx - s * 0.025, chTop - s * 0.04, chw + s * 0.05, s * 0.06, s * 0.03, solid(SNOW, 1));
  if (s >= 12) {
    const sides: [number, number][] = [[-1, l - eave + s * 0.02], [1, r + eave - s * 0.02]];
    for (const [side, from] of sides) {
      for (let k = 0; k < 3; k++) {
        const f = 0.06 + k * 0.13;
        const ex = from + (x - from) * f;
        const ey = top + s * 0.085 + (peak - top) * f;
        const len = s * (0.06 + hash(k + (side > 0 ? 3 : 0), 9) * 0.07);
        const iw = s * 0.022;
        p.poly([[ex - iw, ey - 0.5], [ex + iw, ey - 0.5], [ex, ey + len]], grad(180, 0xffffff, 0.95, SKY_BLUE, 0.6));
      }
    }
  }
}

/**
 * Lantern on a post `height` tall standing at (x, ground), throwing a cone of warm
 * light down on the snow.
 */
function lantern(p: Pen, x: number, ground: number, height: number, t: number): void {
  if (!(height >= 6) || !Number.isFinite(x) || !Number.isFinite(ground)) return;
  const flicker = fire(t + 1.3);
  const k = height;
  const [hx, hy] = [x, ground - k * 0.9];
  p.poly(
    [[hx - k * 0.05, hy], [hx + k * 0.05, hy], [hx + k * 0.45, ground + k * 0.04], [hx - k * 0.45, ground + k * 0.04]],
    grad(180, WARM, 0.26 * flicker, WARM, 0.04),
  );
  p.glowBox(x, ground + k * 0.03, k * 0.5, k * 0.08, WARM, 0.35 * flicker);
  p.glow(hx, hy, k * 0.5, WARM, 0.5 * flicker);
  p.line([[x, ground + k * 0.03], [x, hy]], Math.max(k * 0.05, 0.8), solid(0x1c2533, 1));
  if (k >= 16) {
    p.line([[x - k * 0.08, ground - k * 0.5], [x + k * 0.08, ground - k * 0.5]], Math.max(k * 0.03, 0.5), solid(0x1c2533, 1));
  }
  p.rect(hx - k * 0.075, hy - k * 0.08, k * 0.15, k * 0.15, k * 0.02, grad(180, 0xfffbeb, 1, WARM, 1));
  p.poly([[hx - k * 0.12, hy - k * 0.075], [hx, hy - k * 0.17], [hx + k * 0.12, hy - k * 0.075]], solid(0x1c2533, 1));
  p.rect(hx - k * 0.09, hy - k * 0.2, k * 0.18, k * 0.06, k * 0.03, solid(SNOW, 1));
}

/** Firelight: a calm flicker around 0.8..1. */
function fire(t: number): number {
  return 0.82 + 0.18 * wave(t * 7.3) * wave(t * 4.1 + 1);
}

/** The moon, with a faint halo drawn by ice crystals in the air. */
function moon(p: Pen, x: number, y: number, r: number, t: number): void {
  const breathe = wave(t * 0.5);
  p.glow(x, y, r * 6, 0x7dd3fc, 0.16 + breathe * 0.05);
  p.ring(x, y, r * 3.4, Math.max(r * 0.32, 0.6), FROST, 0.1 + breathe * 0.06);
  p.ring(x, y, r * 3.08, Math.max(r * 0.14, 0.5), 0xfca5a5, 0.06);
  p.glow(x, y, r * 2.4, FROST, 0.4);
  p.circle(x, y, r, grad(135, 0xffffff, 1, SNOW_SHADE, 1));
  if (r >= 3) {
    p.circle(x + r * 0.3, y + r * 0.15, r * 0.22, solid(SKY_BLUE, 0.3));
    p.circle(x - r * 0.28, y - r * 0.3, r * 0.15, solid(SKY_BLUE, 0.25));
    p.circle(x - r * 0.05, y + r * 0.5, r * 0.11, solid(SKY_BLUE, 0.22));
  }
}

/** Snow falling over x in from..to: `count` flakes `size` big at speed `speed`. */
function snowfall(p: Pen, from: number, to: number, count: number, size: number, speed: number, alpha: number, salt: number, t: number): void {
  const h = p.h;
  for (let i = 0; i < count; i++) {
    const life = remEuclid(t * speed * (0.8 + hash(i, salt) * 0.4) + hash(i, salt + 1), 1);
    const x = from + (to - from) * hash(i, salt + 2) + Math.sin(life * 5 + i) * size * 3;
    const y = h * (-0.08 + life * 1.16);
    p.circle(x, y, size * (0.6 + hash(i, salt + 3) * 0.6), solid(0xffffff, fade(life) * alpha));
  }
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Night sky, deepest at the top.
  p.rect(0, 0, w, h, r, grad(90, 0x0c4a6e, 0.08, 0x1e3a5f, 0.9));
  p.rect(0, 0, w, h, r, grad(180, 0x020617, 0.35, 0x3b82f6, 0.14));
  for (let i = 0; i < 6; i++) {
    const x = Math.min(w * (0.42 + hash(i, 1) * 0.55), w - r);
    const y = h * (0.08 + hash(i, 2) * 0.38);
    const twinkle = wave(t * (1 + hash(i, 3) * 2) + i * 1.7) ** 2;
    p.circle(x, y, 0.5 + hash(i, 4) * 0.5, solid(0xffffff, 0.2 + twinkle * 0.6));
  }
  const cx = w - r - h * 1.6;
  moon(p, Math.max(cx - h * 1.25, w * 0.52), h * 0.26, h * 0.1, t);
  // The far hill with a row of hazy pines.
  const back = (x: number) => h * (0.6 + 0.06 * Math.sin((x / h) * 1.3 + 0.5));
  p.band(w * 0.34, w, r, back, () => h, grad(90, ICE, 0, 0xa5c8e8, 0.5));
  for (let i = 0; i < 5; i++) {
    const x = w * (0.5 + i * 0.1 + hash(i, 5) * 0.05);
    if (x > w - r - h * 0.15) continue;
    pine(p, x, back(x) + h * 0.04, h * (0.2 + hash(i, 6) * 0.12), 0x24425e, 0.8, false);
  }
  snowfall(p, w * 0.36, w - r, 10, Math.max(h * 0.012, 0.45), 0.09, 0.55, 20, t);
  // The cabin among its pines, sunk a little in the snow.
  const front = (x: number) => h * (0.86 + 0.035 * Math.sin((x / h) * 1.7 + 1.9));
  const size = h * 0.55;
  pine(p, cx - h * 1.02, front(cx - h * 1.02) + h * 0.05, h * 0.36, PINE, 1, true);
  pine(p, cx - h * 0.62, front(cx - h * 0.62) + h * 0.05, h * 0.56, PINE, 1, true);
  cabin(p, cx, front(cx) + h * 0.03, size, t);
  const bx = w - r - h * 0.4;
  pine(p, bx, front(bx) + h * 0.05, h * 0.84, PINE, 1, true);
  p.band(w * 0.3, w, r, front, () => h, grad(90, SNOW, 0, SNOW, 0.96));
  p.band(w * 0.3, w, r, (x) => front(x) + h * 0.05, () => h, grad(90, 0xbfdbfe, 0, 0xbfdbfe, 0.35));
  // Firelight spilling on the snow, and a lantern by the door.
  const flicker = fire(t);
  p.glowBox(cx - size * 0.2, front(cx) + h * 0.05, size * 0.55, h * 0.06, EMBER, 0.4 * flicker);
  const lx = cx + h * 0.56;
  lantern(p, lx, front(lx) + h * 0.03, h * 0.44, t);
  // Frost glinting on the snow.
  for (let i = 0; i < 3; i++) {
    const phase = (t * 0.6 + i / 3) % 1;
    const n = Math.max(0, Math.trunc(t * 0.6 + i / 3)) * 3 + i;
    const x = Math.min(w * (0.4 + hash(n, 7) * 0.56), w - r * 1.5);
    const y = front(x) + h * (0.03 + hash(n, 8) * 0.06);
    const k = Math.sin(phase * PI) ** 2;
    p.glow(x, y, h * 0.1, FROST, k * 0.5);
    p.sparkle(x, y, h * 0.06 * k, 0, solid(0xffffff, k));
  }
  snowfall(p, w * 0.34, w - r, 11, Math.max(h * 0.022, 0.7), 0.16, 0.9, 30, t);
  // Big crystal flakes drifting past in front.
  for (let i = 0; i < 2; i++) {
    const life = remEuclid(t * (0.045 + i * 0.012) + i * 0.55, 1);
    const x = w * (0.5 + i * 0.27) + Math.sin(life * 4 + i * 2) * h * 0.2;
    const y = h * (-0.2 + life * 1.4);
    const rr = h * (0.12 + i * 0.02);
    const a = fade(life);
    p.glow(x, y, rr * 1.8, ICE, 0.3 * a);
    crystal(p, x, y, rr, t * (0.3 + i * 0.1) + i, a);
  }
}

/** Icicle hanging from (x, y), `len` long and `half` wide at its root. */
function icicle(p: Pen, x: number, y: number, len: number, half: number, alpha: number): void {
  if (!(len >= 1)) return;
  const shape: Pt[] = [[x - half, y], [x + half, y], [x + half * 0.35, y + len * 0.55], [x + half * 0.08, y + len], [x - half * 0.3, y + len * 0.5]];
  p.poly(shape, grad(180, 0xf0f9ff, 0.95 * alpha, 0x7dd3fc, 0.55 * alpha));
  if (len >= 5) {
    p.line([[x - half * 0.45, y + len * 0.05], [x - half * 0.12, y + len * 0.6]], Math.max(half * 0.3, 0.4), solid(0xffffff, 0.75 * alpha));
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const ringR = c + w * 0.6;
  if (!front) {
    p.glow(c, c, c * 1.5, 0x7dd3fc, 0.35);
    // Icicles hanging from the lower half of the ring, a drop gathering at each tip.
    const n = s >= 60 ? 9 : 7;
    for (let i = 0; i < n; i++) {
      const f = (i + 0.5) / n;
      const a = (0.1 + 0.8 * f) * PI;
      const [x, y] = polar(c, c, a, c + w * 1.05);
      const len = s * (0.05 + 0.13 * Math.sin(a) ** 2 * (0.6 + 0.4 * hash(i, 1)));
      const half = w * (0.42 + 0.15 * hash(i, 2));
      icicle(p, x, y - w * 0.5, len + w * 0.5, half, 1);
      const life = remEuclid(t * (0.2 + hash(i, 3) * 0.15) + hash(i, 4), 1);
      const [tx, tip] = [x + half * 0.08, y + len];
      const dr = Math.max(s * 0.014, 0.6);
      if (life < 0.75) {
        const k = life / 0.75;
        p.circle(tx, tip + dr * k * 0.6, dr * k, solid(FROST, 0.9 * k));
      } else {
        const k = (life - 0.75) / 0.25;
        p.circle(tx, tip + dr + k * k * s * 0.3, dr, solid(FROST, 0.9 * (1 - k)));
      }
    }
    // The frosted ice ring, a shine running around it.
    p.conicRing(c, c, ringR, w * 1.2, (u) => {
      const base = cycle([0xe0f2fe, SKY_BLUE, ICE, 0x7dd3fc, 0xdbeafe], u);
      const shine = wave((u - t * 0.12) * TAU) ** 16;
      return [mix(base, 0xffffff, shine * 0.9), 1];
    });
    p.ring(c, c, ringR + w * 0.6, Math.max(w * 0.16, 0.5), 0x3b82f6, 0.5);
    p.ring(c, c, c + w * 0.14, Math.max(w * 0.14, 0.5), 0xffffff, 0.85);
    // Frost glinting on the ice.
    for (let i = 0; i < 3; i++) {
      const phase = (t * 0.7 + i / 3) % 1;
      const n = Math.max(0, Math.trunc(t * 0.7 + i / 3)) * 3 + i;
      const [x, y] = polar(c, c, hash(n, 30) * TAU, ringR);
      const k = Math.sin(phase * PI) ** 2;
      p.glow(x, y, s * 0.06, 0xffffff, k * 0.5);
      p.sparkle(x, y, s * 0.05 * k, 0, solid(0xffffff, k));
    }
    // Snow falling behind.
    for (let i = 0; i < 6; i++) {
      const life = remEuclid(t * (0.3 + hash(i, 26) * 0.15) + hash(i, 27), 1);
      const x = s * (-0.3 + hash(i, 28) * 1.6) + Math.sin(life * 5 + i) * w;
      p.circle(x, s * (-0.3 + life * 1.6), Math.max(s * 0.016, 0.5), solid(0xffffff, fade(life) * 0.8));
    }
  } else {
    // Snow piled on top of the ring, shaded underneath and lit along its crest.
    const [from, to] = [toRad(-158), toRad(-22)];
    const steps = 28;
    const crest: Pt[] = [];
    for (let i = 0; i <= steps; i++) {
      const f = i / steps;
      const a = from + (to - from) * f;
      const lump = 0.72 + 0.2 * Math.sin(f * 11 + 0.5) + 0.08 * Math.sin(f * 29);
      crest.push(polar(c, c, a, c + w * (0.9 + 1.25 * Math.max(Math.sin(f * PI), 0) ** 0.7 * lump)));
    }
    const under = (f: number) => c + w * (0.2 - 0.3 * Math.sin(f * PI));
    const cap = crest.slice();
    for (let i = steps; i >= 0; i--) {
      const f = i / steps;
      cap.push(polar(c, c, from + (to - from) * f, under(f)));
    }
    p.poly(cap, grad(180, 0xffffff, 1, 0xdbeafe, 1));
    const shade: Pt[] = [];
    for (let i = 0; i <= steps; i++) {
      const f = i / steps;
      shade.push(polar(c, c, from + (to - from) * f, under(f) + w * 0.55 * Math.sin(f * PI)));
    }
    for (let i = steps; i >= 0; i--) {
      const f = i / steps;
      shade.push(polar(c, c, from + (to - from) * f, under(f)));
    }
    p.poly(shade, solid(SKY_BLUE, 0.4));
    const lit: Pt[] = crest.slice(3, steps - 2).map(([x, y]): Pt => [c + (x - c) * 0.985, c + (y - c) * 0.985]);
    p.line(lit, Math.max(w * 0.22, 0.5), solid(0xffffff, 0.9));
    // The big crystal at the upper right, glinting.
    const bob = Math.sin(t * 0.9) * s * 0.012;
    const [x, y0] = polar(c, c, -FRAC_PI_2 + 0.85, c + w * 1.3);
    const y = y0 + bob;
    const rr = s * 0.17;
    const spin = t * 0.2;
    p.glow(x, y, rr * 2.2, ICE, 0.5);
    crystal(p, x, y, rr, spin, 1);
    const life = remEuclid(t * 0.6, 1);
    const a = spin + (Math.max(0, Math.trunc(t * 0.6)) % 6) * TAU / 6;
    const [gx, gy] = [x + Math.cos(a) * rr * 0.86, y + Math.sin(a) * rr * 0.86];
    const shine = Math.sin(life * PI) ** 2;
    p.glow(gx, gy, s * 0.07, 0xffffff, shine * 0.6);
    p.sparkle(gx, gy, s * 0.06 * shine, 0, solid(0xffffff, shine));
    // Small flakes drifting down past the left side.
    for (let i = 0; i < 3; i++) {
      const life = remEuclid(t * (0.16 + hash(i, 10) * 0.08) + hash(i, 11), 1);
      const x = s * (-0.3 + hash(i, 12) * 0.22) + Math.sin(life * 4 + i) * w * 0.8;
      const y = s * (-0.1 + life * 1.25);
      crystal(p, x, y, s * (0.05 + hash(i, 13) * 0.035), t * 0.5 + i, fade(life));
    }
  }
}

/** Frost fern growing from (x, y) along `ang`, `len` long, curling by `curl`. */
function fern(p: Pen, x: number, y: number, ang: number, curl: number, len: number, alpha: number): void {
  if (!(len >= 4)) return;
  const point = (f: number): [number, number, number] => {
    const a = ang + curl * f * f;
    const d = len * f;
    return [x + Math.cos(a) * d, y + Math.sin(a) * d, a];
  };
  const stem: Pt[] = [];
  for (let i = 0; i <= 8; i++) {
    const [px, py] = point(i / 8);
    stem.push([px, py]);
  }
  p.line(stem, 1.1, solid(0xf0f9ff, alpha));
  for (let k = 0; k < 6; k++) {
    const f = 0.18 + k * 0.13;
    const [bx, by, a] = point(f);
    const side = k % 2 === 0 ? 1 : -1;
    const b = a + side * 0.85;
    const l = len * 0.3 * (1 - f * 0.75);
    const mid: Pt = [bx + Math.cos(b - side * 0.15) * l * 0.5, by + Math.sin(b - side * 0.15) * l * 0.5];
    p.line([[bx, by], mid, [bx + Math.cos(b) * l, by + Math.sin(b) * l]], 0.8, solid(0xf0f9ff, alpha * 0.85));
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Cold light along the bottom and a soft drift of snow.
  p.glowBox(w * 0.5, h, w * 0.6, h * 0.12, ICE, 0.1);
  const drift = (x: number) => h - 9 - Math.sin(x * 0.035 + 0.8) * 3.5 - Math.sin(x * 0.011) * 4.5;
  p.band(0, w, radius, drift, () => h, grad(180, 0xf0f9ff, 0.16, 0xbfdbfe, 0.07));
  // Frost ferns creeping in from the lower corners.
  const reach = Math.min(Math.min(w, h) * 0.28, 110);
  const corners: [number, number][] = [[1, radius * 0.75], [-1, w - radius * 0.75]];
  for (const [sx, x0] of corners) {
    const up = -FRAC_PI_2 + sx * 0.5;
    const flat = -FRAC_PI_2 + sx * 1.15;
    fern(p, x0, h - radius * 0.75, up, sx * 0.3, reach, 0.12);
    fern(p, x0 + sx * 6, h - radius * 0.75, flat, -sx * 0.25, reach * 0.7, 0.1);
  }
  // Snow at three depths.
  const [lo, hi] = [radius, Math.max(w - radius, radius)];
  const far = [lo, hi];
  snowfall(p, far[0], far[1], 22, 0.7, 0.035, 0.32, 40, t);
  snowfall(p, lo, hi, 10, 1.4, 0.06, 0.5, 50, t);
  for (let i = 0; i < 2; i++) {
    const life = remEuclid(t * (0.025 + i * 0.008) + i * 0.5, 1);
    const x = clamp(w * (0.12 + i * 0.74) + Math.sin(life * 4 + i) * 18, lo, hi);
    const y = h * (-0.05 + life * 1.1);
    crystal(p, x, y, 7, t * 0.3 + i, fade(life) * 0.35);
  }
  // Glints on the drift and the frost.
  for (let i = 0; i < 4; i++) {
    const phase = (t * 0.45 + i / 4) % 1;
    const n = Math.max(0, Math.trunc(t * 0.45 + i / 4)) * 4 + i;
    const x0 = lo + (hi - lo) * hash(n, 60);
    const y = i % 2 === 0 ? drift(x0) + 4 : h - radius - hash(n, 61) * reach * 0.8;
    const x = i % 2 === 0 ? x0 : hash(n, 62) < 0.5 ? lo + reach * 0.4 * hash(n, 63) : hi - reach * 0.4 * hash(n, 63);
    const k = Math.sin(phase * PI) ** 2;
    p.glow(x, y, 9, FROST, k * 0.35);
    p.sparkle(x, y, 3.5 * k, 0, solid(0xffffff, k * 0.75));
  }
}
