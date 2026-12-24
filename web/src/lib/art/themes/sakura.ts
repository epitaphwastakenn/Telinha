import { Pen, bezier, clamp, cssAngle, hash, linear, polar, radial, solid, wave, PI, TAU, type Pt } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, plate, twinkles } from '../kit';

function blossom(p: Pen, x: number, y: number, r: number, rot: number, alpha = 1): void {
  const size = r * 2.6;
  const art = p.sprite('sakura-flor', size, size, (q) => {
    const m = size / 2;
    q.add(() => q.glow(m, m, r * 1.25, 0xf9a8d4, 0.4));
    for (let i = 0; i < 5; i++) {
      const a = (i / 5) * TAU - PI / 2;
      q.petal(m, m, r, a, linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, 0xf0569f, 1], [0.38, 0xfbb9d9, 1], [1, 0xfff6fb, 1]]));
    }
    q.blob(m, m, r * 0.42, r * 0.42, 0xdb2777, 0.55);
    for (let i = 0; i < 7; i++) {
      const [sx, sy] = polar(m, m, (i / 7) * TAU + 0.3, r * (0.2 + (i % 2) * 0.07));
      q.line([[m, m], [sx, sy]], Math.max(r * 0.03, 0.3), solid(0xfde68a, 0.8));
      q.circle(sx, sy, Math.max(r * 0.045, 0.35), solid(0xfbbf24, 1));
    }
    q.add(() => q.glow(m, m, r * 0.3, 0xfef3c7, 0.7));
  });
  p.stampAt(art, x, y, 1, rot, alpha);
}

function leafPair(p: Pen, x: number, y: number, len: number, rot: number): void {
  for (const side of [-0.5, 0.55]) p.leaf(x, y, len, len * 0.3, rot + side, linear(cssAngle(Math.cos(rot + side), Math.sin(rot + side)), [[0, 0x3f7a4a, 1], [1, 0xa7e3b0, 1]]));
}

function petals(p: Pen, count: number, salt: number, t: number, w: number, h: number, size: number, fade: (x: number) => number): void {
  const longest = size * 1.3;
  const m = longest * 0.6 + 1;
  const art = size < 9 ? p.sprite('sakura-petala', m * 2, longest + 2, (q) => q.petal(m, longest + 1, longest, -PI / 2, linear(0, [[0, 0xf472b6, 1], [1, 0xfff1f7, 1]])), 2) : undefined;
  each(count, salt, t, 0.09, (life, i, seed) => {
    const x = w * (0.1 + hash(seed, 1) * 1.05) - life * w * 0.28 + Math.sin(life * 7 + i) * size * 1.6;
    const y = -size + life * (h + size * 2);
    const k = Math.min(life * 6, 1) * Math.min((1 - life) * 6, 1) * fade(x);
    const turn = life * (3 + hash(seed, 2) * 4) + i;
    const squash = 0.35 + 0.65 * Math.abs(Math.cos(turn * 1.3));
    const len = size * (0.7 + hash(seed, 3) * 0.6);
    p.placed(x, y, 1, turn, (q) => {
      if (art) q.part(art, [0, 0, m * 2, longest + 2], [m, longest + 1], 0, size * 0.5, len / longest, len / longest, 0, k);
      else q.petal(0, size * 0.5, len, -PI / 2, linear(0, [[0, 0xf472b6, k], [1, 0xfff1f7, k]]));
    }, squash);
  });
}

