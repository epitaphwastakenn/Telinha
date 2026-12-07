// Aurora: curtains of northern lights rippling over snowy peaks under the stars, with
// ice crystals glittering in the cold air.

import { Pen, circlePoints, cssAngle, fade, grad, hash, mix, polar, solid, wave, clamp, remEuclid, PI, TAU, type Pt } from '../pen';

/** One curtain of light. Heights are fractions of `unit`, measured down from `top`. */
interface Curtain {
  top: number;
  unit: number;
  /** Where the hem hangs, how much it ripples and how far the rays reach up. */
  level: number;
  amp: number;
  reach: number;
  /** Color at the hem and towards the crown (where it fades out). */
  hem: number;
  crown: number;
  alpha: number;
  speed: number;
  phase: number;
}

function hemAt(c: Curtain, x: number, t: number): number {
  const ph = t * c.speed + c.phase;
  const u = x / c.unit;
  return c.top + c.unit * (c.level + Math.sin(u * 1.2 + ph) * c.amp + Math.sin(u * 3.1 - ph * 1.3) * c.amp * 0.32);
}

/**
 * The curtain from x0 to x1: thin rays that shimmer and stretch, bright at the hem
 * and fading upwards, with a brighter fold travelling along. `r` keeps the rays
 * inside the area's rounded top corners.
 */
function paintCurtain(c: Curtain, p: Pen, x0: number, x1: number, r: number, t: number, pieces: number, fine: number): void {
  const span = x1 - x0;
  if (!(span > 4 && c.unit > 1)) return;
  const step = Math.max(Math.max(span / Math.max(pieces, 1), c.unit * 0.055), 2.5);
  const ph = t * c.speed + c.phase;
  const fold = x0 + remEuclid(t * 0.07 + c.phase * 0.13, 1) * (span + c.unit * 3) - c.unit * 1.5;
  let x = x0;
  let i = 0;
  while (x < x1 - 0.5 && i < 400) {
    const x2 = Math.min(x + step, x1);
    const xm = (x + x2) * 0.5;
    const grow = clamp((xm - x0) / (c.unit * 1.5), 0, 1);
    const shimmer = wave((xm / c.unit) * 7.3 + ph * 2.4 + hash(i, 3) * 2) * 0.55 + wave((xm / c.unit) * 1.9 - ph * 1.1) * 0.45;
    const bright = Math.exp(-(((xm - fold) / (c.unit * 0.8)) ** 2));
    const [b1, b2] = [hemAt(c, x, t), hemAt(c, x2, t)];
    const reach = c.unit * c.reach * (0.4 + 0.6 * shimmer) * (0.55 + 0.45 * grow);
    const top = Math.max(Math.min(b1, b2) - reach, p.inset(xm, r) + 0.5);
    const alpha = c.alpha * Math.min(0.3 + 0.7 * shimmer + 0.5 * bright, 1) * grow;
    if (alpha > 0.01 && top < Math.min(b1, b2) - 0.5) {
      // Narrower at the top, so the rays part like real ones.
      const q = (x2 - x) * (0.18 + 0.2 * hash(i, 4));
      p.poly([[x, b1], [x2, b2], [xm + q, top], [xm - q, top]], grad(0, c.hem, alpha, c.crown, 0));
    }
    x = x2;
    i += 1;
  }
  // Fine bright streaks sliding along the curtain.
  const hot = mix(c.hem, 0xffffff, 0.45);
  for (let j = 0; j < fine; j++) {
    const u = remEuclid(hash(j, 7) + t * 0.012 * (hash(j, 8) - 0.5), 1);
    const x = x0 + span * u;
    const grow = clamp((x - x0) / (c.unit * 1.5), 0, 1) * clamp((x1 - x) / (c.unit * 0.3), 0, 1);
    const pulse = wave(t * (0.7 + hash(j, 9)) + j * 2.3);
    const b = hemAt(c, x, t);
    const top = Math.max(b - c.unit * c.reach * (0.5 + 0.5 * pulse), p.inset(x, r) + 0.5);
    const alpha = c.alpha * grow * (0.35 + 0.65 * pulse);
    if (alpha > 0.01 && top < b - 1) {
      p.line([[x, b], [x, top]], Math.max(c.unit * 0.014, 0.5), grad(0, hot, alpha, c.crown, 0));
    }
  }
}

