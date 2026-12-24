import { Pen, bezier, clamp, hash, linear, polar, radial, solid, wave, PI, TAU } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, plate, ridge, shade, starfield, twinkles } from '../kit';

const night = 0x1a0f2e;

function ear(p: Pen, x: number, y: number, size: number, rot: number, still: string): void {
  p.placed(x, y, 1, rot, (q) => q.add(() => q.glow(0, -size * 0.45, size * 0.9, 0xc084fc, 0.4)));
  if (still) p.still(still, x - size * 1.1, y - size * 1.1, size * 2.2, size * 2.2, (q) => earShape(q, x, y, size, rot));
  else earShape(p, x, y, size, rot);
}

function earShape(p: Pen, x: number, y: number, size: number, rot: number): void {
  p.placed(x, y, 1, rot, (q) => {
    q.fill((s) => {
      s.moveTo([-size * 0.56, size * 0.14]);
      s.quadTo([-size * 0.34, -size * 0.74], [size * 0.03, -size]);
      s.quadTo([size * 0.44, -size * 0.62], [size * 0.56, size * 0.14]);
      s.close();
    }, linear(180, [[0, 0xf5e8ff, 1], [0.5, 0xc4b5fd, 1], [1, 0x8b5cf6, 1]]));
    q.fill((s) => {
      s.moveTo([-size * 0.3, size * 0.1]);
      s.quadTo([-size * 0.18, -size * 0.46], [size * 0.03, -size * 0.7]);
      s.quadTo([size * 0.25, -size * 0.4], [size * 0.3, size * 0.1]);
      s.close();
    }, linear(180, [[0, 0xfbcfe8, 1], [1, 0xf472b6, 0.9]]));
  });
}

function pad(p: Pen, x: number, y: number, size: number, rot: number, alpha: number): void {
  if (!(alpha > 0.02)) return;
  p.add((q) => q.glow(x, y, size * 1.5, 0xf472b6, alpha * 0.55));
  p.paw(x, y, size, rot, 0xfbcfe8, alpha);
}

function cat(p: Pen, x: number, y: number, s: number): void {
  const ink = solid(night, 1);
  const [hx, hy] = [x - s * 0.03, y - s * 0.68];
  p.fill((q) => q.ellipse(x, y - s * 0.3, s * 0.25, s * 0.33), ink);
  p.fill((q) => q.ellipse(x + s * 0.05, y - s * 0.15, s * 0.31, s * 0.18), ink);
  p.circle(hx, hy, s * 0.2, ink);
  for (const side of [-1, 1]) p.poly([[hx + side * s * 0.19, hy - s * 0.06], [hx + side * s * 0.15, hy - s * 0.33], [hx + side * s * 0.01, hy - s * 0.17]], ink);
}

function steps(p: Pen, count: number, t: number, at: (i: number) => [number, number, number], size: number, fade: (x: number) => number = () => 1): void {
  const cyc = t * 0.9;
  for (let i = 0; i < count; i++) {
    const age = (((cyc - i) % (count + 2)) + count + 2) % (count + 2);
    const [x, y, rot] = at(i);
    const alpha = clamp(1 - age / (count * 0.8), 0, 1) * Math.min(age * 3, 1) * fade(x);
    if (!(alpha > 0.02)) continue;
    p.add((q) => q.glow(x, y, size * 1.5, 0xf472b6, alpha * 0.55));
    p.still(`gatinho-pata|${rot}`, x - size * 0.6, y - size * 0.6, size * 1.2, size * 1.2, (q) => q.paw(x, y, size, rot, 0xfbcfe8, 1), alpha);
  }
}

function drift(p: Pen, count: number, salt: number, t: number, w: number, h: number, size: number, alpha: number): void {
  each(count, salt, t, 0.06, (life, i, seed) => {
    const x = w * hash(seed, 1) + Math.sin(life * 5 + i) * size;
    const y = h * (1.05 - life * 0.9);
    const k = Math.sin(life * PI) * alpha;
    if (i % 2 === 0) p.heart(x, y, size * (0.5 + hash(seed, 2) * 0.4), Math.sin(life * 4 + i) * 0.3, solid(0xf9a8d4, k));
    else pad(p, x, y, size * (0.7 + hash(seed, 2) * 0.4), Math.sin(life * 3 + i) * 0.4, k);
  });
}

