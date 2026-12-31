import { Pen, PI, TAU, clamp, hash, linear, mix, polar, radial, solid, type Pt, type Shape, type Sprite } from '../pen';
import { cardUnit, span } from '../kit';

export const entranceTime = 4.3;

interface Scene {
  p: Pen;
  s: number;
  w: number;
  h: number;
  cx: number;
  cy: number;
  u: number;
  m: number;
  reach: number;
  gate: number;
}

interface Art {
  chamber?: Sprite;
  pylon?: Sprite;
  hub?: Sprite;
  sky?: Sprite;
  far?: Sprite;
  near?: Sprite;
  emblem?: Sprite;
  orb?: Sprite;
}

const pitch = 0x030506;
export const amber = 0xff9a26;
export const ember = 0xff6a12;
const warm = 0xffe0a6;
export const acid = 0x7dff3c;
export const toxic = 0x2fd13a;
export const pale = 0xe6ffd2;
const contact = 1.04;
const tear = 1.74;
const collapse = 2.52;
const forge = 2.7;
const ignite = 3.08;
const dockFrom = 3.42;
const dockTo = 3.88;

const smooth = (x: number) => x * x * (3 - 2 * x);
const outCubic = (x: number) => 1 - (1 - x) ** 3;
const outBack = (x: number) => 1 + 2.7 * (x - 1) ** 3 + 1.7 * (x - 1) ** 2;
const pulse = (s: number, at: number, fall: number) => (s < at ? 0 : Math.exp(-(s - at) * fall));

function softRing(q: Pen, x: number, y: number, rad: number, wide: number, tone: number, alpha: number) {
  for (let i = 0; i < 9; i++) q.ring(x, y, rad + (wide * (1 - i / 9)) / 2, wide * (1 - i / 9), tone, alpha * (0.06 + 0.02 * i));
}

function edgeGlow(p: Pen, r: number, k: number, tone: number, deep: number, strength: number) {
  const a = Math.min(k * 9, 1) * Math.max(1 - k, 0) ** 1.4 * strength;
  if (!(a > 0.01)) return;
  const [w, h] = [p.w, p.h];
  const fall = (angle: number) => linear(angle, [[0, tone, a * 0.55], [0.4, tone, a * 0.18], [1, tone, 0]]);
  p.add((q) => {
    q.rect(0, 0, w, deep, 0, fall(180));
    q.rect(0, h - deep, w, deep, 0, fall(0));
    q.rect(0, 0, deep, h, 0, fall(90));
    q.rect(w - deep, 0, deep, h, 0, fall(270));
    q.frame(0, 0, w, h, r, 1.8, mix(tone, 0xffffff, 0.75), a);
  });
}

function jagged(from: Pt, to: Pt, rough: number, salt: number, depth = 5): Pt[] {
  let points: Pt[] = [from, to];
  let sway = Math.hypot(to[0] - from[0], to[1] - from[1]) * rough;
  for (let d = 0; d < depth; d++) {
    const next: Pt[] = [points[0]];
    for (let i = 0; i < points.length - 1; i++) {
      const [a, b] = [points[i], points[i + 1]];
      const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
      const len = Math.hypot(dx, dy) || 1;
      const off = (hash(i + d * 64, salt) - 0.5) * 2 * sway;
      next.push([(a[0] + b[0]) / 2 - (dy / len) * off, (a[1] + b[1]) / 2 + (dx / len) * off], b);
    }
    points = next;
    sway *= 0.52;
  }
  return points;
}

export function bolt(q: Pen, from: Pt, to: Pt, width: number, tone: number, alpha: number, salt: number, forks = 3) {
  if (!(alpha > 0.02)) return;
  const main = jagged(from, to, 0.16, salt);
  q.strokes(main, [[width * 7, solid(tone, alpha * 0.1)], [width * 3, solid(tone, alpha * 0.32)], [width, solid(mix(tone, 0xffffff, 0.82), alpha)]]);
  const far = Math.hypot(to[0] - from[0], to[1] - from[1]);
  const lean = Math.atan2(to[1] - from[1], to[0] - from[0]);
  for (let i = 0; i < forks; i++) {
    const root = main[4 + Math.floor(hash(i, salt + 7) * (main.length - 10))];
    const tip = polar(root[0], root[1], lean + (hash(i, salt + 8) - 0.5) * 2.2, far * (0.12 + 0.24 * hash(i, salt + 9)));
    const twig = jagged(root, tip, 0.18, salt + 11 + i, 4);
    q.line(twig, width * 2.2, solid(tone, alpha * 0.24));
    q.taper(twig, width * 0.8, width * 0.15, solid(mix(tone, 0xffffff, 0.7), alpha * 0.85));
  }
}

export const flick = (s: number, rate = 21) => Math.floor(s * rate);

