import { Pen, PI, TAU, cssAngle, hash, linear, mix, polar, radial, smoothstep, solid, wave, type Pt, type Shape, type Sprite } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.9;

const tones: number[][] = [[0xfde68a, 0xf59e0b, 0xc2410c], [0xfdba74, 0xea580c, 0x9a3412], [0xfca5a5, 0xdc2626, 0x7f1d1d], [0xfcd34d, 0xd97706, 0x92400e]];
const ember = [0xfde68a, 0xf0781a, 0xa3200f];
const shadow = [0x8f2c07, 0x8f2c07, 0x8f2c07];
const lobes: [number, number][] = [[-1.92, 0.5], [-0.92, 0.86], [0, 1], [0.92, 0.86], [1.92, 0.5]];
const teeth: [number, number][] = [[0.62, 0.18], [0.7, 0.09], [1, 0], [0.7, -0.09], [0.62, -0.18]];
const sinuses = [0.2, 0.34, 0.34, 0.2];
const drops: [number, number, number][] = [[-0.09, 0.13, 0.017], [0.115, 0.25, 0.012], [0.03, 0.06, 0.008], [-0.15, 0.3, 0.01], [0.17, 0.1, 0.007]];
const corners: [number, number, number, number, number][] = [[12, 12, 15, 2.2, 0], [30, 8, 11, 2.9, 2], [9, 31, 11, 1.5, 1], [-14, -14, 16, -0.9, 1], [-33, -9, 11, -0.3, 3], [-10, -33, 12, -1.6, 2]];
const rings: [number, number][] = [[-1, 0], [1, 0], [0, -1], [0, 1], [-1, -1], [1, -1], [-1, 1], [1, 1], [-2, 0], [2, 0], [0, -2], [0, 2], [-2, -1], [2, -1], [-2, 1], [2, 1], [-1, -2], [1, -2], [-1, 2], [1, 2], [-2, -2], [2, -2], [-2, 2], [2, 2]];
const netCount = 22;
const stemAt = 0.42;
const pivotAt = 0.22;
const tilt = -0.32;
const heroAt = 1.85;
const hitAt = 2.3;
const gustAt = 2.78;

interface Flier {
  art: Sprite | undefined;
  x: number;
  y: number;
  scale: number;
  rot: number;
  flip: number;
  alpha: number;
}

type LeafOf = (tone: number, shade: number) => Sprite | undefined;

function lobePoint(size: number, a: number, len: number, along: number, side: number): Pt {
  const [dx, dy] = [Math.sin(a), -Math.cos(a)];
  return [(dx * along + dy * side) * len * size, (stemAt + (dy * along - dx * side) * len) * size];
}

function rimOf(size: number): Pt[] {
  const rim: Pt[] = [[0, (stemAt + 0.03) * size], [-0.1 * size, (stemAt + 0.17) * size]];
  lobes.forEach(([a, len], i) => {
    for (const [along, side] of teeth) rim.push(lobePoint(size, a, len, along, side));
    if (i < sinuses.length) rim.push(lobePoint(size, (a + lobes[i + 1][0]) / 2, sinuses[i], 1, 0));
  });
  rim.push([0.1 * size, (stemAt + 0.17) * size]);
  return rim;
}

function trace(shape: Shape, rim: Pt[], size: number): void {
  shape.moveTo(rim[0]);
  for (let i = 1; i <= rim.length; i++) {
    const [from, to] = [rim[i - 1], rim[i % rim.length]];
    shape.quadTo([(from[0] + to[0]) * 0.45, (from[1] + to[1]) * 0.45 + 0.02 * size], to);
  }
  shape.close();
}

function cut(points: Pt[], nx: number, ny: number, limit: number): Pt[] {
  const out: Pt[] = [];
  for (let i = 0; i < points.length; i++) {
    const [a, b] = [points[i], points[(i + 1) % points.length]];
    const [da, db] = [nx * a[0] + ny * a[1] - limit, nx * b[0] + ny * b[1] - limit];
    if (da <= 0) out.push(a);
    if ((da < 0) !== (db < 0) && da !== db) out.push([a[0] + ((b[0] - a[0]) * da) / (da - db), a[1] + ((b[1] - a[1]) * da) / (da - db)]);
  }
  return out;
}