function bough(p: Pen, path: Pt[], w0: number, w1: number): void {
  p.taper(path, w0, w1, linear(180, [[0, 0x6b3046, 1], [1, 0x2f1220, 1]]));
  p.taper(path.map(([x, y]) => [x, y - w0 * 0.22] as Pt), w0 * 0.25, w1 * 0.2, solid(0xc98aa5, 0.5));
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'sakura-placa', [[0, 0x2a0d24, 0.3], [0.5, 0x4a1538, 0.9], [1, 0x6d1f4d, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x3b1040, 1], [0.6, 0x8a2a5c, 1], [1, 0xc0507d, 1]]));
    q.add(() => {
      q.blob(X(1.15), h * 0.44, h * 1.5, h * 1.1, 0xf472b6, 0.45);
      q.blob(X(3.4), h * 1.0, h * 1.6, h * 0.5, 0xe879f9, 0.25);
    });
    q.fill((s) => s.circle(X(1.15), h * 0.44, h * 0.34), radial(0.42, 0.38, 1.1, [[0, 0xffffff, 1], [0.6, 0xffe4f1, 1], [1, 0xf9b8d6, 1]]));
    for (let i = 0; i < 10; i++) q.add(() => q.blob(X(0.2 + hash(i, 1) * 4.6), h * hash(i, 2), h * (0.1 + hash(i, 3) * 0.14), h * (0.1 + hash(i, 3) * 0.14), 0xfbcfe8, 0.12 + hash(i, 4) * 0.12));
    const main = bezier([X(-0.15), h * 1.02], [X(0.9), h * 0.62], [X(1.9), h * 0.86], [X(3.3), h * 0.28], 26);
    bough(q, main, h * 0.085, h * 0.02);
    bough(q, bezier(main[9], [X(1.5), h * 0.36], [X(1.7), h * 0.26], [X(2.0), h * 0.12], 12), h * 0.04, h * 0.012);
    bough(q, bezier(main[4], [X(0.5), h * 0.5], [X(0.42), h * 0.3], [X(0.2), h * 0.14], 12), h * 0.04, h * 0.012);
    const spots: [number, number, number][] = [[0.28, 0.2, 0.2], [0.62, 0.62, 0.24], [1.02, 0.86, 0.17], [1.72, 0.74, 0.23], [2.02, 0.16, 0.19], [2.5, 0.6, 0.2], [3.2, 0.3, 0.16], [1.42, 0.46, 0.13], [2.9, 0.44, 0.11]];
    spots.forEach(([u, v, size], i) => {
      if (i % 3 === 0) leafPair(q, X(u), h * v, h * size * 1.1, hash(i, 5) * TAU);
      blossom(q, X(u), h * v, h * size, hash(i, 6) * TAU);
    });
  }, [4.3, 2.3]);
  const { w, h, X, from, to } = at;
  p.add((q) => q.blob(X(1.15), h * 0.44, h * (0.8 + 0.1 * wave(t * 0.6)), h * 0.8, 0xfbcfe8, 0.14 + 0.1 * wave(t * 0.6)));
  petals(p, 9, 20, t, w, h, h * 0.14, (x) => clamp((x / w - from) / (to - from), 0, 1));
  twinkles(p, 2, (i, n) => [X(0.3 + hash(i * 5 + n, 7) * 3.4), h * (0.14 + hash(i * 5 + n, 8) * 0.7)], h * 0.18, 30, t, 0xfbcfe8, 0.5);
}

