import { Pen, PI, TAU, bezier, grad, hash, linear, solid, type Pt, type Sprite } from '../pen';
import { cardUnit, edgeFlash, ridge, span, starfield } from '../kit';

export const entranceTime = 3.8;

const lime = 0xc8f56a;
const pale = 0xf4ffd6;
const teal = 0x34d3a0;
const flyCount = 190;
const trailSteps = 10;
const trailGap = 0.018;
const flockFrom = 1.85;
const ringFrom = 2.7;
const fadeFrom = 3.25;

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function trunk(q: Pen, x: number, width: number, color: number, lit: number, seed: number, limb = 1) {
  const [w, h] = [q.w, q.h];
  const lean = x < w * 0.55 ? 1 : -1;
  q.poly([[x - width * 0.4, 0], [x + width * 0.4, 0], [x + width * 0.64, h], [x - width * 0.64, h]], solid(color, 1));
  q.add(() => q.poly([[x + lean * width * 0.4, 0], [x + lean * width * 0.16, 0], [x + lean * width * 0.36, h], [x + lean * width * 0.64, h]], grad(180, lime, 0.26 * lit, lime, 0)));
  for (let i = 0; i < 2; i++) {
    const y = h * (0.1 + hash(seed + i, 3) * 0.42);
    const side = hash(seed + i, 5) > 0.5 ? 1 : -1;
    q.taper(bezier([x, y + width], [x + side * width * 1.5 * limb, y + width * 0.4], [x + side * width * 2.6 * limb, y - width * 0.6 * limb], [x + side * width * 4 * limb, y - width * 2.4 * limb], 10), width * 0.34 * limb, 0, solid(color, 1));
  }
}

function backArt(p: Pen, u: number): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('vagalumes-abre-fundo', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x11574a, 1], [0.45, 0x082a22, 1], [1, 0x020c09, 1]]));
    q.add(() => {
      q.blob(w * 0.55, 0, w * 0.95, h * 0.45, 0x5ff0a0, 0.45);
      q.blob(w * 0.55, 0, w * 0.36, h * 0.1, pale, 0.6);
      for (let i = 0; i < 18; i++) {
        const x = w * (0.55 + (hash(i, 1) - 0.5) * 0.7);
        const bottom = x + (x - w * 0.55) * 0.8 - w * 0.08;
        const width = w * (0.012 + hash(i, 2) * 0.06);
        q.poly([[x, 0], [x + width * 0.4, 0], [bottom + width, h * 0.95], [bottom, h * 0.95]], grad(180, pale, 0.16, teal, 0));
      }
      q.blob(w * 0.4, h * 0.82, w * 0.95, h * 0.13, teal, 0.22);
    });
    starfield(q, 40, 0, 0, w, h * 0.5, 48, 0.4, [lime, pale, teal]);
    for (let i = 0; i < 8; i++) trunk(q, w * hash(i, 20), (4 + 4 * hash(i, 21)) * u, 0x0f4233, 0.7, i);
    ridge(q, 0, w, (x) => h * 0.8 - u * (9 * Math.sin((x / u) * 0.021 + 1) + 4 * Math.sin((x / u) * 0.07)), h * 1.2, solid(0x0b3327, 1), 2);
    for (let i = 0; i < 5; i++) trunk(q, w * (0.1 + 0.8 * hash(i, 27)), (8 + 6 * hash(i, 28)) * u, 0x08251a, 1, i + 40);
    ridge(q, 0, w, (x) => h * 0.86 - u * (7 * Math.sin((x / u) * 0.027 + 3) + 3 * Math.sin((x / u) * 0.09 + 1)), h * 1.2, solid(0x06201a, 1), 2);
    for (let i = 0; i < 30; i++) {
      const x = w * hash(i, 14);
      q.kelp(x, h * 0.87, (8 + 20 * hash(i, 8)) * u, 2.4 * u, i, 0x06201a, 1);
    }
  });
}

