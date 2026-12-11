import { Pen, clamp, cssAngle, cycle, hash, linear, polar, radial, solid, wave, PI, TAU } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, plate, ridge, twinkles } from '../kit';
import { bloom, cardUnit, edgeFlash, glitter, sweep } from '../kit';

function streak(p: Pen, x: number, y: number, len: number, thick: number, lit: number): void {
  p.blob(x, y, len, thick, 0x4a1260, 0.75);
  p.add((q) => q.blob(x, y + thick * 0.55, len * 0.9, thick * 0.5, 0xfb923c, lit));
  p.add((q) => q.blob(x + len * 0.2, y + thick * 0.7, len * 0.5, thick * 0.3, 0xfde68a, lit * 0.8));
}

function beams(p: Pen, key: string, size: number, rays: number): ReturnType<Pen['sprite']> {
  return p.sprite(key, size * 2, size * 2, (q) => {
    q.add(() => {
      for (let i = 0; i < rays; i++) {
        const a = (i / rays) * TAU + hash(i, 3) * 0.12;
        const reach = size * (0.62 + 0.38 * hash(i, 4));
        const half = 0.05 + hash(i, 5) * 0.07;
        q.poly(
          [polar(size, size, a - half * 0.3, size * 0.3), polar(size, size, a + half * 0.3, size * 0.3), polar(size, size, a + half, reach), polar(size, size, a - half, reach)],
          linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, 0xfff7d6, 0.5], [0.4, 0xfdba74, 0.28], [1, 0xf472b6, 0]]),
        );
      }
    });
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const sea = 0.78;
  const at = plate(p, 'por-do-sol-placa', [[0, 0x1f0a33, 0.3], [0.5, 0x3b0f4f, 0.9], [1, 0x5a1a55, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h * sea, 0, linear(180, [[0, 0x2a0a4a, 1], [0.45, 0x8f1a55, 1], [0.8, 0xe2562a, 1], [1, 0xf59e3b, 1]]));
    q.add(() => {
      q.blob(X(1.25), h * sea, h * 2.4, h * 1.1, 0xf97316, 0.55);
      q.blob(X(1.25), h * sea, h * 1.1, h * 0.8, 0xfde68a, 0.6);
    });
    q.fill((s) => s.circle(X(1.25), h * (sea - 0.06), h * 0.34), radial(0.5, 0.42, 1, [[0, 0xffffff, 1], [0.45, 0xfff3b0, 1], [1, 0xfdba74, 1]]));
    for (let i = 0; i < 6; i++) streak(q, X(0.3 + hash(i, 1) * 4.2), h * (0.1 + hash(i, 2) * 0.42), h * (0.55 + hash(i, 3) * 0.7), h * (0.035 + hash(i, 4) * 0.035), 0.5);
    ridge(q, X(4.6), X(2.6), (x) => h * (sea - 0.1 * Math.max(0, Math.sin(((x - X(4.6)) / (h * 2)) * PI))), h * sea, linear(180, [[0, 0x5b1653, 1], [1, 0x2a0a3a, 1]]), 2);
    q.rect(0, h * sea, w, h * (1 - sea), 0, linear(180, [[0, 0xd9482b, 1], [0.3, 0x8f1a55, 1], [1, 0x2a0a4a, 1]]));
    q.add(() => q.blob(X(1.25), h * (sea + 0.05), h * 1.2, h * 0.14, 0xfff3b0, 0.8));
  }, [4.9, 2.6]);
  const { w, h, X, from, to } = at;
  const fade = (x: number) => clamp((x / w - from) / (to - from), 0, 1);
  p.add((q) => q.blob(X(1.25), h * sea, h * (1.3 + 0.12 * wave(t * 0.6)), h * 0.9, 0xfdba74, 0.18 + 0.1 * wave(t * 0.6)));
  for (let i = 0; i < 9; i++) {
    const y = h * (sea + 0.03 + (i / 9) * (1 - sea - 0.04));
    const spread = h * (0.16 + (i / 9) * 0.5) * (0.7 + 0.3 * Math.sin(t * 1.7 + i * 1.9));
    const x = X(1.25) + Math.sin(t * 1.1 + i * 2.3) * h * 0.06;
    p.add((q) => q.rect(x - spread, y, spread * 2, Math.max(h * 0.022, 0.8), 1, linear(90, [[0, 0xfff3b0, 0], [0.5, 0xfff3b0, 0.75 - i * 0.05], [1, 0xfff3b0, 0]])));
  }
  each(5, 20, t, 0.08, (life, i, seed) => {
    const x = X(-0.3 + life * 5.6);
    const y = h * (0.14 + hash(seed, 1) * 0.3) + Math.sin(life * 9 + i) * h * 0.02;
    const flap = Math.sin(t * 7 + i * 2) * h * 0.035;
    const size = h * (0.045 + hash(seed, 2) * 0.03);
    p.line([[x - size, y - flap], [x, y], [x + size, y - flap]], Math.max(h * 0.02, 0.7), solid(0x2a0a3a, 0.8 * fade(x)));
  });
  twinkles(p, 3, (i, n) => [X(0.3 + hash(i * 5 + n, 7) * 2.4), h * (sea + 0.05 + hash(i * 5 + n, 8) * 0.14)], h * 0.16, 20, t, 0xfde68a, 0.6);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c * 1.1, c * 1.85, c * 1.85, 0xea580c, 0.5);
      q.blob(c, c * 1.3, c * 1.4, c * 1.2, 0xfbbf24, 0.3 + 0.1 * wave(t * 0.8));
      q.stampAt(beams(p, 'por-do-sol-raios', s * 0.95, 22), c, c, 1, t * 0.05, 0.75 + 0.25 * wave(t * 0.7));
      q.stampAt(beams(p, 'por-do-sol-raios-b', s * 0.8, 14), c, c, 1, -t * 0.035, 0.6);
    });
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle([0xa855f7, 0xf472b6, 0xfb923c, 0xfde68a, 0xfb923c, 0xf472b6], u + 0.5 + Math.sin(t * 0.3) * 0.04));
    return;
  }
  const drift = Math.sin(t * 0.35) * s * 0.06;
  const wisp = p.sprite('por-do-sol-nuvem', s * 1.3, s * 0.4, (q) => {
    const [cw, ch] = [s * 1.3, s * 0.4];
    q.blob(cw * 0.5, ch * 0.5, cw * 0.46, ch * 0.3, 0xfbcfe8, 0.85);
    q.blob(cw * 0.34, ch * 0.42, cw * 0.24, ch * 0.3, 0xfde2e4, 0.9);
    q.blob(cw * 0.66, ch * 0.44, cw * 0.2, ch * 0.26, 0xffe4d6, 0.9);
    q.add(() => q.blob(cw * 0.5, ch * 0.34, cw * 0.36, ch * 0.16, 0xfff3b0, 0.5));
    q.blob(cw * 0.5, ch * 0.68, cw * 0.4, ch * 0.16, 0xc0569a, 0.5);
  });
  p.stampAt(wisp, c * 0.5 + drift, s * 1.02, 0.8, 0, 0.95);
  p.stampAt(wisp, c * 1.75 - drift * 0.7, s * 0.9, 0.55, 0, 0.85);
  each(small ? 4 : 8, 30, t, 0.2, (life, i, seed) => {
    const a = -PI / 2 + (hash(seed, 1) - 0.5) * 2.6;
    const [x, y] = polar(c, c, a, c * (1.1 + life * 0.7));
    const k = Math.sin(life * PI);
    p.add((q) => q.glow(x, y, s * 0.04, 0xfde68a, k * 0.9));
  });
  twinkles(p, small ? 2 : 3, (i, n) => polar(c, c, -0.4 - hash(i * 3 + n, 5) * 2.4, c * (1.3 + hash(n + i, 6) * 0.4)), s * (small ? 0.2 : 0.14), 40, t, 0xfde68a);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('por-do-sol-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.85, h * 0.28, w * 0.6, h * 0.24, 0xea580c, 0.3);
      q.blob(w * 0.15, h * 0.95, w * 0.7, h * 0.2, 0xbe185d, 0.3);
    });
    for (let i = 0; i < 7; i++) streak(q, w * hash(i, 1), h * (0.3 + hash(i, 2) * 0.65), w * (0.14 + hash(i, 3) * 0.16), h * (0.006 + hash(i, 4) * 0.006), 0.22);
  }, 0.75);
  p.stamp(back, 0, 0);
  each(16, 40, t, 0.05, (life, i, seed) => {
    const x = w * hash(seed, 1) + Math.sin(life * 6 + i) * 8;
    const y = h * (1.02 - life * 0.9);
    const k = Math.sin(life * PI);
    p.add((q) => q.glow(x, y, 2 + hash(seed, 2) * 3, hash(seed, 3) > 0.5 ? 0xfde68a : 0xf9a8d4, k * 0.5));
  });
  twinkles(p, 2, (i, n) => [w * (0.1 + hash(i * 3 + n, 37) * 0.8), h * (0.35 + hash(i * 3 + n, 38) * 0.6)], clamp(w * 0.03, 5, 12), 36, t, 0xfde68a, 0.3);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(160, [[0, 0xfde68a, 0.95], [0.35, 0xfb923c, 0.6], [0.7, 0xf472b6, 0.65], [1, 0xa855f7, 0.9]]);
  const u = cardEdge(p, 'por-do-sol-moldura', radius, tone, 0xf97316);
  const k = wave(t * 0.7);
  p.add((q) => {
    q.stampAt(beams(p, 'por-do-sol-canto', 40 * u, 16), w - 4 * u, h - 4 * u, 1, t * 0.06, 0.55 + 0.25 * k);
    q.blob(w, h, 46 * u, 46 * u, 0xfb923c, 0.3 + 0.12 * k);
    q.blob(w - 2 * u, h - 2 * u, 16 * u, 16 * u, 0xfff3b0, 0.7);
  });
  edgeSweep(p, t, 0.06, 0xfde68a, u);
  twinkles(p, 2, (i, n) => [w - (14 + hash(i * 3 + n, 3) * 60) * u, h - (12 + hash(i * 3 + n, 4) * 46) * u], 8 * u, 50, t, 0xfff3b0, 0.4);
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  bloom(p, w * 0.5, h * 0.22, Math.max(w, h) * 0.7, k, 0xfb7185, 0.4);
  bloom(p, w * 0.5, h * 0.22, Math.max(w, h) * 0.42, k, 0xfdba74, 0.55);
  sweep(p, r, k - 0.08, 0xfdba74, 0.4);
  glitter(p, k, 12, 73, 8 * u, [0xfff7ed, 0xfdba74]);
  edgeFlash(p, r, k, 0xfdba74);
}
