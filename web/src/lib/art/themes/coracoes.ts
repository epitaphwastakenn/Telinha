import { Pen, bezier, clamp, cycle, hash, linear, polar, radial, solid, wave, PI, TAU } from '../pen';
import { bucket, cardEdge, each, edgeSweep, glowRing, plate, twinkles } from '../kit';
import { bloom, burst, cardUnit, edgeFlash } from '../kit';

function heart(p: Pen, x: number, y: number, size: number, rot: number, alpha = 1): void {
  if (!(size > 0.5)) return;
  const base = bucket(size);
  const span = base * 1.9;
  const art = p.sprite('coracoes-coracao', span, span, (q) => {
    const m = span / 2;
    q.add(() => q.glow(m, m, base * 0.8, 0xfb7185, 0.55));
    q.heart(m, m, base, 0, radial(0.34, 0.26, 1.25, [[0, 0xffd9df, 1], [0.3, 0xff8fa3, 1], [0.66, 0xf43f5e, 1], [1, 0x9f1239, 1]]));
    q.add(() => {
      q.blob(m - base * 0.2, m - base * 0.2, base * 0.2, base * 0.12, 0xffffff, 0.75, -0.7);
      q.blob(m + base * 0.2, m + base * 0.12, base * 0.26, base * 0.3, 0xfb7185, 0.25);
    });
  });
  p.stampAt(art, x, y, size / base, rot, alpha);
}

function beat(t: number): number {
  const u = (t * 0.9) % 1;
  return Math.exp(-((u - 0.08) ** 2) / 0.003) + 0.6 * Math.exp(-((u - 0.3) ** 2) / 0.004);
}