function chamberArt(p: Pen, w: number, h: number): Sprite | undefined {
  const [W, H] = [w * 1.2, h * 1.2];
  return p.sheet('ressonancia-camara', W, H, (q) => {
    const c = W / 2;
    const base = H * 0.75;
    q.rect(0, 0, W, H, 0, linear(180, [[0, 0x04080a, 1], [0.28, 0x111c20, 1], [0.6, 0x203034, 1], [0.76, 0x10191b, 1], [1, 0x040607, 1]]));
    const count = 26;
    const wallX = (a: number) => c + Math.sin(a) * W * 0.6;
    const foot = (a: number) => base - Math.cos(a) * H * 0.07;
    for (let i = 0; i < count; i++) {
      const [a, b] = [(-0.5 + i / count) * PI, (-0.5 + (i + 1) / count) * PI];
      const mid = (a + b) / 2;
      const lit = Math.cos(mid) ** 1.3 * (0.72 + 0.28 * hash(i, 11));
      const [x0, x1] = [wallX(a), wallX(b)];
      q.poly([[x0, 0], [x1, 0], [x1, foot(b)], [x0, foot(a)]], linear(90, [[0, 0x05090a, 1], [0.1, mix(0x0a1113, 0x55706f, lit * 0.9), 1], [0.3, mix(0x0a1113, 0x2c3f42, lit), 1], [0.86, mix(0x080d0f, 0x1b292c, lit), 1], [1, 0x040708, 1]]));
      q.poly([[x0, 0], [x1, 0], [x1, foot(b)], [x0, foot(a)]], linear(180, [[0, 0x020405, 0.92], [0.34, 0x020405, 0.3], [0.7, 0x020405, 0], [1, 0x020405, 0.6]]));
      if (i % 5 === 2) {
        const x = (x0 + x1) / 2;
        const wide = Math.max((x1 - x0) * 0.16, 0.8);
        q.add(() => {
          q.blob(x, H * 0.46, (x1 - x0) * 2.4, H * 0.24, amber, 0.2 * (0.4 + lit));
          q.blob(x, H * 0.46, (x1 - x0) * 0.7, H * 0.17, amber, 0.4 * (0.4 + lit));
        });
        q.rect(x - wide / 2, H * 0.34, wide, H * 0.24, wide / 2, linear(180, [[0, amber, 0.5], [0.5, 0xfff0cc, 1], [1, amber, 0.5]]));
      }
    }
    const hoop = (v: number, bend: number) => Array.from({ length: 41 }, (_, i): Pt => {
      const a = (-0.5 + i / 40) * PI;
      return [wallX(a), v * H + Math.cos(a) * H * bend];
    });
    for (const [v, bend, thick] of [[0.09, 0.075, 9], [0.27, 0.035, 5], [0.62, -0.03, 6], [0.71, -0.055, 8]]) {
      const run = hoop(v, bend);
      q.line(run, thick, solid(0x060a0b, 0.95));
      q.line(run.map(([x, y]): Pt => [x, y - thick * 0.36]), 1.1, linear(90, [[0, 0x6f8c8a, 0], [0.5, 0x9fc0bc, 0.6], [1, 0x6f8c8a, 0]]));
      for (let i = 2; i < 39; i += 2) q.circle(run[i][0], run[i][1], thick * 0.13, solid(0x7d9a97, 0.5 * Math.cos((-0.5 + i / 40) * PI)));
    }
    q.fill((sh) => {
      sh.moveTo([0, H]);
      for (let i = 0; i <= 40; i++) sh.lineTo([wallX((-0.5 + i / 40) * PI), foot((-0.5 + i / 40) * PI)]);
      sh.lineTo([W, H]);
      sh.close();
    }, linear(180, [[0, 0x1b282a, 1], [0.4, 0x0e1517, 1], [1, 0x040607, 1]]));
    const [fy, rx, ry] = [H * 0.83, W * 0.42, H * 0.095];
    q.fill((sh) => sh.ellipse(c, fy + H * 0.012, rx * 1.05, ry * 1.1), solid(0x030505, 0.9));
    q.fill((sh) => sh.ellipse(c, fy, rx, ry), radial(0.5, 0.4, 1, [[0, 0x5a6d69, 1], [0.35, 0x2a383a, 1], [0.8, 0x141d1f, 1], [1, 0x2f4042, 1]]));
    for (const k of [0.94, 0.7, 0.46, 0.24]) q.line(Pen.ellipsePoints(c, fy, rx * k, ry * k, 0, 0, TAU, 70), 1.2, linear(180, [[0, 0x050808, 0.9], [1, 0x8aa8a4, 0.55]]));
    for (let i = 0; i < 28; i++) q.line([Pen.ellipsePoint(c, fy, rx * 0.46, ry * 0.46, 0, (i / 28) * TAU), Pen.ellipsePoint(c, fy, rx * 0.7, ry * 0.7, 0, (i / 28) * TAU)], 0.9, solid(0x050808, 0.7));
    q.add(() => {
      for (let i = 0; i < 24; i++) {
        const a = (i / 24) * TAU;
        const run = Pen.ellipsePoints(c, fy, rx * 0.82, ry * 0.82, 0, a, a + 0.14, 6);
        q.line(run, 3.4, solid(ember, 0.3));
        q.line(run, 1.5, solid(0xffc76a, 0.85));
      }
      for (let i = 0; i < 4; i++) q.poly([[c + (i - 1.5) * W * 0.05, 0], [c + (i - 1.5) * W * 0.3 - W * 0.07, base], [c + (i - 1.5) * W * 0.3 + W * 0.07, base]], linear(180, [[0, 0xcfe6dc, 0.13], [1, 0xcfe6dc, 0]]));
      q.blob(c, fy, rx * 0.9, ry * 1.5, amber, 0.16);
    });
    for (let i = 0; i < 190; i++) {
      const [x, y] = [W * hash(i, 21), H * 0.74 * hash(i, 22)];
      q.line([[x, y], [x + (hash(i, 23) - 0.5) * 3, y + 3 + 16 * hash(i, 24)]], 0.6, solid(i % 3 ? 0x000000 : 0x9fb8b2, 0.05 + 0.1 * hash(i, 25)));
    }
    q.rect(0, 0, W, H, 0, radial(0.5, 0.5, 1.15, [[0, pitch, 0], [0.5, pitch, 0.08], [0.82, pitch, 0.6], [1, pitch, 0.9]]));
  }, 1);
}

function pylonArt(p: Pen, wide: number, tall: number): Sprite | undefined {
  return p.sheet('ressonancia-haste', wide * 2, tall * 1.1, (q) => {
    const c = wide;
    const half = (v: number) => wide * (0.34 - 0.16 * v + 0.08 * Math.sin(v * PI));
    const skin = (sh: Shape) => {
      const right: Pt[] = Array.from({ length: 15 }, (_, i): Pt => [c + half(i / 14), (i / 14) * tall * 0.86]);
      sh.points([...right, [c + wide * 0.05, tall * 0.98], [c - wide * 0.05, tall * 0.98], ...right.map(([x, y]): Pt => [2 * c - x, y]).reverse()]);
    };
    q.fill(skin, linear(90, [[0, 0x0a1012, 1], [0.2, 0x5d7672, 1], [0.32, 0xc4d8d0, 1], [0.44, 0x4a605f, 1], [0.8, 0x141d20, 1], [0.94, 0x36494a, 1], [1, 0x0a1012, 1]]));
    q.clip(skin, () => {
      q.rect(0, 0, wide * 2, tall, 0, linear(180, [[0, 0x020404, 0.75], [0.3, 0x020404, 0.1], [0.8, 0x020404, 0.1], [1, 0x020404, 0.55]]));
      for (let i = 0; i < 9; i++) {
        const y = tall * (0.1 + i * 0.085);
        q.line(Pen.ellipsePoints(c, y, half(y / tall / 0.86) * 1.02, wide * 0.07, 0, 0, PI, 12), wide * 0.075, solid(0x05090a, 0.8));
        if (i % 3 === 1) q.add(() => {
          const band = Pen.ellipsePoints(c, y + wide * 0.09, half(y / tall / 0.86) * 1.02, wide * 0.07, 0, 0, PI, 12);
          q.line(band, wide * 0.14, solid(ember, 0.5));
          q.line(band, wide * 0.05, solid(0xffe3b0, 1));
        });
      }
    });
    q.add(() => {
      for (const y of [0.185, 0.44, 0.695]) q.blob(c, tall * y, wide * 0.8, wide * 0.42, amber, 0.42);
      q.blob(c, tall * 0.96, wide * 0.5, wide * 0.5, amber, 0.8);
      q.blob(c, tall * 0.965, wide * 0.18, wide * 0.18, 0xffffff, 1);
    });
  }, 1.2);
}

function hubArt(p: Pen, rad: number): Sprite | undefined {
  return p.sheet('ressonancia-rotor', rad * 2.4, rad * 1.5, (q) => {
    const [c, y] = [rad * 1.2, rad * 0.66];
    const steel = linear(90, [[0, 0x070b0d, 1], [0.24, 0x3a4c4d, 1], [0.38, 0xa9c0b9, 1], [0.5, 0x3d5051, 1], [0.8, 0x10181a, 1], [1, 0x2b3b3d, 1]]);
    q.rect(c - rad * 0.24, 0, rad * 0.48, y, 0, steel);
    q.fill((sh) => {
      sh.ellipse(c, y - rad * 0.12, rad, rad * 0.24, 0, PI, TAU);
      sh.lineTo([c + rad, y]);
      sh.ellipse(c, y, rad, rad * 0.24, 0, 0, PI);
      sh.close();
    }, steel);
    q.fill((sh) => sh.ellipse(c, y, rad * 0.98, rad * 0.23), radial(0.5, 0.5, 1, [[0, 0x2c3b3c, 1], [0.6, 0x0d1416, 1], [1, 0x070b0c, 1]]));
    q.line(Pen.ellipsePoints(c, y, rad * 0.98, rad * 0.23, 0, 0, PI, 40), 1.3, linear(90, [[0, 0x9fc0bc, 0], [0.4, 0xe6fff6, 0.8], [1, 0x9fc0bc, 0]]));
    q.add(() => {
      for (let i = 0; i < 20; i++) {
        const [x, z] = Pen.ellipsePoint(c, y, rad * 0.8, rad * 0.18, 0, (i / 20) * TAU);
        q.glow(x, z, rad * 0.05, ember, 0.9);
        q.glow(x, z, rad * 0.02, 0xffffff, 0.9);
      }
    });
    q.fill((sh) => sh.points([[c - rad * 0.32, y], [c + rad * 0.32, y], [c + rad * 0.12, y + rad * 0.46], [c - rad * 0.12, y + rad * 0.46]]), steel);
    q.add(() => {
      q.blob(c, y + rad * 0.48, rad * 0.4, rad * 0.24, amber, 0.8);
      q.blob(c, y + rad * 0.48, rad * 0.15, rad * 0.1, 0xffffff, 1);
    });
  }, 1.2);
}

