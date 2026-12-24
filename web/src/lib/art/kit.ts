import { Pen, circlePoints, clamp, cssAngle, cycle, hash, linear, mix, solid, PI, TAU, type Paint, type Pt, type Shape, type Stop } from './pen';

export function cloud(p: Pen, x: number, y: number, w: number, h: number, colors: number[], count: number, salt: number, alpha: number) {
  p.add((q) => {
    for (let i = 0; i < count; i++) {
      const size = h * (0.16 + hash(i, salt + 2) * 0.42);
      const stretch = 1 + hash(i, salt + 3) * 1.1;
      const strength = alpha * (0.35 + hash(i, salt + 4) * 0.65);
      q.blob(x + w * hash(i, salt), y + h * hash(i, salt + 1), size * stretch, size, colors[i % colors.length], strength, hash(i, salt + 5) * PI);
    }
  });
}

export function starfield(p: Pen, count: number, x: number, y: number, w: number, h: number, salt: number, alpha = 1, colors = [0xffffff, 0xdbeafe, 0xfbcfe8]) {
  for (let i = 0; i < count; i++) {
    const [sx, sy] = [x + w * hash(i, salt), y + h * hash(i, salt + 1)];
    const big = hash(i, salt + 2) ** 4;
    const size = 0.3 + big * 0.75;
    const a = (0.3 + hash(i, salt + 3) * 0.6) * alpha;
    const color = colors[i % colors.length];
    if (big > 0.45) p.add((q) => q.glow(sx, sy, size * 3.2, color, a * 0.5));
    p.circle(sx, sy, size, solid(color, a));
  }
}

export function twinkles(p: Pen, count: number, place: (i: number, n: number) => Pt, size: number, salt: number, t: number, color: number, speed = 0.42) {
  const duty = 0.6;
  for (let i = 0; i < count; i++) {
    const cyc = t * speed * (0.7 + hash(i, salt) * 0.6) + hash(i, salt + 1) * 5;
    const n = Math.floor(cyc);
    const life = (cyc - n) / duty;
    if (life >= 1) continue;
    const k = Math.sin(life * PI) ** 1.4;
    const [x, y] = place(i, n);
    p.glint(x, y, size * (0.55 + hash(i + n * 13, salt + 2) * 0.6) * k, color, k, (life - 0.4) * 0.7);
  }
}

export function meteor(p: Pen, from: Pt, dir: Pt, dist: number, len: number, width: number, k: number, color: number, alpha: number) {
  const [dx, dy] = dir;
  const [hx, hy] = [from[0] + dx * dist * k, from[1] + dy * dist * k];
  const tail = len * Math.min(k * 4, 1);
  const a = alpha * Math.max(1 - k, 0) ** 0.6 * Math.min(k * 10, 1);
  if (!(a > 0.01 && tail > 0.5)) return;
  const [nx, ny] = [-dy * width * 0.5, dx * width * 0.5];
  p.add((q) => {
    q.poly([[hx + nx, hy + ny], [hx - dx * tail, hy - dy * tail], [hx - nx, hy - ny]], linear(cssAngle(-dx, -dy), [[0, 0xffffff, a], [0.3, mix(color, 0xffffff, 0.4), a * 0.7], [1, color, 0]]));
    q.glow(hx, hy, width * 4.5, color, a * 0.8);
  });
  p.circle(hx, hy, width * 0.6, solid(0xffffff, a));
}

export function fadeLeft(p: Pen, from: number, to: number, floor = 0) {
  p.mask(linear(90, [[0, 0xffffff, floor], [from, 0xffffff, floor], [to, 0xffffff, 1], [1, 0xffffff, 1]]));
}

export function reveal(x: number, w: number, from: number, to: number): number {
  const k = Math.min(Math.max((x / w - from) / (to - from), 0), 1);
  return k * k * (3 - 2 * k);
}

const wheelIds = new WeakMap<number[], number>();
let nextWheel = 0;

