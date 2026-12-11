import { Pen, cssAngle, hash, linear, mix, solid, PI, type Pt } from './pen';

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