export function island(q: Pen, x: number, y: number, wide: number, tall: number, salt: number, moss: number, stone: number, haze: number, plants: number) {
  const n = 44;
  const top: Pt[] = [];
  const low: Pt[] = [];
  const spikes = 5;
  for (let i = 0; i <= n; i++) {
    const f = i / n;
    const dome = Math.sin(f * PI);
    const hill = 0.1 * Math.sin(f * 7 + salt) + 0.06 * Math.sin(f * 17 + salt * 2) + 0.03 * Math.sin(f * 41 + salt);
    top.push([x + (f - 0.5) * wide, y - tall * (0.1 + hill) * dome ** 0.7]);
    let drop = 0.16 + 0.05 * hash(i, salt + 2);
    for (let j = 0; j < spikes; j++) {
      const at = 0.16 + (0.68 * (j + 0.5 * hash(j, salt + 3) + 0.25)) / spikes;
      const reach = (0.42 + 0.58 * hash(j, salt + 4)) * (1 - 1.1 * Math.abs(at - 0.5));
      drop = Math.max(drop, reach * Math.max(1 - Math.abs(f - at) / (0.09 + 0.07 * hash(j, salt + 5)), 0) ** 1.35 + 0.12);
    }
    low.push([x + (f - 0.5) * wide * 0.99, y + tall * drop * dome ** 0.5]);
  }
  const rock = (sh: Shape) => sh.points([...top, ...low.slice(1, -1).reverse()]);
  const air = 0x2f8f7c;
  q.fill(rock, linear(180, [[0, mix(moss, stone, 0.35), 1], [0.2, mix(stone, moss, 0.22), 1], [0.55, stone, 1], [1, mix(stone, 0x04100c, 0.6), 1]]));
  q.clip(rock, () => {
    for (let i = 0; i < 120; i++) {
      const [px, py] = [x + (hash(i, salt + 6) - 0.5) * wide, y + (hash(i, salt + 7) ** 1.2 - 0.12) * tall];
      const size = wide * (0.012 + 0.04 * hash(i, salt + 8));
      q.blob(px, py, size * 0.5, size * (1.2 + 1.8 * hash(i, salt + 9)), i % 3 ? 0x020806 : mix(stone, 0xffe9a8, 0.55), i % 3 ? 0.42 : 0.24, 0.16 * (hash(i, salt + 10) - 0.5));
    }
    q.add(() => {
      for (let i = 0; i < 60; i++) {
        const root = top[Math.floor(hash(i, salt + 11) * n)];
        const size = wide * (0.02 + 0.045 * hash(i, salt + 12));
        q.blob(root[0], root[1] + tall * 0.02, size * 1.6, size * 0.6, i % 4 ? moss : mix(moss, 0xfff0b0, 0.6), 0.2 + 0.2 * hash(i, salt + 13));
      }
      q.blob(x + wide * 0.32, y - tall * 0.04, wide * 0.34, tall * 0.3, 0xf2ffc0, 0.3);
    });
    q.rect(x - wide, y - tall, wide * 2, tall * 2.2, 0, linear(180, [[0, air, haze * 0.6], [0.5, air, haze], [1, air, Math.min(haze * 1.7, 0.8)]]));
  });
  q.add(() => {
    q.line(top, Math.max(wide * 0.02, 1), solid(moss, 0.12));
    q.line(top, Math.max(wide * 0.005, 0.5), linear(90, [[0, moss, 0.05], [0.55, mix(moss, 0xffffff, 0.4), 0.3], [0.85, 0xfbffdc, 0.75 - haze * 0.6], [1, moss, 0.1]]));
  });
  for (let i = 0; i < plants; i++) {
    const root = top[4 + Math.floor(hash(i, salt + 14) * (n - 8))];
    const size = tall * (0.1 + 0.2 * hash(i, salt + 15));
    const sway = (hash(i, salt + 16) - 0.5) * size;
    const stem: Pt[] = Array.from({ length: 7 }, (_, j): Pt => [root[0] + sway * (j / 6) ** 2, root[1] + tall * 0.02 - size * (j / 6)]);
    q.taper(stem, Math.max(size * 0.09, 0.6), Math.max(size * 0.025, 0.3), solid(mix(stone, moss, 0.4), 0.95));
    const tone = i % 3 ? 0x6dffcf : 0xffb54a;
    q.add(() => {
      q.glow(stem[6][0], stem[6][1], size * 0.42, tone, 0.55);
      q.glow(stem[6][0], stem[6][1], size * 0.14, mix(tone, 0xffffff, 0.6), 1);
    });
  }
}

export function paintSky(q: Pen, W: number, H: number, gain = 1) {
  q.rect(0, 0, W, H, 0, linear(170, [[0, 0x041420, 1], [0.34, 0x0b3f45, 1], [0.58, 0x1f5a3a, 1], [0.78, 0x8a5a1c, 1], [1, 0x35120f, 1]]));
  const gas = [0x1fae90, 0x7a3fae, 0xe2a53a, 0x57c94a, 0x1a7fa8, 0xc24f6a];
  q.add(() => {
    for (let i = 0; i < 58; i++) {
      const size = H * (0.06 + 0.2 * hash(i, 41));
      q.blob(W * hash(i, 42), H * hash(i, 43), size * (1.2 + 1.6 * hash(i, 44)), size, gas[i % gas.length], (0.1 + 0.2 * hash(i, 45)) * gain, -0.5 + 0.5 * hash(i, 46));
    }
    for (let i = 0; i < 26; i++) {
      const v = i / 25;
      q.blob(W * (0.05 + 0.92 * v), H * (0.62 - 0.42 * v + 0.05 * Math.sin(i * 1.3)), H * 0.16, H * 0.05, i % 3 ? 0x8fe86a : 0xffb75a, 0.17 * gain, -0.45);
    }
    q.blob(W * 0.63, H * 0.31, H * 0.3, H * 0.3, 0xeaffb8, 0.5 * gain);
    q.blob(W * 0.63, H * 0.31, H * 0.09, H * 0.09, 0xffffff, 0.95);
  });
  q.layer({ blend: 'multiply' }, () => {
    for (let i = 0; i < 24; i++) q.blob(W * hash(i, 51), H * hash(i, 52), H * (0.1 + 0.2 * hash(i, 53)), H * (0.02 + 0.045 * hash(i, 54)), i % 2 ? 0x0a4a4a : 0x4a1f3a, 0.42, -0.45);
  });
  for (let i = 0; i < 150; i++) {
    const big = hash(i, 55) ** 4;
    q.circle(W * hash(i, 56), H * 0.8 * hash(i, 57), 0.35 + big * 0.8, solid(i % 3 ? 0xffffff : 0xd8ffc8, 0.3 + 0.6 * hash(i, 58)));
  }
}

const skyArt = (p: Pen, size: number) => p.sheet('ressonancia-ceu', size, size, (q) => paintSky(q, size, size, 0.42), 1);

const farArt = (p: Pen, size: number) => p.sheet('ressonancia-ilhas-longe', size, size, (q) => {
  for (const [i, [x, y, wide]] of ([[0.24, 0.3, 0.13], [0.78, 0.47, 0.17], [0.52, 0.2, 0.08], [0.36, 0.58, 0.12], [0.88, 0.24, 0.09]] as [number, number, number][]).entries()) island(q, size * x, size * y, size * wide, size * wide * 0.6, 900 + i * 20, 0x6fae86, 0x1f4a44, 0.5, 0);
}, 1);

const nearArt = (p: Pen, size: number) => p.sheet('ressonancia-ilhas-perto', size, size, (q) => {
  island(q, size * 0.3, size * 0.7, size * 0.46, size * 0.3, 1010, 0x7f9a3e, 0x2a2a1a, 0.1, 9);
  island(q, size * 0.8, size * 0.63, size * 0.3, size * 0.2, 1040, 0x94803a, 0x2b2317, 0.14, 6);
  island(q, size * 0.62, size * 0.4, size * 0.16, size * 0.1, 1070, 0x769a50, 0x22352a, 0.26, 3);
}, 1.1);

