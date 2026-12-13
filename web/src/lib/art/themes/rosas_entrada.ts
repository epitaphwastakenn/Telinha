import { Pen, PI, TAU, clamp, hash, radial, linear, solid, type Pt, type Shape, type Sprite } from '../pen';
import { cardUnit, curve, edgeFlash, span } from '../kit';

export const entranceTime = 3.6;

const crimson = 0xe0244a;
const blush = 0xffd9cc;
const pink = 0xff8fa3;
const lightAngle = -0.75;
const golden = 2.39996;

const petalEdge: Pt[] = [[0, 0], [0.06, -0.14], [0.22, -0.36], [0.46, -0.5], [0.72, -0.5], [0.91, -0.37], [0.99, -0.16], [0.975, 0], [0.995, 0.15], [0.92, 0.36], [0.74, 0.49], [0.48, 0.5], [0.23, 0.36], [0.06, 0.14]];
const petalCount = 30;
const sizes = [0.34, 0.6, 0.84, 1.08, 1.3, 1.4];
const mini = 6;

function petalRim(variant: number): Pt[] {
  return curve(petalEdge.map(([x, y], i): Pt => [x * (1 + (hash(i, variant + 3) - 0.5) * 0.05), y * (1.08 + (hash(i, variant + 7) - 0.5) * 0.1)]), true, 7);
}

function greatPetal(p: Pen, len: number, tier: number, lit: boolean): Sprite | undefined {
  const size = len * 1.3;
  const bold = tier === mini;
  return p.sheet(`rosas-petalao-${tier}-${lit ? 1 : 0}`, size, size, (q) => q.placed(len * 0.15, size / 2, len, 0, (z) => {
    const rim = petalRim(tier);
    const edge = (s: Shape) => s.points(rim);
    const lip = rim.filter(([x]) => x > 0.42);
    const [claw, deep, body, bright] = lit ? (bold ? [0xf59aaa, 0xb5152f, 0xdc2a4c, 0xff6b84] : [0xf59aaa, 0x8a1028, 0xcf1f43, 0xf4536d]) : bold ? [0x6b2233, 0x3a0612, 0x7d0f26, 0xa3152f] : [0x6b2233, 0x24040d, 0x5c0a1c, 0x8a1028];
    if (!lit) z.layer({ shadow: [0x000000, 0.8, bold ? 0.12 : 0.07] }, () => z.fill(edge, solid(deep, 1)));
    z.clip(edge, () => {
      z.rect(-1.1, -1.1, 2.2, 2.2, 0, radial(0.5, 0.5, 1 / 1.1, [[0, claw, 1], [0.1, body, 1], [0.55, body, 1], [0.8, deep, 1], [0.97, bright, 1], [1, bright, 1]]));
      z.rect(-0.2, -0.7, 1.4, 1.4, 0, linear(180, [[0, 0xffffff, lit ? 0.14 : 0.04], [0.3, 0xffffff, 0], [0.5, 0x000000, 0.16], [0.72, 0x000000, 0.04], [1, 0x000000, 0.3]]));
      for (let j = 0; j < (bold ? 0 : 4); j++) {
        const a = (hash(j, tier + 11) - 0.5) * 1.1;
        const far = 0.5 + hash(j, tier + 13) * 0.25;
        z.blob(Math.cos(a) * far, Math.sin(a) * far, 0.2 + hash(j, tier + 17) * 0.14, 0.05, j % 2 ? 0x000000 : 0xffffff, j % 2 ? 0.07 : lit ? 0.05 : 0.02, a);
      }
      z.layer({ shadow: [deep, 0.9, 0.09] }, () => z.line(lip, 0.04, solid(deep, 0.55)));
      z.layer({ shadow: [bright, 1, 0.03] }, () => z.line(lip, bold ? 0.07 : 0.022, solid(bright, 1)));
      z.add(() => z.blob(0.64, -0.2, 0.3, 0.12, pink, lit ? 0.22 : 0.06, -0.4));
    });
    z.add(() => {
      if (lit) {
        z.ribbon(lip, (u) => (bold ? 0.12 : 0.05) * Math.sin(u * PI) ** 2, solid(pink, bold ? 0.4 : 0.22));
        z.ribbon(lip, (u) => (bold ? 0.06 : 0.017) * Math.sin(u * PI) ** 1.6, solid(blush, bold ? 1 : 0.85));
      } else z.ribbon(lip, (u) => (bold ? 0.045 : 0.014) * Math.sin(u * PI) ** 1.4, solid(0xb23a78, bold ? 0.7 : 0.5));
    });
  }), Math.min(tier === 4 || tier === 5 ? 0.8 : 1, 420 / size));
}