function wheelId(colors: number[]): number {
  let id = wheelIds.get(colors);
  if (id === undefined) wheelIds.set(colors, (id = nextWheel++));
  return id;
}

export function glowRing(p: Pen, cx: number, cy: number, r: number, w: number, colors: number[], phase: number, hot = 0.8, turns = 1) {
  const m = r + w * 2 + 1;
  const colorAt = (u: number) => cycle(colors, u * turns);
  const key = `anel|${wheelId(colors)}|${turns}|${hot}|${w.toFixed(2)}`;
  const quality = r < 48 ? 2 : 1.5;
  const turn = (-phase / turns) * TAU;
  const halo = p.sprite(`${key}|halo`, m * 2, m * 2, (q) => q.add(() => {
    q.conicRing(m, m, r, w * 3, (u) => [colorAt(u), 0.13]);
    q.conicRing(m, m, r, w * 1.8, (u) => [colorAt(u), 0.2]);
  }), quality);
  const body = p.sprite(`${key}|corpo`, m * 2, m * 2, (q) => q.conicRing(m, m, r, w, (u) => [colorAt(u), 1]), quality);
  const gloss = p.sprite(`${key}|brilho`, m * 2, m * 2, (q) => {
    q.line(circlePoints(m, m, r, 56), w, linear(135, [[0, 0xffffff, 0.5], [0.45, 0xffffff, 0], [0.62, 0x000000, 0], [1, 0x000000, 0.2]]));
    q.conicRing(m, m, r + w * 0.1, Math.max(w * 0.26, 0.5), (u) => [mix(colorAt(u), 0xffffff, 0.85), hot * (0.35 + 0.65 * Math.abs(Math.cos(u * PI * 2 + 0.6)))]);
  }, quality);
  p.add(() => p.stampAt(halo, cx, cy, 1, turn));
  p.stampAt(body, cx, cy, 1, turn);
  p.stampAt(gloss, cx, cy);
}

export interface Plate {
  w: number;
  h: number;
  from: number;
  to: number;
  X: (u: number) => number;
}

export function plate(p: Pen, key: string, base: Stop[], draw: (q: Pen, at: Plate) => void, span: [number, number] = [4.7, 2.5], floor = 0.1): Plate {
  const [w, h] = [p.w, p.h];
  const at: Plate = { w, h, from: Math.max(1 - (span[0] * h) / w, 0.1), to: Math.max(1 - (span[1] * h) / w, 0.5), X: (u) => w - u * h };
  const back = p.sprite(key, w, h, (q) => {
    draw(q, at);
    fadeLeft(q, at.from, at.to, floor);
    q.layer({ blend: 'destination-over' }, () => q.rect(0, 0, w, h, 0, linear(90, base)));
  });
  p.stamp(back, 0, 0);
  return at;
}

let shot: [number, number] | null = null;

export function burst(k: number, draw: () => void, stagger = 0.42) {
  const before = shot;
  shot = [k, stagger];
  try {
    draw();
  } finally {
    shot = before;
  }
}

export function each(count: number, salt: number, t: number, rate: number, draw: (life: number, i: number, seed: number) => void, spread = 0.5) {
  if (shot) {
    const [k, stagger] = shot;
    for (let i = 0; i < count; i++) {
      const life = (k - hash(i, salt) * stagger) / (1 - stagger);
      if (life > 0 && life < 1) draw(life, i, i * 131 + salt * 17);
    }
    return;
  }
  for (let i = 0; i < count; i++) {
    const cyc = t * rate * (1 - spread / 2 + hash(i, salt) * spread) + hash(i, salt + 1) * 7;
    const n = Math.floor(cyc);
    draw(cyc - n, i, i * 131 + n * 17);
  }
}

