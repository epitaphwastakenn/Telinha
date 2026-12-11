import { Pen, clamp, cycle, hash, linear, mix, polar, solid, wave, PI, TAU, type Pt, type Sprite } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, plate, shade, twinkles } from '../kit';
import { burst, cardUnit, edgeFlash, glitter, sweep } from '../kit';

const pastel = [0xa5f3fc, 0xc4b5fd, 0xfbcfe8, 0xfef9c3, 0xbbf7d0, 0xbfdbfe];

function shard(p: Pen, x: number, y: number, len: number, wide: number, rot: number, salt: number): void {
  const [light, body] = [cycle(pastel, hash(salt, 1)), cycle(pastel, hash(salt, 1) + 0.3)];
  p.placed(x, y, 1, rot, (q) => {
    const tip: Pt = [0, -len];
    const neck = -len * 0.74;
    q.add(() => q.blob(0, -len * 0.5, wide * 2.6, len * 0.6, light, 0.3));
    q.poly([[0, 0], [-wide, -len * 0.1], [-wide, neck], tip], linear(180, [[0, 0xffffff, 0.96], [0.45, light, 0.92], [1, body, 0.85]]));
    q.poly([[0, 0], [wide, -len * 0.1], [wide, neck], tip], linear(180, [[0, light, 0.92], [0.5, body, 0.9], [1, mix(body, 0x4f46e5, 0.45), 0.88]]));
    q.add(() => {
      q.poly([[-wide, neck], tip, [0, neck * 0.96]], solid(0xffffff, 0.5));
      q.line([[0, -len * 0.04], tip], Math.max(wide * 0.1, 0.4), solid(0xffffff, 0.75));
      q.line([[-wide, -len * 0.1], [-wide, neck], tip], Math.max(wide * 0.07, 0.35), solid(0xffffff, 0.55));
    });
  });
}

function cluster(p: Pen, x: number, y: number, size: number, rot: number, salt: number, count = 5): void {
  const order = [0, count - 1, 1, count - 2, 2, 3, 4].filter((i) => i < count);
  for (const i of [...new Set(order)]) {
    const u = count === 1 ? 0 : i / (count - 1) - 0.5;
    const len = size * (1 - Math.abs(u) * 1.1) * (0.82 + hash(i, salt) * 0.3);
    shard(p, x + u * size * 0.34, y, len, size * (0.1 + hash(i, salt + 1) * 0.05), rot + u * 1.5, salt + i * 3);
  }
}

function crystals(p: Pen, key: string, size: number, salt: number, count = 5): Sprite | undefined {
  return p.sprite(`${key}-${salt}`, size * 2.4, size * 1.5, (q) => cluster(q, size * 1.2, size * 1.34, size, 0, salt, count));
}

function holo(p: Pen, x: number, w: number, h: number, wide: number, alpha: number, shift: number): void {
  const lean = h * 0.5;
  const stops = pastel.slice(0, 5).map((_, i): [number, number, number] => [i / 4, cycle(pastel, i / 5 + shift), i === 0 || i === 4 ? 0 : alpha]);
  p.add((q) => q.poly([[x, 0], [x + wide, 0], [x + wide - lean, h], [x - lean, h]], linear(90, stops)));
}