interface Scene {
  p: Pen;
  s: number;
  cx: number;
  cy: number;
  u: number;
  reach: number;
  lens: number[];
  arts: [Sprite | undefined, Sprite | undefined][];
}

function petalAt(scene: Scene, tier: number, x: number, y: number, long: number, rot: number, lit: number, roll = 1, alpha = 1) {
  const len = scene.lens[tier];
  const scale = long / len;
  scene.p.placed(x, y, scale, rot, (q) => {
    q.stamp(scene.arts[tier][0], -len * 0.15, -len * 0.65, alpha);
    q.stamp(scene.arts[tier][1], -len * 0.15, -len * 0.65, alpha * lit);
  }, scale * roll);
}

function unfurl(scene: Scene) {
  const { p, s, cx, cy, reach } = scene;
  const tense = Math.sin(span(s, 0, 0.18) * PI);
  const push = span(s, 0.04, 0.66) ** 1.6;
  const one = (phi0: number, long: number, tier: number, from: number, dim: number) => {
    const open = span(s, from, from + 0.5);
    if (open >= 1) return;
    const out = open * open;
    const lift = Math.sin(Math.min(open * 2.2, 1) * PI * 0.5);
    const grow = reach * long * (1 - 0.03 * tense) * (1 + 0.22 * lift) * (1 + 0.2 * push);
    const phi = phi0 + 0.8 * out - 0.06 * tense - 0.3 * push;
    const rot = phi + 0.6 * out;
    const lit = clamp(clamp(Math.cos(rot - lightAngle) * 0.5 + 0.5, 0, 1) ** 1.4 * dim + glare(s) * 0.7, 0, 1);
    petalAt(scene, tier, cx + Math.cos(phi) * reach * 1.25 * out, cy + Math.sin(phi) * reach * 1.25 * out, grow, rot, lit, 1 - 0.35 * Math.sin(open * PI));
  };
  for (let i = 0; i < 6; i++) one(0.5 + (i / 6) * TAU, 1.4, 5, 0.05 + i * 0.012, 0.55);
  for (let i = petalCount - 1; i >= 0; i--) {
    const v = i / (petalCount - 1);
    const long = (0.07 + 1.21 * v ** 1.25) * (0.95 + hash(i, 5) * 0.1);
    one(i * golden + (hash(i, 9) - 0.5) * 0.22, long, Math.min(Math.floor((long / 1.3) * 4.999), 4), 0.1 + (1 - v) ** 1.15 * 0.42, 1);
  }
  p.blob(cx, cy, reach * 0.05, reach * 0.05, 0x12030a, 0.9 * (1 - span(s, 0.5, 0.62)));
  p.add(() => {
    p.blob(cx + p.w * 0.34, cy - p.h * 0.36, reach * 0.9, reach * 0.7, pink, 0.16 * (1 - span(s, 0.08, 0.3)));
    p.blob(cx - p.w * 0.38, cy + p.h * 0.4, reach * 0.85, reach * 0.65, 0x8a2bd6, 0.2 * (1 - span(s, 0.2, 0.5)));
  });
  for (let i = 0; i < 7; i++) {
    const age = (s - 0.02 - i * 0.055) / 0.36;
    if (!(age > 0 && age < 1)) continue;
    const a = Math.sin(age * PI) ** 1.4;
    const far = reach * (0.2 + hash(i, 101) * 0.6);
    const at = hash(i, 102) * TAU;
    p.glint(cx + Math.cos(at) * far * 0.8, cy + Math.sin(at) * far * 0.8, scene.u * (9 + hash(i, 103) * 9) * a, blush, a, (age - 0.4) * 0.9);
  }
}