const ringColors = [0xfff1f7, 0xf9a8d4, 0xf472b6, 0xfbcfe8, 0xe879f9, 0xf9a8d4];

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0xbe185d, 0.45);
      q.blob(c * 0.6, c * 1.4, c * 1.1, c * 1.1, 0xf472b6, 0.25 + 0.08 * wave(t * 0.8));
    });
    glowRing(p, c, c, c + w * 0.5, w, ringColors, t * 0.05);
    return;
  }
  const sway = Math.sin(t * 0.9) * 0.08;
  const twig = () => bezier(polar(c, c, 3.25, c * 1.3), polar(c, c, 2.7, c * 1.42), polar(c, c, 2.1, c * 1.36), polar(c, c, 1.5, c * 1.22), 14);
  const [bx, by, bw, bh] = [-s * 0.45, -s * 0.45, s * 1.9, s * 1.9];
  p.still('sakura-galho', bx, by, bw, bh, (q) => bough(q, twig(), w * 0.75, w * 0.22));
  const flowers: [number, number, number][] = small ? [[2.4, 1.08, 0.26], [-0.72, 1.1, 0.19]] : [[2.4, 1.1, 0.2], [2.98, 1.2, 0.13], [1.86, 1.2, 0.12], [-0.72, 1.12, 0.15], [-0.26, 1.2, 0.1]];
  flowers.forEach(([a, d, size], i) => {
    const [x, y] = polar(c, c, a, c * d);
    if (!small && i % 2 === 0) p.still(`sakura-folhas|${i}`, bx, by, bw, bh, (q) => leafPair(q, x, y, s * size * 1.25, a + 1.2 + i));
    blossom(p, x, y, s * size, sway * (i % 2 === 0 ? 1 : -1) + i * 1.1);
  });
  petals(p, small ? 2 : 5, 40, t * 0.9, s * 1.5, s * 1.9, s * (small ? 0.13 : 0.085), () => 1);
  twinkles(p, small ? 1 : 3, (i, n) => polar(c, c, -1.4 + hash(i * 3 + n, 5) * 2.6 + (i % 2) * PI, c * (1.32 + hash(n + i, 6) * 0.36)), s * (small ? 0.18 : 0.12), 50, t, 0xfce7f3);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('sakura-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.85, h * 0.3, w * 0.5, h * 0.22, 0xf472b6, 0.25);
      q.blob(w * 0.1, h * 0.95, w * 0.6, h * 0.2, 0xe879f9, 0.2);
      for (let i = 0; i < 16; i++) {
        const size = clamp(w * (0.03 + hash(i, 3) * 0.05), 4, 30);
        q.blob(w * hash(i, 1), h * (0.25 + hash(i, 2) * 0.75), size, size, 0xfbcfe8, 0.08 + hash(i, 4) * 0.1);
      }
    });
  }, 0.6);
  p.stamp(back, 0, 0);
  petals(p, 10, 60, t * 0.7, w, h, clamp(w * 0.03, 5, 12), () => 0.75);
  twinkles(p, 2, (i, n) => [w * (0.1 + hash(i * 3 + n, 37) * 0.8), h * (0.3 + hash(i * 3 + n, 38) * 0.6)], clamp(w * 0.03, 5, 12), 36, t, 0xfbcfe8, 0.3);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(160, [[0, 0xfff1f7, 0.95], [0.4, 0xf9a8d4, 0.55], [0.75, 0xf472b6, 0.65], [1, 0xfbcfe8, 0.95]]);
  const u = cardEdge(p, 'sakura-moldura', radius, tone, 0xec4899, (q, k) => {
    bough(q, bezier([w + 4 * k, h - 78 * k], [w - 16 * k, h - 40 * k], [w - 44 * k, h - 14 * k], [w - 96 * k, h - 9 * k], 18), 4.2 * k, 1.2 * k);
    bough(q, bezier([-4 * k, h - 52 * k], [10 * k, h - 26 * k], [28 * k, h - 12 * k], [58 * k, h - 8 * k], 14), 3.4 * k, 1 * k);
  });
  const sway = Math.sin(t * 0.8) * 0.07;
  const flowers: [number, number, number][] = [[w - 22, h - 24, 13], [w - 52, h - 13, 9], [w - 10, h - 56, 8.5], [w - 82, h - 11, 6.5], [18, h - 20, 10], [42, h - 11, 7], [8, h - 44, 6.5]];
  flowers.forEach(([x, y, size], i) => {
    const fx = x > w / 2 ? w - (w - x) * u : x * u;
    const fy = h - (h - y) * u;
    if (i % 3 === 0) leafPair(p, fx, fy, size * 1.3 * u, 3.8 + i);
    blossom(p, fx, fy, size * u, sway * (i % 2 === 0 ? 1 : -1) + i * 1.3);
  });
  edgeSweep(p, t, 0.06, 0xfce7f3, u);
  petals(p, 4, 90, t * 0.8, w, h, 7 * u, (x) => (x < w * 0.2 || x > w * 0.8 ? 1 : 0.35));
}

export { entrance, entranceTime } from './sakura_entrada';