const longStroke: Pt[] = [[-0.45, -0.61], [-0.1, -0.61], [0.3, 0.35], [0.49, 0.27], [0.555, 0.43], [0.2, 0.585], [-0.215, -0.43], [-0.45, -0.43]];
const shortLeg: Pt[] = [[-0.085, -0.12], [0.02, 0.13], [-0.255, 0.6], [-0.475, 0.6]];
const longRun: Pt[] = [[-0.45, -0.52], [-0.157, -0.52], [0.25, 0.465], [0.52, 0.35]];
const legRun: Pt[] = [[-0.03, 0.005], [-0.365, 0.6]];

export function emblemArt(p: Pen, rad: number, name = 'emblema'): Sprite | undefined {
  const size = rad * 3.2;
  return p.sheet(`ressonancia-${name}`, size, size, (q) => q.placed(size / 2, size / 2, rad, 0, () => {
    q.outline((sh) => sh.circle(0, 0, 0.9), 0.17, solid(0xffffff, 1));
    q.poly(longStroke, solid(0xffffff, 1));
    q.poly(shortLeg, solid(0xffffff, 1));
    q.layer({ blend: 'source-atop' }, () => {
      q.rect(-1.1, -1.1, 2.2, 2.2, 0, linear(160, [[0, 0xffd98a, 1], [0.34, 0xffa02c, 1], [0.7, 0xf4700f, 1], [1, 0xb93c08, 1]]));
      for (let i = 0; i < 46; i++) {
        const [x, y] = polar(0, 0, hash(i, 61) * TAU, 0.2 + 0.8 * hash(i, 62));
        q.blob(x, y, 0.08 + 0.16 * hash(i, 63), 0.04 + 0.08 * hash(i, 64), i % 2 ? 0xffe9b8 : 0xc2420a, 0.2 + 0.25 * hash(i, 65), hash(i, 66) * PI);
      }
      q.layer({ alpha: 0.75 }, () => {
        q.line(Pen.ellipsePoints(0, 0, 0.965, 0.965, 0, PI * 0.95, PI * 1.72, 60), 0.022, linear(90, [[0, 0xfffbe8, 0.2], [0.4, 0xfffbe8, 1], [1, 0xfffbe8, 0]]));
        q.line(Pen.ellipsePoints(0, 0, 0.832, 0.832, 0, -0.1, PI * 0.72, 60), 0.018, linear(90, [[0, 0xfff0c4, 0], [0.6, 0xfff0c4, 0.9], [1, 0xfff0c4, 0.2]]));
        q.line([[-0.44, -0.597], [-0.108, -0.597], [0.292, 0.36]], 0.024, solid(0xfffbe8, 1));
        q.line([[-0.082, -0.1], [-0.46, 0.585]], 0.02, solid(0xfffbe8, 0.9));
      });
    });
    q.layer({ blend: 'destination-over' }, () => {
      for (let i = 0; i < 14; i++) q.outline((sh) => sh.circle(0, 0, 0.9), 0.18 + i * 0.03, solid(ember, 0.075));
      q.blob(0, 0, 1.55, 1.55, ember, 0.5);
    });
  }), 1.2);
}

function orbArt(p: Pen, rad: number): Sprite | undefined {
  const size = rad * 2.6;
  return p.sheet('ressonancia-orbe', size, size, (q) => q.placed(size / 2, size / 2, rad, 0, () => q.add(() => {
    q.blob(0, 0, 1.28, 1.28, toxic, 0.6);
    q.fill((sh) => sh.circle(0, 0, 0.8), radial(0.5, 0.5, 1, [[0, 0xffffff, 1], [0.24, 0xeaffc8, 0.95], [0.5, acid, 0.7], [0.82, toxic, 0.4], [0.95, 0xc8ff8a, 0.75], [1, acid, 0]]));
    for (let i = 0; i < 34; i++) {
      const a = hash(i, 71) * TAU;
      q.line(jagged(polar(0, 0, a, 0.12), polar(0, 0, a + (hash(i, 72) - 0.5) * 0.9, 0.55 + 0.5 * hash(i, 73)), 0.2, 74 + i, 3), 0.012, solid(pale, 0.3 + 0.5 * hash(i, 75)));
    }
  })), 1.1);
}

function crystal(p: Pen, x: number, y: number, size: number, spin: number, lean: number, slim: number, charge: number, alpha: number) {
  const [lit, core, deep] = [mix(0xfff0b4, 0xf0ffd0, charge), mix(0xffa92e, 0x86ff48, charge), mix(0x7a2c06, 0x0f6a1c, charge)];
  p.placed(x, y, size, lean, (q) => {
    const at = (i: number, level: number, rad: number): [number, number, number] => {
      const a = spin + (i / 6) * TAU;
      const z = Math.sin(a) * rad;
      return [Math.cos(a) * rad, level + z * 0.2, z];
    };
    const faces: { z: number; points: Pt[]; light: number; end: number }[] = [];
    for (let i = 0; i < 6; i++) {
      const [a, b, c, d] = [at(i, -0.42, slim), at(i + 1, -0.42, slim), at(i + 1, 0.36, slim * 0.92), at(i, 0.36, slim * 0.92)];
      const facing = spin + ((i + 0.5) / 6) * TAU;
      const light = clamp(0.5 + 0.5 * Math.cos(facing + 2.2), 0, 1);
      const flat = ([px, py]: [number, number, number]): Pt => [px, py];
      const depth = Math.sin(facing);
      faces.push({ z: depth, points: [flat(a), flat(b), flat(c), flat(d)], light, end: 0 }, { z: depth, points: [flat(a), flat(b), [0.03, -1]], light: clamp(light + 0.18, 0, 1), end: 1 }, { z: depth, points: [flat(d), flat(c), [-0.02, 0.84]], light: light * 0.6, end: 2 });
    }
    faces.sort((a, b) => a.z - b.z);
    for (const face of faces) {
      const front = face.z > 0;
      const tone = mix(deep, core, 0.25 + 0.75 * face.light);
      q.poly(face.points, linear(face.end === 2 ? 180 : 200, [[0, mix(tone, lit, face.light * 0.8), alpha * (front ? 0.74 : 0.9)], [0.55, tone, alpha * (front ? 0.62 : 0.9)], [1, mix(deep, tone, 0.4), alpha * (front ? 0.82 : 0.9)]]));
      if (front) q.add(() => q.line([...face.points, face.points[0]], 0.014, solid(lit, alpha * (0.1 + 0.42 * face.light))));
    }
    q.add(() => {
      q.blob(0, -0.05, slim * 0.8, 0.62, core, alpha * 0.6);
      q.blob(-0.03, -0.12, slim * 0.34, 0.42, 0xffffff, alpha * (0.42 + 0.5 * charge));
    });
  });
}

const digitRuns: Pt[][][] = [
  [[[0.08, 0], [0.92, 0], [1, 0.08], [1, 0.92], [0.92, 1], [0.08, 1], [0, 0.92], [0, 0.08], [0.08, 0]]],
  [[[0.3, 0.14], [0.62, 0], [0.62, 1]]],
  [[[0, 0], [0.92, 0], [1, 0.08], [1, 0.46], [0, 0.56], [0, 1], [1, 1]]],
  [[[0, 0], [0.92, 0], [1, 0.08], [1, 0.92], [0.92, 1], [0, 1]], [[0.25, 0.5], [1, 0.5]]],
  [[[0, 0], [0, 0.56], [1, 0.56]], [[0.86, 0], [0.86, 1]]],
  [[[1, 0], [0, 0], [0, 0.46], [0.92, 0.46], [1, 0.54], [1, 0.92], [0.92, 1], [0, 1]]],
  [[[1, 0], [0.08, 0], [0, 0.08], [0, 0.92], [0.08, 1], [0.92, 1], [1, 0.92], [1, 0.48], [0, 0.48]]],
  [[[0, 0], [1, 0], [0.42, 1]]],
  [[[0.08, 0], [0.92, 0], [1, 0.08], [1, 0.92], [0.92, 1], [0.08, 1], [0, 0.92], [0, 0.08], [0.08, 0]], [[0, 0.5], [1, 0.5]]],
  [[[1, 0.52], [0, 0.52], [0, 0.08], [0.08, 0], [0.92, 0], [1, 0.08], [1, 0.92], [0.92, 1], [0, 1]]],
];