function glare(s: number): number {
  return span(s, 0.3, 0.62) ** 2 * (1 - span(s, 0.62, 1.4)) ** 1.6;
}

function backlight(scene: Scene) {
  const { p, s, cx, cy, reach } = scene;
  const a = glare(s);
  if (!(a > 0.004)) return;
  p.add((q) => {
    q.blob(cx, cy, reach * 1.2, reach * 1.2, 0xff2f5b, a * 0.75);
    q.blob(cx, cy, reach * 0.66, reach * 0.66, pink, a * 0.8);
    q.blob(cx, cy, reach * 0.28, reach * 0.28, 0xffffff, a * 0.9);
    for (let i = 0; i < 22; i++) {
      const at = (i / 22) * TAU + hash(i, 71) * 0.2 + s * (i % 2 ? 0.35 : -0.2);
      const long = reach * (0.75 + hash(i, 72) * 0.85);
      const shine = a * (0.2 + 0.5 * Math.sin(s * (5 + hash(i, 73) * 6) + i) ** 2);
      q.blob(cx + Math.cos(at) * long * 0.5, cy + Math.sin(at) * long * 0.5, long * 0.56, reach * (0.016 + hash(i, 74) * 0.03), i % 3 ? blush : pink, shine, at);
    }
  });
}

function echoes(scene: Scene) {
  const { p, s, cx, cy, reach, u } = scene;
  for (let j = 0; j < 3; j++) {
    const life = span(s, 0.56 + j * 0.11, 1.36 + j * 0.11);
    if (!(life > 0 && life < 1)) continue;
    const far = reach * (0.14 + 1.25 * (1 - (1 - life) ** 3));
    const a = Math.min(life * 7, 1) * (1 - life) ** 1.4;
    const count = 5 + j;
    p.add((q) => {
      for (let i = 0; i < count; i++) {
        const at = j * 0.7 + (i / count) * TAU + s * (0.9 - j * 0.25);
        const [ox, oy] = [cx + Math.cos(at) * far * 0.42, cy + Math.sin(at) * far * 0.42];
        const arc = Pen.ellipsePoints(ox, oy, far * 0.62, far * 0.52, at, -1.2, 1.2, 18);
        for (const [wide, tone, strength] of [[20, crimson, 0.07], [13, crimson, 0.09], [8, pink, 0.12], [4, pink, 0.2], [1.6, blush, 0.42]]) q.ribbon(arc, (v) => wide * u * Math.sin(v * PI) ** 1.6, solid(tone, a * strength));
      }
    });
  }
}

function bokeh(scene: Scene) {
  const { p, s, cx, cy, reach, u } = scene;
  for (let i = 0; i < 7; i++) {
    const age = (s - 0.46 - i * 0.055) / 0.6;
    if (!(age > 0 && age < 1)) continue;
    const at = hash(i, 61) * TAU;
    const far = reach * (0.1 + 1.5 * age ** 1.4);
    const [x, y] = [cx + Math.cos(at) * far, cy + Math.sin(at) * far];
    const size = u * (26 + hash(i, 62) * 34) * (0.7 + age * 0.9);
    const a = Math.sin(age * PI) ** 0.8;
    const rot = at + age * (i % 2 ? 2.4 : -2.4);
    p.blob(x, y, size, size * 0.6, 0x9f1239, a * 0.72, rot);
    p.add((q) => q.blob(x + Math.cos(lightAngle) * size * 0.25, y + Math.sin(lightAngle) * size * 0.25, size * 0.7, size * 0.36, 0xff5d7a, a * 0.4, rot));
  }
}

