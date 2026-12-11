import { Pen, clamp, cssAngle, cycle, hash, linear, polar, radial, solid, wave, PI, TAU, type Sprite } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, plate, shade, starfield, twinkles } from '../kit';
import { bloom, burst, cardUnit, edgeFlash } from '../kit';

function corona(p: Pen, r: number, reach: number, salt: number): Sprite | undefined {
  const span = r * reach * 2.1;
  return p.sprite(`eclipse-coroa-${salt}`, span, span, (q) => {
    const m = span / 2;
    q.add(() => {
      q.blob(m, m, r * reach, r * reach, 0xf59e0b, 0.2);
      q.blob(m, m, r * (1 + (reach - 1) * 0.55), r * (1 + (reach - 1) * 0.55), 0xfff1d6, 0.4);
      for (let i = 0; i < 34; i++) {
        const a = (i / 34) * TAU + hash(i, salt) * 0.2;
        const long = r * (1.2 + hash(i, salt + 1) ** 2 * (reach - 1.2));
        q.taper([polar(m, m, a, r * 0.9), polar(m, m, a, long)], r * (0.08 + hash(i, salt + 2) * 0.2), 0, linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, 0xfff7e6, 0.5], [0.4, 0xfde68a, 0.28], [1, 0xfbbf24, 0]]));
      }
    });
  }, 0.75);
}

function moon(p: Pen, x: number, y: number, r: number, pulse: number): void {
  p.add((q) => {
    q.glow(x, y, r * 1.7, 0xffe8c2, 0.5 + 0.2 * pulse);
    q.ring(x, y, r * 1.03, r * 0.1, 0xfff7e6, 0.95);
    for (const [a, size] of [[2.5, 0.15], [1.1, 0.1], [3.6, 0.08]]) {
      const [bx, by] = polar(x, y, a, r * 1.05);
      q.blob(bx, by, r * size * 1.6, r * size * 1.6, 0xfb7185, 0.85);
    }
  });
  p.circle(x, y, r, radial(0.36, 0.34, 1.25, [[0, 0x1c1620, 1], [1, 0x050308, 1]]));
}

function diamond(p: Pen, x: number, y: number, r: number, a: number, size: number, pulse: number): void {
  const [dx, dy] = polar(x, y, a, r);
  p.add((q) => {
    for (let i = 1; i <= 3; i++) {
      const [bx, by] = polar(x, y, a + i * 0.16 * (i % 2 === 0 ? 1 : -1), r);
      q.glow(bx, by, size * 0.22, 0xfff7e6, 0.8 - i * 0.15);
    }
    q.glow(dx, dy, size * (0.9 + 0.3 * pulse), 0xffe8c2, 0.7);
  });
  p.glint(dx, dy, size * (0.85 + 0.35 * pulse), 0xffffff, 1, 0.2);
}

