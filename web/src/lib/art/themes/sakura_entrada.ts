import { Pen, PI, TAU, bezier, clamp, cssAngle, hash, linear, polar, radial, solid, wave, type Pt, type Shape, type Sprite } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.8;

const rose = 0xf472b6;
const blush = 0xf9a8d4;
const pale = 0xfbcfe8;
const snow = 0xfff1f7;
const flowerR = 14;
const petalBox = 20;
const gustFrom = 2.15;
const gustTo = 2.9;
const stormCount = 340;
const helixCount = 120;
const driftCount = 18;
const trees = new Map<string, Tree>();

interface Limb {
  path: Pt[];
  from: number;
  to: number;
  w0: number;
  w1: number;
}

interface Bloom {
  x: number;
  y: number;
  r: number;
  at: number;
  rot: number;
}

interface Tree {
  limbs: Limb[];
  blooms: Bloom[];
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function reachedAt(limb: Limb, v: number): number {
  return limb.from + (limb.to - limb.from) * (1 - Math.sqrt(1 - clamp(v, 0, 1)));
}

function treeFor(w: number, h: number, u: number): Tree {
  const key = `${Math.round(w)}|${Math.round(h)}`;
  const known = trees.get(key);
  if (known) return known;
  const at = (fx: number, fy: number): Pt => [w * fx, h * fy];
  const main: Limb = { path: bezier(at(1.1, 0.72), at(0.74, 0.66), at(0.66, 0.2), at(0.08, 0.2), 44), from: 0.22, to: 1.2, w0: 12 * u, w1: 1.8 * u };
  const limbs = [main];
  const blooms: Bloom[] = [];
  const sprout = (parent: Limb, root: number, bend: Pt, end: Pt, width: number, time: number): Limb => {
    const from = parent.path[Math.round(root * (parent.path.length - 1))];
    const limb = { path: bezier(from, bend, bend, end, 22), from: reachedAt(parent, root), to: reachedAt(parent, root) + time, w0: width * u, w1: 0.9 * u };
    limbs.push(limb);
    return limb;
  };
  const upper = sprout(main, 0.2, at(0.93, 0.42), at(0.84, 0.2), 4.2, 0.55);
  const lower = sprout(main, 0.4, at(0.6, 0.6), at(0.44, 0.68), 4, 0.55);
  const crown = sprout(main, 0.55, at(0.6, 0.2), at(0.5, 0.05), 3.6, 0.55);
  const reach = sprout(main, 0.7, at(0.36, 0.42), at(0.2, 0.5), 3.4, 0.55);
  sprout(main, 0.85, at(0.24, 0.1), at(0.12, 0.04), 2.6, 0.5);
  sprout(upper, 0.5, at(0.97, 0.36), at(1.0, 0.26), 2, 0.4);
  sprout(lower, 0.5, at(0.56, 0.7), at(0.54, 0.82), 2, 0.4);
  sprout(crown, 0.5, at(0.64, 0.16), at(0.68, 0.07), 2, 0.4);
  sprout(reach, 0.55, at(0.32, 0.52), at(0.3, 0.63), 2, 0.4);
  limbs.forEach((limb, n) => {
    const spots = n === 0 ? [0.3, 0.42, 0.5, 0.6, 0.68, 0.78, 0.88, 0.97] : n < 6 ? [0.42, 0.66, 0.86, 1] : [0.6, 1];
    spots.forEach((v, c) => {
      const [x, y] = limb.path[Math.round(v * (limb.path.length - 1))];
      const many = 1 + Math.floor(hash(n * 17 + c, 1) * 2.6);
      for (let m = 0; m < many; m++) {
        const seed = n * 131 + c * 13 + m;
        const [dx, dy] = polar(0, 0, hash(seed, 2) * TAU, m ? (7 + 7 * hash(seed, 3)) * u : 2 * u);
        blooms.push({ x: x + dx, y: y + dy, r: (6 + 6.5 * hash(seed, 4) - m) * u, at: reachedAt(limb, v) + 0.08 + 0.1 * m + 0.1 * hash(seed, 5), rot: hash(seed, 6) * TAU });
      }
    });
  });
  const made = { limbs, blooms };
  if (trees.size > 5) trees.clear();
  trees.set(key, made);
  return made;
}

function flowerArt(p: Pen): Sprite | undefined {
  const size = flowerR * 2.6;
  return p.sheet('sakura-abre-flor', size, size, (q) => {
    const m = size / 2;
    q.add(() => q.glow(m, m, flowerR * 1.25, blush, 0.4));
    for (let i = 0; i < 5; i++) {
      const a = (i / 5) * TAU - PI / 2;
      q.petal(m, m, flowerR, a, linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, 0xf0569f, 1], [0.38, 0xfbb9d9, 1], [1, 0xfff6fb, 1]]));
    }
    q.blob(m, m, flowerR * 0.42, flowerR * 0.42, 0xdb2777, 0.55);
    for (let i = 0; i < 7; i++) {
      const [sx, sy] = polar(m, m, (i / 7) * TAU + 0.3, flowerR * (0.2 + (i % 2) * 0.07));
      q.line([[m, m], [sx, sy]], 0.45, solid(0xfde68a, 0.8));
      q.circle(sx, sy, 0.65, solid(0xfbbf24, 1));
    }
    q.add(() => q.glow(m, m, flowerR * 0.3, 0xfef3c7, 0.7));
  });
}

