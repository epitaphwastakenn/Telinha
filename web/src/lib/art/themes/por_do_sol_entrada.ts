import { Pen, PI, TAU, clamp, cssAngle, hash, linear, mix, polar, radial, solid, type Sprite, type Stop } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.6;

const gold = 0xfde68a;
const amber = 0xfb923c;
const rose = 0xf472b6;
const cream = 0xfff3b0;
const patchWide = 240;
const patchTall = 90;
const horizonAt = 0.56;
const day: [number, number][] = [[0, 0x2a0a4a], [0.24, 0x8f1a55], [0.42, 0xe2562a], [0.546, 0xfbbf24], [0.66, 0xf59e3b], [1, 0x8f1a55]];
const dark: [number, number][] = [[0, 0x08041a], [0.24, 0x1f0a3d], [0.42, 0x6d1b5e], [0.546, 0xe2562a], [0.66, 0x8f1a55], [1, 0x2a0a4a]];
const tones = [[0x4a1260, 0x2a0a4a, 0x5a1a55, 0x3b0f4f], [0xff9a5a, 0xffb86b, 0xff7a45, 0xffc27a], [0xf43f5e, 0xe11d74, 0xff5a6e, 0xc2185b]];

interface Arts {
  shade: (Sprite | undefined)[];
  fire: (Sprite | undefined)[];
  blaze: (Sprite | undefined)[];
  corner: Sprite | undefined;
}

interface Flight {
  p: Pen;
  s: number;
  w: number;
  h: number;
  u: number;
  m: number;
  sx: number;
  sy: number;
  sink: number;
  dusk: number;
  shine: number;
  horizon: number;
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function patchArt(p: Pen, variant: number, tone: number): Sprite | undefined {
  return p.sheet(`por-do-sol-manto-${variant}-${tone}`, patchWide, patchTall, (q) => {
    const salt = 21 + variant * 9;
    for (let i = 0; i < (tone ? 44 : 64); i++) {
      const a = hash(i, salt) * TAU;
      const far = Math.sqrt(hash(i, salt + 1));
      const r = patchTall * (0.07 + 0.13 * hash(i, salt + 2)) * (1.15 - 0.5 * far);
      const y = tone ? 0.6 + 0.24 * far * Math.sin(a) : 0.5 + 0.3 * far * Math.sin(a);
      q.blob(patchWide * (0.5 + 0.4 * far * Math.cos(a)), patchTall * y, r * (1.6 + 1.6 * hash(i, salt + 3)), r * (tone ? 0.8 : 1), tones[tone][i % 4], tone ? 0.45 + 0.35 * hash(i, salt + 4) : 0.7 + 0.25 * hash(i, salt + 4));
    }
  });
}

function raysArt(p: Pen, key: string, size: number, count: number, salt: number): Sprite | undefined {
  return p.sheet(key, size * 2, size * 2, (q) => q.add(() => {
    for (let i = 0; i < count; i++) {
      const a = (i / count) * TAU + hash(i, salt) * 0.2;
      const reach = size * (0.5 + 0.5 * hash(i, salt + 1));
      const half = 0.03 + hash(i, salt + 2) * 0.07;
      q.poly([polar(size, size, a - half * 0.2, size * 0.06), polar(size, size, a + half * 0.2, size * 0.06), polar(size, size, a + half, reach), polar(size, size, a - half, reach)], linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, 0xfff7d6, 0.5], [0.35, 0xfdba74, 0.28], [1, rose, 0]]));
    }
  }));
}

function sky(f: Flight) {
  const { p, s, w, h, u, dusk } = f;
  p.rect(-w * 0.15, -h * 0.15, w * 1.3, h * 1.3, 0, linear(180, day.map(([at, tone], i): Stop => [at, mix(tone, dark[i][1], dusk), 0.97])));
  if (!(dusk > 0.02)) return;
  p.add((q) => {
    for (let i = 0; i < 46; i++) {
      const [x, y] = [w * (-0.1 + 1.2 * hash(i, 201)), h * (-0.1 + 0.5 * hash(i, 202) ** 1.4)];
      const a = dusk * (0.3 + 0.7 * hash(i, 203)) * (0.6 + 0.4 * Math.sin(s * (3 + hash(i, 204) * 5) + i));
      q.glow(x, y, u * 2.4, 0xfbcfe8, a * 0.5);
      q.circle(x, y, u * (0.45 + 0.5 * hash(i, 205) ** 3), solid(0xffffff, a));
    }
  });
}