function specks(p: Pen, count: number, salt: number, t: number, w: number, h: number, size: number, alpha: number, fade: (x: number) => number = () => 1): void {
  each(count, salt, t, 0.07, (life, i, seed) => {
    const x = w * hash(seed, 1) + Math.sin(life * 5 + i) * size * 4;
    const y = h * (1.05 - life * 1.1);
    const k = Math.sin(life * PI) * alpha * (0.4 + 0.6 * wave(t * (2 + hash(seed, 2) * 3) + i)) * fade(x);
    p.add((q) => q.glow(x, y, size * 3, pastel[(seed + i) % pastel.length], k * 0.7));
    p.circle(x, y, size * (0.5 + hash(seed, 3) * 0.5), solid(0xffffff, k));
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const roomy = p.w / p.h >= 6.4;
  const at = plate(p, 'prisma-placa', [[0, 0x14162a, 0.3], [0.5, 0x1e2140, 0.9], [1, 0x2d3160, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(100, [[0, 0x1a1c34, 1], [0.5, 0x30345f, 1], [1, 0x5a62a6, 1]]));
    q.add(() => {
      q.blob(X(1.0), h * 0.7, h * 1.4, h * 0.9, 0xe0e7ff, 0.26);
      q.blob(X(3.4), h * 0.1, h * 1.8, h * 0.5, 0xfbcfe8, 0.2);
      q.blob(X(2.6), h * 1.0, h * 1.8, h * 0.5, 0xa5f3fc, 0.2);
    });
    for (let i = 0; i < 5; i++) holo(q, X(4.9 - i * 1.05), w, h, h * (0.35 + hash(i, 2) * 0.4), 0.07 + hash(i, 3) * 0.07, hash(i, 4));
    cluster(q, X(2.35), h * 1.12, h * 0.52, -0.25, 21, 3);
    cluster(q, X(0.2), h * 1.14, h * 0.6, 0.3, 31, 3);
    cluster(q, X(1.15), h * 1.1, h * 1.0, 0, 11);
  });
  const { w, h, X } = at;
  const fade = shade(at);
  const run = (t * 0.16) % 1;
  holo(p, X(5.2) + run * h * 6.4, w, h, h * 0.9, 0.2 * Math.sin(run * PI) * fade(X(5.2) + run * h * 6.4 + h * 0.4), t * 0.1);
  specks(p, 7, 20, t, w, h, Math.max(h * 0.02, 0.6), 0.9, fade);
  twinkles(p, roomy ? 4 : 3, (i, n) => [X(0.4 + hash(i * 5 + n, 7) * 1.5), h * (0.14 + hash(i * 5 + n, 8) * 0.5)], h * 0.22, 30, t, 0xffffff, 0.6);
  twinkles(p, 2, (i, n) => [X(2.2 + hash(i * 5 + n, 9) * 2.2), h * (0.14 + hash(i * 5 + n, 10) * 0.7)], h * 0.15, 40, t, 0xfbcfe8, 0.45);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  const rr = c + w * 0.5;
  if (!front) {
    p.add((q) => {
      q.blob(c * 0.6, c * 0.8, c * 1.4, c * 1.4, 0xa5f3fc, 0.2);
      q.blob(c * 1.4, c * 1.2, c * 1.4, c * 1.4, 0xf0abfc, 0.2);
      q.blob(c, c, c * 1.5, c * 1.5, 0xe0e7ff, 0.1 + 0.06 * wave(t));
    });
    const size = s * (small ? 0.46 : 0.42);
    const spots: [number, number, number][] = small ? [[2.35, 11, 3], [-0.7, 21, 3]] : [[2.35, 11, 5], [-0.75, 21, 4], [0.75, 31, 3]];
    for (const [a, salt, count] of spots) {
      const [x, y] = polar(c, c, a, c * 0.86);
      const art = crystals(p, 'prisma-cristais', size * (count === 3 && !small ? 0.72 : 1), salt, count);
      if (art) p.placed(x, y, 1, a + PI / 2, (q) => q.stamp(art, -art.w / 2, -art.h * 0.893));
    }
    glowRing(p, c, c, rr, w, (u) => cycle(pastel, u * 2 + t * 0.12), 1);
    return;
  }
  const a = t * 0.9;
  p.add((q) => q.arc(c, c, rr, a - 0.45, a + 0.45, w * 0.8, linear((a * 180) / PI + 180, [[0, 0xffffff, 0], [0.5, 0xffffff, 0.9], [1, 0xffffff, 0]])));
  p.translated(-s * 0.4, -s * 0.4, (q) => specks(q, small ? 2 : 6, 40, t, s * 1.8, s * 1.8, Math.max(s * 0.012, 0.5), 0.9));
  twinkles(p, small ? 2 : 4, (i, n) => polar(c, c, (i % 2 === 0 ? 2.35 : -0.75) + (hash(i * 3 + n, 5) - 0.5) * 0.9, c * (1.25 + hash(n + i, 6) * 0.45)), s * (small ? 0.2 : 0.14), 50, t, 0xffffff, 0.6);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('prisma-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.88, h * 0.3, w * 0.5, h * 0.22, 0xc4b5fd, 0.2);
      q.blob(w * 0.1, h * 0.98, w * 0.6, h * 0.2, 0xa5f3fc, 0.16);
    });
    for (let i = 0; i < 5; i++) holo(q, w * (0.2 + i * 0.24), w, h, w * (0.06 + hash(i, 2) * 0.1), 0.045 + hash(i, 3) * 0.04, hash(i, 4));
  }, 0.6);
  p.stamp(back, 0, 0);
  const run = (t * 0.08) % 1;
  holo(p, -w * 0.3 + run * w * 1.9, w, h, w * 0.3, 0.1 * Math.sin(run * PI), t * 0.08);
  specks(p, 12, 60, t, w, h, clamp(w * 0.004, 0.8, 1.7), 0.7);
  twinkles(p, 3, (i, n) => [w * (0.08 + hash(i * 3 + n, 37) * 0.84), h * (0.3 + hash(i * 3 + n, 38) * 0.64)], clamp(w * 0.03, 5, 12), 36, t, 0xffffff, 0.4);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(135, [[0, 0xffffff, 0.95], [0.25, 0xa5f3fc, 0.7], [0.5, 0xc4b5fd, 0.65], [0.75, 0xfbcfe8, 0.7], [1, 0xfef9c3, 0.95]]);
  const u = cardEdge(p, 'prisma-moldura', radius, tone, 0xa5b4fc, (q, k) => {
    cluster(q, 22 * k, h + 5 * k, 46 * k, 0.3, 11, 4);
    cluster(q, w - 20 * k, h + 5 * k, 38 * k, -0.3, 21, 3);
  });
  edgeSweep(p, t, 0.06, 0xffffff, u);
  twinkles(p, 3, (i, n) => [i === 0 ? w - (8 + hash(n, 3) * 36) * u : (8 + hash(n + i, 3) * 44) * u, h - (12 + hash(n + i, 4) * 30) * u], 10 * u, 80, t, 0xffffff, 0.55);
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  for (let i = 0; i < 3; i++) sweep(p, r, k - i * 0.07, pastel[i * 2], 0.34, 0.6);
  burst(k, () => specks(p, 44, 107, k * 2, w, h, 2 * u, 1));
  glitter(p, k, 18, 108, 11 * u, pastel);
  edgeFlash(p, r, k, 0xe0e7ff);
}
