import { Pen, clamp, cycle, hash, linear, polar, solid, wave, PI, TAU, type Pt } from '../pen';
import { cardEdge, each, edgeSweep, plate, twinkles } from '../kit';

const metal = [0xfff7d6, 0xfcd34d, 0xb45309, 0xfde68a, 0x8a4a0b, 0xfcd34d];
const leafGold = linear(160, [[0, 0xfff3c4, 1], [0.45, 0xfcd34d, 1], [1, 0xb45309, 1]]);

function scroll(p: Pen, x: number, y: number, size: number, rot: number, flip: number, only?: 'light' | 'body'): void {
  const [sn, cs] = [Math.sin(rot), Math.cos(rot)];
  const points: Pt[] = [];
  for (let i = 0; i <= 28; i++) {
    const u = i / 28;
    const a = u * 4.6;
    const reach = size * (0.5 * (1 - u) ** 0.85 + 0.035);
    const [lx, ly] = [size * 0.535 - Math.cos(a) * reach, -Math.sin(a) * reach * flip];
    points.push([x + lx * cs - ly * sn, y + lx * sn + ly * cs]);
  }
  if (only !== 'body') p.add((q) => q.glow(points[14][0], points[14][1], size * 0.5, 0xf59e0b, 0.18));
  if (only === 'light') return;
  p.taper(points, size * 0.085, size * 0.022, leafGold);
  const end = points[28];
  p.circle(end[0], end[1], size * 0.05, solid(0xfff3c4, 1));
  const tipRot = rot + PI - 0.5 * flip;
  p.leaf(x, y, size * 0.34, size * 0.09, tipRot, leafGold);
}

function gem(p: Pen, x: number, y: number, r: number, shine: number): void {
  p.add((q) => q.glow(x, y, r * 2.6, 0xfb7185, 0.35 + 0.3 * shine));
  p.still('ouro-gema', x - r * 1.4, y - r * 1.4, r * 2.8, r * 2.8, (q) => cut(q, x, y, r));
  p.glint(x - r * 0.25, y - r * 0.4, r * 1.3 * shine, 0xffe4e6, shine);
}

function cut(p: Pen, x: number, y: number, r: number): void {
  p.circle(x, y, r * 1.32, linear(150, [[0, 0xfff7d6, 1], [0.5, 0xfcd34d, 1], [1, 0x92400e, 1]]));
  const tips: Pt[] = [[x, y - r], [x + r * 0.86, y], [x, y + r], [x - r * 0.86, y]];
  p.poly(tips, linear(180, [[0, 0xff8fa3, 1], [0.5, 0xe11d48, 1], [1, 0x7f1d3a, 1]]));
  p.poly([tips[0], tips[1], [x, y]], solid(0xffd6de, 0.55));
  p.poly([tips[2], tips[3], [x, y]], solid(0x4c0519, 0.35));
  p.poly([[x - r * 0.3, y - r * 0.45], [x, y - r * 0.8], [x + r * 0.12, y - r * 0.4]], solid(0xffffff, 0.75));
}

function dust(p: Pen, count: number, salt: number, t: number, w: number, h: number, size: number, fade: (x: number) => number): void {
  each(count, salt, t, 0.07, (life, i, seed) => {
    const x = w * hash(seed, 1) + Math.sin(life * 6 + i) * size * 3;
    const y = -size + life * (h + size * 2);
    const k = Math.sin(life * PI) * (0.4 + 0.6 * wave(t * (3 + hash(seed, 2) * 4) + i)) * fade(x);
    p.add((q) => q.glow(x, y, size * 2.6, 0xfbbf24, k * 0.7));
    p.circle(x, y, size * (0.5 + hash(seed, 3) * 0.6), solid(0xfff7d6, k));
  });
}

function sheen(p: Pen, x: number, top: number, bottom: number, wide: number, alpha: number): void {
  const lean = (bottom - top) * 0.45;
  p.add((q) => q.poly([[x, top], [x + wide, top], [x + wide - lean, bottom], [x - lean, bottom]], linear(90, [[0, 0xffffff, 0], [0.5, 0xfff7d6, alpha], [1, 0xffffff, 0]])));
}

