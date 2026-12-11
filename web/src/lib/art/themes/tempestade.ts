import { Pen, clamp, cycle, hash, linear, mix, polar, solid, wave, PI, TAU, type Pt } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, perimeter, plate, shade, spark, zigzag } from '../kit';
import { burst, cardUnit, edgeFlash } from '../kit';

function strike(t: number, rate: number, phase: number): [number, number] {
  const cyc = t * rate + phase;
  const n = Math.floor(cyc);
  const life = (cyc - n) / 0.2;
  return [life >= 1 ? 0 : (1 - life) ** 1.5 * (0.55 + 0.45 * wave(life * 9)), n];
}

function bolt(p: Pen, from: Pt, to: Pt, salt: number, width: number, alpha: number): void {
  if (!(alpha > 0.02)) return;
  const main = zigzag(from, to, 9, salt, 0.17);
  spark(p, main, width, 0x60a5fa, alpha);
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const side = hash(salt, 9) < 0.5 ? -1 : 1;
  const tip: Pt = [main[4][0] + dx * 0.3 - dy * 0.26 * side, main[4][1] + dy * 0.3 + dx * 0.26 * side];
  spark(p, zigzag(main[4], tip, 5, salt + 5, 0.22), width * 0.55, 0x818cf8, alpha * 0.8);
  p.add((q) => {
    for (const k of [2, 5, 8]) q.glow(main[k][0], main[k][1], width * 9, 0x818cf8, alpha * 0.35);
  });
}

function storm(p: Pen, x: number, y: number, w: number, h: number, count: number, salt: number): void {
  for (let i = 0; i < count; i++) {
    const size = h * (0.3 + hash(i, salt + 2) * 0.5);
    p.blob(x + w * hash(i, salt), y + h * hash(i, salt + 1) * 0.7, size * (1.2 + hash(i, salt + 3)), size, mix(0x0b1020, 0x3d4a70, hash(i, salt + 4)), 0.65 + hash(i, salt + 5) * 0.35);
  }
  p.add((q) => {
    for (let i = 0; i < count / 2; i++) {
      const size = h * (0.16 + hash(i, salt + 7) * 0.24);
      q.blob(x + w * hash(i, salt + 6), y + h * (0.1 + hash(i, salt + 8) * 0.5), size * 1.7, size * 0.5, 0xa5b4fc, 0.22 + hash(i, salt + 9) * 0.26);
    }
  });
}

function rain(p: Pen, count: number, salt: number, t: number, w: number, h: number, len: number, alpha: number, fade: (x: number) => number = () => 1): void {
  each(count, salt, t, 0.85, (life, i, seed) => {
    const x = w * (hash(seed, 1) * 1.15) - life * len * 1.4;
    const y = -len + life * (h + len * 2);
    p.line([[x, y], [x - len * 0.28, y + len]], Math.max(len * 0.055, 0.5), solid(0xbfdbfe, alpha * (0.3 + hash(seed, 2) * 0.6) * fade(x)));
  });
}