function flurry(scene: Scene) {
  const { p, s, cx, cy, reach, u } = scene;
  for (let i = 0; i < 46; i++) {
    const age = s - 0.5 - hash(i, 21) * 0.36;
    const life = 1.5 + hash(i, 22) * 1.3;
    if (!(age > 0 && age < life)) continue;
    const near = hash(i, 23) ** 2;
    const speed = reach * (0.8 + hash(i, 24) * 1.1) * (1 + near * 0.6);
    const far = reach * (0.06 + hash(i, 31) * 0.2) + (speed / 2.4) * (1 - Math.exp(-2.4 * age));
    const at = hash(i, 25) * TAU + 1.3 * (1 - Math.exp(-1.6 * age));
    const x = cx + Math.cos(at) * far + Math.sin(age * (2 + hash(i, 26) * 2) + i) * 9 * u;
    const y = cy + Math.sin(at) * far + reach * 0.32 * age * age * (0.6 + near * 0.8);
    const roll = Math.cos(hash(i, 29) * TAU + age * (3 + hash(i, 30) * 5));
    const rot = hash(i, 27) * TAU + age * (2 + hash(i, 28) * 4) * (i % 2 ? 1 : -1);
    const alpha = Math.min(age * 14, 1) * Math.min((life - age) * 2.2, 1);
    const lit = clamp(0.25 + 0.75 * Math.abs(roll) * (Math.cos(rot - lightAngle) * 0.5 + 0.5), 0, 1);
    petalAt(scene, mini, x, y, u * (7 + near * 13), rot, lit, roll, alpha);
  }
  p.add((q) => {
    for (let i = 0; i < 38; i++) {
      const age = s - 0.52 - hash(i, 41) * 0.5;
      const life = 1 + hash(i, 42) * 1.4;
      if (!(age > 0 && age < life)) continue;
      const far = ((reach * (0.5 + hash(i, 43) * 1.3)) / 2) * (1 - Math.exp(-2 * age));
      const at = hash(i, 44) * TAU + 0.9 * (1 - Math.exp(-1.2 * age));
      const x = cx + Math.cos(at) * far + Math.sin(age * 3 + i) * 5 * u;
      const y = cy + Math.sin(at) * far - age * 9 * u;
      const a = Math.sin((age / life) * PI) ** 0.7 * (0.45 + 0.55 * Math.sin(age * (9 + hash(i, 45) * 9) + i) ** 2);
      const size = u * (0.9 + hash(i, 46) * 1.3);
      q.glow(x, y, size * 4.5, 0xff8a5c, a * 0.5);
      q.glow(x, y, size * 1.4, 0xfff1d6, a);
    }
  });
  for (let i = 0; i < 12; i++) {
    const age = (s - 0.6 - hash(i, 51) * 1.7) / 0.55;
    if (!(age > 0 && age < 1)) continue;
    const a = Math.sin(age * PI) ** 1.3;
    p.glint(p.w * (0.06 + hash(i, 52) * 0.88), p.h * (0.06 + hash(i, 53) * 0.88), u * (7 + hash(i, 54) * 8) * a, i % 3 ? blush : 0xffe9c4, a, (age - 0.4) * 0.8);
  }
}

interface Bloom {
  x: number;
  y: number;
  size: number;
  born: number;
  gone: number;
  turn: number;
}

interface Sprig {
  at: number;
  side: number;
  len: number;
  born: number;
  gone: number;
}

interface Vine {
  points: Pt[];
  turns: number[];
  from: number;
  to: number;
  sprigs: Sprig[];
  curls: [number, number][];
}

interface Briar {
  vines: Vine[];
  blooms: Bloom[];
}

const growFrom = 0.62;
const growTo = 1.5;
const fadeFrom = 2.35;
const fadeTo = 3;
const briars = new Map<string, Briar>();

function glide(x: number): number {
  return x * 0.5 + x * x * (3 - 2 * x) * 0.5;
}

function reached(part: number, from: number, to: number): number {
  let [lo, hi] = [0, 1];
  for (let i = 0; i < 14; i++) {
    const mid = (lo + hi) / 2;
    if (glide(mid) < part) lo = mid;
    else hi = mid;
  }
  return from + (to - from) * lo;
}