function cellsOf(grain: number): Pt[][] {
  const wrap = (v: number) => ((v % netCount) + netCount) % netCount;
  const seed = (i: number, j: number): Pt => [(i + 0.5 + (hash(wrap(i) * 131 + wrap(j), 7) - 0.5) * 0.85) * grain, (j + 0.5 + (hash(wrap(i) * 131 + wrap(j), 8) - 0.5) * 0.85) * grain];
  const cells: Pt[][] = [];
  for (let i = -2; i < netCount + 2; i++) for (let j = -2; j < netCount + 2; j++) {
    const [sx, sy] = seed(i, j);
    let cell: Pt[] = [[sx - grain * 1.5, sy - grain * 1.5], [sx + grain * 1.5, sy - grain * 1.5], [sx + grain * 1.5, sy + grain * 1.5], [sx - grain * 1.5, sy + grain * 1.5]];
    for (const [a, b] of rings) {
      const [tx, ty] = seed(i + a, j + b);
      if ((tx - sx) ** 2 + (ty - sy) ** 2 > 4 * Math.max(...cell.map(([x, y]) => (x - sx) ** 2 + (y - sy) ** 2))) continue;
      cell = cut(cell, tx - sx, ty - sy, (tx * tx + ty * ty - sx * sx - sy * sy) / 2);
    }
    cells.push(cell);
  }
  return cells;
}

function netPaint(q: Pen, size: number, tint: number, x0: number, y0: number, x1: number, y1: number): void {
  const grain = size * 0.0125;
  const side = grain * netCount;
  const tile = q.sheet('outono-abre-rede', side, side, (z) => z.outline((shape) => cellsOf(grain).forEach((cell) => shape.points(cell, true)), Math.max(grain * 0.09, 0.5), solid(tint, 0.3)));
  for (let i = Math.floor(x0 / side); i * side < x1; i++) for (let j = Math.floor(y0 / side); j * side < y1; j++) q.stamp(tile, i * side, j * side, 1);
}