function arcs(p: Pen, count: number, salt: number, t: number, cx: number, cy: number, r: number, jitter: number, width: number): void {
  const tick = Math.floor(t * 14);
  each(count, salt, t, 0.55, (life, i, seed) => {
    const a0 = hash(seed, 1) * TAU + life * 0.5;
    const span = 0.5 + hash(seed, 2) * 0.6;
    const points: Pt[] = [];
    for (let k = 0; k <= 7; k++) points.push(polar(cx, cy, a0 + (span * k) / 7, r + (k === 0 || k === 7 ? 0 : (hash(k + tick * 7, seed) - 0.5) * jitter)));
    spark(p, points, width, 0x60a5fa, Math.sin(life * PI) ** 0.5 * (0.5 + 0.5 * hash(tick, seed)));
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'tempestade-placa', [[0, 0x0a0f1f, 0.3], [0.5, 0x121a33, 0.9], [1, 0x1b2547, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x0f172a, 1], [0.55, 0x243266, 1], [1, 0x5563c4, 1]]));
    q.add(() => {
      q.blob(X(2), h * 1.05, h * 3, h * 0.55, 0x818cf8, 0.45);
      q.blob(X(0.8), h * 0.9, h * 1.2, h * 0.5, 0x38bdf8, 0.25);
    });
    storm(q, X(5.2), -h * 0.3, h * 5.4, h * 0.85, 26, 3);
  });
  const { w, h, X } = at;
  const fade = shade(at);
  rain(p, 16, 20, t, w, h, h * 0.3, 0.8, fade);
  const [k, n] = strike(t, 0.42, 0.012);
  const x = X(0.6 + hash(n, 3) * 1.3);
  const lit = k * fade(x);
  p.add((q) => {
    q.blob(x, h * 0.2, h * 1.6, h * 0.6, 0xa5b4fc, lit * 0.6);
    q.rect(0, 0, w, h, 0, linear(90, [[0, 0xc7d2fe, 0], [at.to, 0xc7d2fe, lit * 0.1], [1, 0xc7d2fe, lit * 0.12]]));
  });
  bolt(p, [x, h * 0.2], [x - h * (0.2 + hash(n, 4) * 0.5), h * 1.05], n * 13 + 1, Math.max(h * 0.035, 0.8), lit);
  const [k2, n2] = strike(t, 0.21, 0.74);
  const x2 = X(1.2 + hash(n2, 5) * 2.4);
  p.add((q) => q.blob(x2, h * 0.15, h * 1.1, h * 0.45, 0x818cf8, k2 * fade(x2) * 0.5));
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  const [k, n] = strike(t, 0.3, 0.3);
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x312e81, 0.55);
      q.blob(c, c, c * 1.5, c * 1.5, 0x93c5fd, 0.08 + 0.3 * k);
    });
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle([0xc7d2fe, 0x818cf8, 0x38bdf8, 0x6366f1, 0xa5b4fc, 0x60a5fa], u + t * 0.06));
    return;
  }
  arcs(p, small ? 2 : 4, 30, t, c, c, c + w * 0.5, w * 2.2, Math.max(w * 0.2, 0.6));
  const span = s * 0.78;
  const puff = p.sprite('tempestade-nuvem', span, span * 0.6, (q) => storm(q, span * 0.16, span * 0.1, span * 0.68, span * 0.36, 14, 11));
  const [cx, cy] = polar(c, c, -2.3, c * 1.42);
  p.stampAt(puff, cx + Math.sin(t * 0.4) * s * 0.012, cy, small ? 1.05 : 0.95);
  p.add((q) => q.blob(cx, cy, s * 0.3, s * 0.16, 0xa5b4fc, 0.12 + k * 0.6));
  bolt(p, [cx - s * 0.05, cy + s * 0.05], [cx - s * (0.1 + hash(n, 4) * 0.08), cy + s * 0.62], n * 7 + 3, Math.max(s * 0.016, 0.7), k);
  if (!small) p.translated(cx - s * 0.28, cy + s * 0.06, (q) => rain(q, 5, 40, t, s * 0.42, s * 0.5, s * 0.1, 0.55));
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('tempestade-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.5, h * 1.0, w * 0.9, h * 0.2, 0x6366f1, 0.22);
      q.blob(w * 0.9, h * 0.35, w * 0.4, h * 0.2, 0x818cf8, 0.12);
    });
    q.layer({ alpha: 0.75 }, () => storm(q, -w * 0.1, h * 0.26, w * 1.2, clamp(h * 0.16, 20, 90), 18, 5));
  }, 0.6);
  p.stamp(back, 0, 0);
  rain(p, 16, 60, t, w, h, clamp(h * 0.06, 8, 26), 0.4);
  const [k, n] = strike(t, 0.22, 0.52);
  const x = w * (0.15 + hash(n, 3) * 0.7);
  p.add((q) => {
    q.blob(x, h * 0.32, w * 0.4, h * 0.14, 0xa5b4fc, k * 0.45);
    q.rect(0, 0, w, h, 0, solid(0xc7d2fe, k * 0.06));
  });
  bolt(p, [x, h * 0.32], [x - w * (hash(n, 4) - 0.5) * 0.3, h * (0.62 + hash(n, 5) * 0.2)], n * 11 + 2, clamp(w * 0.006, 1, 2.2), k * 0.9);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(170, [[0, 0xe0e7ff, 0.95], [0.4, 0x818cf8, 0.55], [0.75, 0x38bdf8, 0.5], [1, 0xc7d2fe, 0.95]]);
  const u = cardEdge(p, 'tempestade-moldura', radius, tone, 0x6366f1);
  edgeSweep(p, t, 0.11, 0xc7d2fe, u);
  const tick = Math.floor(t * 14);
  each(4, 80, t, 0.5, (life, i, seed) => {
    const at = hash(seed, 1);
    const points: Pt[] = [];
    for (let k = 0; k <= 6; k++) {
      const [x, y] = perimeter(w, h, at + (k / 6) * 0.07, 2 * u);
      points.push([x + (hash(k + tick * 5, seed) - 0.5) * 4 * u, y + (hash(k + tick * 5, seed + 1) - 0.5) * 4 * u]);
    }
    spark(p, points, 0.8 * u, 0x60a5fa, Math.sin(life * PI) ** 0.5 * (0.5 + 0.5 * hash(tick, seed)));
  });
  const [k] = strike(t, 0.3, 0.3);
  p.add((q) => q.outline((s) => s.rect(1, 1, w - 2, h - 2, Math.max(radius - 1, 0)), 2.5, solid(0xc7d2fe, k * 0.6)));
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const hit = (at: number) => (k < at ? 0 : Math.max(1 - (k - at) / 0.16, 0) ** 2);
  const flash = Math.max(hit(0.06), hit(0.24) * 0.8);
  p.add((q) => q.rect(0, 0, w, h, r, solid(0xc7d2fe, flash * 0.28)));
  bolt(p, [w * 0.7, -4], [w * 0.42, h * 0.62], 91, 1.6 * u, hit(0.06));
  bolt(p, [w * 0.24, -4], [w * 0.5, h * 0.48], 92, 1.3 * u, hit(0.24));
  burst(k, () => rain(p, 92, 93, 0, w, h, 24 * u, 0.9), 0.55);
  edgeFlash(p, r, k, 0xa5b4fc);
}
