import { Pen, clamp, cssAngle, hash, linear, polar, solid, wave, PI, TAU } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, lean, leaning, plate, twinkles } from '../kit';

function tongue(p: Pen, x: number, y: number, dx: number, dy: number, len: number, width: number, heat: number): void {
  const angle = cssAngle(dx, dy);
  p.flame(x, y, dx, dy, len, width, linear(angle, [[0, 0xf97316, 0.6 * heat], [0.6, 0xdc2626, 0.5 * heat], [1, 0x7f1d1d, 0]]));
  p.flame(x, y, dx, dy, len * 0.7, width * 0.62, linear(angle, [[0, 0xfbbf24, 0.85 * heat], [0.65, 0xf97316, 0.55 * heat], [1, 0xf97316, 0]]));
  p.flame(x, y, dx, dy, len * 0.42, width * 0.32, linear(angle, [[0, 0xfffbd0, 0.9 * heat], [1, 0xfbbf24, 0]]));
}

const lenStep = 1.15;
const shortest = 2.4;

type Burn = (x: number, y: number, angle: number, len: number) => void;

function tongues(p: Pen, longest: number, width: number, heat: number, reach: number, many: boolean): Burn {
  const vector: Burn = (x, y, angle, len) => tongue(p, x, y, Math.sin(angle), -Math.cos(angle), len, width, heat);
  if (!many) return vector;
  const rows = Math.ceil(Math.log(Math.max(longest / shortest, 1)) / Math.log(lenStep)) + 1;
  const leans = lean(reach)[0] + 1;
  const wide = width * 1.1 + 2;
  const tail = width * 0.35 + 2;
  const foot = (row: number) => (longest * (1 - lenStep ** -(row + 1))) / (1 - 1 / lenStep) + row * tail + 1;
  const sheet = p.sprite(`brasas-linguas|${heat}`, leans * wide, foot(rows - 1) + tail, (q) => q.add(() => {
    for (let row = 0; row < rows; row++) leaning(q, 0, wide, foot(row), (z, a) => tongue(z, 0, 0, Math.sin(a), -Math.cos(a), longest / lenStep ** row, width, heat), leans);
  }), 2);
  return (x, y, angle, len) => {
    if (len < shortest || !sheet) return vector(x, y, angle, len);
    const row = clamp(Math.round(Math.log(longest / len) / Math.log(lenStep)), 0, rows - 1);
    const drawn = longest / lenStep ** row;
    const [tilt, side] = lean(angle);
    const cell = Math.min(tilt, leans - 1);
    p.part(sheet, [cell * wide, foot(row) - drawn - 1, wide, drawn + tail], [(cell + 0.5) * wide, foot(row)], x, y, side, len / drawn, angle);
  };
}

function blaze(p: Pen, x: number, y: number, size: number, count: number, t: number, salt: number): void {
  const burn = tongues(p, size * 1.2, size * 0.34, 1, 0.38, size < 64);
  p.add(() => {
    for (let i = 0; i < count; i++) {
      const u = count === 1 ? 0.5 : i / (count - 1);
      const side = u - 0.5;
      const flick = 0.72 + 0.28 * Math.sin(t * (5.5 + hash(i, salt) * 4) + i * 2.1) * Math.sin(t * 2.3 + i);
      const len = size * (1 - Math.abs(side) * 1.25) * (0.7 + 0.5 * hash(i, salt + 1)) * flick;
      const lean = side * 0.5 + Math.sin(t * 2.6 + i * 1.3) * 0.12;
      burn(x + side * size * 1.1, y, lean, Math.max(len, 1));
    }
  });
}

function sparks(p: Pen, count: number, salt: number, t: number, x: (seed: number) => number, y0: number, rise: number, size: number, sway: number): void {
  each(count, salt, t, 0.42, (life, i, seed) => {
    const sx = x(seed) + Math.sin(life * 7 + i * 1.7) * sway * life;
    const sy = y0 - rise * life * (0.6 + 0.4 * hash(seed, 9));
    const k = (1 - life) ** 1.3 * Math.min(life * 8, 1);
    p.add((q) => q.glow(sx, sy, size * 3, 0xf97316, k * 0.8));
    p.circle(sx, sy, size * (0.5 + 0.5 * (1 - life)), solid(life < 0.4 ? 0xfffbd0 : 0xfbbf24, k));
  });
}