function frontArt(p: Pen, u: number): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('vagalumes-abre-frente', w, h, (q) => {
    const spots: [number, number][] = [[0.04, 26], [0.8, 19], [0.98, 30]];
    spots.forEach(([fx, width], i) => trunk(q, w * fx, width * u, 0x030f0a, 1.2, i + 80, 0.55));
    ridge(q, 0, w, (x) => h * 0.93 - u * (6 * Math.sin((x / u) * 0.03 + 2) + 3 * Math.sin((x / u) * 0.11)), h * 1.2, solid(0x020b08, 1), 2);
    for (let i = 0; i < 36; i++) {
      const x = w * hash(i, 34);
      q.kelp(x, h * 0.95, (12 + 34 * hash(i, 35) * Math.abs((2 * x) / w - 1) ** 2 + 8 * hash(i, 36)) * u, 3 * u, i, 0x020b08, 1);
    }
    q.blob(w * 0.08, 0, w * 0.5, h * 0.2, 0x020b08, 0.95);
    q.blob(w * 0.98, 0, w * 0.4, h * 0.22, 0x020b08, 0.95);
    for (let i = 0; i < 26; i++) {
      const x = w * (hash(i, 41) < 0.5 ? hash(i, 42) * 0.38 : 0.72 + hash(i, 42) * 0.3);
      q.blob(x, h * 0.12 * hash(i, 43), (14 + 20 * hash(i, 44)) * u, (7 + 9 * hash(i, 45)) * u, 0x03120c, 0.9, hash(i, 46) * PI);
    }
  });
}

function rim(w: number, h: number, r: number, q: number, inset: number): Pt {
  const [x0, y0, x1, y1] = [inset, inset, w - inset, h - inset];
  const rad = Math.max(Math.min(r - inset, (x1 - x0) / 2, (y1 - y0) / 2), 0.01);
  const [across, down, arc] = [x1 - x0 - 2 * rad, y1 - y0 - 2 * rad, (PI / 2) * rad];
  let d = (((q % 1) + 1) % 1) * (2 * across + 2 * down + 4 * arc);
  const corner = (cx: number, cy: number, from: number): Pt => [cx + Math.cos(from + d / rad) * rad, cy + Math.sin(from + d / rad) * rad];
  if (d < across) return [x0 + rad + d, y0];
  d -= across;
  if (d < arc) return corner(x1 - rad, y0 + rad, -PI / 2);
  d -= arc;
  if (d < down) return [x1, y0 + rad + d];
  d -= down;
  if (d < arc) return corner(x1 - rad, y1 - rad, 0);
  d -= arc;
  if (d < across) return [x1 - rad - d, y1];
  d -= across;
  if (d < arc) return corner(x0 + rad, y1 - rad, PI / 2);
  d -= arc;
  if (d < down) return [x0, y1 - rad - d];
  d -= down;
  return corner(x0 + rad, y0 + rad, PI);
}

function where(i: number, s: number, w: number, h: number, u: number, r: number): Pt {
  const [a, b, c, lag] = [hash(i, 1), hash(i, 2), hash(i, 3), hash(i, 4)];
  const roam = (10 + 14 * c) * u;
  let x = w * a + roam * (Math.sin(s * (0.9 + c) + a * 9) + 0.5 * Math.sin(s * 2.3 * (0.6 + b) + b * 7));
  let y = h * (0.2 + 0.72 * b ** 0.8) + roam * 0.7 * (Math.cos(s * (1.1 + a) + c * 8) + 0.5 * Math.sin(s * 1.9 * (0.7 + c) + a * 5));
  const join = span(s, flockFrom + 0.3 * lag, flockFrom + 0.3 * lag + 0.5);
  if (join > 0) {
    const turn = TAU * 1.1 * (((s - flockFrom) / (ringFrom + 0.5 - flockFrom)) * 1.2 - lag * 0.36) + 3.6;
    const wide = 44 * u * Math.sqrt(hash(i, 5)) * (0.8 + 0.2 * Math.sin(turn * 1.4 + a * 6));
    const k = smooth(join);
    x += (w * (0.5 + 0.4 * Math.sin(turn)) + wide * Math.cos(b * TAU + turn * 0.6) - x) * k;
    y += (h * (0.52 + 0.27 * Math.sin(turn * 2 + 1.2)) + wide * Math.sin(b * TAU + turn * 0.6) - y) * k;
  }
  const land = span(s, ringFrom + 0.3 * lag, ringFrom + 0.3 * lag + 0.5);
  if (land > 0) {
    const [ex, ey] = rim(w, h, r, hash(i, 6) + 0.5 * (1 - (1 - span(s, ringFrom, ringFrom + 1)) ** 2), (2 + 6 * c) * u);
    const k = smooth(land);
    x += (ex - x) * k;
    y += (ey - y) * k;
  }
  return [x, y];
}