export function cardEdge(p: Pen, key: string, radius: number, tone: Paint, glow: number, extra?: (q: Pen, u: number) => void): number {
  const [w, h] = [p.w, p.h];
  const u = clamp(Math.min(w, h) / 320, 0.5, 1.6);
  const edge = (s: Shape) => s.rect(1, 1, w - 2, h - 2, Math.max(radius - 1, 0));
  const art = p.sprite(key, w, h, (q) => {
    q.layer({ shadow: [glow, 1, 7] }, () => q.outline(edge, 1.6, tone));
    q.outline(edge, 1.2, tone);
    extra?.(q, u);
  });
  p.stamp(art, 0, 0);
  return u;
}

export function edgeSweep(p: Pen, t: number, speed: number, color: number, u: number) {
  const [w, h] = [p.w, p.h];
  const d = ((t * speed) % 1) * (w + h) * 2;
  const [x, y] = d < w ? [d, 1] : d < w + h ? [w - 1, d - w] : d < w * 2 + h ? [w * 2 + h - d, h - 1] : [1, (w + h) * 2 - d];
  p.add((q) => {
    q.glow(x, y, 16 * u, color, 0.7);
    q.glow(x, y, 5 * u, 0xffffff, 0.9);
  });
}

export function ridge(p: Pen, x0: number, x1: number, y: (x: number) => number, bottom: number, bg: Paint, step = 3) {
  const points: Pt[] = [];
  const n = Math.max(Math.ceil((x1 - x0) / step), 2);
  for (let i = 0; i <= n; i++) {
    const x = x0 + ((x1 - x0) * i) / n;
    points.push([x, y(x)]);
  }
  points.push([x1, bottom], [x0, bottom]);
  p.poly(points, bg);
}

export function shade(at: Plate): (x: number) => number {
  return (x) => clamp((x / at.w - at.from) / (at.to - at.from), 0, 1);
}

export function perimeter(w: number, h: number, u: number, inset = 0): Pt {
  const [iw, ih] = [w - inset * 2, h - inset * 2];
  const d = (((u % 1) + 1) % 1) * (iw + ih) * 2;
  if (d < iw) return [inset + d, inset];
  if (d < iw + ih) return [w - inset, inset + d - iw];
  if (d < iw * 2 + ih) return [w - inset - (d - iw - ih), h - inset];
  return [inset, h - inset - (d - iw * 2 - ih)];
}

export function zigzag(from: Pt, to: Pt, n: number, salt: number, sway: number): Pt[] {
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const len = Math.hypot(dx, dy) || 1;
  const points: Pt[] = [];
  for (let i = 0; i <= n; i++) {
    const off = i === 0 || i === n ? 0 : (hash(i, salt) - 0.5) * len * sway;
    points.push([from[0] + (dx * i) / n - (dy / len) * off, from[1] + (dy * i) / n + (dx / len) * off]);
  }
  return points;
}

export function spark(p: Pen, points: Pt[], width: number, color: number, alpha: number) {
  if (!(alpha > 0.02)) return;
  p.add((q) => {
    q.line(points, width * 5, solid(color, alpha * 0.2));
    q.line(points, width * 2.4, solid(mix(color, 0xffffff, 0.45), alpha * 0.5));
    q.line(points, width, solid(0xffffff, alpha));
  });
}

export function bucket(size: number): number {
  return 4 * 1.5 ** Math.ceil(Math.log(Math.max(size, 0.5) / 4) / Math.log(1.5));
}

export function cardUnit(p: Pen): number {
  return clamp(Math.min(p.w, p.h) / 320, 0.5, 1.6);
}

export function edgeFlash(p: Pen, r: number, k: number, color: number, strength = 1) {
  const a = Math.min(k * 9, 1) * Math.max(1 - k, 0) ** 1.3 * strength;
  if (!(a > 0.01)) return;
  const [w, h] = [p.w, p.h];
  p.add((q) => {
    q.frame(0, 0, w, h, r, 22, color, a * 0.1);
    q.frame(0, 0, w, h, r, 12, color, a * 0.2);
    q.frame(0, 0, w, h, r, 5, color, a * 0.5);
    q.frame(0, 0, w, h, r, 1.8, mix(color, 0xffffff, 0.75), a);
  });
}