function coals(p: Pen, x0: number, x1: number, y: number, size: number, salt: number): void {
  const n = Math.round((x1 - x0) / (size * 1.1));
  for (let i = 0; i < n; i++) {
    const x = x0 + ((i + hash(i, salt) * 0.6) / n) * (x1 - x0);
    const r = size * (0.6 + hash(i, salt + 1) * 0.6);
    p.blob(x, y + r * 0.3, r * 1.5, r, 0x1a0503, 1);
    p.add((q) => {
      q.blob(x, y + r * 0.1, r * 1.1, r * 0.5, 0xdc2626, 0.5 + hash(i, salt + 2) * 0.4);
      q.blob(x + r * 0.2, y, r * 0.5, r * 0.22, 0xfbbf24, 0.55);
    });
  }
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'brasas-placa', [[0, 0x1a0605, 0.3], [0.5, 0x2a0a06, 0.9], [1, 0x3b0d06, 1]], (q, { w, h, X }) => {
    q.add(() => {
      q.blob(X(1.4), h * 1.05, h * 3.2, h * 0.9, 0xb91c1c, 0.55);
      q.blob(X(1.3), h * 1.0, h * 1.5, h * 0.7, 0xf97316, 0.5);
      q.blob(X(3.6), h * 1.1, h * 1.6, h * 0.4, 0x9a3412, 0.4);
    });
    coals(q, X(4.6), w, h * 0.9, h * 0.11, 5);
  });
  const { w, h, X } = at;
  p.add((q) => q.blob(X(1.3), h * 0.8, h * (1.5 + 0.2 * wave(t * 3.1)), h * 0.9, 0xf97316, 0.16 + 0.1 * wave(t * 4.3)));
  blaze(p, X(2.5), h * 0.94, h * 0.62, 6, t + 3, 21);
  blaze(p, X(1.25), h * 0.96, h * 1.12, 10, t, 11);
  blaze(p, X(0.3), h * 0.94, h * 0.55, 5, t + 7, 31);
  sparks(p, 12, 40, t, (seed) => X(0.3 + hash(seed, 1) * 3.2), h * 0.8, h * 1.0, Math.max(h * 0.034, 0.7), h * 0.25);
  if (w / h > 6.4) sparks(p, 4, 50, t, (seed) => X(3.6 + hash(seed, 1) * 1.2), h * 0.9, h * 0.8, Math.max(h * 0.018, 0.5), h * 0.2);
}

const ringColors = [0xfff7ad, 0xfbbf24, 0xf97316, 0xef4444, 0xf97316, 0xfbbf24];

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c * 0.92, c * 1.85, c * 1.85, 0xb91c1c, 0.55);
      q.blob(c, c * 0.8, c * 1.4, c * 1.4, 0xf97316, 0.28 + 0.1 * wave(t * 3.7));
      const burn = tongues(p, c * 1.1, c * 0.3, 0.9, PI / 4, s < 80);
      const n = small ? 16 : 30;
      for (let i = 0; i < n; i++) {
        const a = (i / n) * TAU + Math.sin(t * 0.7 + i) * 0.04;
        const up = 0.5 - 0.5 * Math.sin(a);
        const flick = 0.7 + 0.3 * Math.sin(t * (5 + hash(i, 3) * 4) + i * 2.3) * Math.sin(t * 2.1 + i * 0.7);
        const len = c * (0.26 + 0.68 * up) * (0.65 + 0.5 * hash(i, 4)) * flick;
        const [dx, dy] = [Math.cos(a) * (1 - up * 0.35), Math.sin(a) * (1 - up * 0.2) - 0.55 * (1 - up * 0.4)];
        const [bx, by] = polar(c, c, a, c + w * 0.4);
        burn(bx, by, Math.atan2(dx, -dy), Math.max(len, 1));
      }
    });
    glowRing(p, c, c, c + w * 0.5, w, ringColors, t * 0.12, 1);
    return;
  }
  sparks(p, small ? 5 : 11, 60, t, (seed) => c + (hash(seed, 1) - 0.5) * s * 1.3, c * 0.9, s * 0.8, Math.max(s * 0.012, 0.5), s * 0.12);
  twinkles(p, small ? 1 : 2, (i, n) => polar(c, c, -PI / 2 + (hash(i * 3 + n, 5) - 0.5) * 2.4, c * (1.3 + hash(n + i, 6) * 0.4)), s * (small ? 0.18 : 0.12), 40, t, 0xfde68a, 0.6);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('brasas-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.5, h * 1.02, w * 0.9, h * 0.22, 0xb91c1c, 0.5);
      q.blob(w * 0.7, h * 1.0, w * 0.5, h * 0.12, 0xf97316, 0.35);
      q.blob(w * 0.9, h * 0.3, w * 0.4, h * 0.2, 0x9a3412, 0.25);
    });
  }, 0.6);
  p.stamp(back, 0, 0);
  p.add((q) => q.blob(w * 0.5, h, w * 0.7, h * (0.12 + 0.02 * wave(t * 3.3)), 0xf97316, 0.12 + 0.08 * wave(t * 4.1)));
  sparks(p, 22, 70, t * 0.35, (seed) => w * hash(seed, 1), h * 1.02, h * 0.95, 1.1, 14);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(180, [[0, 0xfbbf24, 0.5], [0.5, 0xf97316, 0.6], [1, 0xfff7ad, 0.95]]);
  const u = cardEdge(p, 'brasas-moldura', radius, tone, 0xef4444);
  const n = clamp(Math.round(w / (15 * u)), 8, 40);
  p.add((q) => {
    for (let i = 0; i < n; i++) {
      const x = ((i + 0.5 + (hash(i, 2) - 0.5) * 0.6) / n) * w;
      const edge = Math.abs(x / w - 0.5) * 2;
      const flick = 0.7 + 0.3 * Math.sin(t * (5 + hash(i, 3) * 4) + i * 2.3) * Math.sin(t * 2.1 + i * 0.7);
      const len = (7 + 16 * edge ** 2) * u * (0.7 + 0.5 * hash(i, 4)) * flick;
      const lean = Math.sin(t * 2.4 + i * 1.3) * 0.18;
      tongue(q, x, h - 1, Math.sin(lean), -Math.cos(lean), len, 9 * u, 0.8);
    }
  });
  edgeSweep(p, t, 0.08, 0xfde68a, u);
  sparks(p, 8, 80, t * 0.7, (seed) => w * hash(seed, 1), h - 4 * u, 46 * u, 0.9 * u, 6 * u);
}

export { entrance, entranceTime } from './brasas_entrada';
