import { Pen, clamp, cssAngle, cycle, hash, linear, polar, solid, wave, TAU } from '../pen';
import { cardEdge, each, edgeSweep, fadeLeft, glowRing, plate, reveal, ridge, starfield, twinkles } from '../kit';
import { cardUnit, edgeFlash, glitter, sweep } from '../kit';

const lights = [0x2dd4bf, 0x4ade80, 0x22d3ee, 0x8b5cf6, 0xe879f9];

function curtain(p: Pen, x0: number, x1: number, foot: (x: number) => number, tall: number, salt: number, alpha: number): void {
  const step = Math.max(tall * 0.035, 0.9);
  p.add((q) => {
    for (let x = x0, i = 0; x < x1; x += step, i++) {
      const u = (x - x0) / (x1 - x0);
      const fold = 0.5 + 0.5 * Math.sin(u * 17 + salt) * Math.sin(u * 5.3 + salt * 2.1);
      const ray = (0.45 + 0.55 * hash(i, salt)) * (0.35 + 0.65 * fold);
      const height = tall * (0.55 + 0.45 * fold) * (0.8 + 0.2 * hash(i, salt + 1));
      const color = cycle(lights, u * 0.9 + salt * 0.13);
      const y = foot(x);
      q.rect(x, y - height, step * 1.6, height, 0, linear(180, [[0, 0x8b5cf6, 0], [0.4, color, alpha * ray * 0.45], [0.86, color, alpha * ray], [1, 0xf0fdfa, 0]]));
    }
  });
}

function veil(p: Pen, key: string, salt: number, phase: number, lift: number): ReturnType<Pen['sprite']> {
  const [w, h] = [p.w, p.h];
  return p.sprite(key, w, h, (q) => {
    curtain(q, 0, w, (x) => h * (lift + 0.13 * Math.sin((x / h) * 1.25 + phase)), h * 0.8, salt, 0.75);
    fadeLeft(q, Math.max(1 - (4.9 * h) / w, 0.1), Math.max(1 - (2.6 * h) / w, 0.5), 0.06);
  });
}

function crown(p: Pen, key: string, s: number, salt: number): ReturnType<Pen['sprite']> {
  const span = s * 1.9;
  const c = s / 2;
  return p.sprite(key, span, span, (q) => {
    const m = span / 2;
    q.add(() => {
      const n = 120;
      for (let i = 0; i < n; i++) {
        const a = (i / n) * TAU;
        const fold = 0.5 + 0.5 * Math.sin(a * 5 + salt) * Math.sin(a * 2 + salt * 1.7);
        const len = c * (0.2 + 0.68 * fold) * (0.75 + 0.25 * hash(i, salt));
        const half = (TAU / n) * 0.9;
        const color = cycle(lights, i / n + salt * 0.21);
        const k = 0.3 + 0.7 * fold;
        q.poly(
          [polar(m, m, a - half, c * 0.96), polar(m, m, a + half, c * 0.96), polar(m, m, a + half * 0.4, c * 0.96 + len), polar(m, m, a - half * 0.4, c * 0.96 + len)],
          linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, 0xf0fdfa, 0.5 * k], [0.25, color, 0.75 * k], [1, 0x8b5cf6, 0]]),
        );
      }
    });
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'aurora-placa', [[0, 0x04121f, 0.3], [0.5, 0x06202e, 0.9], [1, 0x0b2440, 1]], (q, { w, h, X }) => {
    q.add(() => {
      q.blob(X(1.6), h * 1.05, h * 2.6, h * 0.5, 0x0d9488, 0.5);
      q.blob(X(0.6), h * 0.1, h * 1.4, h * 0.6, 0x4c1d95, 0.45);
    });
    starfield(q, Math.round(20 + (w / h) * 4), X(5.4), 0, h * 5.4, h * 0.7, 12, 0.9, [0xffffff, 0xccfbf1, 0xddd6fe]);
    const peak = (x: number) => h * (0.86 - 0.3 * Math.max(0, 1 - Math.abs(x - X(1.5)) / (h * 1.1)) - 0.18 * Math.max(0, 1 - Math.abs(x - X(0.45)) / (h * 0.8)) - 0.1 * Math.max(0, 1 - Math.abs(x - X(2.9)) / (h * 0.9)));
    ridge(q, X(4.4), w, peak, h, linear(180, [[0, 0x1b4460, 1], [0.35, 0x0c2238, 1], [1, 0x040d18, 1]]), 2);
    ridge(q, X(4.4), w, (x) => peak(x) + h * 0.22 + Math.sin(x * 0.35) * h * 0.02, h, linear(180, [[0, 0x071a2b, 1], [1, 0x020810, 1]]), 2);
  });
  const { w, h, X, from, to } = at;
  const sway = Math.sin(t * 0.32);
  const a = veil(p, 'aurora-veu-a', 3, 0.4, 0.66);
  const b = veil(p, 'aurora-veu-b', 9, 2.6, 0.58);
  p.add((q) => {
    q.stamp(a, sway * h * 0.12, 0, 0.55 + 0.4 * wave(t * 0.5));
    q.stamp(b, -sway * h * 0.16, Math.sin(t * 0.4) * h * 0.03, 0.5 + 0.45 * wave(t * 0.5 + 2.2));
    q.blob(X(1.8) + sway * h * 0.4, h * 0.42, h * 1.5, h * 0.4, 0x5eead4, 0.1 + 0.1 * wave(t * 0.7));
  });
  for (let i = 0; i < 9; i++) {
    const x = w * (from + hash(i, 1) * (0.98 - from));
    const y = h * (0.06 + hash(i, 2) * 0.5);
    const k = wave(t * (0.9 + hash(i, 3) * 2) + i * 1.7) ** 3 * reveal(x, w, from, to);
    p.add((q) => q.glow(x, y, h * 0.08, 0xccfbf1, k * 0.7));
    p.circle(x, y, 0.5 + k * 0.4, solid(0xffffff, k));
  }
  twinkles(p, 2, (i, n) => [X(0.4 + hash(i * 5 + n, 7) * 3.2), h * (0.14 + hash(i * 5 + n, 8) * 0.3)], h * 0.2, 20, t, 0x99f6e4);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  if (!front) {
    p.add((q) => q.blob(c, c, c * 1.7, c * 1.7, 0x0f766e, 0.5));
    const a = crown(p, 'aurora-coroa-a', s, 2);
    const b = crown(p, 'aurora-coroa-b', s, 7);
    p.add((q) => {
      q.stampAt(a, c, c, 1, t * 0.09, 0.55 + 0.4 * wave(t * 0.6));
      q.stampAt(b, c, c, 1, -t * 0.07, 0.5 + 0.45 * wave(t * 0.6 + 2.4));
    });
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle([0x2dd4bf, 0x4ade80, 0x22d3ee, 0x8b5cf6, 0xe879f9, 0x22d3ee], u - t * 0.05));
    return;
  }
  each(small ? 4 : 9, 30, t, 0.22, (life, i, seed) => {
    const a = hash(seed, 1) * TAU;
    const [x, y] = polar(c, c, a + life * 0.5, c * (1.05 + life * 0.7));
    const k = Math.sin(life * Math.PI);
    p.add((q) => q.glow(x, y, s * 0.045, cycle(lights, hash(seed, 2)), k * 0.9));
    p.circle(x, y, Math.max(s * 0.008, 0.4), solid(0xffffff, k));
  });
  twinkles(p, small ? 2 : 3, (i, n) => polar(c, c, hash(i * 3 + n, 5) * TAU, c * (1.3 + hash(n + i, 6) * 0.4)), s * (small ? 0.2 : 0.14), 40, t, 0x99f6e4);
}

