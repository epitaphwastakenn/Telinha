import { Pen, clamp, cycle, hash, linear, polar, solid, wave, PI, TAU } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, plate, shade, twinkles } from '../kit';
import { burst, cardUnit, edgeFlash, sweep } from '../kit';

const bands = [0xff5a6e, 0xff9f43, 0xffe14d, 0x5ce08a, 0x38c8ff, 0x6c7cff, 0xc77dff];

function bow(p: Pen, cx: number, cy: number, r: number, thick: number, from: number, to: number, alpha: number, flip = false): void {
  const bw = thick / bands.length;
  p.add((q) => q.arc(cx, cy, r - thick / 2, from, to, thick * 2, solid(0xffffff, alpha * 0.07)));
  bands.forEach((color, i) => p.arc(cx, cy, r - ((flip ? bands.length - 1 - i : i) + 0.5) * bw, from, to, bw * 1.14, solid(color, alpha)));
  p.add((q) => {
    q.arc(cx, cy, r - bw * 0.6, from, to, bw * 0.5, solid(0xffffff, alpha * 0.3));
    q.arc(cx, cy, r - thick / 2, from, to, thick, solid(0xffffff, alpha * 0.08));
  });
}

function puff(p: Pen, x: number, y: number, size: number, salt: number): void {
  p.blob(x, y + size * 0.16, size * 1.1, size * 0.36, 0xc4b5fd, 0.5);
  for (let i = 0; i < 7; i++) {
    const r = size * (0.34 + hash(i, salt) * 0.26);
    p.blob(x + (i / 6 - 0.5) * size * 1.5, y - Math.sin((i / 6) * PI) * size * 0.32 + hash(i, salt + 1) * size * 0.1, r * 1.25, r, 0xffffff, 0.9);
  }
  p.add((q) => q.blob(x - size * 0.1, y - size * 0.25, size * 0.9, size * 0.4, 0xfff1f9, 0.3));
}

function cloud(p: Pen, x: number, y: number, size: number, salt: number, alpha = 1): void {
  const art = p.sprite(`arco-iris-nuvem-${salt}`, size * 3, size * 2, (q) => puff(q, size * 1.5, size * 1.15, size, salt));
  p.stamp(art, x - size * 1.5, y - size * 1.15, alpha);
}

