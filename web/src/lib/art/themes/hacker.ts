import { Pen, arcPoints, clamp, hash, linear, mix, polar, solid, wave, PI, TAU, type Sprite } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, plate, shade } from '../kit';

const green = 0x4ade80;
const mint = 0xbbf7d0;
const deep = 0x16a34a;

function glyph(p: Pen, x: number, y: number, cell: number, seed: number, color: number, alpha: number): void {
  const bit = cell / 4;
  for (let j = 0; j < 4; j++) {
    for (let i = 0; i < 3; i++) if (hash(seed * 12 + j * 3 + i, 91) < 0.48) p.rect(x + i * bit + bit * 0.5, y + j * bit, bit * 0.86, bit * 0.86, 0, solid(color, alpha));
  }
}

function strand(p: Pen, cell: number, n: number, salt: number): Sprite | undefined {
  const unit = Math.max(Math.round(cell), 2);
  return p.sprite(`hacker-fio-${salt}`, unit, unit * n * 1.25, (q) => {
    for (let j = 0; j < n; j++) {
      const k = (j + 1) / n;
      glyph(q, 0, j * unit * 1.25, unit, salt * 31 + j, j === n - 1 ? 0xf0fdf4 : mix(deep, green, k), j === n - 1 ? 1 : k ** 1.6 * 0.9);
    }
    q.add(() => q.blob(unit / 2, unit * (n - 0.5) * 1.25, unit * 1.4, unit * 1.6, green, 0.55));
  });
}

function rain(p: Pen, count: number, salt: number, t: number, x0: number, w: number, h: number, cell: number, alpha: number, fade: (x: number) => number = () => 1): void {
  const unit = Math.max(Math.round(cell), 2);
  each(count, salt, t, 0.22, (life, i, seed) => {
    const n = 5 + (i % 3);
    const art = strand(p, cell, n, i % 4);
    const tall = unit * n * 1.25;
    const x = x0 + Math.floor((hash(seed, 1) * w) / (unit * 1.6)) * unit * 1.6;
    const y = Math.floor((-tall + life * (h + tall)) / (unit * 0.625)) * unit * 0.625;
    p.stamp(art, x, y, alpha * (0.5 + hash(seed, 2) * 0.5) * fade(x));
  });
}

function dashes(p: Pen, cx: number, cy: number, r: number, n: number, duty: number, rot: number, width: number, color: number, alpha: number): void {
  const paths = Array.from({ length: n }, (_, i) => arcPoints(cx, cy, r, rot + (i / n) * TAU, rot + (i / n) * TAU + (TAU / n) * duty));
  p.tubes(paths, [[width, solid(color, alpha)]]);
}

function reticle(p: Pen, x: number, y: number, r: number, t: number): void {
  p.add((q) => {
    q.glow(x, y, r * 1.5, deep, 0.5);
    dashes(q, x, y, r, 3, 0.72, t * 0.5, r * 0.09, green, 0.9);
    dashes(q, x, y, r * 0.72, 12, 0.5, -t * 0.35, r * 0.06, mint, 0.6);
    dashes(q, x, y, r * 1.22, 2, 0.3, -t * 0.8, r * 0.05, mint, 0.75);
    q.glow(x, y, r * 0.5, green, 0.5 + 0.3 * wave(t * 3));
    const a = t * 1.6;
    q.poly([[x, y], polar(x, y, a, r * 0.96), polar(x, y, a - 0.5, r * 0.96)], linear((a * 180) / PI + 180, [[0, green, 0.5], [1, green, 0]]));
  });
  p.circle(x, y, r * 0.12, solid(0xf0fdf4, 1));
}

function bracket(p: Pen, x: number, y: number, sx: number, sy: number, len: number, width: number): void {
  p.strokes([[x + sx * len, y], [x, y], [x, y + sy * len]], [[width * 3, solid(green, 0.25), 'lighter'], [width, solid(mint, 1)]]);
}

function corners(p: Pen, c: number, s: number, reach: number, len: number, width: number, alpha: number): void {
  const mark = (width: number, color: number, tone: number) => (q: Pen) => {
    for (const [sx, sy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) {
      const [x, y] = [c + sx * reach, c + sy * reach];
      q.line([[x - sx * len, y], [x, y], [x, y - sy * len]], width, solid(color, tone));
    }
  };
  p.add((q) => q.still('hacker-cantos-luz', c - s, c - s, s * 2, s * 2, mark(width * 3, green, 0.25), alpha));
  p.still('hacker-cantos', c - s, c - s, s * 2, s * 2, mark(width, mint, 1), alpha);
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'hacker-placa', [[0, 0x03120a, 0.3], [0.5, 0x051c10, 0.9], [1, 0x082a17, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(100, [[0, 0x03120a, 1], [0.6, 0x052814, 1], [1, 0x094526, 1]]));
    q.add(() => {
      q.blob(X(1.0), h * 0.5, h * 1.3, h * 0.9, green, 0.16);
      const step = h * 0.2;
      for (let x = X(5.2); x < w; x += step) q.rect(x, 0, Math.max(h * 0.012, 0.5), h, 0, solid(green, 0.07));
      for (let y = step * 0.5; y < h; y += step) q.rect(X(5.2), y, h * 5.2, Math.max(h * 0.012, 0.5), 0, solid(green, 0.07));
    });
    const cell = Math.max(h * 0.14, 2);
    for (let i = 0; i < 18; i++) glyph(q, X(5) + hash(i, 1) * h * 4.8, hash(i, 2) * h, cell, i, green, 0.1 + hash(i, 3) * 0.16);
  });
  const { w, h, X } = at;
  const fade = shade(at);
  rain(p, w / h >= 6.4 ? 8 : 5, 20, t, X(4.6), h * 3, h, Math.max(h * 0.15, 2), 1, fade);
  reticle(p, X(1.0), h * 0.5, h * 0.3, t);
  const scan = ((t * 0.28) % 1) * h * 5.4;
  const beam = p.sprite('hacker-feixe', h * 0.95, h, (q) => {
    q.rect(0, 0, h * 0.7, h, 0, linear(90, [[0, mint, 0], [1, mint, 0.12]]));
    q.rect(h * 0.7, 0, h * 0.25, h, 0, linear(90, [[0, mint, 0.12], [1, mint, 0]]));
  });
  p.add((q) => {
    q.stamp(beam, X(5.2) + scan - h * 0.7, 0, fade(X(5.2) + scan));
    q.rect(X(5.2) + scan - h * 0.012, 0, Math.max(h * 0.024, 0.8), h, 0, solid(mint, 0.4 * fade(X(5.2) + scan)));
  });
  if (Math.floor(t * 2) % 2 === 0) p.rect(X(2.1), h * 0.62, h * 0.09, h * 0.16, 0, solid(mint, 0.9));
  p.rect(X(2.9), h * 0.7, h * 0.7, Math.max(h * 0.03, 0.8), 0, solid(green, 0.5 * fade(X(2.9))));
}

