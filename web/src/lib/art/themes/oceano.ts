import { Pen, clamp, cycle, hash, linear, polar, radial, solid, wave, PI, TAU, type Pt } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, plate, ridge, twinkles } from '../kit';
import { burst, cardUnit, edgeFlash, sweep } from '../kit';

function shafts(p: Pen, x0: number, x1: number, top: number, reach: number, count: number, salt: number, alpha: number): void {
  p.add((q) => {
    for (let i = 0; i < count; i++) {
      const x = x0 + (x1 - x0) * ((i + hash(i, salt) * 0.7) / count);
      const wide = reach * (0.05 + hash(i, salt + 1) * 0.09);
      const lean = reach * 0.42;
      q.poly([[x - wide * 0.3, top], [x + wide * 0.3, top], [x - lean + wide, top + reach], [x - lean - wide, top + reach]], linear(180, [[0, 0xe0fbff, alpha * (0.5 + hash(i, salt + 2) * 0.5)], [1, 0x67e8f9, 0]]));
    }
  });
}

function bubble(p: Pen, x: number, y: number, r: number, alpha: number): void {
  if (!(r > 0.3)) return;
  p.add((q) => q.glow(x, y, r * 1.5, 0x67e8f9, alpha * 0.3));
  p.fill((s) => s.circle(x, y, r), radial(0.36, 0.32, 1.1, [[0, 0xffffff, alpha * 0.5], [0.4, 0xa5f3fc, alpha * 0.1], [0.82, 0x67e8f9, alpha * 0.16], [1, 0xecfeff, alpha * 0.85]]));
  p.circle(x - r * 0.34, y - r * 0.36, Math.max(r * 0.2, 0.3), solid(0xffffff, alpha * 0.9));
}

function bubbles(p: Pen, count: number, salt: number, t: number, x: (seed: number) => number, y0: number, rise: number, size: number, sway: number): void {
  each(count, salt, t, 0.16, (life, i, seed) => {
    const bx = x(seed) + Math.sin(life * 8 + i * 1.9) * sway;
    bubble(p, bx, y0 - rise * life, size * (0.5 + hash(seed, 7) * 0.8) * (0.7 + life * 0.4), Math.min(life * 6, 1) * Math.min((1 - life) * 5, 1));
  });
}

function swimmer(p: Pen, x: number, y: number, len: number, t: number, alpha: number): void {
  const beat = Math.sin(t * 8) * len * 0.1;
  p.poly([[x - len * 0.3, y], [x - len * 0.62, y - len * 0.2 + beat], [x - len * 0.62, y + len * 0.2 + beat]], solid(0x0b3b5c, alpha));
  p.fill((s) => s.ellipse(x, y, len * 0.42, len * 0.17), linear(180, [[0, 0x67e8f9, alpha], [1, 0x0b3b5c, alpha]]));
}