function lit(q: Pen, run: Pt[], width: number, tone: number, alpha: number) {
  q.line(run, width * 3.4, solid(tone, alpha * 0.14));
  q.line(run, width * 1.9, solid(tone, alpha * 0.3));
  q.line(run, width, solid(mix(tone, 0xffffff, 0.35), alpha));
}

function readout(q: Pen, value: number, x: number, y: number, tall: number, tone: number, alpha: number) {
  const wide = tall * 0.52;
  const text = String(Math.round(value));
  for (let i = 0; i < 3; i++) {
    const mark = text[i - (3 - text.length)];
    const left = x + i * wide * 1.5;
    const place = ([a, b]: Pt): Pt => [left + a * wide + (1 - b) * tall * 0.06, y + b * tall];
    if (mark === undefined) {
      for (const run of digitRuns[8]) q.line(run.map(place), tall * 0.1, solid(tone, alpha * 0.1));
      continue;
    }
    for (const run of digitRuns[Number(mark)]) lit(q, run.map(place), tall * 0.115, tone, alpha);
  }
}

function vitals(s: number): number {
  if (s < contact) return 100 * smooth(span(s, 0.14, 0.52));
  if (s < ignite) return [100, 71, 38, 9][[1.16, 1.46, tear].filter((at) => s >= at).length] - 3 * hash(flick(s, 12), 81);
  return 9 + 91 * outCubic(span(s, ignite, ignite + 0.26));
}

function visor(scene: Scene) {
  const { p, s, w, h, cx, cy, u, m } = scene;
  const boot = span(s, 0.06, 0.36);
  const show = boot * (1 - span(s, dockFrom - 0.02, dockFrom + 0.24));
  if (!(show > 0.01)) return;
  const life = vitals(s);
  const chaos = s > contact && s < forge ? 1 : 0;
  const blink = s < 0.4 ? (hash(flick(s, 26), 82) > 0.35 ? 1 : 0.25) : chaos ? (hash(flick(s, 18), 83) > 0.18 ? 1 : 0.3) : 1;
  const a = show * blink * 0.95;
  const tear2 = chaos ? (hash(flick(s, 16), 84) - 0.5) * 9 * u * (hash(flick(s, 16), 85) > 0.6 ? 1 : 0.15) : 0;
  const tone = life < 25 ? 0xff3a1c : amber;
  const [pad, tall] = [15 * u, 19 * u];
  const base = h - pad - tall;
  const paint = (dx: number, hue: number, gain: number) => p.add((q) => q.translated(dx, 0, () => {
    const [ix, iy, arm] = [pad + 8 * u, base + tall / 2, 7 * u];
    lit(q, [[ix - arm, iy], [ix + arm, iy]], 4.2 * u, hue, a * gain);
    lit(q, [[ix, iy - arm], [ix, iy + arm]], 4.2 * u, hue, a * gain);
    readout(q, life, pad + 23 * u, base, tall, hue, a * gain);
    const right = w - pad - 44 * u;
    readout(q, s < contact ? life : s < ignite ? 0 : life, right, base, tall, hue, a * gain);
    const shield: Pt[] = [[right - 22 * u, base + 1 * u], [right - 8 * u, base + 1 * u], [right - 8 * u, base + 11 * u], [right - 15 * u, base + tall], [right - 22 * u, base + 11 * u], [right - 22 * u, base + 1 * u]];
    lit(q, shield, 1.8 * u, hue, a * gain);
    q.poly(shield, solid(hue, a * gain * 0.28));
  }));
  paint(tear2, tone, 1);
  if (chaos) {
    paint(tear2 + 3 * u, 0xff2a10, 0.35);
    paint(tear2 - 3 * u, toxic, 0.35);
  }
  p.add((q) => {
    const far = m * (0.46 - 0.05 * outCubic(boot)) * (1 + 0.04 * chaos * Math.sin(s * 50));
    const turn = s * 0.5;
    for (let i = 0; i < 4; i++) {
      const mid = turn + (i / 4) * TAU;
      q.arc(cx, cy, far, mid - 0.3 * boot, mid + 0.3 * boot, 1.2 * u, solid(tone, a * 0.55));
      q.arc(cx, cy, far + 5 * u, mid - 0.06, mid + 0.06, 2.6 * u, solid(tone, a * 0.8));
    }
    for (const [sx, sy] of [[-1, -1], [1, -1]]) {
      const [x, y] = [sx < 0 ? pad : w - pad, pad];
      q.line([[x, y + 13 * u], [x, y], [x - sx * 13 * u, y]], 1.4 * u, solid(tone, a * 0.8));
    }
    const beat: Pt[] = [];
    for (let i = 0; i <= 46; i++) {
      const f = i / 46;
      const phase = (f * 2.4 - s * 1.5 + 40) % 1;
      const spike = Math.exp(-(((phase - 0.5) / 0.035) ** 2)) - 0.45 * Math.exp(-(((phase - 0.58) / 0.04) ** 2));
      beat.push([pad + 20 * u + f * 74 * u, pad + 9 * u - spike * (chaos ? 13 : 8) * u + (chaos ? (hash(i, flick(s, 24)) - 0.5) * 6 * u : 0)]);
    }
    q.line(beat, 1.1 * u, linear(90, [[0, tone, 0], [0.7, tone, a * 0.7], [1, 0xffffff, a]]));
    if (chaos && hash(flick(s, 7), 86) > 0.3) {
      const [x, y, r] = [w - pad - 24 * u, pad + 13 * u, 11 * u];
      const sign: Pt[] = [[x, y - r], [x + r * 1.05, y + r * 0.8], [x - r * 1.05, y + r * 0.8], [x, y - r]];
      lit(q, sign, 2 * u, 0xff3a1c, a);
      lit(q, [[x, y - r * 0.32], [x, y + r * 0.22]], 2 * u, 0xff3a1c, a);
      q.circle(x, y + r * 0.52, 1.3 * u, solid(0xffd0b8, a));
    }
  });
  if (boot < 1) p.add((q) => q.rect(0, h * boot - 26 * u, w, 26 * u, 0, linear(180, [[0, amber, 0], [0.9, amber, 0.2], [1, 0xffe0b0, 0.7]])));
  for (let y = 0; y < h; y += 3) p.rect(0, y, w, 1, 0, solid(0x000000, 0.1 * show));
}

function shaken(scene: Scene, draw: (q: Pen) => void) {
  const { p, s, cx, cy, u } = scene;
  const force = s < contact ? 0.25 * span(s, 0.5, contact) : Math.max(span(s, contact, tear) * 0.8, pulse(s, contact, 5) * 1.1) * (1 - span(s, collapse, forge)) + pulse(s, tear, 6) * 1.4;
  const n = s * 34;
  const [dx, dy] = [Math.sin(n) * 4.6 * u * force, Math.cos(n * 1.31) * 4.2 * u * force];
  p.placed(cx + dx, cy + dy, 1 + 0.045 * span(s, 0, tear), 0.012 * Math.sin(n * 0.7) * force, (q) => q.translated(-cx, -cy, draw));
}

function spinAt(s: number): number {
  const v = Math.max(s, 0);
  return 0.6 + 0.9 * v + 2.4 * v ** 2.6;
}

