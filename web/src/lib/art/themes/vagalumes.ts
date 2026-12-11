import { Pen, bezier, clamp, cssAngle, cycle, hash, linear, polar, solid, wave, PI, TAU, type Pt } from '../pen';
import { cardEdge, edgeSweep, glowRing, plate, ridge, twinkles } from '../kit';
import { bloom, cardUnit, edgeFlash } from '../kit';

function firefly(p: Pen, x: number, y: number, size: number, blink: number): void {
  p.add((q) => {
    q.glow(x, y, size * 5, 0xa3e635, blink * 0.55);
    q.glow(x, y, size * 2.2, 0xfef08a, blink * 0.9);
  });
  p.circle(x, y, size * (0.6 + 0.4 * blink), solid(0xfefce8, 0.35 + 0.65 * blink));
}

function swarm(p: Pen, count: number, salt: number, t: number, cx: number, cy: number, rx: number, ry: number, size: number, fade: (x: number) => number): void {
  for (let i = 0; i < count; i++) {
    const [a, b] = [0.23 + hash(i, salt) * 0.3, 0.31 + hash(i, salt + 1) * 0.3];
    const x = cx + rx * Math.sin(t * a + hash(i, salt + 2) * TAU) * (0.45 + 0.55 * hash(i, salt + 3));
    const y = cy + ry * Math.sin(t * b + hash(i, salt + 4) * TAU) * (0.45 + 0.55 * hash(i, salt + 5));
    const blink = wave(t * (1.3 + hash(i, salt + 6) * 1.6) + i * 2.3) ** 2.2;
    firefly(p, x, y, size * (0.7 + hash(i, salt + 7) * 0.6), blink * fade(x));
  }
}

function blades(p: Pen, x0: number, x1: number, base: number, tall: number, salt: number, tone: [number, number]): void {
  const n = Math.max(Math.round((x1 - x0) / (tall * 0.16)), 4);
  for (let i = 0; i < n; i++) {
    const x = x0 + ((i + hash(i, salt) * 0.8) / n) * (x1 - x0);
    const height = tall * (0.45 + hash(i, salt + 1) * 0.55);
    const lean = (hash(i, salt + 2) - 0.5) * height * 0.9;
    const blade = bezier([x, base], [x + lean * 0.1, base - height * 0.5], [x + lean * 0.5, base - height * 0.85], [x + lean, base - height], 8);
    p.taper(blade, tall * 0.075, tall * 0.01, linear(180, [[0, tone[0], 1], [1, tone[1], 1]]));
  }
}

function pines(p: Pen, x0: number, x1: number, base: number, tall: number, salt: number, bg: number, alpha: number): void {
  const n = Math.max(Math.round((x1 - x0) / (tall * 0.42)), 2);
  for (let i = 0; i < n; i++) {
    const x = x0 + ((i + hash(i, salt) * 0.7) / n) * (x1 - x0);
    const height = tall * (0.55 + hash(i, salt + 1) * 0.45);
    const wide = height * 0.3;
    const points: Pt[] = [[x, base - height]];
    for (let k = 1; k <= 4; k++) points.push([x + wide * (k / 4), base - height * (1 - k / 4) + height * 0.04], [x + wide * (k / 4) * 0.55, base - height * (1 - k / 4)]);
    points.push([x, base]);
    for (let k = 4; k >= 1; k--) points.push([x - wide * (k / 4) * 0.55, base - height * (1 - k / 4)], [x - wide * (k / 4), base - height * (1 - k / 4) + height * 0.04]);
    p.poly(points, solid(bg, alpha));
  }
}

