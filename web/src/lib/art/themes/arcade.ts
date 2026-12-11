import { Pen, clamp, cycle, hash, linear, mix, polar, solid, wave, PI, TAU } from '../pen';
import { cardEdge, each, perimeter, plate, shade } from '../kit';
import { burst, cardUnit, edgeFlash, ripple } from '../kit';

const heartRows = ['.##.##.', '#######', '#######', '.#####.', '..###..', '...#...'];
const starRows = ['...#...', '..###..', '#######', '.#####.', '.#####.', '.##.##.', '.#...#.'];
const gemRows = ['..##..', '.####.', '######', '######', '.####.', '..##..'];
const plusRows = ['..#..', '..#..', '#####', '..#..', '..#..'];
const pink = 0xff3d9a;
const cyan = 0x22e3ff;
const gold = 0xffe14d;
const violet = 0x9d5cff;
const lime = 0x5cff8f;

function pix(p: Pen, key: string, rows: string[], x: number, y: number, cell: number, color: number, alpha = 1): void {
  if (!(cell > 0.2)) return;
  const unit = Math.max(Math.ceil(cell * 2) / 2, 0.5);
  const [cols, lines] = [rows[0].length, rows.length];
  const pad = unit * 2.5;
  const art = p.sprite(`arcade-${key}-${color}`, cols * unit + pad * 2, lines * unit + pad * 2, (q) => {
    q.add(() => q.blob(pad + (cols * unit) / 2, pad + (lines * unit) / 2, cols * unit * 0.85, lines * unit * 0.85, color, 0.5));
    rows.forEach((row, j) => {
      for (let i = 0; i < cols; i++) if (row[i] === '#') q.rect(pad + i * unit, pad + j * unit, unit * 0.9, unit * 0.9, unit * 0.16, solid(mix(color, 0xffffff, 0.62 * (1 - j / lines) ** 1.6), 1));
    });
  });
  p.stampAt(art, x, y, cell / unit, 0, alpha);
}

function block(p: Pen, x: number, y: number, size: number, color: number, alpha = 1): void {
  p.rect(x, y, size * 0.92, size * 0.92, size * 0.14, linear(180, [[0, mix(color, 0xffffff, 0.5), alpha], [0.3, color, alpha], [1, mix(color, 0x12062e, 0.45), alpha]]));
}

function stars(p: Pen, count: number, salt: number, t: number, w: number, h: number, cell: number, fade: (x: number) => number = () => 1): void {
  each(count, salt, t, 0.09, (life, i, seed) => {
    const x = Math.round((w * (1 - life)) / cell) * cell;
    const y = Math.round((h * hash(seed, 1)) / cell) * cell;
    const size = cell * (hash(seed, 2) < 0.3 ? 1.6 : 1);
    p.rect(x, y, size, size, 0, solid(cycle([0xffffff, cyan, pink, gold], hash(seed, 3)), (0.4 + 0.6 * wave(t * 5 + i)) * fade(x)));
  }, 0.9);
}