function floaters(p: Pen, count: number, salt: number, t: number, x: (seed: number) => number, y0: number, rise: number, size: number, fade: (x: number) => number): void {
  each(count, salt, t, 0.13, (life, i, seed) => {
    const hx = x(seed) + Math.sin(life * 6 + i * 1.7) * size * 0.9;
    const k = Math.min(life * 5, 1) * (1 - life) ** 0.8 * fade(hx);
    heart(p, hx, y0 - rise * life, size * (0.55 + hash(seed, 3) * 0.6) * (0.75 + life * 0.35), Math.sin(life * 5 + i) * 0.3, k);
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'coracoes-placa', [[0, 0x2a0714, 0.3], [0.5, 0x4d0c24, 0.9], [1, 0x7a1235, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(100, [[0, 0x4d0c24, 1], [0.6, 0xa3174a, 1], [1, 0xe8457a, 1]]));
    q.add(() => {
      q.blob(X(1.15), h * 0.5, h * 1.7, h * 1.1, 0xfb7185, 0.5);
      q.blob(X(3.6), h * 1.0, h * 1.6, h * 0.5, 0xf472b6, 0.25);
      for (let i = 0; i < 9; i++) {
        const size = h * (0.1 + hash(i, 3) * 0.16);
        q.blob(X(0.1 + hash(i, 1) * 4.8), h * hash(i, 2), size, size, 0xfecdd3, 0.1 + hash(i, 4) * 0.12);
      }
      const ribbon = bezier([X(5), h * 0.8], [X(3.6), h * 0.2], [X(2.6), h * 1.0], [X(1.6), h * 0.56], 30);
      for (const f of [1, 0.55, 0.22]) q.ribbon(ribbon, (u) => Math.max(h * 0.2 * f * Math.sin(u * PI) ** 0.7, 0.1), solid(0xffd9df, 0.16));
    });
  });
  const { w, h, X, from, to } = at;
  const fade = (x: number) => clamp((x / w - from) / (to - from), 0, 1);
  const pulse = beat(t);
  p.add((q) => q.blob(X(1.15), h * 0.5, h * (0.9 + 0.3 * pulse), h * (0.8 + 0.25 * pulse), 0xff8fa3, 0.14 + 0.2 * pulse));
  floaters(p, 7, 20, t, (seed) => X(0.2 + hash(seed, 1) * 4.2), h * 1.1, h * 1.25, h * 0.2, fade);
  heart(p, X(0.42), h * 0.26, h * 0.26, 0.35 + Math.sin(t * 1.1) * 0.06);
  heart(p, X(1.95), h * 0.72, h * 0.3, -0.3 + Math.sin(t * 0.9 + 1) * 0.06);
  p.placed(X(1.15), h * 0.52, 1 + 0.09 * pulse, -0.14, (q) => heart(q, 0, 0, h * 0.72, 0));
  twinkles(p, 3, (i, n) => [X(0.3 + hash(i * 5 + n, 7) * 3.2), h * (0.14 + hash(i * 5 + n, 8) * 0.7)], h * 0.2, 30, t, 0xffe4e6, 0.5);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  const pulse = beat(t);
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0xbe123c, 0.5);
      q.blob(c, c, c * (1.45 + 0.2 * pulse), c * (1.45 + 0.2 * pulse), 0xfb7185, 0.14 + 0.18 * pulse);
    });
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle([0xffe4e6, 0xfda4af, 0xfb7185, 0xf43f5e, 0xfb7185, 0xfda4af], u + t * 0.05));
    return;
  }
  floaters(p, small ? 2 : 5, 30, t, (seed) => c + (hash(seed, 1) - 0.5) * s * 1.7, s * 1.3, s * 1.5, s * (small ? 0.2 : 0.13), () => 1);
  const [bx, by] = polar(c, c, -0.72, c * 1.12);
  p.placed(bx, by, 1 + 0.1 * pulse, 0.3, (q) => heart(q, 0, 0, s * (small ? 0.36 : 0.3), 0));
  const [sx, sy] = polar(c, c, 2.5, c * 1.14);
  heart(p, sx, sy, s * (small ? 0.24 : 0.18), -0.35 + Math.sin(t * 1.2) * 0.08);
  if (!small) {
    const [tx, ty] = polar(c, c, -0.2, c * 1.26);
    heart(p, tx, ty, s * 0.1, 0.5 + Math.sin(t * 1.4 + 1) * 0.1);
  }
  twinkles(p, small ? 1 : 3, (i, n) => polar(c, c, hash(i * 3 + n, 5) * TAU, c * (1.3 + hash(n + i, 6) * 0.38)), s * (small ? 0.18 : 0.12), 40, t, 0xffe4e6);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('coracoes-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.85, h * 0.3, w * 0.5, h * 0.22, 0xfb7185, 0.25);
      q.blob(w * 0.1, h * 0.95, w * 0.6, h * 0.2, 0xf472b6, 0.22);
      for (let i = 0; i < 14; i++) {
        const size = clamp(w * (0.03 + hash(i, 3) * 0.05), 4, 30);
        q.blob(w * hash(i, 1), h * (0.25 + hash(i, 2) * 0.75), size, size, 0xfecdd3, 0.07 + hash(i, 4) * 0.09);
      }
    });
  }, 0.6);
  p.stamp(back, 0, 0);
  floaters(p, 9, 60, t * 0.6, (seed) => w * hash(seed, 1), h * 1.05, h * 0.9, clamp(w * 0.045, 7, 18), () => 0.55);
  twinkles(p, 2, (i, n) => [w * (0.1 + hash(i * 3 + n, 37) * 0.8), h * (0.3 + hash(i * 3 + n, 38) * 0.6)], clamp(w * 0.03, 5, 12), 36, t, 0xffe4e6, 0.3);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(160, [[0, 0xffe4e6, 0.95], [0.4, 0xfda4af, 0.55], [0.75, 0xf43f5e, 0.65], [1, 0xfecdd3, 0.95]]);
  const u = cardEdge(p, 'coracoes-moldura', radius, tone, 0xf43f5e);
  const pulse = beat(t);
  edgeSweep(p, t, 0.06, 0xffe4e6, u);
  floaters(p, 4, 90, t * 0.8, (seed) => (hash(seed, 1) < 0.5 ? (10 + hash(seed, 2) * 40) * u : w - (10 + hash(seed, 2) * 40) * u), h - 4 * u, 80 * u, 8 * u, () => 0.8);
  heart(p, w - 46 * u, h - 13 * u, 13 * u, -0.25 + Math.sin(t * 1.1) * 0.08);
  heart(p, w - 12 * u, h - 46 * u, 10 * u, 0.5 + Math.sin(t * 1.3 + 1) * 0.08);
  heart(p, 16 * u, h - 15 * u, 15 * u, -0.3 + Math.sin(t + 2) * 0.08);
  p.placed(w - 21 * u, h - 20 * u, 1 + 0.1 * pulse, 0.2, (q) => heart(q, 0, 0, 24 * u, 0));
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  bloom(p, w * 0.5, h * 0.5, Math.max(w, h) * 0.75, k, 0xf43f5e, 0.4);
  bloom(p, w * 0.5, h * 0.5, Math.max(w, h) * 0.6, k - 0.18, 0xfb7185, 0.3);
  burst(k, () => floaters(p, 37, 87, 0, (seed) => w * hash(seed, 1), h * 1.06, h * 1.2, 15 * u, () => 1));
  edgeFlash(p, r, k, 0xfda4af);
}