function leafPaint(q: Pen, size: number, [light, mid, dark]: number[], fine: boolean, extra?: () => void): void {
  const rim = rimOf(size);
  const build = (shape: Shape) => trace(shape, rim, size);
  const stem: Pt = [0, stemAt * size];
  const stalk: Pt[] = [[0, (stemAt - 0.02) * size], [0.012 * size, (stemAt + 0.2) * size], [0.05 * size, (stemAt + 0.41) * size]];
  q.taper(stalk, 0.018 * size, 0.011 * size, solid(mix(mid, dark, 0.6), 1));
  if (fine) q.taper(stalk, 0.005 * size, 0.003 * size, solid(light, 0.45));
  q.fill(build, radial(0.5, 0.62, 1.1, [[0, light, 1], [0.4, mid, 1], [1, dark, 1]]));
  q.clip(build, () => {
    const [ribs, rungs]: Pt[][][] = [[], []];
    const on = (line: Pt[], t: number): Pt => {
      const [from, to, u] = t < 0.5 ? [line[0], line[1], t * 2] : [line[1], line[2], t * 2 - 1];
      return [from[0] + (to[0] - from[0]) * u, from[1] + (to[1] - from[1]) * u];
    };
    for (const [a, len] of lobes) {
      const [tip, lit] = [lobePoint(size, a, len, 1, 0), lobePoint(size, a, len, 0.45, -0.1)];
      q.poly([stem, lobePoint(size, a, len, 0.62, 0.18), lobePoint(size, a, len, 0.7, 0.09), tip], solid(dark, 0.17));
      q.blob(tip[0], tip[1], 0.27 * len * size, 0.27 * len * size, dark, 0.6);
      q.blob(lit[0], lit[1], 0.2 * len * size, 0.2 * len * size, light, 0.24);
      const count = (len > 0.6 ? 5 : 3) + (fine ? 3 : 0);
      const prev: Pt[][] = [];
      for (let j = 0; j < count; j++) for (const way of [-1, 1]) {
        const f = 0.2 + (0.7 * j) / count + (way > 0 ? 0.03 : 0);
        const reach = 0.5 * Math.min(1.2 * f, 0.7) * len * size;
        const from = lobePoint(size, a, len, f, 0);
        const bend: Pt = [from[0] + Math.sin(a + way * 0.8) * reach, from[1] - Math.cos(a + way * 0.8) * reach];
        const rib: Pt[] = [from, bend, [bend[0] + Math.sin(a + way * 0.5) * reach, bend[1] - Math.cos(a + way * 0.5) * reach]];
        const before = prev[(way + 1) / 2];
        if (fine && before) for (const t of [0.14, 0.34, 0.54, 0.74]) rungs.push([on(before, t + 0.06 * hash(ribs.length, 9)), on(rib, t + 0.1)]);
        prev[(way + 1) / 2] = rib;
        ribs.push(rib);
      }
    }
    extra?.();
    if (fine) for (const [a, len] of lobes) q.taper([[0.005 * size, (stemAt + 0.004) * size], lobePoint(size, a, len, 0.97, 0.01)], 0.034 * size * (0.55 + 0.45 * len), 0.005 * size, solid(dark, 0.28));
    if (fine) q.outline((shape) => rungs.forEach((rung) => shape.points(rung, false)), Math.max(0.0019 * size, 0.5), solid(light, 0.3));
    if (fine) for (const rib of ribs) q.taper(rib, 0.0075 * size, 0.0015 * size, solid(mix(light, mid, 0.12), 0.85));
    else q.outline((shape) => ribs.forEach((rib) => shape.points(rib, false)), Math.max(0.008 * size, 0.4), solid(light, 0.42));
    for (const [a, len] of lobes) q.taper([stem, lobePoint(size, a, len, 0.97, 0)], (fine ? 0.024 : 0.03) * size * (0.55 + 0.45 * len), 0.003 * size, solid(mix(light, mid, fine ? 0.2 : 0), 0.88));
    if (fine) for (const [a, len] of lobes) q.taper([stem, lobePoint(size, a, len, 0.9, 0)], 0.007 * size, 0.001 * size, solid(0xfffbeb, 0.6));
  });
  q.outline(build, Math.max(0.011 * size, 0.5), solid(light, 0.38));
}

function leafArt(p: Pen, size: number, tone: number[], name: string): Sprite | undefined {
  return p.sheet(`outono-abre-${name}`, size * 1.86, size * 1.86, (q) => q.placed(size * 0.93, size * 0.874, 1, 0, () => leafPaint(q, size, tone, false)), Math.min(96 / size, 1));
}

function heroArt(p: Pen, size: number): Sprite | undefined {
  return p.sheet('outono-abre-heroi', size * 1.86, size * 1.86, (q) => q.placed(size * 0.93, size * 0.874, 1, 0, () => leafPaint(q, size, ember, true, () => netPaint(q, size, ember[2], -0.7 * size, -0.6 * size, 0.7 * size, 0.63 * size))));
}

function lay(p: Pen, art: Sprite | undefined, size: number, x: number, y: number, scale: number, rot: number, flip: number, alpha: number, pivot = 0.056): void {
  p.placed(x, y, scale, rot, (q) => q.stamp(art, -size * 0.93, -size * (0.874 + pivot), alpha), scale * (Math.abs(flip) < 0.14 ? 0.14 : flip));
}