function machine(scene: Scene, art: Art, front: boolean) {
  const { p, s, cx, cy, m } = scene;
  const [top, rad] = [cy - m * 0.42, m * 0.335];
  const speed = 0.9 + 6.2 * Math.max(s, 0) ** 1.6;
  const ghosts = clamp(Math.floor(speed / 4), 1, 4);
  const arms: { x: number; y: number; z: number; a: number }[] = [];
  for (let i = 0; i < 3; i++) for (let g = 0; g < ghosts; g++) {
    const at = spinAt(s) + (i / 3) * TAU - g * speed * 0.011;
    arms.push({ x: cx + Math.cos(at) * rad, y: top + Math.sin(at) * rad * 0.2, z: Math.sin(at), a: (g === 0 ? 1 : 0.5) / (g === 0 ? 1 : g + 0.6) });
  }
  arms.sort((a, b) => a.z - b.z);
  for (const arm of arms) {
    if (arm.z >= 0 !== front) continue;
    const scale = 1 + 0.2 * arm.z;
    const tall = art.pylon?.h ?? 0;
    p.placed(arm.x, arm.y, scale, 0, (q) => q.stamp(art.pylon, -(art.pylon?.w ?? 0) / 2, 0, arm.a));
    if (arm.z < 0) p.placed(arm.x, arm.y, scale, 0, (q) => q.rect(-(art.pylon?.w ?? 0) * 0.17, 0, (art.pylon?.w ?? 0) * 0.34, tall * 0.8, 0, solid(0x070c0e, 0.45 * -arm.z * arm.a)));
  }
  if (front) p.stamp(art.hub, cx - (art.hub?.w ?? 0) / 2, top - (art.hub?.h ?? 0) * 0.46);
}

function beam(scene: Scene) {
  const { p, s, cx, cy, u, m, h } = scene;
  const on = span(s, 0.46, 0.62) * (0.8 + 0.2 * Math.sin(s * 70));
  if (!(on > 0)) return;
  const wild = span(s, contact, contact + 0.12);
  const tone = mix(amber, acid, wild);
  const wide = (3 + 3 * span(s, 0.6, contact) + wild * (10 + 7 * hash(flick(s, 30), 91))) * u;
  const [top, low] = [cy - m * 0.24, h * 1.02 * 0.8 + cy * 0.08];
  p.add((q) => {
    for (const [k, a] of [[7, 0.1], [3.6, 0.2], [1.8, 0.5]]) q.rect(cx - (wide * k) / 2, top, wide * k, low - top, 0, linear(90, [[0, tone, 0], [0.5, tone, a * on], [1, tone, 0]]));
    q.rect(cx - wide * 0.4, top, wide * 0.8, low - top, wide * 0.4, solid(0xffffff, 0.9 * on));
    q.blob(cx, low, m * 0.3, m * 0.07, tone, 0.7 * on);
    q.blob(cx, top, m * 0.12, m * 0.07, tone, 0.9 * on);
    for (let i = 0; i < 16; i++) {
      const v = (s * (1.2 + hash(i, 92)) + hash(i, 93)) % 1;
      const a = v * 14 + i;
      q.glow(cx + Math.cos(a) * wide * 2.4, low - (low - top) * v, 2.6 * u, tone, on * Math.sin(v * PI));
    }
  });
}

const crystalY = (scene: Scene) => scene.cy + scene.m * (0.1 + 0.42 * (1 - outCubic(span(scene.s, 0.26, contact - 0.06))));

function specimen(scene: Scene) {
  const { p, s, cx, u, m } = scene;
  const show = span(s, 0.26, 0.5);
  if (!(show > 0)) return;
  const charge = span(s, contact, contact + 0.2);
  const y = crystalY(scene) + Math.sin(s * 3) * 2 * u;
  const size = m * 0.17 * (1 + 0.14 * pulse(s, contact, 6));
  const spin = s * 1.6 + 5 * charge * (s - contact);
  const tone = mix(amber, acid, charge);
  p.add((q) => {
    q.blob(cx, y, size * 2.6, size * 2.6, tone, (0.34 + 0.4 * charge) * show);
    q.blob(cx, y, size * 1.2, size * 1.5, mix(tone, 0xffffff, 0.4), (0.24 + 0.4 * charge) * show);
  });
  for (const [ox, oy, k, lean, slim] of [[-0.5, 0.34, 0.5, -0.62, 0.3], [0.52, 0.36, 0.56, 0.56, 0.28], [0.2, 0.6, 0.4, 0.95, 0.32]]) crystal(p, cx + ox * size * (1 + 0.4 * charge), y + oy * size, size * k, spin * 0.8 + ox * 5, lean, slim, charge, show);
  crystal(p, cx, y, size, spin, 0.06 * Math.sin(s * 2), 0.36, charge, show);
}

function arcs(scene: Scene) {
  const { p, s, w, h, cx, cy, u, m, gate } = scene;
  if (s < contact || s > collapse + 0.1) return;
  const open = s >= tear;
  const power = open ? 1 - span(s, collapse, collapse + 0.1) : span(s, contact, contact + 0.06);
  const count = open ? 9 : 4 + Math.floor(9 * span(s, contact, tear));
  const y = crystalY(scene);
  p.add((q) => {
    for (let i = 0; i < count; i++) {
      const step = flick(s + i * 0.017, 17);
      const seed = 1200 + i * 37 + step * 13;
      if (hash(i, step) < 0.22) continue;
      const a = hash(i, step + 400) * TAU;
      const from = open ? polar(cx, cy, a, gate * 0.99) : polar(cx, y, a, m * 0.05);
      const to: Pt = [clamp(cx + Math.cos(a) * w * 0.75, -6, w + 6), clamp(cy + Math.sin(a) * h * 0.7, -6, h + 6)];
      bolt(q, from, to, (1 + 1.3 * hash(i, step + 401)) * u, acid, power * (0.6 + 0.4 * hash(i, step + 402)), seed, 3);
      q.glow(to[0], to[1], 34 * u, acid, power * 0.7);
      q.glow(to[0], to[1], 9 * u, 0xffffff, power * 0.9);
    }
  });
}

function orbs(scene: Scene, art: Sprite | undefined) {
  const { p, s, w, h, u } = scene;
  if (!art || s < contact || s > collapse) return;
  const spots: Pt[] = [[0.17, 0.3], [0.84, 0.62], [0.8, 0.2], [0.2, 0.74], [0.12, 0.52], [0.9, 0.4]];
  for (const [i, [x, y]] of spots.entries()) {
    const life = span(s, contact + 0.08 + i * 0.12, contact + 0.62 + i * 0.12);
    if (!(life > 0 && life < 1)) continue;
    const size = (life < 0.25 ? outBack(life / 0.25) : 1 - span(life, 0.75, 1) ** 2) * (0.6 + 0.35 * hash(i, 101));
    const at: Pt = [w * x, h * y];
    p.add((q) => {
      q.stampAt(art, at[0], at[1], Math.max(size, 0.01), s * 5 + i, 0.95);
      for (let j = 0; j < 3; j++) bolt(q, at, polar(at[0], at[1], hash(i * 3 + j, flick(s, 18)) * TAU, 44 * u * size), 0.8 * u, acid, 0.8 * size, 1700 + i * 31 + j * 7 + flick(s, 18) * 11, 1);
    });
  }
}

function sparks(scene: Scene) {
  const { p, s, cx, cy, u, m, h } = scene;
  p.add((q) => {
    for (let i = 0; i < 84; i++) {
      const late = i % 2 === 0;
      const born = late ? ignite - 0.02 + 0.1 * hash(i, 111) : contact + 0.1 + 0.75 * hash(i, 111);
      const age = s - born;
      const life = 0.45 + 0.6 * hash(i, 112);
      if (!(age > 0 && age < life)) continue;
      const a = late ? hash(i, 113) * TAU : PI * (0.15 + 0.7 * hash(i, 113));
      const from: Pt = late ? polar(cx, cy, a, m * 0.3) : [cx + (hash(i, 114) - 0.5) * m * 0.6, cy - m * 0.34];
      const v = (late ? 150 + 260 * hash(i, 115) : 50 + 90 * hash(i, 115)) * u;
      const at = (t: number): Pt => {
        const y = from[1] + Math.sin(a) * v * t * 0.8 + 330 * u * t * t;
        return [from[0] + Math.cos(a) * v * t, y > h - 3 * u ? 2 * (h - 3 * u) - y : y];
      };
      const [head, tail] = [at(age), at(Math.max(age - 0.035, 0))];
      const glow = (1 - age / life) ** 0.8;
      q.taper([tail, head], 0.2 * u, 1.9 * u, solid(0xffdc9a, glow));
      q.glow(head[0], head[1], 5 * u, ember, glow * 0.7);
    }
  });
}