function petalArt(p: Pen, tone: number, n: number): Sprite | undefined {
  return p.sheet(`sakura-abre-petala-${n}`, petalBox, petalBox, (q) => q.petal(petalBox / 2, petalBox - 1, petalBox - 2, -PI / 2, linear(0, [[0, tone, 1], [0.55, 0xfbcfe8, 1], [1, 0xfffafc, 1]])));
}

function skyArt(p: Pen, u: number): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('sakura-abre-noite', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x1a0a2c, 0.98], [0.45, 0x451343, 0.98], [0.8, 0x8a2a5c, 0.98], [1, 0xb44877, 0.98]]));
    for (let i = 0; i < 70; i++) q.circle(w * hash(i, 11), h * 0.7 * hash(i, 12), (0.4 + 0.7 * hash(i, 13)) * u, solid(0xffe4f1, 0.15 + 0.5 * hash(i, 14) ** 2));
    const [mx, my, mr] = [w * 0.33, h * 0.3, Math.min(w, h) * 0.25];
    q.add(() => {
      q.blob(mx, my, mr * 3.2, mr * 3.2, rose, 0.4);
      q.blob(mx, my, mr * 1.7, mr * 1.7, 0xffd9ec, 0.4);
      q.blob(w * 0.8, h * 1.02, w * 0.7, h * 0.24, 0xe879f9, 0.3);
      q.blob(w * 0.15, h * 0.98, w * 0.6, h * 0.2, rose, 0.3);
      for (let i = 0; i < 18; i++) {
        const size = (10 + 26 * hash(i, 15)) * u;
        q.blob(w * hash(i, 16), h * (0.62 + 0.4 * hash(i, 17)), size, size, pale, 0.07 + 0.12 * hash(i, 18));
      }
    });
    q.fill((shape) => shape.circle(mx, my, mr), radial(0.42, 0.38, 1.1, [[0, 0xffffff, 1], [0.6, 0xffe9f3, 1], [1, 0xf7b3d3, 1]]));
    q.clip((shape) => shape.circle(mx, my, mr), (z) => {
      for (let i = 0; i < 7; i++) {
        const [cx, cy] = polar(mx, my, hash(i, 19) * TAU, mr * (0.15 + 0.6 * hash(i, 20)));
        z.blob(cx, cy, mr * (0.12 + 0.2 * hash(i, 21)), mr * (0.1 + 0.16 * hash(i, 22)), 0xeea2c8, 0.3);
      }
    });
  });
}

function limbArt(q: Pen, limb: Limb, s: number) {
  const grown = 1 - (1 - span(s, limb.from, limb.to)) ** 2;
  if (grown <= 0) return;
  const last = limb.path.length - 1;
  const upto = grown * last;
  const whole = Math.floor(upto);
  const points = limb.path.slice(0, whole + 1);
  if (whole < last) {
    const [a, b] = [limb.path[whole], limb.path[whole + 1]];
    points.push([a[0] + (b[0] - a[0]) * (upto - whole), a[1] + (b[1] - a[1]) * (upto - whole)]);
  }
  if (points.length < 2) return;
  const width = (v: number) => (limb.w0 + (limb.w1 - limb.w0) * v * grown) * Math.min((1 - v) * grown * 9 + 0.1, 1);
  q.ribbon(points, width, linear(180, [[0, 0x6b3046, 1], [1, 0x2a101c, 1]]));
  q.ribbon(points.map(([x, y]): Pt => [x - limb.w0 * 0.06, y - limb.w0 * 0.2]), (v) => width(v) * 0.26, solid(0xd79ab4, 0.5));
}

