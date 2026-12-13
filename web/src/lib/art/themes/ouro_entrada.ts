import { Pen, PI, TAU, clamp, cycle, hash, linear, solid, wave, type Paint, type Pt, type Sprite } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.7;

const cream = 0xfff7d6;
const gold = 0xfcd34d;
const amber = 0xf59e0b;
const umber = 0x8a4a0b;
const soot = 0x1c1004;
const metal = [0xfff7d6, 0xfcd34d, 0xb45309, 0xfde68a, 0x8a4a0b, 0xfcd34d];
const leafGold = linear(160, [[0, 0xfff3c4, 1], [0.45, 0xfcd34d, 1], [1, 0xb45309, 1]]);
const pourEnd = 0.85;
const carveFrom = 0.95;
const carveTo = 2.1;
const openFrom = 2.55;
const openTo = 3.32;
const stripCount = 40;
const dustCount = 80;
const dripCount = 7;
const volutes: [number, number, number, number, number, number][] = [
  [0.2, 0.08, 0.66, 0.98, 1, 0],
  [0.2, 0.08, 0.42, 0.15, -1, 0.12],
  [0.56, 0.5, 0.44, 2.0, -1, 0.32],
  [0.62, 0.2, 0.34, -0.35, 1, 0.42],
  [0.26, 0.64, 0.38, 1.25, 1, 0.52],
  [0.88, 0.88, 0.34, 3.85, 1, 0.68],
  [0.88, 0.88, 0.28, 4.5, -1, 0.76],
];

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function scrollPoints(x: number, y: number, size: number, rot: number, flip: number): Pt[] {
  const [sn, cs] = [Math.sin(rot), Math.cos(rot)];
  const points: Pt[] = [];
  for (let i = 0; i <= 28; i++) {
    const v = i / 28;
    const a = v * 4.6;
    const reach = size * (0.5 * (1 - v) ** 0.85 + 0.035);
    const [lx, ly] = [size * 0.535 - Math.cos(a) * reach, -Math.sin(a) * reach * flip];
    points.push([x + lx * cs - ly * sn, y + lx * sn + ly * cs]);
  }
  return points;
}

function volute(q: Pen, points: Pt[], size: number, u: number, grown: number, live: boolean) {
  const count = Math.ceil(grown * 28);
  if (count < 1) return;
  const part = points.slice(0, count + 1);
  const width = (v: number) => size * (0.085 - 0.063 * v * grown) * Math.min((1 - v) * grown * 8 + 0.15, 1);
  q.ribbon(part.map(([x, y]): Pt => [x + 0.9 * u, y + 1.2 * u]), width, solid(soot, 0.6));
  q.ribbon(part, width, leafGold);
  q.ribbon(part.map(([x, y]): Pt => [x - 0.3 * u, y - 0.45 * u]), (v) => width(v) * 0.26, solid(cream, 0.85));
  const [tx, ty] = part[part.length - 1];
  if (grown >= 1) q.circle(tx, ty, size * 0.05, solid(0xfff3c4, 1));
  else if (live) {
    q.add(() => {
      q.glow(tx, ty, 9 * u, amber, 0.8);
      q.glow(tx, ty, 3.4 * u, 0xffffff, 1);
    });
    q.glint(tx, ty, 9 * u, cream, 0.9);
  }
}

function ringArt(p: Pen, u: number, r: number): Sprite | undefined {
  const size = (r + 8 * u) * 2;
  return p.sheet('ouro-abre-anel', size, size, (z) => {
    const c = size / 2;
    z.conicRing(c, c, r, 3 * u, (v) => [cycle(metal, v * 2 + 0.08), 1]);
    z.ring(c, c, r + 1.5 * u, 0.6 * u, 0xfffbeb, 0.75);
    z.conicRing(c, c, r - 5 * u, 1.2 * u, (v) => [cycle(metal, v * 3 + 0.4), 0.9]);
    for (let i = 0; i < 16; i++) z.circle(c + Math.cos((i / 16) * TAU) * (r + 5.5 * u), c + Math.sin((i / 16) * TAU) * (r + 5.5 * u), 1.3 * u, solid(i % 2 ? gold : cream, 1));
  }, 1.4);
}