function gateway(scene: Scene, art: Art) {
  const { p, s, cx, cy, u, m, gate } = scene;
  if (!(gate > 1)) return;
  const wobble = (k: number, salt: number, amp: number) => Array.from({ length: 48 }, (_, i): Pt => polar(cx, cy, (i / 48) * TAU, gate * k * (1 + amp * Math.sin(i * 0.78 + s * 9 + salt) + amp * (hash(i, salt + flick(s, 20)) - 0.5) * 1.6)));
  const rim = wobble(1, 3, 0.014);
  const flight = span(s, tear, collapse);
  p.clip((sh) => sh.smooth(rim), () => {
    const size = m * 1.05;
    p.stampAt(art.sky, cx, cy, 1.02 + 0.16 * flight, -0.05 + 0.08 * flight);
    p.stampAt(art.far, cx - 4 * u * flight, cy, 1 + 0.3 * flight, -0.02);
    p.add((q) => {
      for (let i = 0; i < 9; i++) q.placed(cx + size * 0.13, cy - size * 0.19, 1, 0.5 + i * 0.26 + 0.05 * Math.sin(s * 3 + i), (z) => z.poly([[0, 0], [size * 0.9, -size * 0.03], [size * 0.9, size * 0.04]], linear(90, [[0, 0xf4ffd0, 0.16], [1, acid, 0]])));
    });
    p.stampAt(art.near, cx + 5 * u * flight, cy + 8 * u * flight, 0.94 + 0.55 * flight ** 1.3, 0.03 * flight);
    for (let i = 0; i < 22; i++) {
      const v = (hash(i, 121) + flight * (0.5 + 0.5 * hash(i, 122))) % 1;
      const [x, y] = polar(cx, cy, hash(i, 123) * TAU, gate * 1.1 * v ** 1.5);
      const r = (0.8 + 7 * v * v * hash(i, 124)) * u;
      p.placed(x, y, r, s * 3 + i, (q) => {
        q.poly([[-1, -0.3], [-0.2, -0.9], [0.9, -0.5], [1, 0.4], [0.1, 0.9], [-0.8, 0.5]], linear(150, [[0, 0xc8c96a, 1], [0.4, 0x4b4a2c, 1], [1, 0x14130c, 1]]));
      });
    }
    p.fill((sh) => sh.circle(cx, cy, gate * 1.04), radial(0.5, 0.5, 1, [[0, 0x062a10, 0], [0.55, 0x062a10, 0], [0.8, 0x0a4a18, 0.5], [0.93, toxic, 0.8], [1, pale, 1]]));
    p.rect(0, 0, p.w, p.h, 0, solid(0xeaffd0, (1 - span(s, tear, tear + 0.2)) ** 1.5));
  });
  p.add((q) => {
    softRing(q, cx, cy, gate, 74 * u, toxic, 0.6);
    softRing(q, cx, cy, gate, 22 * u, acid, 0.9);
    for (let i = 0; i < 4; i++) {
      const loop = wobble(1 + (i - 1.5) * 0.018, 11 + i * 7, 0.03);
      q.line([...loop, loop[0]], (i % 2 ? 0.9 : 1.7) * u, solid(i % 2 ? acid : 0xf4ffe6, 0.9));
    }
  });
}

function partial(points: Pt[], k: number): Pt[] {
  const lens = points.slice(1).map((b, i) => Math.hypot(b[0] - points[i][0], b[1] - points[i][1]));
  let left = lens.reduce((a, b) => a + b, 0) * clamp(k, 0, 1);
  const out: Pt[] = [points[0]];
  for (let i = 0; i < lens.length; i++) {
    if (left >= lens[i]) {
      out.push(points[i + 1]);
      left -= lens[i];
      continue;
    }
    out.push([points[i][0] + ((points[i + 1][0] - points[i][0]) * left) / lens[i], points[i][1] + ((points[i + 1][1] - points[i][1]) * left) / lens[i]]);
    break;
  }
  return out;
}

export const cornerAt = (w: number, h: number, u: number): Pt => [w - 25 * u, h - 25 * u];
export const cornerSize = 13;

function insignia(scene: Scene, art: Sprite | undefined, rad: number) {
  const { p, s, w, h, cx, cy, u, reach } = scene;
  if (s < forge - 0.06) return;
  const heat = 1 - span(s, ignite, ignite + 0.4);
  const move = smooth(span(s, dockFrom, dockTo));
  const to = cornerAt(w, h, u);
  const bow = Math.sin(move * PI) * h * 0.1;
  const [x, y] = [cx + (to[0] - cx) * move, cy + (to[1] - cy) * move - bow];
  const size = rad * (1 + 0.1 * pulse(s, ignite, 7)) * (1 - move) + cornerSize * u * move;
  const seedling = Math.sin(clamp(span(s, forge - 0.06, forge + 0.22), 0, 1) * PI);
  p.add((q) => {
    q.blob(cx, cy, reach * 0.95, reach * 0.95, amber, 0.5 * seedling);
    q.blob(cx, cy, reach * 0.14 * seedling, reach * 0.14 * seedling, 0xffffff, seedling);
  });
  if (s < ignite + 0.06) {
    const k = smooth(span(s, forge, ignite));
    const arc = Pen.ellipsePoints(0, 0, 0.9, 0.9, 0, -PI / 2, -PI / 2 + TAU, 64);
    const runs = [partial(arc, k), [arc[0], arc[0]], partial(longRun, span(k, 0.1, 0.92)), partial(legRun, span(k, 0.5, 1))].filter((run) => run.length > 1);
    p.add((q) => {
      for (const [i, run] of runs.entries()) {
        const line = run.map(([a, b]): Pt => [x + a * rad, y + b * rad]);
        for (let j = 0; j < 12; j++) q.line(line, rad * (0.62 - j * 0.042), solid(j < 6 ? ember : amber, 0.035 + j * 0.012));
        q.line(line, rad * 0.12, solid(0xffd08a, 0.6));
        q.line(line, rad * 0.07, solid(0xfff6dc, 1));
        if (k >= 1) continue;
        const tip = line[line.length - 1];
        q.glow(tip[0], tip[1], 30 * u, amber, 0.9);
        q.glow(tip[0], tip[1], 11 * u, 0xffffff, 1);
        for (let j = 0; j < 3; j++) bolt(q, tip, polar(tip[0], tip[1], hash(i * 3 + j, flick(s, 24)) * TAU, (26 + 40 * hash(j, flick(s, 24) + 9)) * u), 0.9 * u, j ? amber : acid, 0.9, 2100 + i * 17 + j * 5 + flick(s, 24) * 3, 1);
      }
    });
  }
  const solidness = span(s, ignite - 0.05, ignite + 0.05);
  if (solidness > 0 && s < dockTo + 0.02) {
    const trail = Math.sin(move * PI);
    for (let i = 3; i > 0; i--) if (trail > 0.05) {
      const back = smooth(span(s - i * 0.028, dockFrom, dockTo));
      p.add((q) => q.stampAt(art, cx + (to[0] - cx) * back, cy + (to[1] - cy) * back - Math.sin(back * PI) * h * 0.1, (rad * (1 - back) + cornerSize * u * back) / rad, 0, (0.22 * trail) / i));
    }
    p.stampAt(art, x, y, size / rad, 0, solidness);
    if (heat > 0.01) p.add((q) => {
      q.stampAt(art, x, y, size / rad, 0, heat);
      q.stampAt(art, x, y, size / rad, 0, heat ** 2);
      q.blob(x, y, size * 2.4, size * 2.4, amber, 0.55 * heat);
    });
  }
  const wave1 = span(s, ignite, ignite + 0.62);
  if (wave1 > 0 && wave1 < 1) p.add((q) => {
    const far = rad * 0.9 + reach * 1.25 * outCubic(wave1);
    const a = (1 - wave1) ** 1.7;
    softRing(q, cx, cy, far, 64 * u, ember, a * 0.9);
    softRing(q, cx, cy, far, 16 * u, 0xffd28a, a * 0.9);
    q.conicRing(cx, cy, far, 1.6 * u, (v) => [0xfff3d6, a * (0.4 + 0.6 * Math.sin(v * TAU * 5 + 1) ** 2)]);
    for (let i = 0; i < 22; i++) {
      const at = (i / 22) * TAU + hash(i, 131) * 0.3;
      const [n, f] = [rad * 1.05 + reach * 0.75 * outCubic(wave1) * (0.5 + hash(i, 132)), reach * 0.22 * (1 - wave1) * (0.4 + hash(i, 133))];
      q.taper([polar(cx, cy, at, n), polar(cx, cy, at, n + f)], 0.3 * u, 2 * u, solid(i % 5 ? 0xffbf66 : pale, a * 0.7));
    }
  });
  const landed = span(s, dockTo, dockTo + 0.36);
  if (landed > 0 && landed < 1) p.add((q) => {
    const a = (1 - landed) ** 1.6;
    softRing(q, to[0], to[1], u * (12 + 44 * outCubic(landed)), 12 * u, amber, a);
    q.glow(to[0], to[1], 36 * u, amber, a * 0.8);
    for (let i = 0; i < 3; i++) bolt(q, to, polar(to[0], to[1], PI + (i / 2) * (PI / 2), 66 * u * (0.7 + 0.5 * hash(i, flick(s)))), 0.9 * u, acid, a, 2400 + i * 9 + flick(s) * 7, 2);
  });
}