/** The bright, rippling hem: a soft glow and a hot thread of light. */
function paintHem(c: Curtain, p: Pen, x0: number, x1: number, t: number): void {
  if (!(x1 - x0 > 4)) return;
  const points: Pt[] = [];
  for (let i = 0; i <= 40; i++) {
    const x = x0 + ((x1 - x0) * i) / 40;
    points.push([x, hemAt(c, x, t)]);
  }
  p.line(points, c.unit * 0.1, grad(90, c.hem, 0, c.hem, c.alpha * 0.26));
  const hot = mix(c.hem, 0xffffff, 0.55);
  p.line(points, Math.max(c.unit * 0.022, 0.8), grad(90, hot, 0, hot, c.alpha * 0.95));
}

/**
 * Jagged mountain range: (height 0..1 at x, height where its snow starts, whether x is on
 * the lit left side of its peak).
 */
function range(x: number, width: number, salt: number): [number, number, boolean] {
  const v = Math.max(x / Math.max(width, 1), 0);
  const cell = Math.floor(v);
  const f = v - cell;
  const i = Math.max(0, Math.trunc(cell));
  const peak = 0.45 + hash(i, salt) * 0.55;
  const apex = 0.3 + hash(i, salt + 1) * 0.4;
  const rise = f < apex ? f / apex : (1 - f) / (1 - apex);
  const jag = Math.sin(v * 9.7 + hash(i, salt + 2) * 6) * 0.06 * rise;
  const valley = 0.22;
  const height = valley + (peak - valley) * clamp(rise + jag, 0, 1);
  return [height, valley + (peak - valley) * 0.58, f < apex];
}