function sun(f: Flight) {
  const { p, s, w, u, m, sx, sy, sink, dusk, shine } = f;
  const big = 13 * u * (1 + 0.35 * sink);
  p.add((q) => {
    q.blob(sx, sy, m * 0.9, m * 0.9, rose, 0.26 * (1 - 0.3 * dusk));
    q.blob(sx, sy, m * 0.55, m * 0.55, amber, 0.45 * (0.4 + 0.6 * shine));
    q.blob(sx, sy, m * 0.26, m * 0.26, gold, 0.6 * shine);
    q.blob(sx, sy, m * 0.1, m * 0.1, 0xffffff, 0.7 * shine);
    q.blob(sx, sy, w * 0.6, 3.4 * u, cream, 0.4 * shine);
    q.blob(sx, sy, w * 0.34, 7 * u, gold, 0.3 * shine);
    for (let i = 0; i < 14; i++) {
      const a = hash(i, 301) * TAU + s * 0.12 * (i % 2 ? 1 : -1);
      const long = m * (0.55 + 0.8 * hash(i, 302));
      const flick = 0.3 + 0.7 * (0.5 + 0.5 * Math.sin(s * (2.2 + hash(i, 303) * 3) + i * 2.4)) ** 2;
      q.blob(sx + Math.cos(a) * long * 0.5, sy + Math.sin(a) * long * 0.5, long * 0.5, (9 + 16 * hash(i, 304)) * u, 0xffe2a6, 0.13 * flick * shine, a);
    }
  });
  p.add((z) => z.placed(sx, sy, 1, 0, (q) => q.fill((shape) => shape.circle(0, 0, big * 1.25), radial(0.5, 0.5, 1, [[0, 0xffffff, 1], [0.55, mix(0xffffff, 0xffe9b0, dusk), 1], [0.78, mix(cream, 0xffb070, dusk), 0.85], [1, mix(gold, 0xff7a59, dusk), 0]])), 1 - 0.16 * sink));
}

function deck(f: Flight, arts: Arts, above: boolean, warm: number, hot: number) {
  const { p, s, w, h, m, sx, sy, dusk, horizon } = f;
  const rows = above ? 8 : 6;
  const order: [number, number][] = [];
  for (let k = 0; k < rows; k++) order.push([((k + s * 0.8) % rows) / rows, k + Math.floor((k + s * 0.8) / rows) * rows]);
  order.sort((a, b) => a[0] - b[0]);
  for (const [d, row] of order) {
    const y0 = above ? horizon - (horizon + h * 0.3) * d * d : horizon + (h - horizon + h * 0.3) * d * d;
    const base = ((0.5 + 2.6 * d ** 1.5) * w) / 320;
    const shown = span(d, above ? 0.16 : 0.04, above ? 0.5 : 0.2) * (1 - span(d, 0.88, 1));
    if (!(shown > 0.01)) continue;
    for (let j = 0; j < 5; j++) {
      const seed = (above ? 0 : 5000) + row * 5 + j;
      if (above && hash(seed, 600) < 0.22) continue;
      const x = w / 2 + ((j + 0.5) / 5 - 0.5 + (hash(seed, 601) - 0.5) * 0.3) * w * (1 + 2.4 * d);
      const y = y0 + (hash(seed, 603) - 0.5) * h * 0.1 * d;
      const size = base * (0.7 + 0.7 * hash(seed, 604));
      const tilt = 0.3 * Math.atan2(x - w / 2, Math.abs(horizon - y) + h * 0.2) * (above ? 1 : -1);
      const alpha = shown * (above ? span(Math.hypot((x - sx) * 0.6, y - sy), m * 0.07, m * 0.2) : 1);
      if (!(alpha > 0.01)) continue;
      const pick = seed % 2;
      p.placed(x, y, size * (hash(seed, 602) > 0.5 ? -1 : 1), tilt, (z) => {
        z.stamp(arts.shade[pick], -patchWide / 2, -patchTall / 2, alpha * (0.7 + 0.2 * dusk));
        z.stamp(arts.fire[pick], -patchWide / 2, -patchTall / 2, alpha * warm * (1 - 0.4 * d));
        z.stamp(arts.blaze[pick], -patchWide / 2, -patchTall / 2, alpha * hot * (1 - 0.25 * d));
      }, size * (0.34 + 0.4 * d) * (above ? 1 : -1));
    }
  }
}