const ringColors = [mint, green, deep, green, 0x86efac, deep];

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.06, 1.5);
  const small = s < 40;
  const rr = c + w * 0.5;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x15803d, 0.45);
      q.blob(c, c, c * 1.4, c * 1.4, green, 0.08 + 0.06 * wave(t * 2));
    });
    glowRing(p, c, c, rr, w, ringColors, -t * 0.08, 0.7);
    p.add((q) => {
      dashes(q, c, c, rr + w * 1.7, 3, 0.7, t * 0.4, Math.max(w * 0.4, 0.7), green, 0.85);
      dashes(q, c, c, rr + w * 2.9, small ? 12 : 24, 0.35, -t * 0.25, Math.max(w * 0.5, 0.7), mint, 0.5);
    });
    return;
  }
  const a = t * 1.5;
  p.add((q) => {
    q.arc(c, c, rr, a - 1.1, a, w * 1.1, linear((a * 180) / PI + 90, [[0, mint, 0], [1, mint, 0.7]]));
    const [hx, hy] = polar(c, c, a, rr);
    q.glow(hx, hy, w * 3, mint, 0.9);
  });
  const reach = c + w * (small ? 3.4 : 4.2);
  const len = s * (small ? 0.16 : 0.13);
  const blink = 0.7 + 0.3 * wave(t * 4);
  corners(p, c, s, reach * 0.76, len, Math.max(s * 0.014, 0.8), blink);
  if (small) return;
  const cell = Math.max(s * 0.035, 2);
  rain(p, 2, 40, t, -s * 0.36, s * 0.16, s * 1.1, cell, 0.9);
  rain(p, 2, 50, t, s * 1.2, s * 0.16, s * 1.1, cell, 0.9);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const cell = clamp(w * 0.022, 4, 9);
  const back = p.sprite('hacker-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.88, h * 0.3, w * 0.5, h * 0.22, green, 0.14);
      q.blob(w * 0.1, h * 0.98, w * 0.6, h * 0.2, deep, 0.22);
      const step = clamp(w * 0.08, 14, 36);
      for (let x = step * 0.5; x < w; x += step) q.rect(x, 0, 0.6, h, 0, solid(green, 0.06));
      for (let y = step * 0.5; y < h; y += step) q.rect(0, y, w, 0.6, 0, solid(green, 0.06));
    });
    for (let i = 0; i < 40; i++) glyph(q, Math.floor((hash(i, 1) * w) / (cell * 1.6)) * cell * 1.6, h * (0.24 + hash(i, 2) * 0.76), cell, i, green, 0.06 + hash(i, 3) * 0.1);
  });
  p.stamp(back, 0, 0);
  rain(p, 9, 60, t * 0.6, 0, w, h, cell, 0.5);
  const scan = ((t * 0.12) % 1) * h * 1.2;
  p.add((q) => q.rect(0, scan - h * 0.12, w, h * 0.12, 0, linear(180, [[0, mint, 0], [1, mint, 0.07]])));
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(170, [[0, mint, 0.9], [0.4, green, 0.5], [0.75, deep, 0.55], [1, mint, 0.9]]);
  const u = cardEdge(p, 'hacker-moldura', radius, tone, deep, (q, k) => {
    const inset = 7 * k;
    for (const [x, y, sx, sy] of [[inset, inset, 1, 1], [w - inset, inset, -1, 1], [inset, h - inset, 1, -1], [w - inset, h - inset, -1, -1]]) bracket(q, x, y, sx, sy, 16 * k, 1.4 * k);
    for (let i = 0; i < 14; i++) q.rect(w * 0.3 + i * 5 * k, 4 * k, 1 * k, (i % 5 === 0 ? 6 : 3) * k, 0, solid(mint, 0.6));
  });
  edgeSweep(p, t, 0.09, mint, u);
  for (let i = 0; i < 3; i++) p.rect(w - (30 + i * 8) * u, h - 13 * u, 5 * u, 5 * u, 0, solid(i === Math.floor(t * 2) % 3 ? mint : deep, i === Math.floor(t * 2) % 3 ? 1 : 0.5));
}

export { entrance, entranceTime } from './hacker_entrada';