/** Pine tree silhouette `tall` high standing at (x, base). */
function pine(p: Pen, x: number, base: number, tall: number, color: number, alpha: number): void {
  const k = tall;
  const points = (
    [
      [0, -1],
      [0.16, -0.68],
      [0.08, -0.68],
      [0.27, -0.36],
      [0.12, -0.37],
      [0.36, 0],
      [0.04, 0],
      [0.04, 0.12],
      [-0.04, 0.12],
      [-0.04, 0],
      [-0.36, 0],
      [-0.12, -0.37],
      [-0.27, -0.36],
      [-0.08, -0.68],
      [-0.16, -0.68],
    ] as Pt[]
  ).map(([u, v]): Pt => [x + u * k, base + v * k]);
  p.poly(points, solid(color, alpha));
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Polar night, a little teal low in the sky where the lights glow.
  p.plate(r, grad(90, 0x061a2e, 0.2, 0x07142f, 0.95));
  p.glowBox(w * 0.74, h * 0.72, w * 0.34, h * 0.5, 0x0d9488, 0.3);
  for (let i = 0; i < 22; i++) {
    const x = w * (0.26 + hash(i, 1) * 0.72);
    const y = h * (0.05 + hash(i, 2) * 0.55);
    if (y < p.inset(x, r) + 1) continue;
    const twinkle = wave(t * (0.9 + hash(i, 3) * 2) + i * 1.7) ** 3;
    const reveal = clamp((x / w - 0.24) / 0.2, 0, 1);
    p.circle(x, y, 0.4 + hash(i, 4) * 0.55 + twinkle * 0.3, solid(0xe0f2fe, (0.2 + twinkle * 0.7) * reveal));
  }
  const x0 = w * 0.33;
  const back: Curtain = { top: 0, unit: h, level: 0.4, amp: 0.07, reach: 0.4, hem: 0xa78bfa, crown: 0xf472b6, alpha: 0.5, speed: 0.22, phase: 1.7 };
  const front: Curtain = { top: 0, unit: h, level: 0.6, amp: 0.1, reach: 0.56, hem: 0x4ade80, crown: 0x22d3ee, alpha: 0.75, speed: 0.3, phase: 0 };
  p.glowBox(w * 0.75, h * 0.52, w * 0.28, h * 0.3, 0x10b981, 0.26 + 0.1 * wave(t * 0.5));
  paintCurtain(back, p, x0 + h * 0.5, w, r, t, 30, 6);
  paintHem(back, p, x0 + h * 0.5, w - 1, t);
  paintCurtain(front, p, x0, w, r, t, 50, 12);
  paintHem(front, p, x0, w - 1, t);
  // Snowy peaks, their snow catching the green light on the lit side.
  const mx0 = w * 0.36;
  const taper = (x: number) => clamp((x - mx0) / (h * 1.1), 0, 1);
  const width = h * 0.95;
  const lift = (height: number, x: number) => h * (1.03 - taper(x) * (0.05 + 0.55 * height));
  const ridge = (x: number) => lift(range(x, width, 41)[0], x);
  const snow = (x: number, lit: boolean) => {
    const [height, line, left] = range(x, width, 41);
    const top = lift(height, x);
    if (height <= line || left !== lit) return top;
    return Math.max(lift(line, x) + Math.sin((x / h) * 9) * h * 0.02, top);
  };
  p.band(mx0, w, r, ridge, () => h, grad(180, 0x1e3a5f, 0.98, 0x0b1a2e, 0.98));
  p.band(mx0, w, r, ridge, (x) => snow(x, true), grad(180, 0xf8fafc, 0.95, 0xa7f3d0, 0.75));
  p.band(mx0, w, r, ridge, (x) => snow(x, false), grad(180, 0xbfdbfe, 0.7, 0x475569, 0.55));
  const rim: Pt[] = [];
  for (let i = 0; i <= 60; i++) {
    const x = mx0 + ((w - r * 0.5 - mx0) * i) / 60;
    rim.push([x, ridge(x)]);
  }
  p.line(rim, Math.max(h * 0.012, 0.6), grad(90, 0x6ee7b7, 0, 0xa7f3d0, 0.5));
  // Dark foothills with pines in front.
  const near = (x: number) => {
    const u = x / h;
    return h * (1.04 - taper(x - h * 0.4) * (0.12 + 0.05 * Math.sin(u * 2.3) + 0.03 * Math.sin(u * 5.1)));
  };
  p.band(mx0, w, r, near, () => h, solid(0x020617, 0.97));
  for (let i = 0; i < 9; i++) {
    const x = w - r - h * (0.25 + i * 0.23 + hash(i, 50) * 0.1);
    if (x < w * 0.52) break;
    pine(p, x, near(x) + h * 0.03, h * (0.13 + hash(i, 51) * 0.1), 0x020617, 1);
  }
  // Ice crystals glittering as they drift down.
  for (let i = 0; i < 4; i++) {
    const cyc = t * 0.3 + hash(i, 60);
    const life = cyc - Math.trunc(cyc);
    const n = Math.max(0, Math.trunc(Math.floor(cyc))) * 4 + i;
    const x = w * (0.45 + hash(n, 61) * 0.48);
    const y = h * (0.12 + hash(n, 62) * 0.45) + life * h * 0.15;
    const k = Math.sin(life * PI) ** 2;
    p.glow(x, y, h * 0.12, 0x99f6e4, k * 0.4);
    p.sparkle(x, y, h * 0.075 * k, life * 0.6, solid(0xf0fdfa, k * 0.95));
  }
  for (let i = 0; i < 8; i++) {
    const life = remEuclid(t * (0.08 + hash(i, 63) * 0.06) + hash(i, 64), 1);
    const x = w * (0.4 + hash(i, 65) * 0.56) + Math.sin(life * 5 + i) * h * 0.08;
    p.circle(x, h * (0.05 + life * 0.9), Math.max(h * 0.012, 0.5), solid(0xf0f9ff, fade(life) * 0.75));
  }
}

/**
 * Ribbons of aurora wound around the avatar: a bright rippling hem with crisp rays rising
 * off it over a faint wash of light, the rays sliding along as they shimmer. The part of each loop that comes towards us (the
 * lower side) is drawn in front of the ring.
 */