function railAt(w: number, h: number, m: number, c: number, d: number): [number, number, number, number] {
  const [top, side, arc] = [w - 2 * (m + c), h - 2 * (m + c), (c * PI) / 2];
  const around = 2 * (top + side) + 4 * arc;
  let v = ((d % around) + around) % around;
  const corner = (ox: number, oy: number, from: number): [number, number, number, number] => {
    const a = from + (v / arc) * (PI / 2);
    return [ox + Math.cos(a) * c, oy + Math.sin(a) * c, -Math.cos(a), -Math.sin(a)];
  };
  if (v < top) return [m + c + v, m, 0, 1];
  v -= top;
  if (v < arc) return corner(w - m - c, m + c, -PI / 2);
  v -= arc;
  if (v < side) return [w - m, m + c + v, -1, 0];
  v -= side;
  if (v < arc) return corner(w - m - c, h - m - c, 0);
  v -= arc;
  if (v < top) return [w - m - c - v, h - m, 0, -1];
  v -= top;
  if (v < arc) return corner(m + c, h - m - c, PI / 2);
  v -= arc;
  if (v < side) return [m, h - m - c - v, 1, 0];
  v -= side;
  return corner(m + c, m + c, PI);
}

function briarOf(w: number, h: number, radius: number, u: number): Briar {
  const key = `${w}|${h}|${radius}`;
  const kept = briars.get(key);
  if (kept) return kept;
  const m = 8.5 * u;
  const c = Math.max(radius - m, 5 * u);
  const [top, side, arc] = [w - 2 * (m + c), h - 2 * (m + c), (c * PI) / 2];
  const around = 2 * (top + side) + 4 * arc;
  const end: Pt = [w - 25 * u, 25 * u];
  const blooms: Bloom[] = [];
  const runs: [number, number, number[], number[]][] = [
    [2 * top + side + 3 * arc + 78 * u - m - c, around + w - 40 * u - m - c, [0.14, 0.34, 0.5, 0.72, 0.92], [11, 13, 15, 12, 11]],
    [top + side + 2 * arc + w - m - c - 90 * u, top + arc + 44 * u - m - c, [0.2, 0.43, 0.62, 0.8, 0.93], [12, 15, 12, 13, 11]],
  ];
  const vines = runs.map(([d0, d1, marks, sizes], which): Vine => {
    const n = Math.max(Math.ceil(Math.abs(d1 - d0) / (3 * u)), 24);
    const points: Pt[] = [];
    const inward: Pt[] = [];
    for (let i = 0; i <= n; i++) {
      const [x, y, nx, ny] = railAt(w, h, m, c, d0 + ((d1 - d0) * i) / n);
      const sway = u * (3.4 * Math.sin(i * 0.2 + which * 2.1) + 1.3 * Math.sin(i * 0.47 + which));
      const near = span(i, n - 14, n) ** 1.5;
      points.push([x + nx * sway + (end[0] - x - nx * sway) * near, y + ny * sway + (end[1] - y - ny * sway) * near]);
      inward.push([nx, ny]);
    }
    const turns = points.map((_, i) => {
      const [a, b] = [points[Math.max(i - 1, 0)], points[Math.min(i + 1, n)]];
      return Math.atan2(b[1] - a[1], b[0] - a[0]);
    });
    const [from, to] = [growFrom + which * 0.03, growTo + which * 0.03];
    const taken = marks.map((mark) => Math.round(mark * n));
    taken.forEach((at, j) => {
      const size = sizes[j] * u;
      blooms.push({ x: points[at][0] + inward[at][0] * size * 0.35, y: points[at][1] + inward[at][1] * size * 0.35, size, born: reached(at / n, from, to) + 0.04, gone: reached(at / n, fadeFrom, fadeTo), turn: hash(at, which + 3) * TAU });
    });
    const sprigs: Sprig[] = [];
    for (let at = 4; at < n - 5; at += 5) {
      if (taken.some((mark) => Math.abs(mark - at) < 3)) continue;
      sprigs.push({ at, side: (at / 5 + which) % 2 ? 1 : -1, len: u * (11 + hash(at, which + 11) * 6), born: reached(at / n, from, to) + 0.03, gone: reached(at / n, fadeFrom, fadeTo) });
    }
    return { points, turns, from, to, sprigs, curls: [[Math.round(n * (which ? 0.3 : 0.25)), 1], [Math.round(n * (which ? 0.7 : 0.63)), -1]] };
  });
  blooms.push({ x: end[0], y: end[1], size: 19 * u, born: growTo - 0.02, gone: fadeTo + 0.04, turn: 0.7 });
  const made = { vines, blooms };
  if (briars.size > 6) briars.clear();
  briars.set(key, made);
  return made;
}