function band(p: Pen, c: number, r: number, w: number, t: number): void {
  const m = r + w * 1.4 + 1;
  const quality = r < 48 ? 2 : 1.5;
  const halo = p.sprite(`ouro-halo|${w.toFixed(2)}`, m * 2, m * 2, (q) => q.add(() => {
    q.ring(m, m, r + w * 1.4, w * 2.8, 0xf59e0b, 0.14);
    q.ring(m, m, r + w * 0.85, w * 1.7, 0xfbbf24, 0.2);
  }), quality);
  const metalBand = p.sprite(`ouro-anel|${w.toFixed(2)}`, m * 2, m * 2, (q) => {
    q.conicRing(m, m, r, w, (u) => [cycle(metal, u * 2 + 0.08), 1]);
    q.ring(m, m, r + w * 0.5, Math.max(w * 0.16, 0.5), 0xfffbeb, 0.75);
    q.ring(m, m, r - w * 0.3, Math.max(w * 0.14, 0.4), 0x7c3f08, 0.45);
  }, quality);
  p.add(() => p.stampAt(halo, c, c));
  p.stampAt(metalBand, c, c);
  const a = t * 0.8;
  p.add((q) => q.arc(c, c, r, a - 0.5, a + 0.5, w * 0.8, linear((a * 180) / PI + 180, [[0, 0xffffff, 0], [0.5, 0xffffff, 0.85], [1, 0xffffff, 0]])));
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'ouro-placa', [[0, 0x1c1408, 0.3], [0.5, 0x2e1f08, 0.9], [1, 0x4a2f0a, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(100, [[0, 0x2e1f08, 1], [0.55, 0x5c3709, 1], [0.85, 0x9a6410, 1], [1, 0xd69a1e, 1]]));
    q.add(() => {
      q.blob(X(1.1), h * 0.5, h * 1.3, h * 0.8, 0xfbbf24, 0.26);
      for (let i = 0; i < 4; i++) sheenStatic(q, X(4.6 - i * 1.25), h, h * (0.2 + hash(i, 2) * 0.3), 0.1 + hash(i, 3) * 0.1);
    });
    q.rect(X(5), h * 0.1, h * 5, Math.max(h * 0.025, 0.8), 0, linear(90, [[0, 0xfff7d6, 0], [0.6, 0xfff7d6, 0.8], [1, 0xfcd34d, 0.4]]));
    q.rect(X(5), h * 0.875, h * 5, Math.max(h * 0.025, 0.8), 0, linear(90, [[0, 0xfff7d6, 0], [0.6, 0xfff7d6, 0.8], [1, 0xfcd34d, 0.4]]));
    const [gx, gy] = [X(1.1), h * 0.5];
    for (const flip of [-1, 1]) {
      scroll(q, gx + h * 0.17, gy, h * 0.44, 0, flip);
      scroll(q, gx - h * 0.17, gy, h * 0.44, PI, flip);
      scroll(q, gx + h * 0.64, gy + flip * h * 0.04, h * 0.24, 0.2 * flip, -flip);
      scroll(q, gx - h * 0.64, gy + flip * h * 0.04, h * 0.24, PI - 0.2 * flip, -flip);
    }
  });
  const { w, h, X, from, to } = at;
  const fade = (x: number) => clamp((x / w - from) / (to - from), 0, 1);
  const run = (t * 0.2) % 1;
  sheen(p, X(5.2) + run * h * 6.6, 0, h, h * 0.7, 0.45 * Math.sin(run * PI) * fade(X(5.2) + run * h * 6.6 + h * 0.4));
  gem(p, X(1.1), h * 0.5, h * 0.15, wave(t * 1.6) ** 3);
  for (let i = 0; i < 14; i++) {
    const [x, y] = [X(0.15 + hash(i, 1) * 4.2), h * (0.12 + hash(i, 2) * 0.76)];
    const k = wave(t * (1.4 + hash(i, 3) * 2.6) + i * 1.9) ** 5 * fade(x);
    p.glint(x, y, h * (0.06 + hash(i, 4) * 0.08) * k, 0xfde68a, k);
  }
}