function band(p: Pen, key: string, salt: number, phase: number): ReturnType<Pen['sprite']> {
  const [w, h] = [p.w, p.h];
  return p.sprite(key, w, h * 0.6, (q) => curtain(q, 0, w, (x) => h * (0.52 + 0.04 * Math.sin((x / w) * 5 + phase)), h * 0.24, salt, 0.36), 0.6);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('aurora-fundo', w, h, (q) => {
    starfield(q, clamp(Math.round((w * h) / 1500), 30, 200), 0, 0, w, h * 0.8, 14, 0.7, [0xffffff, 0xccfbf1, 0xddd6fe]);
    q.add(() => q.blob(w * 0.5, h * 1.02, w * 0.8, h * 0.16, 0x0d9488, 0.3));
  }, 0.75);
  p.stamp(back, 0, 0);
  const sway = Math.sin(t * 0.25);
  const a = band(p, 'aurora-faixa-a', 4, 0.5);
  const b = band(p, 'aurora-faixa-b', 11, 3.1);
  p.add((q) => {
    q.stamp(a, sway * w * 0.03, 0, 0.5 + 0.4 * wave(t * 0.45));
    q.stamp(b, -sway * w * 0.04, h * 0.03, 0.45 + 0.45 * wave(t * 0.45 + 2.2));
  });
  for (let i = 0; i < 16; i++) {
    const [x, y] = [w * hash(i, 1), h * hash(i, 2) * 0.85];
    const k = wave(t * (0.7 + hash(i, 3) * 2) + i * 1.7) ** 3;
    p.add((q) => q.glow(x, y, 3, 0xccfbf1, k * 0.6));
    p.circle(x, y, 0.5 + k * 0.5, solid(0xffffff, k * 0.9));
  }
  twinkles(p, 2, (i, n) => [w * (0.1 + hash(i * 3 + n, 37) * 0.8), h * (0.35 + hash(i * 3 + n, 38) * 0.6)], clamp(w * 0.03, 5, 12), 36, t, 0x99f6e4, 0.3);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(170, [[0, 0x5eead4, 0.95], [0.35, 0x4ade80, 0.5], [0.7, 0x8b5cf6, 0.65], [1, 0xe879f9, 0.9]]);
  const u = cardEdge(p, 'aurora-moldura', radius, tone, 0x2dd4bf);
  const glow = p.sprite('aurora-pe', w, 40 * u, (q) => curtain(q, 0, w, () => 40 * u, 34 * u, 5, 0.6));
  p.add((q) => q.stamp(glow, Math.sin(t * 0.3) * 4 * u, h - 40 * u, 0.5 + 0.4 * wave(t * 0.5)));
  edgeSweep(p, t, 0.06, 0x99f6e4, u);
  twinkles(p, 2, (i, n) => [i === 0 ? 16 * u + hash(n, 3) * 30 * u : w - 16 * u - hash(n, 4) * 30 * u, h - (10 + hash(n + i, 5) * 22) * u], 9 * u, 50, t, 0x99f6e4, 0.35);
}

export function entrance(p: Pen, r: number, k: number): void {
  const u = cardUnit(p);
  sweep(p, r, k, 0x2dd4bf, 0.45, 0.7);
  sweep(p, r, k - 0.1, 0x8b5cf6, 0.4, 0.7);
  sweep(p, r, k - 0.2, 0x4ade80, 0.3, 0.7);
  glitter(p, k, 15, 71, 8 * u, [0xffffff, 0x99f6e4, 0xddd6fe]);
  edgeFlash(p, r, k, 0x5eead4);
}