function dust(p: Pen, count: number, salt: number, t: number, w: number, h: number, size: number, alpha: number): void {
  each(count, salt, t, 0.05, (life, i, seed) => {
    const x = w * hash(seed, 1) + Math.sin(life * 5 + i) * size * 4;
    const y = h * (1.02 - life * 1.05);
    const k = Math.sin(life * PI) * alpha * (0.4 + 0.6 * wave(t * (2 + hash(seed, 2) * 3) + i));
    p.add((q) => q.glow(x, y, size * 3, 0xfbbf24, k * 0.6));
    p.circle(x, y, size * (0.5 + hash(seed, 3) * 0.5), solid(0xfff7e6, k));
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'eclipse-placa', [[0, 0x0a0806, 0.3], [0.5, 0x14100a, 0.9], [1, 0x1f170a, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(100, [[0, 0x0a0806, 1], [0.55, 0x1c1408, 1], [1, 0x4a2f0c, 1]]));
    q.add(() => q.blob(X(1.25), h * 0.5, h * 2.4, h * 1.3, 0xd97706, 0.3));
    starfield(q, 46, X(5.2), 0, h * 5.2, h, 5, 0.9, [0xffffff, 0xfef3c7, 0xfed7aa]);
  });
  const { w, h, X } = at;
  const fade = shade(at);
  const [x, y, rad] = [X(w / h < 6.4 ? 1.05 : 1.25), h * 0.5, h * 0.27];
  const pulse = wave(t * 0.9);
  p.stampAt(corona(p, rad, 3.3, 1), x, y, 1 + 0.03 * pulse, t * 0.05);
  p.stampAt(corona(p, rad, 3.3, 9), x, y, 0.92, -t * 0.035, 0.55);
  moon(p, x, y, rad, pulse);
  diamond(p, x, y, rad * 1.02, -0.75, h * 0.3, wave(t * 1.4) ** 2);
  twinkles(p, 3, (i, n) => [X(2.2 + hash(i * 5 + n, 7) * 2.2), h * (0.14 + hash(i * 5 + n, 8) * 0.7)], h * 0.15, 30, t, 0xfef3c7, 0.5);
  for (let i = 0; i < 5; i++) {
    const sx = X(2.3 + hash(i, 11) * 2.4);
    p.circle(sx, h * (0.12 + hash(i, 12) * 0.76), Math.max(h * 0.012, 0.4), solid(0xfff7e6, wave(t * (1 + hash(i, 13) * 2) + i * 2) * 0.8 * fade(sx)));
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.05, 1.4);
  const small = s < 40;
  const pulse = wave(t * 0.9);
  if (!front) {
    p.stampAt(corona(p, c, 1.86, 1), c, c, 1 + 0.02 * pulse, t * 0.05);
    p.stampAt(corona(p, c, 1.86, 9), c, c, 0.96, -t * 0.035, 0.55);
    p.circle(c, c, c + w * 0.4, solid(0x050308, 1));
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle([0xfff7e6, 0xfde68a, 0xfbbf24, 0xfff1d6, 0xf59e0b, 0xfde68a], u + t * 0.04), 1);
    p.add((q) => {
      for (const [a, size] of [[2.5, 0.07], [1.1, 0.05], [3.7, 0.04]]) {
        const [bx, by] = polar(c, c, a, c + w * 1.1);
        q.blob(bx, by, s * size, s * size, 0xfb7185, 0.85);
      }
    });
    return;
  }
  diamond(p, c, c, c + w * 0.6, -0.78, s * (small ? 0.3 : 0.24), wave(t * 1.4) ** 2);
  twinkles(p, small ? 1 : 2, (i, n) => polar(c, c, 1 + hash(i * 3 + n, 5) * 3.4, c * (1.3 + hash(n + i, 6) * 0.4)), s * (small ? 0.16 : 0.1), 40, t, 0xfef3c7, 0.5);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('eclipse-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.88, h * 0.3, w * 0.55, h * 0.24, 0xd97706, 0.24);
      q.blob(w * 0.1, h * 1.0, w * 0.6, h * 0.2, 0x92400e, 0.25);
    });
    starfield(q, 50, 0, h * 0.24, w, h * 0.76, 7, 0.7, [0xffffff, 0xfef3c7, 0xfed7aa]);
  });
  p.stamp(back, 0, 0);
  dust(p, 10, 60, t, w, h, clamp(w * 0.004, 0.8, 1.6), 0.7);
  twinkles(p, 3, (i, n) => [w * (0.08 + hash(i * 3 + n, 37) * 0.84), h * (0.3 + hash(i * 3 + n, 38) * 0.64)], clamp(w * 0.03, 5, 12), 36, t, 0xfef3c7, 0.35);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(225, [[0, 0xfff7e6, 1], [0.3, 0xfbbf24, 0.6], [0.7, 0x78350f, 0.55], [1, 0xfde68a, 0.75]]);
  const u = cardEdge(p, 'eclipse-moldura', radius, tone, 0xf59e0b, (q, k) => {
    q.add(() => {
      q.blob(w - 6 * k, 6 * k, 60 * k, 60 * k, 0xfbbf24, 0.3);
      for (let i = 0; i < 9; i++) {
        const a = PI * (0.5 + (i / 8) * 0.5);
        q.taper([[w - 4 * k, 4 * k], polar(w - 4 * k, 4 * k, a, (30 + hash(i, 3) * 50) * k)], (2 + hash(i, 4) * 4) * k, 0, linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, 0xfff7e6, 0.5], [1, 0xfbbf24, 0]]));
      }
    });
  });
  edgeSweep(p, t, 0.05, 0xfde68a, u);
  const pulse = wave(t * 1.4) ** 2;
  p.glint(w - 9 * u, 9 * u, (12 + 5 * pulse) * u, 0xffffff, 0.9, 0.2);
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const a = Math.min(k * 6, 1) * Math.max(1 - k, 0) ** 1.2;
  bloom(p, w * 0.5, h * 0.3, Math.max(w, h) * 0.8, k, 0xf59e0b, 0.4);
  p.glint(w * 0.5, h * 0.3, 70 * u * (0.4 + 0.6 * a), 0xfbbf24, a, k * 0.5);
  burst(k, () => dust(p, 48, 99, k * 2, w, h, 2 * u, 1));
  edgeFlash(p, r, k, 0xfbbf24);
}