function cirrus(f: Flight) {
  const { p, s, w, u, m, dusk, horizon } = f;
  p.add((q) => {
    for (let i = 0; i < 14; i++) {
      const a = -PI * (0.06 + 0.88 * hash(i, 801));
      const turn = (hash(i, 802) + s * 0.5) % 1;
      const far = m * (0.22 + 0.95 * turn * turn);
      q.blob(w / 2 + Math.cos(a) * far, horizon + Math.sin(a) * far * 0.9, m * (0.07 + 0.22 * turn), (5 + 12 * turn) * u, mix(0xffc27a, 0xff5a6e, dusk), 0.2 * Math.sin(turn * PI) * (1 - 0.5 * span(s, 2.6, 3)), a);
    }
  });
}

function wisps(f: Flight, arts: Arts) {
  const { p, s, w, h } = f;
  for (let i = 0; i < 5; i++) {
    const q = 0.35 + 0.1 * i + s * 1.25;
    if (q > 1) continue;
    const turn = (i % 2 ? 0 : PI) + (hash(i, 403) - 0.5) * 1.6;
    const far = w * (0.1 + 1.3 * q * q);
    const scale = ((1.2 + 5 * q * q) * w) / 320;
    p.placed(w / 2 + Math.cos(turn) * far, h * 0.5 + Math.sin(turn) * far * 0.6, scale, 0, (z) => {
      z.stamp(arts.shade[i % 2], -patchWide / 2, -patchTall / 2, 0.55 * (1 - q) ** 0.7);
      z.stamp(arts.fire[i % 2], -patchWide / 2, -patchTall / 2, 0.5 * (1 - q) ** 0.7);
    }, scale * 0.8);
  }
}

function flock(f: Flight) {
  const { p, s, w, h, u, dusk, horizon } = f;
  const pass = span(s, 0.5, 2.5);
  if (!(pass > 0 && pass < 1)) return;
  const show = Math.min(pass * 8, 1) * Math.min((1 - pass) * 8, 1) * (1 - 0.4 * dusk);
  for (let i = 0; i < 9; i++) {
    const row = Math.ceil(i / 2);
    const x = w * (-0.15 + 1.3 * pass) - row * 11 * u;
    const y = horizon - h * (0.1 + 0.16 * pass) + (i % 2 ? 1 : -1) * row * 5 * u + Math.sin(s * 3 + i) * 1.5 * u;
    const size = (4.2 - row * 0.3) * u;
    const flap = Math.sin(s * 13 + i * 1.9) * size * 0.75;
    p.line([[x - size, y - flap], [x - size * 0.35, y - flap * 0.25], [x, y], [x + size * 0.35, y - flap * 0.25], [x + size, y - flap]], Math.max(1.1 * u, 0.7), solid(0x2a0a3a, 0.85 * show));
  }
}

function flare(f: Flight) {
  const { p, w, h, u, sx, sy, shine } = f;
  if (!(shine > 0.02)) return;
  p.add((q) => {
    for (const [k, size, tone, a] of [[0.35, 10, 0x7dd3fc, 0.14], [0.62, 22, amber, 0.1], [1.35, 30, rose, 0.09], [1.7, 14, 0x86efac, 0.1]]) {
      q.glow(sx + (w * 0.44 - sx) * 2 * k, sy + (h * 0.66 - sy) * 2 * k, size * u, tone, a * shine);
    }
  });
}

