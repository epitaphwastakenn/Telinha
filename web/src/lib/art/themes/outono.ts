import { Pen, clamp, cssAngle, cycle, hash, linear, mix, polar, solid, wave, PI, TAU } from '../pen';
import { bucket, cardEdge, each, edgeSweep, glowRing, plate, ridge, shade, twinkles } from '../kit';
import { burst, cardUnit, edgeFlash, sweep } from '../kit';

const tones: [number, number, number][] = [[0xfde68a, 0xf59e0b, 0xc2410c], [0xfdba74, 0xea580c, 0x9a3412], [0xfca5a5, 0xdc2626, 0x7f1d1d], [0xfcd34d, 0xd97706, 0x92400e]];

function foliage(p: Pen, x: number, y: number, size: number, rot: number, tone: number, alpha = 1): void {
  if (!(size > 0.6)) return;
  const base = bucket(size);
  const span = base * 2.6;
  const [light, mid, dark] = tones[tone % tones.length];
  const art = p.sprite(`outono-folha-${tone % tones.length}`, span, span, (q) => {
    const m = span / 2;
    q.add(() => q.glow(m, m, base * 0.8, mid, 0.3));
    for (const [a, len, wide] of [[-2.35, 0.62, 0.2], [-0.8, 0.62, 0.2], [-2.0, 0.84, 0.24], [-1.14, 0.84, 0.24], [-PI / 2, 1, 0.26]]) {
      q.leaf(m, m + base * 0.4, base * len, base * wide, a, linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, dark, 1], [0.5, mid, 1], [1, light, 1]]));
      q.line([[m, m + base * 0.4], polar(m, m + base * 0.4, a, base * len * 0.82)], Math.max(base * 0.022, 0.3), solid(light, 0.55));
    }
    q.line([[m, m + base * 0.38], [m + base * 0.06, m + base * 0.72]], Math.max(base * 0.045, 0.4), solid(dark, 1));
  });
  p.stampAt(art, x, y, size / base, rot, alpha);
}

function falling(p: Pen, count: number, salt: number, t: number, w: number, h: number, size: number, alpha: number, fade: (x: number) => number = () => 1): void {
  each(count, salt, t, 0.1, (life, i, seed) => {
    const x = w * (hash(seed, 1) * 1.1) - life * w * 0.12 + Math.sin(life * 7 + i) * size * 1.6;
    const y = -size + life * (h + size * 2);
    foliage(p, x, y, size * (0.6 + hash(seed, 2) * 0.6), life * (3 + hash(seed, 3) * 5) * (i % 2 === 0 ? 1 : -1) + i, seed + i, alpha * Math.min(life * 6, 1) * Math.min((1 - life) * 5, 1) * fade(x));
  });
}

function tree(p: Pen, x: number, base: number, size: number, salt: number): void {
  p.taper([[x, base], [x + size * 0.03, base - size * 0.55]], size * 0.09, size * 0.04, linear(180, [[0, 0x7c2d12, 1], [1, 0x2a1206, 1]]));
  for (let i = 0; i < 9; i++) {
    const [light, mid, dark] = tones[(i + salt) % tones.length];
    const a = hash(i, salt) * TAU;
    const d = size * 0.3 * hash(i, salt + 1) ** 0.6;
    const r = size * (0.2 + hash(i, salt + 2) * 0.14);
    p.blob(x + Math.cos(a) * d * 1.2, base - size * 0.72 + Math.sin(a) * d * 0.8, r * 1.15, r, mix(mid, i % 3 === 0 ? light : dark, 0.35), 0.95);
  }
  p.add((q) => q.blob(x - size * 0.12, base - size * 0.86, size * 0.3, size * 0.2, 0xfde68a, 0.3));
}

function pile(p: Pen, x0: number, x1: number, y: number, size: number, salt: number): void {
  const n = Math.max(Math.round((x1 - x0) / (size * 0.75)), 2);
  for (let i = 0; i < n; i++) foliage(p, x0 + ((i + hash(i, salt) * 0.8) / n) * (x1 - x0), y - hash(i, salt + 1) * size * 0.5, size * (0.7 + hash(i, salt + 2) * 0.5), hash(i, salt + 3) * TAU, i + salt);
}