export function sweep(p: Pen, r: number, k: number, color: number, strength = 0.5, span = 0.62) {
  const s = k / span;
  if (!(s > 0 && s < 1)) return;
  const [w, h] = [p.w, p.h];
  const e = s * s * (3 - 2 * s);
  const band = Math.max(w, h) * 0.5;
  const x = -band + (w + h * 0.5 + band * 2) * e - h * 0.25;
  const a = Math.sin(s * PI) ** 0.7 * Math.min(strength * 1.7, 1);
  p.clip((c) => c.rect(0, 0, w, h, r), (q) => q.add((z) => z.placed(x, h / 2, 1, 0.4, (y) => y.rect(-band / 2, -h, band, h * 2, 0, linear(90, [[0, color, 0], [0.5, mix(color, 0xffffff, 0.55), a], [1, color, 0]])))));
}

export function bloom(p: Pen, x: number, y: number, size: number, k: number, color: number, strength = 0.6) {
  const a = Math.min(k * 7, 1) * Math.max(1 - k, 0) ** 1.4 * strength;
  if (!(a > 0.01)) return;
  const reach = size * (0.35 + 0.65 * (1 - (1 - Math.min(k, 1)) ** 3));
  p.add((q) => {
    q.blob(x, y, reach, reach, color, a);
    q.blob(x, y, reach * 0.45, reach * 0.45, mix(color, 0xffffff, 0.6), a * 0.8);
  });
}

export function ripple(p: Pen, x: number, y: number, size: number, k: number, colors: number[], width = 1.6) {
  for (let i = 0; i < colors.length; i++) {
    const life = (k - i * 0.13) / 0.7;
    if (!(life > 0 && life < 1)) continue;
    const reach = size * (0.1 + 0.9 * (1 - (1 - life) ** 2.4));
    const a = Math.min(life * 6, 1) * (1 - life) ** 1.2;
    p.add((q) => {
      q.ring(x, y, reach + width * 7, width * 14, colors[i], a * 0.12);
      q.ring(x, y, reach + width * 3, width * 6, colors[i], a * 0.3);
      q.ring(x, y, reach + width * 0.6, width * 1.2, mix(colors[i], 0xffffff, 0.6), a * 0.8);
    });
  }
}

export function glitter(p: Pen, k: number, count: number, salt: number, size: number, colors: number[]) {
  const [w, h] = [p.w, p.h];
  burst(k, () => each(count, salt, 0, 1, (life, i, seed) => {
    const a = Math.sin(life * PI) ** 1.3;
    p.glint(w * (0.04 + hash(seed, 1) * 0.92), h * (0.04 + hash(seed, 2) * 0.92), size * (0.5 + hash(seed, 3) * 0.7) * a, colors[i % colors.length], a, (life - 0.4) * 0.8);
  }), 0.6);
}

export function span(x: number, from: number, to: number): number {
  return clamp((x - from) / (to - from), 0, 1);
}

export function curve(points: Pt[], closed: boolean, steps: number): Pt[] {
  const n = points.length;
  if (n < 3) return points.slice();
  const at = (i: number) => points[closed ? ((i % n) + n) % n : clamp(i, 0, n - 1)];
  const out: Pt[] = [];
  const count = closed ? n : n - 1;
  for (let i = 0; i < count; i++) {
    const [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
    for (let j = 0; j < steps; j++) {
      const t = j / steps;
      const [t2, t3] = [t * t, t * t * t];
      out.push([0.5 * (2 * b[0] + (c[0] - a[0]) * t + (2 * a[0] - 5 * b[0] + 4 * c[0] - d[0]) * t2 + (3 * b[0] - a[0] - 3 * c[0] + d[0]) * t3), 0.5 * (2 * b[1] + (c[1] - a[1]) * t + (2 * a[1] - 5 * b[1] + 4 * c[1] - d[1]) * t2 + (3 * b[1] - a[1] - 3 * c[1] + d[1]) * t3)]);
    }
  }
  if (!closed) out.push(points[n - 1]);
  return out;
}