function sheenStatic(p: Pen, x: number, h: number, wide: number, alpha: number): void {
  p.poly([[x, 0], [x + wide, 0], [x + wide - h * 0.45, h], [x - h * 0.45, h]], linear(90, [[0, 0xffffff, 0], [0.5, 0xfff7d6, alpha], [1, 0xffffff, 0]]));
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.09, 2);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0xb45309, 0.5);
      q.blob(c, c * 0.8, c * 1.3, c * 1.3, 0xfbbf24, 0.16 + 0.06 * wave(t));
    });
    band(p, c, c + w * 0.5, w, t);
    return;
  }
  const [bx, by] = [c, s + w * 1.35];
  const size = s * (small ? 0.4 : 0.34);
  const scrolls = (q: Pen, only: 'light' | 'body') => {
    scroll(q, bx + s * 0.03, by, size, 0, -1, only);
    scroll(q, bx - s * 0.03, by, size, PI, 1, only);
    if (small) return;
    scroll(q, c + s * 0.1, -w * 0.9, s * 0.2, 0, 1, only);
    scroll(q, c - s * 0.1, -w * 0.9, s * 0.2, PI, -1, only);
  };
  p.add((q) => q.still('ouro-arabescos-luz', -s * 0.45, -s * 0.45, s * 1.9, s * 1.9, (z) => scrolls(z, 'light')));
  p.still('ouro-arabescos', -s * 0.45, -s * 0.45, s * 1.9, s * 1.9, (q) => {
    scrolls(q, 'body');
    q.circle(bx, by, size * 0.09, solid(0xfff3c4, 1));
  });
  gem(p, c, -w * 0.45, s * (small ? 0.09 : 0.075), wave(t * 1.6) ** 3);
  p.translated(-s * 0.4, -s * 0.4, (q) => dust(q, small ? 3 : 7, 30, t, s * 1.8, s * 1.8, Math.max(s * 0.012, 0.5), () => 1));
  twinkles(p, small ? 2 : 4, (i, n) => polar(c, c, hash(i * 3 + n, 5) * TAU, c * (1.02 + hash(n + i, 6) * 0.6)), s * (small ? 0.2 : 0.13), 40, t, 0xfde68a, 0.6);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('ouro-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.85, h * 0.3, w * 0.5, h * 0.22, 0xd97706, 0.3);
      q.blob(w * 0.1, h * 0.95, w * 0.6, h * 0.2, 0xb45309, 0.3);
      for (let i = 0; i < 5; i++) sheenStatic(q, w * (0.2 + i * 0.22), h, w * (0.05 + hash(i, 2) * 0.08), 0.035 + hash(i, 3) * 0.035);
    });
  }, 0.6);
  p.stamp(back, 0, 0);
  const run = (t * 0.1) % 1;
  sheen(p, -w * 0.4 + run * w * 1.8, 0, h, w * 0.22, 0.1 * Math.sin(run * PI));
  dust(p, 18, 60, t, w, h, clamp(w * 0.004, 0.8, 1.8), () => 1);
  twinkles(p, 3, (i, n) => [w * (0.08 + hash(i * 3 + n, 37) * 0.84), h * (0.3 + hash(i * 3 + n, 38) * 0.64)], clamp(w * 0.03, 5, 12), 36, t, 0xfde68a, 0.35);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(150, [[0, 0xfff7d6, 1], [0.3, 0xfcd34d, 0.75], [0.6, 0xb45309, 0.7], [0.8, 0xfde68a, 0.85], [1, 0xfff7d6, 1]]);
  const u = cardEdge(p, 'ouro-moldura', radius, tone, 0xf59e0b, (q, k) => {
    q.outline((s) => s.rect(4.5 * k, 4.5 * k, w - 9 * k, h - 9 * k, Math.max(radius - 4.5 * k, 0)), 0.8 * k, solid(0xfcd34d, 0.4));
    const inset = 11 * k;
    const size = 30 * k;
    const corners: [number, number, number, number][] = [[inset, inset, 1, 1], [w - inset, inset, -1, 1], [inset, h - inset, 1, -1], [w - inset, h - inset, -1, -1]];
    for (const [x, y, sx, sy] of corners) {
      scroll(q, x, y, size, sx > 0 ? 0 : PI, sx * sy);
      scroll(q, x, y, size * 0.9, sy > 0 ? PI / 2 : -PI / 2, -sx * sy);
      q.add(() => q.glow(x, y, 7 * k, 0xfde68a, 0.8));
      q.circle(x, y, 2.6 * k, solid(0xfff7d6, 1));
    }
  });
  edgeSweep(p, t, 0.07, 0xfff7d6, u);
  for (let i = 0; i < 4; i++) {
    const [x, y] = [i % 2 === 0 ? 11 * u : w - 11 * u, i < 2 ? 11 * u : h - 11 * u];
    const k = wave(t * 1.3 + i * 1.6) ** 4;
    p.glint(x, y, 9 * u * k, 0xfde68a, k);
  }
  dust(p, 6, 80, t, w, h, 1 * u, (x) => (x < w * 0.16 || x > w * 0.84 ? 1 : 0));
}

export { entrance, entranceTime } from './ouro_entrada';