function ornament(q: Pen, u: number, grownAt: (order: number) => number, live: boolean, band: Sprite | undefined) {
  const [w, h] = [q.w, q.h];
  const [half, tall, m] = [w / 2, h / 2, Math.min(w, h) / 2];
  for (const [sx, sy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) {
    for (const [fx, fy, size, rot, flip, order] of volutes) {
      const grown = grownAt(order);
      if (grown <= 0) continue;
      const points = scrollPoints(half * fx, tall * fy, m * size, rot, flip).map(([x, y]): Pt => [half + sx * x, tall + sy * y]);
      volute(q, points, m * size, u, grown, live);
    }
  }
  const ring = grownAt(-0.08);
  q.stampAt(band, half, tall, 0.6 + 0.4 * ring, 0, ring);
}

function plateArt(p: Pen, u: number): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('ouro-abre-placa', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x7a4f12, 1], [0.3, 0x4a2f0a, 1], [0.65, 0x2e1f08, 1], [1, 0x6b4410, 1]]));
    q.add(() => {
      for (let i = 0; i < 7; i++) {
        const x = w * (0.05 + i * 0.16);
        const wide = w * (0.05 + hash(i, 2) * 0.09);
        q.poly([[x, 0], [x + wide, 0], [x + wide - h * 0.42, h], [x - h * 0.42, h]], linear(90, [[0, 0xffffff, 0], [0.5, cream, 0.05 + hash(i, 3) * 0.08], [1, 0xffffff, 0]]));
      }
      q.blob(w / 2, h / 2, w * 0.7, h * 0.6, amber, 0.2);
    });
    for (let i = 0; i < 120; i++) q.rect(w * hash(i, 5), h * hash(i, 6), (10 + 30 * hash(i, 7)) * u, 0.5 * u, 0, solid(i % 2 ? cream : soot, 0.05));
    const trim: Paint = linear(150, [[0, cream, 1], [0.3, gold, 1], [0.6, 0xb45309, 1], [0.8, 0xfde68a, 1], [1, cream, 1]]);
    for (const x of [0, w / 2]) {
      q.outline((shape) => shape.rect(x + 5 * u, 5 * u, w / 2 - 10 * u, h - 10 * u, 5 * u), 1.8 * u, trim);
      q.outline((shape) => shape.rect(x + 9.5 * u, 9.5 * u, w / 2 - 19 * u, h - 19 * u, 3 * u), 0.7 * u, solid(gold, 0.5));
    }
    q.rect(w / 2 - 0.7 * u, 0, 1.4 * u, h, 0, solid(soot, 0.95));
    q.rect(w / 2 - 1.6 * u, 0, 0.8 * u, h, 0, solid(cream, 0.6));
    q.rect(w / 2 + 0.8 * u, 0, 0.8 * u, h, 0, solid(umber, 0.8));
  });
}

function doorArt(p: Pen, u: number, plate: Sprite | undefined, band: Sprite | undefined): Sprite | undefined {
  return p.sheet('ouro-abre-porta', p.w, p.h, (q) => {
    q.stamp(plate, 0, 0, 1);
    ornament(q, u, () => 1, false, band);
  });
}

function moltenArt(p: Pen): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('ouro-abre-fundido', w, h, (q) => {
    const stops: [number, number, number][] = [];
    for (let i = 0; i <= 18; i++) stops.push([i / 18, [0x8a4a0b, 0xf2b01e, 0xfff3c4, 0xfcd34d, 0xb45309, 0xfde68a, 0xd97706, 0x6b3a08, 0xfbbf24][(i * 4 + Math.floor(hash(i, 9) * 2)) % 9], 1]);
    q.rect(0, 0, w, h, 0, linear(90, stops));
    for (let i = 0; i < 26; i++) q.blob(w * hash(i, 15), h * hash(i, 16), w * (0.02 + 0.05 * hash(i, 17)), h * (0.25 + 0.45 * hash(i, 18)), i % 3 ? umber : 0x5c3709, 0.34);
    q.add(() => {
      for (let i = 0; i < 22; i++) q.blob(w * hash(i, 11), h * hash(i, 12), w * (0.012 + 0.03 * hash(i, 13)), h * (0.2 + 0.4 * hash(i, 14)), i % 2 ? 0xfffbe6 : gold, 0.3);
    });
  });
}

function gemArt(p: Pen, r: number): Sprite | undefined {
  return p.sheet('ouro-abre-gema', r * 2.8, r * 2.8, (q) => {
    const [x, y] = [r * 1.4, r * 1.4];
    q.circle(x, y, r * 1.32, linear(150, [[0, cream, 1], [0.5, gold, 1], [1, 0x92400e, 1]]));
    const tips: Pt[] = [[x, y - r], [x + r * 0.86, y], [x, y + r], [x - r * 0.86, y]];
    q.poly(tips, linear(180, [[0, 0xff8fa3, 1], [0.5, 0xe11d48, 1], [1, 0x7f1d3a, 1]]));
    q.poly([tips[0], tips[1], [x, y]], solid(0xffd6de, 0.55));
    q.poly([tips[2], tips[3], [x, y]], solid(0x4c0519, 0.35));
    q.poly([[x - r * 0.3, y - r * 0.45], [x, y - r * 0.8], [x + r * 0.12, y - r * 0.4]], solid(0xffffff, 0.75));
  }, 1.5);
}