export function nameplate(p: Pen, r: number, t: number): void {
  const roomy = p.w / p.h >= 6.4;
  const at = plate(p, 'gatinho-placa', [[0, 0x1c1033, 0.3], [0.5, 0x2a1845, 0.9], [1, 0x3b2060, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x231447, 1], [0.6, 0x4a2372, 1], [1, 0x8e4aa8, 1]]));
    const [mx, my] = [X(1.0), h * 0.44];
    q.add(() => {
      q.blob(mx, my, h * 1.5, h * 1.2, 0xe9d5ff, 0.35);
      q.blob(X(3.4), h * 1.0, h * 2.2, h * 0.5, 0xf472b6, 0.25);
    });
    starfield(q, 30, X(5.2), 0, h * 5.2, h * 0.7, 5, 0.8, [0xffffff, 0xf5d0fe, 0xddd6fe]);
    q.circle(mx, my, h * 0.36, radial(0.4, 0.36, 1.2, [[0, 0xffffff, 1], [0.6, 0xfaf0ff, 1], [1, 0xe4ccff, 1]]));
    q.add(() => {
      q.blob(mx - h * 0.1, my + h * 0.08, h * 0.09, h * 0.07, 0xc4b5fd, 0.35);
      q.blob(mx + h * 0.14, my - h * 0.12, h * 0.06, h * 0.05, 0xc4b5fd, 0.3);
    });
    ridge(q, X(5.2), w, (x) => h * (0.86 + 0.05 * Math.sin((w - x) / (h * 0.9) + 0.6)), h, solid(night, 1), 3);
    cat(q, mx + h * 0.02, h * 0.84, h * 0.6);
  });
  const { w, h, X } = at;
  const fade = shade(at);
  const [cx, cy, size] = [X(1.0) + h * 0.02, h * 0.84, h * 0.6];
  const sway = Math.sin(t * 1.3) * size * 0.12;
  p.taper(bezier([cx + size * 0.26, cy - size * 0.08], [cx + size * 0.6, cy - size * 0.02], [cx + size * 0.66, cy - size * 0.42], [cx + size * 0.46 + sway, cy - size * 0.58], 14), size * 0.085, size * 0.05, solid(night, 1));
  const blink = (t * 0.23) % 1 < 0.03 ? 0.1 : 1;
  for (const side of [-1, 1]) {
    const [ex, ey] = [cx - size * 0.03 + side * size * 0.075, cy - size * 0.69];
    p.add((q) => q.glow(ex, ey, size * 0.12, 0xfde68a, 0.8 * blink));
    p.fill((s) => s.ellipse(ex, ey, size * 0.036, size * 0.036 * blink), solid(0xfef9c3, 1));
  }
  steps(p, roomy ? 5 : 3, t, (i) => [X(roomy ? 4.3 - i * 0.48 : 3.3 - i * 0.48), h * (0.66 + (i % 2) * 0.12), 1.35], h * 0.1, fade);
  twinkles(p, 3, (i, n) => [X(1.9 + hash(i * 5 + n, 7) * 2.4), h * (0.12 + hash(i * 5 + n, 8) * 0.4)], h * 0.17, 30, t, 0xf5d0fe, 0.5);
}

