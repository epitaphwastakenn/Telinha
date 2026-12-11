import { Pen, bezier, clamp, cssAngle, cycle, hash, linear, polar, radial, solid, wave, PI, TAU, type Pt } from '../pen';
import { bucket, cardEdge, each, edgeSweep, glowRing, plate, shade, twinkles } from '../kit';
import { bloom, burst, cardUnit, edgeFlash } from '../kit';

const petalTone = radial(0.5, 0.5, 1, [[0, 0x5c0a18, 1], [0.6, 0xb5152f, 1], [0.88, 0xe8334d, 1], [1, 0xff8a98, 1]]);

function rose(p: Pen, x: number, y: number, size: number, rot = 0, alpha = 1): void {
  if (!(size > 0.6)) return;
  const base = bucket(size);
  const span = base * 2.7;
  const art = p.sprite('rosas-rosa', span, span, (q) => {
    const m = span / 2;
    q.add(() => q.glow(m, m, base * 1.2, 0xe11d48, 0.45));
    for (const [a, len] of [[2.5, 1.2], [0.5, 1.15], [-1.4, 1.05]]) {
      const [lx, ly] = polar(m, m, a, base * 0.5);
      q.leaf(lx, ly, base * len * 0.7, base * 0.26, a, linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, 0x052e1a, 1], [0.6, 0x14532d, 1], [1, 0x3f9b5c, 1]]));
      q.line([[lx, ly], polar(lx, ly, a, base * len * 0.6)], Math.max(base * 0.02, 0.3), solid(0x86efac, 0.35));
    }
    const rings: [number, number, number, number][] = [[6, 0.6, 0.46, 0], [5, 0.4, 0.38, 0.5], [4, 0.23, 0.29, 0.2], [3, 0.1, 0.2, 0.9]];
    for (const [n, dist, r, turn] of rings) {
      for (let i = 0; i < n; i++) {
        const a = (i / n) * TAU + turn;
        const [px, py] = polar(m, m, a, base * dist);
        q.fill((s) => s.ellipse(px, py, base * r, base * r * 0.86, a), petalTone);
      }
    }
    q.circle(m, m, base * 0.13, radial(0.4, 0.4, 1.1, [[0, 0x7f0d20, 1], [1, 0x3d0610, 1]]));
    q.add(() => {
      q.arc(m, m, base * 0.1, 3.4, 5.6, Math.max(base * 0.03, 0.3), solid(0xff8a98, 0.8));
      q.blob(m - base * 0.3, m - base * 0.34, base * 0.4, base * 0.26, 0xffc2ca, 0.3, -0.6);
    });
  });
  p.stampAt(art, x, y, size / base, rot, alpha);
}

function vine(p: Pen, points: Pt[], width: number, salt: number): void {
  p.add((q) => q.taper(points, width * 3, width * 2, solid(0x14532d, 0.2)));
  p.taper(points, width, width * 0.5, linear(120, [[0, 0x0b2a16, 1], [0.5, 0x1f6b3a, 1], [1, 0x0b2a16, 1]]));
  for (let i = 2; i < points.length - 2; i += 3) {
    const [a, b] = [points[i], points[i + 1]];
    const side = (i + salt) % 2 === 0 ? 1 : -1;
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const len = Math.hypot(dx, dy) || 1;
    p.taper([a, [a[0] - (dy / len) * width * 2.2 * side + (dx / len) * width, a[1] + (dx / len) * width * 2.2 * side + (dy / len) * width]], width * 0.8, 0, solid(0x2f8f4f, 1));
  }
}

function petals(p: Pen, count: number, salt: number, t: number, w: number, h: number, size: number, alpha: number, fade: (x: number) => number = () => 1): void {
  each(count, salt, t, 0.09, (life, i, seed) => {
    const x = w * (hash(seed, 1) * 1.1) - life * w * 0.1 + Math.sin(life * 6 + i) * size * 2;
    const y = -size + life * (h + size * 2);
    const rot = life * (3 + hash(seed, 3) * 4) * (i % 2 === 0 ? 1 : -1) + i;
    const k = alpha * Math.min(life * 6, 1) * Math.min((1 - life) * 5, 1) * fade(x);
    const len = size * (0.7 + hash(seed, 2) * 0.6);
    p.leaf(x, y, len, len * (0.28 + 0.14 * Math.abs(Math.sin(life * 9 + i))), rot, linear(cssAngle(Math.cos(rot), Math.sin(rot)), [[0, 0x8f1026, k], [0.6, 0xe8334d, k], [1, 0xffa3ae, k]]));
  });
}