function pour(p: Pen, s: number, u: number, plate: Sprite | undefined, molten: Sprite | undefined) {
  const [w, h] = [p.w, p.h];
  const run = span(s, 0, pourEnd);
  const front = -40 * u + (h + 110 * u) * run ** 1.6;
  const lead = Math.sin(PI * span(s, 0, pourEnd * 1.04)) ** 0.8;
  const cool = smooth(span(s, 0.72, 1.3));
  const line: Pt[] = [];
  for (let x = -6 * u; x <= w + 10 * u; x += 4 * u) {
    let y = front + 3 * u * Math.sin((x / u) * 0.05 + s * 4);
    for (let j = 0; j < dripCount; j++) y += (30 + 60 * hash(j, 1)) * u * lead * Math.exp(-(((x - (w * (j + 0.5 + (hash(j, 2) - 0.5) * 0.6)) / dripCount) / ((8 + 8 * hash(j, 3)) * u)) ** 2));
    line.push([x, y]);
  }
  p.clip((shape) => shape.points([[-6 * u, -6 * u], [w + 10 * u, -6 * u], ...line.slice().reverse()]), (q) => {
    q.stamp(plate, 0, 0, 1);
    q.stamp(molten, 0, 0, 1 - cool);
    q.add(() => {
      q.line(line, 30 * u, solid(amber, 0.25 * (1 - cool)));
      for (let i = 0; i < 9; i++) q.blob(w * hash(i, 21), ((s * (0.6 + hash(i, 22)) * h * 1.6 + h * hash(i, 23)) % (h * 1.3)) - h * 0.15, w * (0.02 + 0.03 * hash(i, 24)), h * 0.2, 0xfffbe6, 0.45 * (1 - cool));
    });
  });
  if (run < 1) {
    p.line(line, 5 * u, solid(umber, 0.95));
    p.line(line.map(([x, y]): Pt => [x, y - 2.4 * u]), 2 * u, solid(0xfffbe6, 0.95));
    p.add((q) => q.line(line, 14 * u, solid(amber, 0.2)));
  }
}