const ringColors = [0xf5e8ff, 0xc4b5fd, 0xa78bfa, 0xf0abfc, 0xc084fc, 0xddd6fe];

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x7c3aed, 0.45);
      q.blob(c, c, c * 1.4, c * 1.4, 0xf0abfc, 0.1 + 0.07 * wave(t));
    });
    const twitch = Math.max(Math.sin(t * 1.7) - 0.9, 0) * 1.6;
    const [lx, ly] = polar(c, c, -2.2, c * 0.98);
    ear(p, lx, ly, s * 0.36, -0.52 - twitch, twitch ? '' : 'gatinho-orelha-a');
    const [rx, ry] = polar(c, c, -0.94, c * 0.98);
    ear(p, rx, ry, s * 0.36, 0.52, 'gatinho-orelha-b');
    glowRing(p, c, c, c + w * 0.5, w, ringColors, t * 0.04);
    return;
  }
  const sway = Math.sin(t * 1.3);
  const [tx, ty] = polar(c, c, 0.95, c + w * 0.5);
  const tail = bezier([tx, ty], [tx + s * 0.26, ty + s * 0.12], [tx + s * 0.4, ty - s * 0.2], [tx + s * (0.24 + 0.05 * sway), ty - s * (0.42 + 0.03 * sway)], 16);
  p.add((q) => q.taper(tail, w * 3, w * 2.2, solid(0xc084fc, 0.2)));
  p.taper(tail, w * 1.5, w * 1.15, linear(0, [[0, 0x8b5cf6, 1], [0.6, 0xc4b5fd, 1], [1, 0xfbcfe8, 1]]));
  p.add((q) => q.taper(tail, w * 0.35, w * 0.2, solid(0xffffff, 0.45)));
  const [px, py] = polar(c, c, 2.4, c * 1.2);
  steps(p, small ? 1 : 2, t, (i) => [px - i * s * 0.14, py + i * s * 0.1, -0.5], s * (small ? 0.13 : 0.1));
  twinkles(p, small ? 1 : 3, (i, n) => polar(c, c, hash(i * 3 + n, 5) * TAU, c * (1.3 + hash(n + i, 6) * 0.4)), s * (small ? 0.18 : 0.11), 40, t, 0xf5d0fe, 0.55);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('gatinho-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.88, h * 0.3, w * 0.5, h * 0.22, 0xc084fc, 0.22);
      q.blob(w * 0.1, h * 0.98, w * 0.6, h * 0.2, 0xf472b6, 0.2);
    });
    for (let i = 0; i < 9; i++) q.paw(w * (0.06 + hash(i, 1) * 0.88), h * (0.3 + hash(i, 2) * 0.66), clamp(w * (0.03 + hash(i, 3) * 0.03), 6, 20), hash(i, 4) * TAU, 0xe9d5ff, 0.07);
  }, 0.75);
  p.stamp(back, 0, 0);
  drift(p, 7, 60, t, w, h, clamp(w * 0.028, 5, 12), 0.4);
  twinkles(p, 3, (i, n) => [w * (0.08 + hash(i * 3 + n, 37) * 0.84), h * (0.3 + hash(i * 3 + n, 38) * 0.64)], clamp(w * 0.03, 5, 12), 36, t, 0xf5d0fe, 0.35);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(160, [[0, 0xf5e8ff, 0.95], [0.4, 0xc4b5fd, 0.55], [0.75, 0xa855f7, 0.55], [1, 0xfbcfe8, 0.95]]);
  const u = cardEdge(p, 'gatinho-moldura', radius, tone, 0xa855f7, (q, k) => {
    const tail = bezier([w - 4 * k, h - 44 * k], [w - 30 * k, h - 40 * k], [w - 44 * k, h - 10 * k], [w - 22 * k, h - 9 * k], 14);
    q.add(() => q.taper(tail, 9 * k, 5 * k, solid(0xc084fc, 0.2)));
    q.taper(tail, 4.5 * k, 2.6 * k, linear(180, [[0, 0x8b5cf6, 1], [1, 0xfbcfe8, 1]]));
  });
  edgeSweep(p, t, 0.05, 0xf5d0fe, u);
  const n = Math.max(Math.min(Math.floor((w * 0.6) / (22 * u)), 7), 2);
  steps(p, n, t, (i) => [(16 + i * 22) * u, h - (9 + (i % 2) * 7) * u, PI / 2], 6 * u);
}

export { entrance, entranceTime } from './gatinho_entrada';