function leafArt(p: Pen, len: number): Sprite | undefined {
  return p.sheet('rosas-folha', len * 1.3, len * 0.9, (q) => q.placed(len * 0.15, len * 0.45, len, 0, (z) => {
    const edge = (s: Shape) => {
      s.moveTo([0, 0]);
      s.cubicTo([0.28, -0.36], [0.74, -0.28], [1, 0]);
      s.cubicTo([0.74, 0.28], [0.28, 0.36], [0, 0]);
      s.close();
    };
    z.layer({ shadow: [0x000000, 0.7, 0.08] }, () => z.fill(edge, solid(0x04140b, 1)));
    z.clip(edge, () => {
      z.rect(0, -0.4, 1, 0.8, 0, linear(90, [[0, 0x04140b, 1], [0.5, 0x0f4a26, 1], [1, 0x36a35c, 1]]));
      z.rect(0, 0, 1, 0.4, 0, solid(0x000000, 0.26));
      z.add(() => {
        z.rect(0, -0.4, 1, 0.4, 0, linear(180, [[0, 0x8fe0a8, 0.34], [1, 0x8fe0a8, 0]]));
        for (let j = 1; j <= 4; j++) {
          z.line([[j * 0.17, 0], [j * 0.17 + 0.16, -0.2]], 0.014, solid(0xbff5cf, 0.22));
          z.line([[j * 0.17, 0], [j * 0.17 + 0.16, 0.2]], 0.014, solid(0xbff5cf, 0.12));
        }
      });
    });
    z.add(() => z.taper([[0.02, 0], [0.5, -0.012], [0.97, 0]], 0.04, 0.008, solid(0xbff5cf, 0.6)));
  }));
}

function rosette(scene: Scene, x: number, y: number, size: number, open: number, turn: number, glow: number) {
  const { p } = scene;
  p.add((q) => q.glow(x, y, size * 2.3, crimson, 0.3 + glow * 0.5));
  for (let i = 10; i >= 0; i--) {
    const v = i / 10;
    const part = (1 - v) * 0.4;
    const kick = span(open, part, part + 0.6) - 1;
    const o = 1 + kick * kick * (3.2 * kick + 2.2);
    const at = turn + i * golden + (1 - o) * 1.1;
    const lit = clamp(clamp(Math.cos(at - lightAngle) * 0.5 + 0.5, 0, 1) ** 1.2 + glow * 0.5, 0, 1);
    petalAt(scene, mini, x, y, size * (0.2 + 0.8 * v) * (0.32 + 0.68 * o), at, lit);
  }
  p.add((q) => q.blob(x + Math.cos(lightAngle) * size * 0.4, y + Math.sin(lightAngle) * size * 0.4, size * 0.7, size * 0.45, pink, 0.2 + glow * 0.4, lightAngle + PI / 2));
}