function swell(p: Pen, c: number, base: number, amp: number, lobes: number, turn: number, colors: [number, number], alpha: number): void {
  const outer: Pt[] = [];
  const inner: Pt[] = [];
  for (let i = 0; i <= 96; i++) {
    const a = (i / 96) * TAU;
    const lift = amp * (0.55 + 0.45 * Math.sin(a * lobes + turn) * Math.cos(a * (lobes - 3) - turn * 0.6));
    outer.push(polar(c, c, a, base + Math.max(lift, 0)));
    inner.unshift(polar(c, c, a, base - amp * 0.4));
  }
  p.poly([...outer, ...inner], radial(0.5, 0.5, 1, [[0, colors[1], alpha], [0.7, colors[1], alpha], [0.9, colors[0], alpha * 0.7], [1, colors[0], alpha * 0.2]]));
  p.add((q) => q.line(outer, Math.max(amp * 0.3, 0.6), solid(0xa5f3fc, alpha * 0.22)));
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'oceano-placa', [[0, 0x051f38, 0.3], [0.5, 0x073457, 0.9], [1, 0x0b4a75, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x2aa7dc, 1], [0.4, 0x0e6f9c, 1], [1, 0x062a4a, 1]]));
    q.add(() => q.blob(X(1.4), -h * 0.1, h * 2.6, h * 0.7, 0xa5f3fc, 0.55));
    const floor = (x: number) => h * (0.86 + 0.07 * Math.sin(x / (h * 0.9)) + 0.04 * Math.sin(x / (h * 0.33) + 1));
    ridge(q, X(5), w, (x) => floor(x) - h * 0.1, h, linear(180, [[0, 0x0d5578, 1], [1, 0x062a4a, 1]]), 2);
    ridge(q, X(5), w, floor, h, linear(180, [[0, 0x0a3b5a, 1], [1, 0x041c33, 1]]), 2);
    q.add(() => q.outline((s) => s.smooth(Array.from({ length: 18 }, (_, i) => [X(5) + ((w - X(5)) * i) / 17, floor(X(5) + ((w - X(5)) * i) / 17)] as Pt), false), Math.max(h * 0.02, 0.6), solid(0x67e8f9, 0.35)));
  });
  const { w, h, X, from, to } = at;
  const fade = (x: number) => clamp((x / w - from) / (to - from), 0, 1);
  const rays = p.sprite('oceano-raios', h * 4.4, h, (q) => shafts(q, h * 0.9, h * 4.3, 0, h * 1.05, 9, 4, 0.34));
  p.add((q) => {
    q.stamp(rays, X(4.4) + Math.sin(t * 0.3) * h * 0.1, 0, (0.55 + 0.4 * wave(t * 0.7)) * 0.9);
    q.stamp(rays, X(4.1) - Math.sin(t * 0.23) * h * 0.14, 0, (0.5 + 0.4 * wave(t * 0.7 + 2)) * 0.6);
  });
  for (const [u, tall, phase] of [[0.5, 0.62, 0], [0.95, 0.44, 1.3], [3.2, 0.5, 2.2]]) p.kelp(X(u), h * 0.98, h * tall, Math.max(h * 0.035, 0.8), t * 0.8 + phase, 0x0f766e, 0.9);
  p.jelly(X(2.15) + Math.sin(t * 0.3) * h * 0.2, h * (0.4 + 0.08 * Math.sin(t * 0.8)), h * 0.34, t, 0xc4b5fd, 0.85);
  each(5, 14, t, 0.045, (life, i, seed) => {
    const x = X(5.2 - life * 5.6 + (i % 3) * 0.22);
    const y = h * (0.3 + hash(seed, 1) * 0.12 + ((i * 7) % 5) * 0.045) + Math.sin(t * 1.1 + i) * h * 0.02;
    swimmer(p, x, y, h * (0.16 + hash(i, 2) * 0.06), t + i, 0.85 * fade(x));
  }, 0);
  bubbles(p, 9, 20, t, (seed) => X(0.2 + hash(seed, 1) * 3.6), h * 1.05, h * 1.1, h * 0.07, h * 0.05);
  twinkles(p, 2, (i, n) => [X(0.4 + hash(i * 5 + n, 7) * 3), h * (0.1 + hash(i * 5 + n, 8) * 0.2)], h * 0.18, 20, t, 0xa5f3fc, 0.5);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x0369a1, 0.6);
      q.blob(c, c * 0.8, c * 1.3, c * 1.3, 0x22d3ee, 0.2 + 0.08 * wave(t));
    });
    swell(p, c, c + w * 1.5, w * 2.3, 7, t * 0.9, [0x0ea5e9, 0x075985], 0.75);
    swell(p, c, c + w * 1.1, w * 1.7, 9, -t * 1.2 + 1, [0x67e8f9, 0x0891b2], 0.85);
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle([0xa5f3fc, 0x22d3ee, 0x0ea5e9, 0x2dd4bf, 0x38bdf8, 0x67e8f9], u + t * 0.07));
    return;
  }
  bubbles(p, small ? 4 : 9, 30, t, (seed) => c + (hash(seed, 1) < 0.5 ? -1 : 1) * c * (1.02 + hash(seed, 2) * 0.55), s * 1.15, s * 1.35, s * 0.05, s * 0.03);
  twinkles(p, small ? 2 : 3, (i, n) => polar(c, c, hash(i * 3 + n, 5) * TAU, c * (1.3 + hash(n + i, 6) * 0.4)), s * (small ? 0.2 : 0.13), 40, t, 0xcffafe);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('oceano-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.6, -h * 0.02, w * 0.9, h * 0.2, 0x38bdf8, 0.4);
      q.blob(w * 0.2, h * 1.0, w * 0.7, h * 0.2, 0x0f766e, 0.3);
    });
    shafts(q, w * 0.3, w * 1.2, 0, h * 0.9, 8, 6, 0.16);
  }, 0.6);
  p.add((q) => q.stamp(back, Math.sin(t * 0.2) * w * 0.015, 0, 0.75 + 0.25 * wave(t * 0.6)));
  bubbles(p, 14, 50, t * 0.6, (seed) => w * hash(seed, 1), h * 1.04, h * 1.0, clamp(w * 0.016, 2.5, 7), 6);
  twinkles(p, 2, (i, n) => [w * (0.1 + hash(i * 3 + n, 37) * 0.8), h * (0.3 + hash(i * 3 + n, 38) * 0.6)], clamp(w * 0.03, 5, 12), 36, t, 0xa5f3fc, 0.3);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(170, [[0, 0xa5f3fc, 0.95], [0.4, 0x22d3ee, 0.5], [0.75, 0x0ea5e9, 0.6], [1, 0x67e8f9, 0.95]]);
  const u = cardEdge(p, 'oceano-moldura', radius, tone, 0x0ea5e9);
  for (const [lift, speed, color, alpha] of [[15, 1.1, 0x0ea5e9, 0.3], [10, -1.5, 0x67e8f9, 0.34]] as [number, number, number, number][]) {
    const crest = (x: number) => h - (lift + 3.5 * Math.sin(x / (17 * u) + t * speed) + 2 * Math.sin(x / (7 * u) - t * speed * 1.4)) * u;
    ridge(p, 0, w, crest, h, linear(180, [[0, color, alpha], [1, color, alpha * 0.3]]), 3);
    p.add((q) => q.line(Array.from({ length: 41 }, (_, i) => [(w * i) / 40, crest((w * i) / 40)] as Pt), 1, solid(0xecfeff, 0.28)));
  }
  edgeSweep(p, t, 0.06, 0xa5f3fc, u);
  bubbles(p, 6, 80, t, (seed) => (hash(seed, 1) < 0.5 ? 14 * u + hash(seed, 2) * 26 * u : w - 14 * u - hash(seed, 2) * 26 * u), h - 6 * u, 70 * u, 3.4 * u, 3 * u);
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  sweep(p, r, k, 0x38bdf8, 0.4);
  burst(k, () => bubbles(p, 41, 77, 0, (seed) => w * hash(seed, 1), h * 1.05, h * 1.2, 7 * u, 6 * u));
  edgeFlash(p, r, k, 0x7dd3fc);
}