function wreath(p: Pen, s: number): ReturnType<Pen['sprite']> {
  const span = s * 1.9;
  const c = s / 2;
  return p.sprite('vagalumes-ramo', span, span, (q) => {
    const m = span / 2;
    const n = s < 40 ? 9 : 14;
    for (let i = 0; i < n; i++) {
      const a = (i / n) * TAU + hash(i, 3) * 0.2;
      const out = i % 2 === 0;
      const [x, y] = polar(m, m, a, c * (out ? 1.1 : 1.0));
      const rot = a + (out ? 0.65 : 2.3) + (hash(i, 4) - 0.5) * 0.4;
      const len = c * (out ? 0.52 : 0.34) * (0.8 + hash(i, 5) * 0.4);
      q.leaf(x, y, len, len * 0.3, rot, linear(cssAngle(Math.cos(rot), Math.sin(rot)), [[0, 0x14532d, 1], [0.55, 0x22a04b, 1], [1, 0xb5f08a, 1]]));
      q.line([[x, y], polar(x, y, rot, len * 0.8)], Math.max(len * 0.03, 0.3), solid(0xd9f99d, 0.4));
    }
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'vagalumes-placa', [[0, 0x03140c, 0.3], [0.5, 0x062516, 0.9], [1, 0x0a3320, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x0a2a2a, 1], [0.6, 0x0c3a22, 1], [1, 0x062012, 1]]));
    q.add(() => {
      q.blob(X(1.3), h * 0.2, h * 1.5, h * 0.8, 0x86efac, 0.3);
      q.blob(X(1.3), h * 0.2, h * 0.5, h * 0.5, 0xecfccb, 0.55);
      q.blob(X(2.6), h * 0.9, h * 2.6, h * 0.36, 0x4ade80, 0.22);
    });
    pines(q, X(5.2), w, h * 0.86, h * 0.62, 4, 0x0f4a2c, 0.75);
    pines(q, X(5.0), w + h * 0.3, h * 0.96, h * 0.86, 9, 0x062414, 0.95);
    ridge(q, X(5.2), w, (x) => h * (0.86 + 0.03 * Math.sin(x / (h * 0.5))), h, linear(180, [[0, 0x0b3a1e, 1], [1, 0x03140c, 1]]), 3);
    blades(q, X(5.2), w, h * 1.02, h * 0.4, 6, [0x052010, 0x2f8f4a]);
  });
  const { w, h, X, from, to } = at;
  p.add((q) => q.blob(X(2.2), h * 0.6, h * 2.2, h * 0.5, 0xbef264, 0.05 + 0.05 * wave(t * 0.8)));
  swarm(p, w / h > 6.4 ? 13 : 10, 20, t, X(2.2), h * 0.5, h * 2.3, h * 0.4, Math.max(h * 0.03, 0.7), (x) => clamp((x / w - from) / (to - from), 0, 1));
  twinkles(p, 1, (i, n) => [X(0.5 + hash(n, 7) * 2), h * (0.1 + hash(n, 8) * 0.2)], h * 0.15, 20, t, 0xd9f99d, 0.4);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x15803d, 0.5);
      q.blob(c, c, c * 1.4, c * 1.4, 0xbef264, 0.1 + 0.07 * wave(t * 1.1));
    });
    p.stampAt(wreath(p, s), c, c, 1, Math.sin(t * 0.5) * 0.05);
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle([0xbef264, 0x4ade80, 0x16a34a, 0x86efac, 0x22c55e, 0xa3e635], u + t * 0.04), 0.6);
    return;
  }
  const n = small ? 3 : 7;
  for (let i = 0; i < n; i++) {
    const a = t * (0.25 + hash(i, 31) * 0.3) * (i % 2 === 0 ? 1 : -1) + (i / n) * TAU;
    const d = c * (1.22 + 0.36 * hash(i, 32) + 0.12 * Math.sin(t * 0.9 + i * 2));
    const [x, y] = polar(c, c, a, d);
    firefly(p, x, y, Math.max(s * 0.016, 0.6), wave(t * (1.3 + hash(i, 33) * 1.5) + i * 2.1) ** 2);
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('vagalumes-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.5, h * 1.0, w * 0.9, h * 0.18, 0x4ade80, 0.25);
      q.blob(w * 0.85, h * 0.3, w * 0.4, h * 0.2, 0x86efac, 0.14);
    });
    blades(q, 0, w, h + 2, clamp(h * 0.09, 14, 44), 8, [0x03140c, 0x1d6b38]);
  }, 0.75);
  p.stamp(back, 0, 0);
  swarm(p, 16, 60, t, w * 0.5, h * 0.6, w * 0.5, h * 0.4, clamp(w * 0.006, 1, 2.4), () => 1);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(170, [[0, 0xd9f99d, 0.9], [0.4, 0x4ade80, 0.5], [0.75, 0x16a34a, 0.55], [1, 0xbef264, 0.9]]);
  const u = cardEdge(p, 'vagalumes-moldura', radius, tone, 0x22c55e, (q, k) => {
    blades(q, 0, w * 0.34, h + 1, 30 * k, 12, [0x052010, 0x3fae5a]);
    blades(q, w * 0.66, w, h + 1, 34 * k, 13, [0x052010, 0x3fae5a]);
  });
  edgeSweep(p, t, 0.05, 0xd9f99d, u);
  swarm(p, 3, 80, t, w * 0.14, h - 34 * u, w * 0.12, 26 * u, 1.5 * u, () => 1);
  swarm(p, 3, 90, t, w * 0.86, h - 38 * u, w * 0.12, 30 * u, 1.5 * u, () => 1);
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  bloom(p, w * 0.5, h * 0.6, Math.max(w, h) * 0.7, k, 0x65a30d, 0.3);
  p.layer({ alpha: Math.sin(Math.min(k, 1) * PI) ** 0.6 }, () => swarm(p, 40, 83, 4 + k * 7, w * 0.5, h * 0.5, w * 0.52, h * 0.5, 3.2 * u, () => 1));
  edgeFlash(p, r, k, 0xbef264);
}