function blinks(p: Pen, count: number, salt: number, t: number, place: (seed: number) => [number, number], cell: number): void {
  each(count, salt, t, 0.5, (life, i, seed) => {
    if (life > 0.5) return;
    const [x, y] = place(seed);
    pix(p, 'mais', plusRows, x, y, cell * (life < 0.12 || life > 0.38 ? 0.6 : 1), [0xffffff, cyan, gold][i % 3], 1);
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'arcade-placa', [[0, 0x0c0420, 0.3], [0.5, 0x180838, 0.9], [1, 0x260c52, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(100, [[0, 0x12062e, 1], [0.6, 0x2a0f5c, 1], [1, 0x5b1a8c, 1]]));
    q.add(() => {
      q.blob(X(1.2), h * 0.3, h * 1.6, h * 0.9, pink, 0.3);
      q.blob(X(3.4), h * 1.0, h * 2.2, h * 0.5, cyan, 0.22);
    });
    const dot = h * 0.14;
    for (let x = X(5.2); x < w; x += dot) for (let y = dot * 0.5; y < h; y += dot) q.rect(x, y, dot * 0.16, dot * 0.16, 0, solid(0xc4b5fd, 0.16));
    const size = h * 0.15;
    const cols = Math.ceil((h * 5.2) / size);
    for (let i = 0; i < cols; i++) {
      const tall = 1 + Math.floor(hash(Math.floor(i / 2), 5) * 2.4);
      for (let j = 0; j < tall; j++) block(q, w - (i + 1) * size, h - (j + 1) * size, size, j === tall - 1 ? cyan : violet, j === tall - 1 ? 1 : 0.85);
    }
    q.add(() => q.rect(X(5.2), h * 0.52, h * 5.2, h * 0.5, 0, linear(180, [[0, cyan, 0], [1, cyan, 0.14]])));
  });
  const { w, h, X } = at;
  const fade = shade(at);
  const cell = Math.max(h * 0.035, 0.8);
  stars(p, 9, 20, t, w, h * 0.5, cell, fade);
  for (let i = 0; i < 3; i++) pix(p, 'vida', heartRows, X(0.42 + i * 0.44), h * 0.24, h * 0.05, pink, i === 2 ? 0.35 + 0.65 * (Math.floor(t * 2.2) % 2) : 1);
  const hop = Math.round((Math.abs(Math.sin(t * 2.6)) * h * 0.16) / cell) * cell;
  pix(p, 'gema', gemRows, X(2.1), h * 0.44 - hop, h * 0.052, gold);
  pix(p, 'estrela', starRows, X(3.25), h * 0.3, h * 0.04, cyan, (0.5 + 0.5 * (Math.floor(t * 3) % 2)) * fade(X(3.25)));
  blinks(p, 2, 30, t, (seed) => [X(0.3 + hash(seed, 1) * 3), h * (0.14 + hash(seed, 2) * 0.4)], h * 0.03);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.085, 2);
  const small = s < 40;
  const n = small ? 16 : 28;
  const rr = c + w * 0.55;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x6d28d9, 0.5);
      q.blob(c * 0.6, c * 0.7, c * 1.1, c * 1.1, pink, 0.14 + 0.06 * wave(t));
      q.blob(c * 1.4, c * 1.3, c * 1.1, c * 1.1, cyan, 0.14 + 0.06 * wave(t + 2));
    });
    const span = s * 1.5;
    const ring = p.sprite('arcade-anel', span, span, (q) => {
      const m = span / 2;
      q.ring(m, m, rr, w * 1.35, 0x1a0b3d, 1);
      q.add(() => q.conicRing(m, m, rr, w * 2.6, (u) => [cycle([pink, violet, cyan, violet], u), 0.16]));
      for (let i = 0; i < n; i++) {
        const a = (i / n) * TAU;
        const [x, y] = polar(m, m, a, rr);
        const color = cycle([pink, violet, cyan, violet], i / n);
        q.placed(x, y, 1, a, (z) => block(z, -w * 0.5, -w * 0.5, w * 1.05, color, 0.9));
      }
    });
    p.stampAt(ring, c, c);
    const step = Math.floor(t * 7);
    p.add((q) => {
      for (let i = 0; i < n; i++) {
        if ((i + step) % 4 !== 0) continue;
        const a = (i / n) * TAU;
        const [x, y] = polar(c, c, a, rr);
        q.glow(x, y, w * 2.2, cycle([pink, gold, cyan, gold], i / n), 0.8);
        q.placed(x, y, 1, a, (z) => z.rect(-w * 0.42, -w * 0.42, w * 0.84, w * 0.84, w * 0.12, solid(0xffffff, 0.85)));
      }
    });
    return;
  }
  const bob = Math.round(Math.sin(t * 2) * 2) * s * 0.008;
  const [hx, hy] = polar(c, c, -0.75, c * 1.16);
  pix(p, 'vida', heartRows, hx, hy + bob, s * (small ? 0.055 : 0.042), pink);
  const [sx, sy] = polar(c, c, 2.45, c * 1.18);
  pix(p, 'estrela', starRows, sx, sy - bob, s * (small ? 0.045 : 0.034), gold);
  if (!small) {
    const [gx, gy] = polar(c, c, 0.55, c * 1.3);
    pix(p, 'gema', gemRows, gx, gy + bob, s * 0.022, cyan);
  }
  blinks(p, small ? 1 : 3, 40, t, (seed) => polar(c, c, hash(seed, 1) * TAU, c * (1.3 + hash(seed, 2) * 0.4)), s * (small ? 0.03 : 0.02));
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('arcade-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.9, h * 0.3, w * 0.5, h * 0.22, pink, 0.2);
      q.blob(w * 0.1, h * 0.95, w * 0.6, h * 0.22, cyan, 0.2);
    });
    const dot = clamp(w * 0.035, 7, 16);
    for (let x = dot * 0.5; x < w; x += dot) for (let y = dot * 0.5; y < h; y += dot) q.rect(x, y, dot * 0.14, dot * 0.14, 0, solid(0xc4b5fd, 0.14));
  });
  p.stamp(back, 0, 0);
  const cell = clamp(w * 0.008, 1.5, 3.5);
  p.placed(0, h, 1, -PI / 2, (q) => stars(q, 12, 60, t * 0.5, h, w, cell));
  blinks(p, 3, 70, t, (seed) => [w * (0.08 + hash(seed, 1) * 0.84), h * (0.3 + hash(seed, 2) * 0.64)], cell * 0.9);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(135, [[0, pink, 0.95], [0.5, violet, 0.7], [1, cyan, 0.95]]);
  const scale = clamp(Math.min(w, h) / 320, 0.5, 1.6);
  const count = Math.max(Math.round(((w + h) * 2) / (15 * scale) / 4) * 4, 8);
  const u = cardEdge(p, 'arcade-moldura', radius, tone, violet, (q, k) => {
    for (let i = 0; i < count; i++) {
      const [x, y] = perimeter(w, h, i / count, 6 * k);
      q.circle(x, y, 1.5 * k, solid(cycle([pink, violet, cyan, violet], i / count), 0.6));
    }
    for (const [x, y, sx, sy] of [[0, 0, 1, 1], [w, 0, -1, 1], [0, h, 1, -1], [w, h, -1, -1]] as const) {
      for (let i = 0; i < 3; i++) {
        const size = 5 * k;
        const d = 11 * k + i * size;
        block(q, x + sx * d - (sx < 0 ? size : 0), y + sy * 11 * k - (sy < 0 ? size : 0), size, i === 0 ? gold : lime, 1 - i * 0.25);
        if (i > 0) block(q, x + sx * 11 * k - (sx < 0 ? size : 0), y + sy * d - (sy < 0 ? size : 0), size, lime, 1 - i * 0.25);
      }
    }
  });
  const step = Math.floor(t * 6);
  p.add((q) => {
    for (let i = 0; i < count; i++) {
      if ((i + step) % 4 !== 0) continue;
      const [x, y] = perimeter(w, h, i / count, 6 * u);
      q.glow(x, y, 5 * u, cycle([pink, gold, cyan, gold], i / count), 0.85);
      q.circle(x, y, 1.3 * u, solid(0xffffff, 0.9));
    }
  });
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const cell = Math.max(Math.round(3 * u), 2);
  burst(k, () => stars(p, 68, 95, k * 3, w, h, cell), 0.5);
  burst(k, () => blinks(p, 17, 96, 0, (seed) => [w * hash(seed, 1), h * hash(seed, 2)], cell), 0.6);
  ripple(p, w * 0.5, h * 0.5, Math.max(w, h) * 0.7, k, [cyan, pink, gold], 1.5 * u);
  edgeFlash(p, r, k, cyan);
}