function briar(scene: Scene, radius: number) {
  const { p, s, u } = scene;
  if (s < growFrom || s > fadeTo + 0.6) return;
  const { vines, blooms } = briarOf(p.w, p.h, radius, u);
  const leaf = leafArt(p, 14 * u);
  const [lx, ly] = [Math.cos(lightAngle) * u, Math.sin(lightAngle) * u];
  for (const vine of vines) {
    const n = vine.points.length - 1;
    const head = glide(span(s, vine.from, vine.to)) * n;
    const tail = glide(span(s, fadeFrom, fadeTo)) * n;
    if (head - tail < 0.5) continue;
    const [i0, i1] = [Math.floor(tail), Math.min(Math.ceil(head), n)];
    const shown = vine.points.slice(i0, i1 + 1);
    const thick = (v: number) => {
      const i = i0 + v * (i1 - i0);
      return u * (3.4 - 1.2 * (i / n)) * clamp((head - i) / 9, 0, 1) ** 0.6 * clamp((i - tail) / 6, 0, 1) ** 0.6;
    };
    p.add((q) => {
      q.ribbon(shown, (v) => thick(v) * 4.2, solid(crimson, 0.1));
      q.ribbon(shown, (v) => thick(v) * 2.3, solid(0x36a35c, 0.14));
    });
    for (let i = i0 + 2; i < i1 - 1; i += 4) {
      if (i % 5 === 4) continue;
      const side = (i / 4) % 2 < 1 ? 1 : -1;
      const out = vine.turns[i] + side * 1.35;
      const [x, y] = vine.points[i];
      const long = u * 4.8 * clamp((head - i) / 5, 0, 1) * clamp((i - tail) / 3, 0, 1);
      const [tx, ty] = [Math.cos(vine.turns[i]) * u * 1.1, Math.sin(vine.turns[i]) * u * 1.1];
      p.poly([[x - tx, y - ty], [x + tx, y + ty], [x + Math.cos(out) * long + tx * 0.8, y + Math.sin(out) * long + ty * 0.8]], solid(0x6b1626, 1));
    }
    p.ribbon(shown, thick, solid(0x0a2413, 1));
    p.ribbon(shown.map(([x, y]): Pt => [x + lx * 0.5, y + ly * 0.5]), (v) => thick(v) * 0.55, solid(0x1f6b3a, 1));
    p.add((q) => q.ribbon(shown.map(([x, y]): Pt => [x + lx * 0.85, y + ly * 0.85]), (v) => thick(v) * 0.2, solid(0xbff5cf, 0.55)));
    for (const [at, side] of vine.curls) {
      const grown = span(s, reached(at / n, vine.from, vine.to), reached(at / n, vine.from, vine.to) + 0.55) * (1 - span(s, reached(at / n, fadeFrom, fadeTo) - 0.1, reached(at / n, fadeFrom, fadeTo) + 0.1));
      if (!(grown > 0.02)) continue;
      const curl: Pt[] = [vine.points[at]];
      let dir = vine.turns[at] + side * 0.9;
      const steps = Math.ceil(26 * grown);
      for (let j = 0; j < steps; j++) {
        dir += side * (0.03 + j * 0.016);
        const [qx, qy] = curl[j];
        curl.push([qx + Math.cos(dir) * u * 1.7, qy + Math.sin(dir) * u * 1.7]);
      }
      p.taper(curl, u * 1.5, u * 0.45, solid(0x14532d, 1));
      p.add((q) => q.taper(curl.map(([x, y]): Pt => [x + lx * 0.4, y + ly * 0.4]), u * 0.5, u * 0.15, solid(0xbff5cf, 0.5)));
    }
    for (const sprig of vine.sprigs) {
      const grown = span(s, sprig.born, sprig.born + 0.34) * (1 - span(s, sprig.gone - 0.06, sprig.gone + 0.1));
      if (!(grown > 0.01)) continue;
      const kick = grown - 1;
      const scale = (sprig.len / (14 * u)) * (1 + kick * kick * (3 * kick + 2));
      const [x, y] = vine.points[sprig.at];
      const rot = vine.turns[sprig.at] + sprig.side * (0.95 + 0.1 * Math.sin(s * 4 + sprig.at));
      p.placed(x, y, scale, rot, (q) => q.stamp(leaf, -14 * u * 0.15, -14 * u * 0.45));
    }
  }
  for (const [i, bloom] of blooms.entries()) {
    const age = s - bloom.born;
    if (age <= 0 || s > bloom.gone + 0.12) continue;
    const sprout = span(age, 0, 0.16) - 1;
    const scale = (1 + sprout * sprout * (2.6 * sprout + 1.6)) * (1 + 0.03 * Math.sin(s * 3 + i)) * (1 - span(s, bloom.gone, bloom.gone + 0.12) ** 2);
    const flash = Math.sin(span(age, 0.08, 0.5) * PI) ** 2;
    rosette(scene, bloom.x, bloom.y, bloom.size * scale, span(age, 0.06, 0.6), bloom.turn + (1 - span(age, 0, 0.6)) * 0.8, flash);
    const shine = Math.max(flash, Math.sin(span(s, 1.96 + i * 0.03, 2.3 + i * 0.03) * PI) ** 2);
    if (shine > 0.05) p.glint(bloom.x + bloom.size * 0.5, bloom.y - bloom.size * 0.6, bloom.size * 0.9 * shine, blush, shine, s * 1.5);
  }
}