function swarm(q: Pen, s: number, u: number, r: number, near: boolean) {
  const [w, h] = [q.w, q.h];
  const sync = smooth(span(s, 1.15, 1.8));
  const flock = smooth(span(s, flockFrom, flockFrom + 0.5));
  const last = span(s, fadeFrom, entranceTime);
  const landed = s > ringFrom + 0.25;
  for (let i = 0; i < flyCount; i++) {
    const depth = hash(i, 7);
    if ((depth > 0.45 || landed) !== near) continue;
    const wake = smooth(span(s, 0.25 + 0.95 * (i / flyCount) ** 1.6, 0.5 + 0.95 * (i / flyCount) ** 1.6));
    if (wake <= 0) continue;
    const [x, y] = where(i, s, w, h, u, r);
    const own = Math.max(Math.sin(s * (3 + 3 * hash(i, 8)) + hash(i, 9) * TAU), 0) ** 2;
    const pulse = Math.max(Math.sin(s * 11 - (Math.hypot(x - w * 0.3, y - h * 0.78) * 0.02) / u), 0) ** 2;
    const lit = Math.max(own + (pulse - own) * sync, 0.8 * flock) * wake * (last > 0 ? (0.6 + 0.4 * Math.cos((s - fadeFrom) * 14)) * (1 - smooth(last)) : 1);
    if (lit < 0.02) continue;
    const size = (1.1 + 1.9 * depth) * u;
    const trail: Pt[] = [[x, y]];
    for (let j = 1; j <= trailSteps; j++) trail.push(where(i, s - j * trailGap, w, h, u, r));
    const [tx, ty] = trail[trailSteps];
    if (Math.hypot(tx - x, ty - y) > 5 * u) {
      q.taper(trail, size * 1.5, 0, solid(lime, lit * 0.3));
      q.taper(trail.slice(0, 4), size * 0.6, 0, solid(pale, lit * 0.55));
    }
    q.glow(x, y, size * 5, lime, lit * (0.55 - 0.3 * flock));
    q.glow(x, y, size * 1.8, pale, lit * (1 - 0.35 * flock));
    q.glow(x, y, size * 0.7, 0xffffff, lit);
  }
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const [back, front] = [backArt(p, u), frontArt(p, u)];
  const scene = smooth(span(s, 0, 0.35)) * (1 - smooth(span(s, 2.85, 3.3)));
  const beat = smooth(span(s, 1.15, 1.8)) * Math.max(Math.sin(s * 11 - 2), 0) ** 2 * (1 - smooth(span(s, 2.6, 3)));
  p.stamp(back, 0, 0, scene);
  p.add((q) => {
    q.blob(w * 0.4, h * 0.8, w * 0.9, h * 0.34, lime, 0.1 * beat * scene);
    swarm(q, s, u, r, false);
  });
  p.stamp(front, 0, 0, scene);
  p.add((q) => {
    for (let i = 0; i < 9; i++) {
      const wake = smooth(span(s, 0.5 + 0.1 * i, 1 + 0.1 * i)) * scene;
      q.glow(w * hash(i, 61) + Math.sin(s * 0.8 + i) * 18 * u, h * (0.3 + 0.6 * hash(i, 62)) + Math.cos(s * 0.6 + i * 2) * 12 * u, (14 + 12 * hash(i, 63)) * u, lime, 0.16 * wake * (0.4 + 0.6 * Math.max(Math.sin(s * (2 + hash(i, 64)) + i), 0)));
    }
    swarm(q, s, u, r, true);
  });
  edgeFlash(p, r, span(s, 2.95, entranceTime), lime, 0.9);
}