function dewPaint(q: Pen, size: number, [light, , dark]: number[]): void {
  for (const [dx, dy, dr] of drops) {
    const [x, y, round] = [dx * size, dy * size, dr * size];
    q.blob(x + round * 0.3, y + round * 0.4, round * 1.3, round * 1.15, 0x3a1206, 0.5);
    q.fill((shape) => shape.circle(x, y, round), radial(0.64, 0.7, 1.2, [[0, 0xfff7d6, 0.85], [0.55, light, 0.4], [1, dark, 0.6]]));
    q.arc(x, y, round * 0.86, 0.15, 1.9, round * 0.16, solid(0xfff3c4, 0.75));
    q.fill((shape) => shape.ellipse(x - round * 0.36, y - round * 0.4, round * 0.28, round * 0.17, -0.6), solid(0xffffff, 0.92));
  }
}

function macroArt(p: Pen, w: number, h: number, size: number): Sprite | undefined {
  const [mw, mh] = [w * 1.4, h * 1.4];
  const reach = Math.hypot(mw, mh) / 2;
  return p.sheet('outono-abre-macro', mw, mh, (q) => q.placed(mw / 2, mh / 2, 1, tilt, () => q.translated(0, -pivotAt * size, () => {
    leafPaint(q, size, ember, true, () => netPaint(q, size, ember[2], -reach, pivotAt * size - reach, reach, pivotAt * size + reach));
    dewPaint(q, size, ember);
  })));
}

function farArt(p: Pen, wide: number, leafOf: LeafOf): Sprite | undefined {
  return p.sheet('outono-abre-copa', wide, wide, (q) => {
    const c = wide / 2;
    q.rect(0, 0, wide, wide, 0, radial(0.5, 0.5, 1, [[0, 0xfff6d8, 1], [0.14, 0xffe9a8, 1], [0.3, 0xf9c56a, 1], [0.52, 0xdc7a26, 1], [0.8, 0x7c3410, 1], [1, 0x24100a, 1]]));
    for (let i = 0; i < 14; i++) {
      const a = ((i + hash(i, 21) * 0.7) / 14) * TAU;
      q.taper([polar(c, c, a, wide * 0.56), polar(c, c, a + (hash(i, 22) - 0.5) * 0.3, wide * (0.1 + 0.13 * hash(i, 23)))], wide * 0.016, wide * 0.003, solid(0x6b2f10, 0.72));
    }
    for (let i = 0; i < 430; i++) {
      const from = wide * (0.115 + 0.44 * Math.sqrt((i + hash(i, 24)) / 430));
      const [x, y] = polar(c, c, hash(i, 25) * TAU, from);
      const shade = from > wide * 0.37 ? 1 + Math.round(hash(i, 26)) : hash(i, 26) > 0.62 ? 1 : 0;
      q.stampAt(leafOf(i % 4, shade), x, y, (0.32 + (0.9 * from) / wide) * (0.7 + 0.6 * hash(i, 27)), hash(i, 28) * TAU, 0.94);
    }
    q.add(() => q.glow(c, c, wide * 0.2, 0xfff3c4, 0.3));
  }, Math.min(516 / wide, 0.8));
}