function crawl(scene: Scene) {
  const { p, s, w, h, u } = scene;
  const show = span(s, ignite, ignite + 0.1) * (1 - span(s, 3.7, 4.2));
  if (!(show > 0.02)) return;
  p.add((q) => {
    for (let i = 0; i < 6; i++) {
      const step = flick(s + i * 0.021, 15);
      if (hash(i, step + 31) < 0.35) continue;
      const along = hash(i, step + 32);
      const vertical = i % 2 === 0;
      const side = hash(i, step + 33) > 0.5;
      const len = 0.16 + 0.26 * hash(i, step + 34);
      const [a, b]: Pt[] = vertical ? [[side ? 1 : w - 1, h * along], [side ? 1 : w - 1, h * Math.min(along + len, 1)]] : [[w * along, side ? 1 : h - 1], [w * Math.min(along + len, 1), side ? 1 : h - 1]];
      bolt(q, a, b, 1 * u, acid, show * 0.8, 2600 + i * 29 + step * 3, 2);
    }
  });
}

const recipes: ((p: Pen, scene: Scene, art: Art) => Sprite | undefined)[] = [
  (p, { w, h }, art) => (art.chamber = chamberArt(p, w, h)),
  (p, { m }, art) => (art.pylon = pylonArt(p, m * 0.085, m * 0.5)),
  (p, { m }, art) => (art.hub = hubArt(p, m * 0.4)),
  (p, { u }, art) => (art.orb = orbArt(p, 40 * u)),
  (p, { m }, art) => (art.sky = skyArt(p, m * 1.05)),
  (p, { m }, art) => (art.far = farArt(p, m * 1.05)),
  (p, { m }, art) => (art.near = nearArt(p, m * 1.05)),
  (p, { m }, art) => (art.emblem = emblemArt(p, m * 0.31)),
];

const flying = new Map<string, [number, number]>();
const sizeKey = (p: Pen) => `${Math.round(p.w)}x${Math.round(p.h)}`;

export function docking(p: Pen): boolean {
  const [seen, s] = flying.get(sizeKey(p)) ?? [-1e9, 0];
  return performance.now() - seen < 160 && s < dockTo - 0.02;
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h] = [p.w, p.h];
  flying.set(sizeKey(p), [performance.now(), s]);
  const m = Math.min(w, h * 1.02);
  const swell = s < collapse ? outBack(span(s, tear, tear + 0.36)) * (1 + 0.02 * Math.sin(s * 22)) : 1 - span(s, collapse, forge - 0.03) ** 1.8;
  const scene: Scene = { p, s, w, h, cx: w / 2, cy: h * 0.47, u: cardUnit(p), m, reach: Math.hypot(w, h) / 2, gate: s < tear || s > forge ? 0 : m * 0.42 * Math.max(swell, 0) };
  const art: Art = {};
  const ready = s >= contact - 0.05 ? recipes.length : clamp(2 + Math.floor(s / 0.07), 2, recipes.length);
  for (let i = 0; i < ready; i++) {
    const made = recipes[i](p, scene, art);
    if (s < contact && i >= ready - 2) p.stamp(made, 0, 0, 0.004);
  }
  const dim = span(s, 0, 0.24) ** 0.8 * (1 - smooth(span(s, 3.3, 3.86)));
  if (dim > 0.004) p.rect(0, 0, w, h, 0, solid(pitch, dim));
  const room = span(s, 0.08, 0.4) * (1 - span(s, collapse + 0.02, forge));
  const flare = s > contact ? 0.35 + 0.65 * hash(flick(s, 19), 141) : 0;
  if (room > 0.004) p.layer({ alpha: room }, () => shaken(scene, () => {
    p.stamp(art.chamber, -w * 0.1, -h * 0.1);
    if (s > contact) p.add((q) => {
      q.rect(-w * 0.1, -h * 0.1, w * 1.2, h * 1.2, 0, solid(0x1c5a14, 0.34 * flare));
      q.blob(scene.cx, scene.cy, scene.reach, scene.reach, toxic, 0.34 * flare);
    });
    if (s < tear + 0.1) {
      machine(scene, art, false);
      beam(scene);
      specimen(scene);
      machine(scene, art, true);
    }
  }));
  if (s > contact) p.add((q) => {
    const hit = pulse(s, contact, 7);
    const y = crystalY(scene);
    q.blob(scene.cx, y, scene.reach * 1.1, scene.reach * 1.1, acid, 0.75 * hit);
    q.blob(scene.cx, y, scene.reach * 0.4, scene.reach * 0.4, 0xffffff, hit);
    const grow = span(s, contact + 0.1, tear) ** 2.2 * (1 - span(s, tear, tear + 0.1));
    q.blob(scene.cx, y, scene.reach * 0.7 * grow, scene.reach * 0.7 * grow, acid, grow);
    q.blob(scene.cx, y, scene.reach * 0.32 * grow, scene.reach * 0.32 * grow, 0xffffff, grow);
  });
  if (s > collapse) p.rect(0, 0, w, h, 0, solid(pitch, 0.8 * Math.sin(span(s, collapse, forge + 0.2) * PI)));
  gateway(scene, art);
  arcs(scene);
  orbs(scene, art.orb);
  if (s > tear) p.add((q) => q.rect(0, 0, w, h, 0, solid(0xd8ffb8, 0.8 * pulse(s, tear, 11))));
  insignia(scene, art.emblem, m * 0.31);
  sparks(scene);
  crawl(scene);
  visor(scene);
  edgeGlow(p, r, span(s, contact, contact + 0.7), acid, 46 * scene.u, 0.8);
  edgeGlow(p, r, span(s, ignite, ignite + 0.95), amber, 46 * scene.u, 0.95);
}