function ember(f: Flight, arts: Arts, r: number) {
  const { p, s, w, h, u, sx, horizon } = f;
  const green = Math.exp(-(((s - 2.6) / 0.07) ** 2));
  const ride = smooth(span(s, 2.8, 3.26));
  const [toX, toY] = [w - 3 * u, h - 3 * u];
  const burst = span(s, 3.2, 3.6);
  const flashed = Math.min(burst * 7, 1) * (1 - burst) ** 1.4;
  p.blob(sx, horizon - 2 * u, 26 * u, 6 * u, 0x10b981, 0.95 * green);
  p.blob(sx, horizon - 2 * u, 13 * u, 3.4 * u, 0x6ee7b7, green);
  p.add((q) => {
    q.glow(sx, horizon - 2 * u, 5 * u, 0xd9ffe6, green);
    if (s > 2.74 && s < 3.3) {
      const live = Math.min((s - 2.74) / 0.08, 1) * (1 - span(s, 3.22, 3.3));
      for (let n = 0; n < 7; n++) {
        const at = clamp(ride - n * 0.035, 0, 1);
        const [x, y] = [sx + (toX - sx) * at, horizon + (toY - horizon) * at ** 1.6];
        q.glow(x, y, (14 - n * 1.4) * u, amber, 0.7 * live * (1 - n / 7));
        if (!n) q.glow(x, y, 5 * u, 0xffffff, live);
      }
    }
    q.stampAt(arts.corner, toX, toY, 1 + 0.5 * flashed, s * 0.6, flashed);
    q.blob(w, h, 80 * u, 80 * u, amber, 0.55 * flashed);
    q.blob(toX, toY, 22 * u, 22 * u, cream, 0.9 * flashed);
    for (let i = 0; i < 34; i++) {
      const age = (s - 2.85 - 0.4 * hash(i, 701)) / (0.32 + 0.2 * hash(i, 702));
      if (!(age > 0 && age < 1)) continue;
      const x = w * hash(i, 703) + Math.sin(age * 5 + i) * 6 * u;
      const y = h * (1.02 - (0.25 + 0.6 * hash(i, 704)) * age);
      const a = Math.sin(age * PI) * (0.5 + 0.5 * Math.sin(age * 18 + i) ** 2);
      q.glow(x, y, (2.5 + 3 * hash(i, 705)) * u, i % 2 ? gold : 0xf9a8d4, a * 0.7);
      q.glow(x, y, 1.2 * u, 0xffffff, a * 0.8);
    }
  });
  edgeFlash(p, r, span(s, 3.18, 3.6), 0xfdba74, 0.95);
  edgeFlash(p, r, span(s, 3.26, 3.6), rose, 0.5);
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const m = Math.max(w, h);
  const sink = smooth(span(s, 1.1, 2.55));
  const dusk = smooth(span(s, 1.5, 2.8));
  const world = span(s, 0, 0.2) * (1 - smooth(span(s, 2.85, 3.32)));
  const horizon = h * horizonAt;
  const arts: Arts = { shade: [0, 1].map((variant) => patchArt(p, variant, 0)), fire: [0, 1].map((variant) => patchArt(p, variant, 1)), blaze: [0, 1].map((variant) => patchArt(p, variant, 2)), corner: raysArt(p, 'por-do-sol-brasa', 46 * u, 16, 5) };
  const f: Flight = { p, s, w, h, u, m, sx: w * 0.5, sy: horizon - h * 0.15 + (h * 0.15 + 16 * u) * sink ** 1.3, sink, dusk, shine: 1 - span(s, 2.3, 2.55), horizon };
  const warm = 1 - smooth(span(s, 1.4, 2.5));
  const hot = smooth(span(s, 1.2, 2.4)) * (1 - 0.8 * smooth(span(s, 2.7, 3.2)));
  if (world > 0.004) {
    p.layer({ alpha: world }, () => p.placed(w / 2, h / 2, 1.12, 0.05 * Math.sin(s * 1.5 + 0.6) * (1 - dusk), (q) => q.translated(-w / 2, -h / 2, () => {
      sky(f);
      sun(f);
      q.rect(-w * 0.15, horizon, w * 1.3, h * 0.6, 0, linear(180, [[0, mix(0xd9567a, 0x4a1260, dusk), 0.97], [0.5, mix(0x8f1a55, 0x2a0a4a, dusk), 0.97], [1, 0x2a0a4a, 0.97]]));
      q.add(() => {
        q.blob(w / 2, horizon, w * 0.8, 15 * u, mix(gold, amber, dusk), 0.75 * (1 - 0.5 * dusk));
        q.blob(w / 2, horizon + h * 0.13, w * 0.2, h * 0.2, gold, 0.3 * f.shine);
      });
      deck(f, arts, false, warm, hot);
      cirrus(f);
      deck(f, arts, true, warm, hot);
      flock(f);
      wisps(f, arts);
      flare(f);
    })));
    p.add((q) => q.blob(w / 2, h / 2, m, m, 0xfff3d6, 0.55 * (1 - span(s, 0, 0.4))));
  }
  ember(f, arts, r);
}