function ribbons(p: Pen, c: number, w: number, t: number, front: boolean): void {
  const N = 30;
  for (let k = 0; k < 2; k++) {
    const dir = k === 0 ? 1 : -1;
    const start = t * 0.28 * dir + k * 2.9;
    const span = 3.8;
    const [hem, crown] = k === 0 ? [0x4ade80, 0x22d3ee] : [0xc084fc, 0xf472b6];
    const hot = mix(hem, 0xffffff, 0.55);
    // (angle, hem radius, height of the light, fade at the ends) at fraction u.
    const sample = (u: number): [number, number, number, number] => {
      const a = start + span * u;
      const env = Math.max(Math.sin(u * PI), 0) ** 0.6;
      const base = c + w * (1.3 + 0.35 * Math.sin(a * 2.5 + t * 0.8 * dir + k * 1.7));
      const shimmer = wave(a * 7 + t * 1.9 * dir) * 0.5 + wave(a * 2.3 - t * 0.7) * 0.5;
      return [a, base, w * (1.6 + 1.6 * shimmer) * env, env];
    };
    const lean = 0.12 * dir;
    let i = 0;
    while (i < N) {
      const j = Math.min(i + 4, N);
      const [am, , , env] = sample(((i + j) * 0.5) / N);
      if ((Math.sin(am) > 0.25) === front && env > 0.02) {
        const thread: Pt[] = [];
        for (let q = i; q <= j; q++) {
          const [a, base] = sample(q / N);
          thread.push(polar(c, c, a, base));
        }
        const body = thread.slice();
        for (let q = j; q >= i; q--) {
          const [a, base, len] = sample(q / N);
          body.push(polar(c, c, a + lean, base + Math.max(len, 0.3)));
        }
        p.poly(body, grad(cssAngle(Math.cos(am), Math.sin(am)), hem, 0.4 * env, crown, 0));
        p.line(thread, Math.max(w * 0.55, 1), solid(hem, 0.35 * env));
        p.line(thread, Math.max(w * 0.2, 0.55), solid(hot, env));
      }
      i = j;
    }
    const RAYS = 22;
    for (let f = 0; f < RAYS; f++) {
      const u = remEuclid((f + 0.5) / RAYS + t * 0.012 * dir, 1);
      const [a, base, len, env] = sample(u);
      if ((Math.sin(a) > 0.25) !== front || env < 0.05) continue;
      const pulse = wave(t * (1.1 + hash(f + k * RAYS, 10)) + f * 2);
      const tip = polar(c, c, a + lean * 1.1, base + len * (0.75 + 0.45 * pulse));
      const color = f % 3 === 0 ? hot : hem;
      p.line([polar(c, c, a, base), tip], Math.max(w * 0.2, 0.5), grad(cssAngle(Math.cos(a), Math.sin(a)), color, env * (0.45 + 0.55 * pulse), crown, 0));
    }
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const ringR = c + w * 0.5;
  if (!front) {
    p.glow(c, c, c * 1.55, 0x064e3b, 0.55);
    [0x10b981, 0x22d3ee, 0x8b5cf6].forEach((color, i) => {
      const [x, y] = polar(c, c, t * 0.35 + (i * TAU) / 3, c * 0.85);
      p.glow(x, y, c * 1.1, color, 0.4);
    });
    for (let i = 0; i < 9; i++) {
      const [x, y] = polar(c, c, hash(i, 14) * TAU, c + w * (1.6 + hash(i, 15) * 2.6));
      const twinkle = wave(t * (1.2 + hash(i, 16) * 2) + i * 1.9) ** 2;
      p.circle(x, y, Math.max(s * 0.01, 0.45), solid(0xe0f2fe, 0.25 + twinkle * 0.6));
    }
    ribbons(p, c, w, t, false);
    // The ring: green and teal turning, with violet washing over.
    const loopPoints = circlePoints(c, c, ringR, 60);
    const turn = remEuclid(t * 30, 360);
    p.line(loopPoints, w, grad(turn, 0x34d399, 1, 0x0e7490, 1));
    p.line(loopPoints, w, grad(turn + 150, 0xc084fc, 0.9, 0xc084fc, 0));
    p.ring(c, c, c + w * 0.3, Math.max(w * 0.2, 0.5), 0xf0fdfa, 0.38);
  } else {
    ribbons(p, c, w, t, true);
    // Ice crystals glinting near the rim.
    for (let i = 0; i < 2; i++) {
      const cyc = t * 0.5 + i * 0.5;
      const n = Math.max(0, Math.trunc(Math.floor(cyc))) * 2 + i;
      const [x, y] = polar(c, c, hash(n, 6) * TAU, c + w * (2 + hash(n, 7) * 1.2));
      const k = Math.sin((cyc - Math.trunc(cyc)) * PI) ** 2;
      p.glow(x, y, s * 0.1, 0x99f6e4, k * 0.5);
      p.sparkle(x, y, s * 0.065 * k, 0.3, solid(0xf0fdfa, k));
    }
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Stars, thinning out downwards.
  for (let i = 0; i < 26; i++) {
    const [x, y] = [w * hash(i, 1), h * hash(i, 2) * Math.max(hash(i, 5), 0.3)];
    if (y < p.inset(x, radius) + 1) continue;
    const twinkle = wave(t * (0.7 + hash(i, 3) * 2) + i * 1.7) ** 3;
    p.circle(x, y, 0.45 + hash(i, 4) * 0.6, solid(0xe0f2fe, 0.1 + twinkle * 0.4));
  }
  // Two wide, faint curtains drifting across the middle of the card.
  const unit = h * 0.3;
  const back: Curtain = { top: h * 0.1, unit, level: 0.75, amp: 0.12, reach: 0.7, hem: 0xa78bfa, crown: 0xf472b6, alpha: 0.12, speed: 0.15, phase: 2.2 };
  const front: Curtain = { top: h * 0.18, unit, level: 0.95, amp: 0.15, reach: 0.85, hem: 0x34d399, crown: 0x22d3ee, alpha: 0.16, speed: 0.2, phase: 0.4 };
  p.glowBox(w * 0.78, h * 0.42, w * 0.25, h * 0.12, 0x10b981, 0.08 + 0.04 * wave(t * 0.4));
  paintCurtain(back, p, w * 0.5, w - radius, radius, t, 24, 4);
  paintCurtain(front, p, w * 0.38, w - radius, radius, t, 32, 8);
  paintHem(front, p, w * 0.38, w - radius, t);
  // Snowy mountains low along the bottom edge.
  const width = Math.max(w * 0.22, 8);
  const ridge = (x: number) => h * (1.01 - 0.11 * range(x + w * 0.3, width, 47)[0]);
  p.band(0, w, radius, ridge, () => h, grad(180, 0x1e3a5f, 0.5, 0x0b1a2e, 0.6));
  const snow = (x: number) => {
    const [height, line, left] = range(x + w * 0.3, width, 47);
    const top = h * (1.01 - 0.11 * height);
    if (height <= line || !left) return top;
    return Math.max(h * (1.01 - 0.11 * line), top);
  };
  p.band(0, w, radius, ridge, snow, grad(180, 0xf8fafc, 0.32, 0xa7f3d0, 0.18));
  // Snow and glittering ice drifting down.
  for (let i = 0; i < 14; i++) {
    const life = remEuclid(t * (0.035 + hash(i, 20) * 0.04) + hash(i, 21), 1);
    const x = radius + (w - radius * 2) * hash(i, 22) + Math.sin(life * 6 + i) * 8;
    p.circle(x, h * (0.02 + life * 0.9), 0.6 + hash(i, 23) * 0.7, solid(0xf0f9ff, fade(life) * 0.4));
  }
  for (let i = 0; i < 3; i++) {
    const cyc = t * 0.2 + i / 3;
    const n = Math.max(0, Math.trunc(Math.floor(cyc))) * 3 + i;
    const [x, y] = [w * (0.1 + hash(n, 24) * 0.8), h * (0.25 + hash(n, 25) * 0.55)];
    const k = Math.sin((cyc - Math.trunc(cyc)) * PI) ** 2;
    p.glow(x, y, 10, 0x99f6e4, k * 0.25);
    p.sparkle(x, y, 4 * k, 0.3, solid(0xf0fdfa, k * 0.6));
  }
}