function frontAt(s: number, y: number, w: number, h: number, u: number): number {
  return w + 70 * u - (w + 230 * u) * smooth(span(s, gustFrom, gustTo)) + 26 * u * Math.sin((y / h) * 4 + 1);
}

function band(shape: Shape, s: number, from: number, to: number, w: number, h: number, u: number) {
  const points: Pt[] = [];
  for (let n = 0; n <= 8; n++) points.push([Math.max(frontAt(s, (h * n) / 8, w, h, u) + from, -10 * u), (h * n) / 8 + (n ? (n === 8 ? 6 * u : 0) : -6 * u)]);
  for (let n = 8; n >= 0; n--) points.push([frontAt(s, (h * n) / 8, w, h, u) + to, (h * n) / 8 + (n ? (n === 8 ? 6 * u : 0) : -6 * u)]);
  shape.points(points);
}

function storm(p: Pen, s: number, u: number, arts: (Sprite | undefined)[]) {
  const [w, h] = [p.w, p.h];
  const cross = w + 130 * u;
  for (let i = 0; i < stormCount; i++) {
    const depth = hash(i, 31);
    const tau = s - gustFrom + 0.1 - 0.85 * hash(i, 32) ** 1.5;
    if (tau <= 0) continue;
    const x = w + 30 * u - ((0.7 + 0.9 * depth) * cross * tau) / 0.8;
    if (x < -30 * u) continue;
    const y = h * (-0.15 + 1.3 * hash(i, 33)) + Math.sin(tau * (4 + 5 * hash(i, 34)) + i) * (12 + 30 * hash(i, 35)) * u + 70 * u * tau * tau * (0.3 + hash(i, 36));
    const size = ((5.5 + 16 * depth ** 2) * u) / petalBox;
    p.placed(x, y, size, tau * (5 + 9 * hash(i, 37)) + i, (z) => z.stamp(arts[i % arts.length], -petalBox / 2, -petalBox / 2, (0.5 + 0.5 * depth) * Math.min(tau * 10, 1)), size * (0.25 + 0.75 * Math.abs(Math.cos(tau * (6 + 8 * hash(i, 38)) + i * 2))));
  }
  const coil = (tau: number, strand: number): [number, number, number] => {
    const turn = tau * 8.5 + strand * PI;
    return [w + 40 * u - (cross * tau) / 0.72, h * (0.5 + 0.1 * Math.sin(tau * 3)) + h * 0.3 * (0.55 + 0.45 * Math.sin(tau * 2.5 + 1)) * Math.sin(turn), turn];
  };
  p.add((q) => {
    for (const strand of [0, 1]) {
      for (let n = 0; n <= 30; n++) {
        const tau = s - gustFrom - (n / 30) * 0.55;
        if (tau > 0 && tau < 1.05) q.glow(coil(tau, strand)[0], coil(tau, strand)[1], 22 * u, n % 2 ? rose : blush, 0.1);
      }
    }
  });
  for (let j = 0; j < helixCount; j++) {
    const tau = s - gustFrom - (j / helixCount) * 0.55;
    if (tau <= 0 || tau > 1.05) continue;
    const [cx, cy, turn] = coil(tau, j % 2);
    const near = 1 + 0.45 * Math.cos(turn);
    const size = ((10 + 8 * hash(j, 43)) * u * near) / petalBox;
    p.placed(cx + (hash(j, 41) - 0.5) * 22 * u, cy + (hash(j, 42) - 0.5) * 22 * u, size, turn * 1.4 + j, (z) => z.stamp(arts[j % arts.length], -petalBox / 2, -petalBox / 2, clamp(0.4 + 0.45 * near, 0, 1)), size * (0.3 + 0.7 * Math.abs(Math.cos(turn * 0.8 + j))));
  }
  const blow = span(s, gustFrom - 0.05, gustTo + 0.25);
  if (blow > 0 && blow < 1) {
    p.add((q) => {
      const x = frontAt(s, h / 2, w, h, u);
      const a = Math.sin(blow * PI);
      q.glowBox(x, h / 2, 90 * u, h * 0.75, blush, 0.3 * a);
      q.glowBox(x + 20 * u, h / 2, 40 * u, h * 0.6, snow, 0.22 * a);
      for (let i = 0; i < 12; i++) {
        const tau = s - gustFrom - 0.5 * hash(i, 51);
        if (tau <= 0) continue;
        q.glowBox(w + 60 * u - (cross * tau * (1 + hash(i, 52))) / 0.5, h * hash(i, 53), (40 + 60 * hash(i, 54)) * u, 1.3 * u, snow, 0.5 * a);
      }
      for (let i = 0; i < 14; i++) {
        const tau = s - gustFrom - 0.6 * hash(i, 55);
        if (tau <= 0) continue;
        const r = (14 + 22 * hash(i, 56)) * u;
        q.glowBox(w + 50 * u - (cross * tau * (1.5 + hash(i, 57))) / 0.5, h * hash(i, 58) + 30 * u * tau, r * 1.5, r, i % 2 ? blush : pale, 0.2);
      }
    });
  }
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const tree = treeFor(w, h, u);
  const [sky, flower] = [skyArt(p, u), flowerArt(p)];
  const arts = [petalArt(p, rose, 0), petalArt(p, 0xf06aa8, 1), petalArt(p, blush, 2)];
  const cover = smooth(span(s, 0, 0.32));
  const soft = 90 * u;
  const blowing = s > gustFrom;
  if (s < gustTo + 0.05) {
    p.stamp(sky, 0, 0, cover * (1 - smooth(span(s, gustFrom + 0.12, gustTo - 0.06))));
    p.add((q) => q.blob(w * 0.33, h * 0.3, Math.min(w, h) * 0.6, Math.min(w, h) * 0.6, pale, cover * (0.1 + 0.08 * wave(s * 2.2)) * (blowing ? 1 - span(s, gustFrom, gustFrom + 0.3) : 1)));
    p.clip((shape) => band(shape, s, -w * 3, -soft * 0.5, w, h, u), (q) => {
      for (const limb of tree.limbs) limbArt(q, limb, s);
    });
    for (const bloom of tree.blooms) {
      const open = span(s, bloom.at, bloom.at + 0.36);
      if (open <= 0) continue;
      const away = clamp((bloom.x - frontAt(s, bloom.y, w, h, u) + soft * 0.5) / (110 * u), 0, 1);
      if (away >= 1) continue;
      const pop = 1 + 2.70158 * (open - 1) ** 3 + 1.70158 * (open - 1) ** 2;
      const sway = Math.sin(s * 2.2 + bloom.rot * 3) * 0.08 + (blowing ? Math.sin(s * 30 + bloom.rot) * 0.2 : 0);
      if (open < 1) p.add((q) => q.glow(bloom.x, bloom.y, bloom.r * 2.4, snow, 0.7 * (1 - open)));
      p.stampAt(flower, bloom.x - away * (70 + 90 * hash(bloom.rot * 100, 7)) * u, bloom.y + away * away * (20 + 40 * hash(bloom.rot * 100, 8)) * u, (bloom.r / flowerR) * pop * (1 - 0.35 * away), bloom.rot + (1 - open) * 1.6 + sway - away * 5, 1 - away ** 2);
    }
    for (let i = 0; i < driftCount; i++) {
      const tau = (s - 0.8 - 1.1 * hash(i, 61)) / 1.6;
      if (tau <= 0 || tau >= 1 || s > gustFrom + 0.2) continue;
      const x = w * (0.2 + 0.8 * hash(i, 62)) - tau * w * 0.2 + Math.sin(tau * 7 + i) * 12 * u;
      const y = h * (0.15 + 0.4 * hash(i, 63)) + tau * h * 0.55;
      const size = ((6 + 5 * hash(i, 64)) * u) / petalBox;
      p.placed(x, y, size, tau * (4 + 5 * hash(i, 65)) + i, (z) => z.stamp(arts[i % 3], -petalBox / 2, -petalBox / 2, Math.sin(tau * PI) ** 0.5 * 0.9 * (1 - span(s, gustFrom, gustFrom + 0.2))), size * (0.3 + 0.7 * Math.abs(Math.cos(tau * 8 + i))));
    }
  }
  if (blowing) storm(p, s, u, arts);
  edgeFlash(p, r, span(s, 2.85, entranceTime), blush, 1);
  edgeFlash(p, r, span(s, 3, entranceTime), snow, 0.5);
}