function embers(p: Pen, count: number, salt: number, t: number, w: number, h: number, size: number, alpha: number, fade: (x: number) => number = () => 1): void {
  each(count, salt, t, 0.06, (life, i, seed) => {
    const x = w * hash(seed, 1) + Math.sin(life * 5 + i) * size * 4;
    const y = h * (1.05 - life * 1.1);
    const k = Math.sin(life * PI) * alpha * (0.4 + 0.6 * wave(t * (2 + hash(seed, 2) * 3) + i)) * fade(x);
    p.add((q) => q.glow(x, y, size * 3, 0xfb7185, k * 0.7));
    p.circle(x, y, size * (0.5 + hash(seed, 3) * 0.5), solid(0xffe4e6, k));
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'rosas-placa', [[0, 0x0c0406, 0.3], [0.5, 0x1a060b, 0.9], [1, 0x2a0710, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(100, [[0, 0x12060a, 1], [0.55, 0x34091a, 1], [1, 0x7a1228, 1]]));
    q.add(() => {
      q.blob(X(1.0), h * 0.5, h * 1.8, h * 1.1, 0xe11d48, 0.3);
      q.blob(X(3.5), h * 1.0, h * 2, h * 0.5, 0x9f1239, 0.3);
    });
    vine(q, bezier([X(5.0), h * 0.86], [X(3.9), h * 0.3], [X(2.9), h * 1.1], [X(1.9), h * 0.56], 30), Math.max(h * 0.045, 0.8), 0);
    vine(q, bezier([X(2.2), h * 0.9], [X(1.5), h * 1.05], [X(0.7), h * 0.1], [X(-0.1), h * 0.4], 24), Math.max(h * 0.045, 0.8), 1);
    rose(q, X(3.25), h * 0.66, h * 0.19, 0.4);
    rose(q, X(2.2), h * 0.62, h * 0.27, 1.2);
    rose(q, X(0.3), h * 0.3, h * 0.24, 2.2);
    rose(q, X(1.15), h * 0.52, h * 0.42, 0.2);
  });
  const { w, h, X } = at;
  const fade = shade(at);
  p.add((q) => q.blob(X(1.15), h * 0.52, h * 0.9, h * 0.8, 0xff5a70, (0.06 + 0.1 * wave(t * 0.9)) * fade(X(1.15))));
  embers(p, 6, 20, t, w, h, Math.max(h * 0.02, 0.6), 0.8, fade);
  petals(p, w / h >= 6.4 ? 6 : 4, 30, t, w, h, h * 0.2, 1, fade);
  twinkles(p, 3, (i, n) => [X(0.3 + hash(i * 5 + n, 7) * 3.2), h * (0.14 + hash(i * 5 + n, 8) * 0.7)], h * 0.17, 40, t, 0xffe4e6, 0.5);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x7f1d1d, 0.55);
      q.blob(c, c, c * 1.4, c * 1.4, 0xe11d48, 0.12 + 0.08 * wave(t * 0.9));
    });
    const span = s * 1.9;
    const brier = p.sprite('rosas-ramo', span, span, (q) => {
      const m = span / 2;
      const rr = c + w * 1.5;
      for (const [from, to, salt] of [[0.5, 2.5, 0], [3.5, 5.6, 1]]) {
        const points: Pt[] = [];
        for (let i = 0; i <= 26; i++) points.push(polar(m, m, from + ((to - from) * i) / 26, rr + Math.sin(i * 0.9 + salt) * w * 0.55));
        vine(q, points, Math.max(s * 0.02, 0.8), salt);
      }
    });
    p.stampAt(brier, c, c);
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle([0xff8a98, 0xe11d48, 0x7f1d1d, 0xbe123c, 0xfb7185, 0x9f1239], u + t * 0.04), 0.75);
    return;
  }
  const sway = Math.sin(t * 0.8) * 0.05;
  const [ax, ay] = polar(c, c, 0.9, c * 1.14);
  const [bx, by] = polar(c, c, 0.35, c * 1.2);
  const [dx, dy] = polar(c, c, 1.5, c * 1.18);
  if (!small) {
    rose(p, bx, by, s * 0.13, 1 + sway);
    rose(p, dx, dy, s * 0.11, 2.4 - sway);
  }
  rose(p, ax, ay, s * (small ? 0.26 : 0.21), 0.3 + sway);
  const [ex, ey] = polar(c, c, -2.3, c * 1.16);
  rose(p, ex, ey, s * (small ? 0.18 : 0.14), 1.6 - sway);
  p.translated(-s * 0.4, -s * 0.4, (q) => petals(q, small ? 2 : 4, 40, t, s * 1.8, s * 1.8, s * (small ? 0.12 : 0.085), 1));
  twinkles(p, small ? 1 : 2, (i, n) => polar(c, c, hash(i * 3 + n, 5) * TAU, c * (1.3 + hash(n + i, 6) * 0.4)), s * (small ? 0.16 : 0.1), 50, t, 0xffe4e6, 0.5);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('rosas-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.88, h * 0.3, w * 0.5, h * 0.22, 0xbe123c, 0.24);
      q.blob(w * 0.1, h * 0.98, w * 0.6, h * 0.2, 0x9f1239, 0.3);
    });
    q.layer({ alpha: 0.35 }, () => {
      vine(q, bezier([-4, h * 0.6], [w * 0.2, h * 0.5], [w * 0.1, h * 0.86], [w * 0.4, h * 1.02], 30), clamp(w * 0.008, 1.2, 3), 0);
      vine(q, bezier([w + 4, h * 0.42], [w * 0.8, h * 0.5], [w * 0.95, h * 0.8], [w * 0.7, h * 1.02], 30), clamp(w * 0.008, 1.2, 3), 1);
    });
  }, 0.75);
  p.stamp(back, 0, 0);
  embers(p, 8, 60, t, w, h, clamp(w * 0.004, 0.8, 1.6), 0.6);
  petals(p, 7, 70, t * 0.7, w, h, clamp(w * 0.04, 7, 16), 0.65);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(160, [[0, 0xffc2ca, 0.95], [0.4, 0xe11d48, 0.6], [0.75, 0x7f1d1d, 0.65], [1, 0xfb7185, 0.95]]);
  const u = cardEdge(p, 'rosas-moldura', radius, tone, 0xe11d48, (q, k) => {
    vine(q, bezier([5 * k, h - 74 * k], [22 * k, h - 40 * k], [-2 * k, h - 22 * k], [20 * k, h - 8 * k], 20), 2 * k, 0);
    vine(q, bezier([14 * k, h - 9 * k], [44 * k, h - 20 * k], [60 * k, h + 2 * k], [88 * k, h - 7 * k], 20), 2 * k, 1);
    vine(q, bezier([w - 6 * k, 70 * k], [w - 20 * k, 40 * k], [w + 2 * k, 24 * k], [w - 18 * k, 9 * k], 20), 2 * k, 0);
    rose(q, 46 * k, h - 13 * k, 9 * k, 1.3);
    rose(q, 11 * k, h - 44 * k, 8 * k, 2.1);
    rose(q, 19 * k, h - 17 * k, 15 * k, 0.3);
    rose(q, w - 16 * k, 15 * k, 12 * k, 0.9);
  });
  edgeSweep(p, t, 0.05, 0xffc2ca, u);
  twinkles(p, 2, (i, n) => (i === 0 ? [(8 + hash(n, 3) * 40) * u, h - (8 + hash(n, 4) * 40) * u] : [w - (8 + hash(n, 3) * 26) * u, (8 + hash(n, 4) * 26) * u]), 9 * u, 80, t, 0xffe4e6, 0.5);
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  bloom(p, w * 0.5, h * 0.4, Math.max(w, h) * 0.75, k, 0xbe123c, 0.35);
  burst(k, () => petals(p, 48, 111, 0, w, h, 13 * u, 1), 0.35);
  edgeFlash(p, r, k, 0xff7d8c);
}