function motes(p: Pen, count: number, salt: number, t: number, w: number, h: number, size: number, alpha: number, fade: (x: number) => number = () => 1): void {
  each(count, salt, t, 0.05, (life, i, seed) => {
    const x = w * hash(seed, 1) + Math.sin(life * 4 + i) * size * 2;
    const y = h * (1.05 - life * 1.1);
    const k = Math.sin(life * PI) * alpha * fade(x);
    const r = size * (0.6 + hash(seed, 2) * 0.9);
    p.add((q) => q.blob(x, y, r, r, bands[(seed + i) % bands.length], k));
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'arco-iris-placa', [[0, 0x171040, 0.3], [0.5, 0x1d1a5c, 0.9], [1, 0x24307a, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(100, [[0, 0x1d1a5c, 1], [0.5, 0x2f3fa0, 1], [1, 0x5aa7e8, 1]]));
    q.add(() => {
      q.blob(X(0.6), h * 0.1, h * 1.6, h * 0.9, 0xf9a8d4, 0.4);
      q.blob(X(3.6), h * 0.95, h * 2.2, h * 0.5, 0x7dd3fc, 0.25);
    });
    bow(q, X(1.85), h * 1.2, h * 1.5, h * 0.2, PI, TAU, 0.22, true);
    bow(q, X(1.85), h * 1.2, h * 1.12, h * 0.36, PI, TAU, 0.92);
    puff(q, X(3.0), h * 0.98, h * 0.42, 3);
    puff(q, X(0.72), h * 1.0, h * 0.46, 7);
  });
  const { w, h, X } = at;
  const fade = shade(at);
  const run = (t * 0.22) % 1;
  const [sx, sy] = polar(X(1.85), h * 1.2, PI + run * PI, h * 0.94);
  p.add((q) => q.blob(sx, sy, h * 0.42, h * 0.42, 0xffffff, 0.4 * Math.sin(run * PI) * fade(sx)));
  motes(p, 6, 20, t, w, h, h * 0.1, 0.45, fade);
  bands.slice(0, 3).forEach((_, k) => twinkles(p, 1, (i, n) => [X(0.3 + hash(n + k * 7, 7) * 3.4), h * (0.12 + hash(n + k * 7, 8) * 0.6)], h * 0.2, 30 + k * 5, t, [0xffffff, 0xffe14d, 0xf9a8d4][k], 0.5));
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.085, 2);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x7c3aed, 0.35);
      q.conicRing(c, c, c + w * 0.5, w * 4.2, (u) => [cycle(bands, u + t * 0.05), 0.1 + 0.04 * wave(t)]);
    });
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle(bands, u + t * 0.05), 0.9);
    return;
  }
  const bob = Math.sin(t * 0.8) * s * 0.012;
  const [ax, ay] = polar(c, c, 2.3, c * 1.14);
  cloud(p, ax, ay + bob, s * (small ? 0.2 : 0.17), 3);
  const [bx, by] = polar(c, c, 0.82, c * 1.16);
  cloud(p, bx, by - bob, s * (small ? 0.16 : 0.13), 7);
  [0xffffff, 0xffe14d, 0x7dd3fc].forEach((color, k) => {
    if (small && k > 0) return;
    twinkles(p, 1, (i, n) => polar(c, c, -PI * (0.1 + hash(n + k * 5, 5) * 0.8), c * (1.25 + hash(n + k, 6) * 0.4)), s * (small ? 0.2 : 0.13), 40 + k * 7, t, color, 0.55);
  });
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('arco-iris-fundo', w, h, (q) => {
    q.layer({ alpha: 0.2 }, () => bow(q, w * 0.05, h * 1.02, Math.min(w * 0.98, h * 0.7), Math.min(w, h) * 0.16, -PI / 2, 0, 1));
    q.add(() => {
      q.blob(w * 0.9, h * 0.3, w * 0.5, h * 0.2, 0xf9a8d4, 0.18);
      for (let i = 0; i < 12; i++) {
        const size = clamp(w * (0.03 + hash(i, 3) * 0.05), 4, 30);
        q.blob(w * hash(i, 1), h * (0.25 + hash(i, 2) * 0.75), size, size, bands[i % bands.length], 0.06 + hash(i, 4) * 0.08);
      }
    });
  }, 0.6);
  p.stamp(back, 0, 0);
  motes(p, 8, 60, t, w, h, clamp(w * 0.03, 5, 14), 0.22);
  twinkles(p, 3, (i, n) => [w * (0.08 + hash(i * 3 + n, 37) * 0.84), h * (0.3 + hash(i * 3 + n, 38) * 0.64)], clamp(w * 0.03, 5, 12), 36, t, 0xffffff, 0.35);
}

export function frame(p: Pen, radius: number, t: number): void {
  const tone = linear(120, bands.map((color, i) => [i / (bands.length - 1), color, 0.9]));
  const u = cardEdge(p, 'arco-iris-moldura', radius, tone, 0xc77dff, (q, k) => {
    puff(q, 26 * k, q.h - 4 * k, 20 * k, 3);
    puff(q, q.w - 22 * k, q.h - 3 * k, 17 * k, 7);
  });
  edgeSweep(p, t, 0.06, 0xffffff, u);
  twinkles(p, 2, (i, n) => [i === 0 ? (8 + hash(n, 3) * 44) * u : p.w - (8 + hash(n, 3) * 40) * u, p.h - (10 + hash(n, 4) * 16) * u], 9 * u, 80, t, 0xffffff, 0.5);
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  for (let i = 0; i < bands.length; i += 2) sweep(p, r, k - i * 0.035, bands[i], 0.3, 0.6);
  burst(k, () => motes(p, 44, 97, 0, w, h, 9 * u, 0.8));
  edgeFlash(p, r, k, cycle(bands, k * 1.5));
}