function nearArt(p: Pen, wide: number, leafOf: LeafOf): Sprite | undefined {
  return p.sheet('outono-abre-troncos', wide, wide, (q) => {
    const c = wide / 2;
    const leafAt = ([x, y]: Pt, n: number) => {
      const from = Math.hypot(x - c, y - c);
      const shade = from > wide * 0.42 ? 2 : from > wide * 0.3 ? 1 + Math.round(hash(n, 45)) : Math.round(hash(n, 45));
      q.stampAt(leafOf(n % 4, shade), x, y, (0.55 + (1.1 * from) / wide) * (0.75 + 0.5 * hash(n, 46)), hash(n, 47) * TAU, 1);
    };
    const trees = [0, 1, 2, 3, 4, 5].map((i) => {
      const a = ((i + 0.2 + hash(i, 31) * 0.6) / 6) * TAU;
      const [foot, top] = [polar(c, c, a, wide * 0.76), polar(c, c, a + (hash(i, 32) - 0.5) * 0.3, wide * (0.2 + 0.07 * hash(i, 33)))];
      const len = Math.hypot(top[0] - foot[0], top[1] - foot[1]);
      return { foot, top, ax: (top[0] - foot[0]) / len, ay: (top[1] - foot[1]) / len, girth: wide * (0.085 + 0.04 * hash(i, 34)), bow: (hash(i, 35) - 0.5) * wide * 0.04 };
    });
    for (let i = 0; i < 36; i++) leafAt(polar(c, c, hash(i, 43) * TAU, wide * (0.3 + 0.28 * Math.sqrt((i + hash(i, 41)) / 36))), i);
    trees.forEach(({ foot, top, ax, ay, girth }, i) => {
      for (let j = 0; j < 3; j++) {
        const f = 0.5 + 0.17 * j;
        const from: Pt = [foot[0] + (top[0] - foot[0]) * f, foot[1] + (top[1] - foot[1]) * f];
        const end = polar(from[0], from[1], Math.atan2(ay, ax) + (j % 2 ? 1 : -1) * (0.45 + 0.4 * hash(i * 3 + j, 36)), wide * (0.09 + 0.07 * hash(i * 3 + j, 37)));
        q.taper([from, end], girth * (1 - 0.72 * f) * 0.42, wide * 0.004, solid(0x241006, 1));
        for (let n = 0; n < 3; n++) leafAt(polar(end[0], end[1], hash(i * 48 + j * 8 + n, 38) * TAU, wide * 0.045 * Math.sqrt(hash(i * 48 + j * 8 + n, 39))), 60 + i * 9 + j * 3 + n);
      }
    });
    for (const { foot, top, ax, ay, girth, bow } of trees) {
      const spine: Pt[] = [foot, [(foot[0] + top[0]) / 2 - ay * bow, (foot[1] + top[1]) / 2 + ax * bow], top];
      const side = (off: number): Pt[] => spine.map(([x, y], j) => [x - ay * girth * off * (1 - 0.36 * j), y + ax * girth * off * (1 - 0.36 * j)]);
      q.taper(spine, girth, girth * 0.28, linear(cssAngle(ax, ay), [[0, 0x180a04, 1], [1, 0x4a210b, 1]]));
      q.taper(side(0.34), girth * 0.11, girth * 0.03, solid(0xd0762a, 0.5));
      q.taper(side(-0.37), girth * 0.07, girth * 0.02, solid(0x8a4214, 0.4));
      for (const off of [-0.14, 0.02, 0.17]) q.taper(side(off), girth * 0.03, girth * 0.008, solid(0x0e0502, 0.5));
    }
    trees.forEach(({ top }, i) => {
      for (let n = 0; n < 6; n++) leafAt(polar(top[0], top[1], hash(i * 48 + n, 48) * TAU, wide * 0.06 * Math.sqrt(hash(i * 48 + n, 49))), 120 + i * 8 + n);
    });
  });
}

function raysArt(p: Pen, wide: number): Sprite | undefined {
  return p.sheet('outono-abre-raios', wide, wide, (q) => {
    const c = wide / 2;
    for (let i = 0; i < 18; i++) {
      const a = ((i + hash(i, 51) * 0.8) / 18) * TAU;
      const half = 0.025 + 0.09 * hash(i, 52) ** 2;
      q.poly([[c, c], polar(c, c, a - half, wide), polar(c, c, a + half, wide)], solid(0xfff1c2, 0.25 + 0.5 * hash(i, 53)));
    }
    q.mask(radial(0.5, 0.5, 1, [[0, 0xffffff, 1], [0.35, 0xffffff, 0.55], [1, 0xffffff, 0]]));
  }, Math.min(394 / wide, 0.5));
}