function motes(p: Pen, count: number, salt: number, t: number, w: number, h: number, size: number, alpha: number, fade: (x: number) => number = () => 1): void {
  each(count, salt, t, 0.05, (life, i, seed) => {
    const x = w * hash(seed, 1) + Math.sin(life * 5 + i) * size * 5;
    const y = h * (hash(seed, 2) + Math.sin(life * 3 + i) * 0.1);
    const k = Math.sin(life * PI) * alpha * fade(x);
    p.add((q) => q.glow(x, y, size * 3, 0xfbbf24, k));
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'outono-placa', [[0, 0x1c0d05, 0.3], [0.5, 0x2e1608, 0.9], [1, 0x45200b, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x3a1808, 1], [0.5, 0x9a4a12, 1], [1, 0xf0a23a, 1]]));
    q.add(() => {
      q.blob(X(2.5), h * 0.74, h * 1.5, h * 0.9, 0xfde68a, 0.5);
      q.blob(X(2.5), h * 0.74, h * 0.4, h * 0.4, 0xfffbeb, 0.8);
      q.blob(X(0.4), h * 0.1, h * 1.4, h * 0.6, 0xdc2626, 0.22);
    });
    ridge(q, X(5.2), w, (x) => h * (0.72 + 0.07 * Math.sin(x / (h * 1.1) + 2)), h, linear(180, [[0, 0xc2621a, 1], [1, 0x7c2d12, 1]]), 3);
    tree(q, X(3.7), h * 0.82, h * 0.5, 2);
    ridge(q, X(5.2), w, (x) => h * (0.84 + 0.05 * Math.sin(x / (h * 0.8))), h, linear(180, [[0, 0x8a3a10, 1], [1, 0x3a1808, 1]]), 3);
    tree(q, X(1.75), h * 0.94, h * 0.72, 5);
    tree(q, X(0.6), h * 1.02, h * 1.0, 9);
    pile(q, X(5), w, h * 1.02, h * 0.17, 13);
  });
  const { w, h, X } = at;
  const fade = shade(at);
  p.add((q) => q.blob(X(2.5), h * 0.74, h * 1.2, h * 0.6, 0xfde68a, 0.1 * wave(t * 0.7) * fade(X(2.5))));
  motes(p, 5, 20, t, w, h, Math.max(h * 0.03, 0.8), 0.5, fade);
  falling(p, w / h >= 6.4 ? 7 : 5, 30, t, w, h, h * 0.17, 1, fade);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x9a3412, 0.5);
      q.blob(c, c * 0.9, c * 1.4, c * 1.4, 0xfbbf24, 0.12 + 0.06 * wave(t));
    });
    const span = s * 1.9;
    const garland = p.sprite('outono-guirlanda', span, span, (q) => {
      const m = span / 2;
      const n = small ? 7 : 11;
      for (let i = 0; i < n; i++) {
        const a = 0.2 + (i / (n - 1)) * (PI - 0.4);
        const out = i % 2 === 0;
        const [x, y] = polar(m, m, a, c * (out ? 1.16 : 1.04));
        foliage(q, x, y, s * (out ? 0.19 : 0.14) * (0.85 + hash(i, 3) * 0.3), a - PI / 2 + (hash(i, 4) - 0.5) * 1.2 + PI, i);
      }
      for (const [a, size, tone] of [[-2.45, 0.15, 1], [-2.15, 0.11, 2], [-0.62, 0.12, 0]]) {
        const [x, y] = polar(m, m, a, c * 1.12);
        foliage(q, x, y, s * size, a + PI / 2, tone);
      }
    });
    p.stampAt(garland, c, c, 1, Math.sin(t * 0.5) * 0.03);
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle([0xfde68a, 0xf59e0b, 0xc2410c, 0xfdba74, 0xdc2626, 0xfbbf24], u + t * 0.04), 0.7);
    return;
  }
  p.translated(-s * 0.4, -s * 0.4, (q) => falling(q, small ? 2 : 5, 40, t, s * 1.8, s * 1.8, s * (small ? 0.14 : 0.1), 1));
  twinkles(p, small ? 1 : 3, (i, n) => polar(c, c, -PI * (0.1 + hash(i * 3 + n, 5) * 0.8), c * (1.2 + hash(n + i, 6) * 0.4)), s * (small ? 0.16 : 0.1), 50, t, 0xfde68a, 0.5);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('outono-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.88, h * 0.3, w * 0.5, h * 0.22, 0xf59e0b, 0.2);
      q.blob(w * 0.3, h * 1.0, w * 0.8, h * 0.18, 0xea580c, 0.28);
    });
    q.layer({ alpha: 0.75 }, () => pile(q, -4, w + 4, h + 2, clamp(w * 0.05, 9, 22), 21));
  }, 0.75);
  p.stamp(back, 0, 0);
  motes(p, 7, 60, t, w, h, clamp(w * 0.006, 1, 2.4), 0.3);
  falling(p, 8, 70, t * 0.7, w, h, clamp(w * 0.04, 7, 16), 0.7);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(160, [[0, 0xfde68a, 0.95], [0.4, 0xf59e0b, 0.55], [0.75, 0x9a3412, 0.6], [1, 0xfdba74, 0.95]]);
  const u = cardEdge(p, 'outono-moldura', radius, tone, 0xea580c, (q, k) => {
    for (const [x, y, size, rot, tint] of [[12, 12, 15, 2.2, 0], [30, 8, 11, 2.9, 2], [9, 31, 11, 1.5, 1], [-14, -14, 16, -0.9, 1], [-33, -9, 11, -0.3, 3], [-10, -33, 12, -1.6, 2]]) {
      foliage(q, (x < 0 ? w : 0) + x * k, (y < 0 ? h : 0) + y * k, size * k, rot, tint);
    }
  });
  edgeSweep(p, t, 0.05, 0xfde68a, u);
  twinkles(p, 2, (i, n) => (i === 0 ? [(8 + hash(n, 3) * 30) * u, (8 + hash(n, 4) * 30) * u] : [w - (8 + hash(n, 3) * 30) * u, h - (8 + hash(n, 4) * 30) * u]), 9 * u, 80, t, 0xfde68a, 0.5);
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  sweep(p, r, k, 0xf59e0b, 0.32);
  burst(k, () => falling(p, 41, 109, 0, w, h, 15 * u, 1), 0.35);
  edgeFlash(p, r, k, 0xf0b168);
}