function briarLights(scene: Scene, radius: number) {
  const { p, s, u } = scene;
  if (s < growFrom || s > fadeTo + 0.7) return;
  const { vines, blooms } = briarOf(p.w, p.h, radius, u);
  p.add((q) => {
    for (const [which, vine] of vines.entries()) {
      const n = vine.points.length - 1;
      for (const [from, to, tone, rise] of [[vine.from, vine.to, pink, 0], [fadeFrom, fadeTo, 0xffb36b, 1]]) {
        const part = span(s, from, to);
        if (part > 0 && part < 1) {
          const at = glide(part) * n;
          const [a, b] = [vine.points[Math.floor(at)], vine.points[Math.min(Math.floor(at) + 1, n)]];
          const [x, y] = [a[0] + (b[0] - a[0]) * (at % 1), a[1] + (b[1] - a[1]) * (at % 1)];
          q.glow(x, y, 19 * u, tone, 0.8);
          q.glow(x, y, 6 * u, 0xffffff, 1);
          for (let back = 1; back <= 9; back++) {
            const [tx, ty] = vine.points[clamp(Math.round(at) - back * 2 * (rise ? -1 : 1), 0, n)];
            q.glow(tx, ty, (11 - back) * u, tone, 0.34 * (1 - back / 10));
          }
        }
        for (let j = 0; j < 30; j++) {
          const mark = (j + hash(j, which + 81)) / 30;
          const age = s - reached(mark, from, to);
          const life = 0.45 + hash(j, which + 82) * 0.5;
          if (!(age > 0 && age < life)) continue;
          const i = Math.round(mark * n);
          const out = vine.turns[i] + (hash(j, which + 83) - 0.5) * 2.6 + (which ? -1.57 : 1.57);
          const far = u * (8 + hash(j, which + 84) * 22) * (1 - Math.exp(-3 * age));
          const x = vine.points[i][0] + Math.cos(out) * far;
          const y = vine.points[i][1] + Math.sin(out) * far + (rise ? -34 : 16) * u * age * age;
          const a = (1 - age / life) ** 1.2 * (0.5 + 0.5 * Math.sin(age * 30 + j) ** 2);
          q.glow(x, y, u * 4.2, tone, a * 0.55);
          q.glow(x, y, u * 1.3, 0xfff1d6, a);
        }
      }
    }
  });
  for (const [i, bloom] of blooms.entries()) {
    const age = s - bloom.gone;
    if (!(age > 0 && age < 0.62)) continue;
    const pop = Math.sin(span(age, 0, 0.3) * PI);
    p.add((q) => q.glow(bloom.x, bloom.y, bloom.size * 2.6, pink, pop * 0.7));
    for (let j = 0; j < 7; j++) {
      const out = hash(j, i + 91) * TAU;
      const far = bloom.size * (0.5 + hash(j, i + 92) * 2.4) * (1 - Math.exp(-4 * age));
      const roll = Math.cos(hash(j, i + 93) * TAU + age * 9);
      const rot = out + age * (j % 2 ? 5 : -5);
      petalAt(scene, mini, bloom.x + Math.cos(out) * far, bloom.y + Math.sin(out) * far + 150 * u * age * age, bloom.size * (0.45 + hash(j, i + 94) * 0.35), rot, clamp(0.3 + 0.7 * Math.abs(roll), 0, 1), roll, Math.min((0.62 - age) * 5, 1));
    }
  }
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const reach = Math.hypot(p.w, p.h) / 2;
  const u = cardUnit(p);
  const lens = [...sizes.map((long) => reach * long), 18 * u];
  const scene: Scene = { p, s, cx: p.w / 2, cy: p.h / 2, u, reach, lens, arts: lens.map((len, tier) => [greatPetal(p, len, tier, false), greatPetal(p, len, tier, true)]) };
  p.rect(0, 0, p.w, p.h, 0, solid(0x12030a, 1 - span(s, 0.08, 0.3)));
  backlight(scene);
  briar(scene, r);
  if (s < 1.1) unfurl(scene);
  echoes(scene);
  flurry(scene);
  bokeh(scene);
  briarLights(scene, r);
  edgeFlash(p, r, span(s, 0.58, 1.6), pink, 0.9);
}