function hazeArt(p: Pen, wide: number, far: Sprite | undefined, near: Sprite | undefined): Sprite | undefined {
  return p.sheet('outono-abre-desfoque', wide, wide, (q) => {
    q.stamp(far, 0, 0, 1);
    q.stampAt(near, wide / 2, wide / 2, 1.08, 1.1, 0.85);
    q.add(() => q.glow(wide / 2, wide / 2, wide * 0.3, 0xfff3c4, 0.6));
  }, 0.1);
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const s = k * entranceTime;
  const eye: Pt = [w * 0.5, h * 0.44];
  const reach = Math.hypot(Math.max(eye[0], w - eye[0]), Math.max(eye[1], h - eye[1]));
  const wide = reach * 2.12;
  const size = wide * 0.085;
  const big = Math.hypot(w, h) * 1.5;
  const leafOf: LeafOf = (tone, shade) => leafArt(p, size, tones[tone].map((c) => mix(c, 0x2a1206, shade * 0.28)), `folha-${tone}-${shade}`);
  const far = farArt(p, wide, leafOf);
  const near = nearArt(p, wide, leafOf);
  const rays = raysArt(p, wide * 1.3);
  const small = leafArt(p, size, ember, 'brasa');
  const shade = leafArt(p, size, shadow, 'sombra');
  const hero = s > 0.05 ? heroArt(p, big) : undefined;
  const macro = s > 0.09 ? macroArt(p, w, h, big) : undefined;
  const haze = s > 0.13 ? hazeArt(p, wide, far, near) : undefined;
  if (s < 0.22) {
    for (const art of [far, near, rays, small, shade, hero, macro, haze]) p.stamp(art, 0, 0, 0.004);
    p.add((q) => [0xfff3c4, 0xffffff, 0xfde68a, 0xffe9a8, 0xfff7d6].forEach((tint) => q.glow(0, 0, 2, tint, 0.01)));
  }
  const open = smoothstep(span(s, 0, 0.34));
  const blur = smoothstep(span(s, heroAt + 0.12, hitAt));
  const gone = smoothstep(span(s, gustAt + 0.03, gustAt + 0.48));
  const turn = 0.25 + s * 0.07;
  const sun = polar(eye[0], eye[1], turn - 0.75, wide * 0.13);
  if (blur < 1) {
    p.stampAt(far, eye[0], eye[1], 1.02 + 0.02 * s, turn, open);
    p.add((q) => {
      q.glow(sun[0], sun[1], wide * 0.12, 0xfff3c4, 0.6 * open);
      q.glow(sun[0], sun[1], wide * 0.035, 0xffffff, 0.9 * open);
      q.stampAt(rays, sun[0], sun[1], 1, s * 0.06, (0.28 + 0.24 * wave(s * 4.3)) * open);
      q.stampAt(rays, sun[0], sun[1], 0.8, 1 - s * 0.045, (0.2 + 0.2 * wave(s * 3.1 + 2)) * open);
    });
    p.stampAt(near, eye[0], eye[1], 1.28 - 0.24 * open + 0.035 * s, turn * 1.8 + 0.6, open);
    p.add((q) => {
      q.glow(sun[0], sun[1], wide * 0.3, 0xfde68a, 0.16 * open);
      for (let i = 0; i < 12; i++) q.glow(w * hash(i, 55) + Math.sin(s * 0.9 + i) * 8 * u, h * hash(i, 56) - s * 5 * u, (1.2 + 2 * hash(i, 57)) * u, 0xfff3c4, 0.6 * open * (1 - blur) * wave(s * 2.2 + i * 1.9));
    });
  }
  if (blur > 0 && gone < 1) p.stampAt(haze, eye[0], eye[1], 1.1, turn, blur * (1 - gone));
  const fliers: Flier[] = [];
  if (s < hitAt + 0.2) for (let i = 0; i < 54; i++) {
    const dur = 1 + 0.5 * hash(i, 62);
    const life = (s - 0.36 - hash(i, 61) * (hitAt - dur - 0.26)) / dur;
    if (life <= 0 || life >= 1) continue;
    const depth = 1 - 0.95 * life ** 1.1;
    const [x, y] = polar(eye[0], eye[1], hash(i, 64) * TAU + 0.45 * Math.sin(life * 5 + i), (reach * (0.05 + 0.3 * hash(i, 63))) / depth ** 0.85);
    const flip = Math.cos(life * (4 + 7 * hash(i, 65)) + i);
    const scale = (0.194 * (0.8 + 0.5 * hash(i, 66))) / depth;
    fliers.push({ art: leafOf(i % 4, flip < 0 ? 1 : 0), x: x + Math.sin(life * 9 + i * 1.7) * size * scale * 0.4, y, scale, rot: hash(i, 67) * TAU + life * (2 + 5 * hash(i, 68)) * (i % 2 ? 1 : -1), flip, alpha: Math.min(life * 7, 1) * (depth < 0.14 ? 0.55 + (0.45 * depth) / 0.14 : 1) });
  }
  fliers.sort((a, b) => a.scale - b.scale);
  for (const leaf of fliers) lay(p, leaf.art, size, leaf.x, leaf.y, leaf.scale, leaf.rot, leaf.flip, leaf.alpha);
  const pose = (at: number): [number, number, number, number, number] => {
    const [fall, away] = [span(at, heroAt, hitAt), span(at, gustAt, gustAt + 0.62) ** 1.6];
    const settle = at > hitAt ? 0.05 * Math.exp((hitAt - at) * 9) * Math.cos((at - hitAt) * 22) : 0;
    const x = eye[0] + (w * 0.5 - eye[0]) * fall ** 1.5 + Math.cos(fall * 5.5) * (1 - fall) ** 1.5 * reach * 0.12 - away * w * 1.25;
    const y = eye[1] + (h * 0.5 - eye[1]) * fall ** 1.5 + Math.sin(fall * 5.5) * (1 - fall) ** 1.5 * reach * 0.12 + away * h * 0.3 - Math.sin(away * PI) * h * 0.12;
    return [x, y, (0.012 + 0.988 * fall ** 3.2 + settle) * (1 - 0.5 * away), tilt - (1 - fall) ** 1.4 * 3.4 - 1.9 * away + (fall >= 1 ? 0.02 * Math.sin(at * 2.1) : 0), Math.cos((1 - fall) ** 2 * 7.5) * Math.cos(away * 4.4)];
  };
  if (s > heroAt && s < gustAt + 0.62) {
    const [x, y, grow, spin, flip] = pose(s);
    const sharp = smoothstep(span(s, hitAt - 0.06, hitAt + 0.1)) * (1 - span(s, gustAt + 0.04, gustAt + 0.17));
    if (s > gustAt) for (const [back, alpha] of [[0.066, 0.14], [0.033, 0.3]]) {
      const [gx, gy, gk, gs, gf] = pose(s - back);
      lay(p, hero, big, gx, gy, gk, gs, gf, alpha, pivotAt);
    }
    if (grow * big < size * 1.6) lay(p, small, size, x, y, (grow * big) / size, spin, flip, 1, pivotAt);
    else if (sharp < 1) lay(p, hero, big, x, y, grow, spin, flip, 1, pivotAt);
    p.stampAt(macro, x, y, grow, spin - tilt, sharp);
    if (sharp > 0) {
      const held = span(s, hitAt, gustAt);
      p.add((q) => {
        q.glow(x + w * (0.24 - 0.34 * held), y - h * 0.2, Math.min(w, h) * 0.5, 0xffe9a8, 0.36 * sharp);
        q.rect(0, 0, w, h, 0, solid(0xffd9a0, 0.2 * Math.exp((hitAt - 0.02 - s) * 13) * sharp));
      });
      for (let i = 0; i < 3; i++) lay(p, shade, size, w * (1.3 - 1.9 * held) + (i - 1) * w * 0.42, h * (0.15 + 0.3 * i + 0.25 * held), 6 + i, 0.8 * i + held * 1.5, 1, 0.2 * sharp);
      drops.forEach(([dx, dy, dr], i) => {
        const [lx, ly] = [(dx - dr * 0.36) * big, (dy - dr * 0.4 - pivotAt) * big];
        const twinkle = wave(s * 11 + i * 2.4) ** 3;
        p.glint(x + grow * (lx * Math.cos(spin) - ly * Math.sin(spin)), y + grow * (lx * Math.sin(spin) + ly * Math.cos(spin)), dr * big * (1.2 + 1.6 * twinkle), 0xfff7d6, sharp * (0.35 + 0.65 * twinkle), 0.5);
      });
    }
  }
  if (s > gustAt - 0.1) {
    const leak = span(s, gustAt, gustAt + 0.2) * (1 - span(s, gustAt + 0.3, 3.6));
    p.add((q) => q.glow(w * 0.88, h * 0.08, Math.min(w, h) * 0.7, 0xfde68a, 0.3 * leak));
    const gust: Flier[] = [];
    for (let i = 0; i < 40; i++) {
      const life = (s - gustAt + 0.08 - hash(i, 71) * 0.5) / (0.6 + 0.4 * hash(i, 72));
      if (life <= 0 || life >= 1) continue;
      const close = hash(i, 73);
      const scale = 0.3 + 0.9 * close + 2.6 * close ** 6;
      gust.push({ art: leafOf(i % 4, i % 3 === 0 ? 1 : 0), x: w * (1.2 - 1.55 * life ** 0.9 * (0.85 + 0.4 * close)), y: h * (hash(i, 74) * 1.1 - 0.15 + 0.22 * life) + Math.sin(life * PI * (1 + 1.5 * hash(i, 75)) + i) * h * 0.07, scale, rot: hash(i, 76) * TAU - life * (3 + 6 * hash(i, 77)), flip: Math.cos(life * (6 + 8 * hash(i, 78)) + i), alpha: Math.min(life * 8, 1) * Math.min((1 - life) * 5, 1) * (scale > 2 ? 0.8 : 1) });
    }
    corners.forEach(([cx, cy, leafSize, rot, tone], i) => {
      const land = 3.52 + 0.05 * i;
      const life = span(s, gustAt + 0.22 + 0.07 * i, land);
      if (life <= 0 || s > land + 0.24) return;
      const e = 1 - (1 - life) ** 2.4;
      const [tx, ty] = [(cx < 0 ? w : 0) + cx * u, (cy < 0 ? h : 0) + cy * u];
      const [fx, fy] = [w * 1.15, h * (0.15 + 0.6 * hash(i, 81))];
      const [ox, oy] = polar(0, -Math.sin(e * PI) * h * 0.16, e * 7 + i, (1 - e) ** 2 * 26 * u);
      gust.push({ art: leafOf(tone, 0), x: fx + (tx - fx) * e + ox, y: fy + (ty - fy) * e + oy, scale: (leafSize * u * (1 + 1.6 * (1 - e))) / size, rot: rot + (1 - e) * (5 + i), flip: Math.cos((1 - e) * (8 + i)), alpha: Math.min(life * 6, 1) * (1 - span(s, land + 0.02, land + 0.22)) });
      const pop = span(s, land - 0.05, land + 0.3);
      p.glint(tx, ty, 11 * u * Math.sin(pop * PI), 0xfde68a, 0.9 * Math.sin(pop * PI), pop);
    });
    gust.sort((a, b) => a.scale - b.scale);
    for (const leaf of gust) lay(p, leaf.art, size, leaf.x, leaf.y, leaf.scale, leaf.rot, leaf.flip, leaf.alpha, 0);
    for (let i = 0; i < 18; i++) {
      const life = (s - gustAt - hash(i, 91) * 0.5) / (0.7 + 0.4 * hash(i, 92));
      if (life > 0 && life < 1) p.glint(w * (1.1 - 1.3 * life), h * (hash(i, 93) + 0.1 * Math.sin(life * 6 + i)), (2 + 3 * hash(i, 94)) * u, 0xfde68a, Math.sin(life * PI) * 0.8, life * 3);
    }
  }
  edgeFlash(p, r, span(s, gustAt + 0.35, entranceTime), 0xf0b168, 1);
}