function doors(p: Pen, s: number, u: number, door: Sprite | undefined) {
  const [w, h] = [p.w, p.h];
  const swing = smooth(span(s, openFrom, openTo));
  const turn = (PI / 2) * 0.985 * swing;
  const [across, away] = [Math.cos(turn), Math.sin(turn)];
  const seen = 1 - smooth(span(s, openTo - 0.32, openTo - 0.1));
  const light = Math.sin(PI * span(s, openFrom - 0.05, openTo + 0.25) ** 0.6) ** 1.5;
  p.add((q) => {
    const gapHalf = (w / 2) * (1 - across);
    q.glowBox(w / 2, h / 2, gapHalf + 46 * u, h * 0.75, cream, 0.75 * light);
    q.glowBox(w / 2, h / 2, gapHalf * 0.6 + 14 * u, h * 0.6, 0xffffff, 0.8 * light);
    for (let i = 0; i < 14; i++) {
      const a = (i / 14) * TAU + 0.2 + 0.25 * Math.sin(s * 1.3 + i);
      const len = Math.max(w, h) * (0.5 + 0.45 * hash(i, 31));
      q.placed(w / 2, h / 2, 1, a, (z) => z.glowBox(len * 0.5, 0, len * 0.5, (4 + 6 * hash(i, 32)) * u, i % 2 ? gold : cream, 0.5 * light * (0.6 + 0.4 * wave(s * 5 + i * 2))));
    }
  });
  p.layer({ alpha: seen }, (q) => {
    for (const side of [0, 1]) {
      for (let n = 0; n < stripCount; n++) {
        const [u0, u1] = [n / stripCount, (n + 1) / stripCount];
        const shrink = 1 - 0.22 * away * ((u0 + u1) / 2);
        const [x0, x1] = side ? [w - (u1 * w) / 2, w - (u0 * w) / 2] : [(u0 * w) / 2, (u1 * w) / 2];
        q.placed(side ? w * (1 - across) : 0, (h / 2) * (1 - shrink), across, 0, (z) => z.clip((shape) => shape.rect(x0 - 0.5, -2, x1 - x0 + 1, h + 4), () => {
          z.stamp(door, 0, 0, 1);
          z.rect(x0 - 1, 0, x1 - x0 + 2, h, 0, solid(0x120a02, away * (0.12 + 0.5 * ((u0 + u1) / 2))));
        }), shrink);
      }
      const edge = side ? w - (w / 2) * across : (w / 2) * across;
      const lift = (h / 2) * 0.22 * away;
      const thick = 6 * u * away;
      q.rect(side ? edge - thick : edge, lift, thick, h - lift * 2, 0, solid(gold, 1));
      q.rect(side ? edge - thick * 0.35 : edge, lift, thick * 0.35, h - lift * 2, 0, solid(cream, 1));
      q.rect(side ? edge - thick : edge + thick * 0.65, lift, thick * 0.35, h - lift * 2, 0, solid(0x92400e, 1));
      const hinge = side ? w : 0;
      q.line([[hinge, 0], [edge, lift]], 1.6 * u, solid(gold, 0.9));
      q.line([[hinge, h], [edge, h - lift]], 1.6 * u, solid(umber, 0.9));
    }
  });
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const plate = plateArt(p, u);
  const band = ringArt(p, u, Math.min(w, h) * 0.1);
  const door = doorArt(p, u, plate, band);
  if (s < 1.32) pour(p, s, u, plate, moltenArt(p));
  else if (s < carveTo + 0.05) p.stamp(plate, 0, 0, 1);
  if (s >= carveFrom && s < carveTo + 0.05) ornament(p, u, (order) => span(s, carveFrom + order * (carveTo - carveFrom - 0.42), carveFrom + order * (carveTo - carveFrom - 0.42) + 0.42), true, band);
  if (s >= carveTo + 0.05 && s < openFrom) p.stamp(door, 0, 0, 1);
  if (s >= openFrom && s < openTo + 0.05) doors(p, s, u, door);
  const sweep = span(s, 2.05, 2.5);
  if (sweep > 0 && sweep < 1) {
    const x = -w * 0.5 + sweep * w * 2;
    p.add((q) => q.poly([[x, 0], [x + w * 0.3, 0], [x + w * 0.3 - h * 0.45, h], [x - h * 0.45, h]], linear(90, [[0, 0xffffff, 0], [0.5, cream, 0.6 * Math.sin(sweep * PI)], [1, 0xffffff, 0]])));
  }
  const set = span(s, 1.95, 2.25);
  const gone = span(s, openFrom, openFrom + 0.22);
  if (set > 0 && gone < 1) {
    const pop = 1 + 2.70158 * (set - 1) ** 3 + 1.70158 * (set - 1) ** 2;
    const unlock = Math.exp(-(((s - openFrom + 0.04) / 0.09) ** 2));
    const shine = clamp(wave(s * 5) ** 3 * 0.6 + unlock, 0, 1);
    const round = Math.min(w, h) * 0.058;
    const size = pop * (1 + 0.5 * gone);
    p.add((q) => q.glow(w / 2, h / 2, round * size * 2.8, 0xfb7185, (0.35 + 0.45 * shine) * (1 - gone)));
    p.stampAt(gemArt(p, round), w / 2, h / 2, size, 0, 1 - gone);
    p.glint(w / 2 - round * size * 0.25, h / 2 - round * size * 0.4, round * size * 1.6 * shine, 0xffe4e6, shine * (1 - gone));
    if (unlock > 0.02) {
      p.add((q) => {
        q.glow(w / 2, h / 2, w * 0.5 * unlock, 0xffe4e6, 0.8 * unlock);
        q.glowBox(w / 2, h / 2, w * 0.7 * unlock, 3 * u, 0xffffff, unlock);
        q.glowBox(w / 2, h / 2, 3 * u, h * 0.6 * unlock, 0xffffff, unlock);
      });
    }
  }
  p.add((q) => {
    for (let i = 0; i < dustCount; i++) {
      const age = (s - openFrom - 0.05 - 0.5 * hash(i, 41)) / (0.7 + 0.5 * hash(i, 42));
      if (age <= 0 || age >= 1) continue;
      const side = i % 2 ? 1 : -1;
      const x = w / 2 + side * w * (0.04 + 0.46 * hash(i, 43)) * (0.4 + 0.6 * age) + Math.sin(age * 6 + i) * 6 * u;
      const y = h * hash(i, 44) + (20 + 70 * hash(i, 45)) * u * age * age;
      const a = Math.sin(age * PI) ** 0.7 * (0.4 + 0.6 * wave(s * (6 + 5 * hash(i, 46)) + i));
      q.glow(x, y, (2.5 + 3 * hash(i, 47)) * u, 0xfbbf24, a * 0.7);
      q.glow(x, y, 1 * u, cream, a);
    }
  });
  edgeFlash(p, r, span(s, 3, entranceTime), gold, 1);
  edgeFlash(p, r, span(s, 3.15, entranceTime), cream, 0.5);
}
