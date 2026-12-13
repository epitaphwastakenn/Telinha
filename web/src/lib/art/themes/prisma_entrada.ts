import { Pen, PI, TAU, clamp, cycle, hash, mix, polar, solid, wave, type Pt, type Shape, type Sprite } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.8;

const pastel = [0xa5f3fc, 0xc4b5fd, 0xfbcfe8, 0xfef9c3, 0xbbf7d0, 0xbfdbfe];
const spectrum = [0xff9ec7, 0xffc48a, 0xfff29a, 0x9af5b8, 0x86ecff, 0x9db8ff, 0xc9a2ff];
const tones = [0x16182e, 0x1b1e3a, 0x212447, 0x272b54, 0x1e2244, 0x2d3160];
const beamAt = 0.45;
const fanAt = 0.72;
const floodAt = 1.7;
const burstAt = 2.25;
const spokes = 16;
const bands = [0.13, 0.3, 0.5, 0.74, 1.08];
const rays = 28;

type V3 = [number, number, number];

interface Shard {
  points: Pt[];
  mid: Pt;
  far: number;
  turn: number;
  tone: number;
  salt: number;
}

interface Face {
  points: Pt[];
  normal: V3;
  mid: Pt;
  index: number;
}

const meshes = new Map<string, Shard[]>();

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function meshFor(w: number, h: number, cx: number, cy: number, reach: number): Shard[] {
  const key = `${Math.round(w)}x${Math.round(h)}`;
  const cached = meshes.get(key);
  if (cached) return cached;
  const at = (j: number, i: number): Pt => {
    const turn = ((i % spokes) + 0.5 * (j % 2) + (hash((i % spokes) + j * 31, 1) - 0.5) * 0.5) * (TAU / spokes);
    return polar(cx, cy, turn, reach * bands[j - 1] * (1 + (hash((i % spokes) + j * 31, 2) - 0.5) * 0.22));
  };
  const out: Shard[] = [];
  const add = (points: Pt[]) => {
    const mid: Pt = [(points[0][0] + points[1][0] + points[2][0]) / 3, (points[0][1] + points[1][1] + points[2][1]) / 3];
    out.push({ points, mid, far: Math.hypot(mid[0] - cx, mid[1] - cy) / reach, turn: Math.atan2(mid[1] - cy, mid[0] - cx), tone: Math.floor(hash(out.length, 3) * tones.length), salt: out.length });
  };
  for (let i = 0; i < spokes; i++) add([[cx, cy], at(1, i), at(1, i + 1)]);
  for (let j = 1; j < bands.length; j++) {
    for (let i = 0; i < spokes; i++) {
      const [a, b, c, d] = [at(j, i), at(j, i + 1), at(j + 1, i + 1), at(j + 1, i)];
      if (hash(i + j * 31, 4) < 0.5) add([a, b, c]);
      else add([a, b, d]);
      if (hash(i + j * 31, 4) < 0.5) add([a, c, d]);
      else add([b, c, d]);
    }
  }
  if (meshes.size > 8) meshes.clear();
  meshes.set(key, out);
  return out;
}

function gemFaces(cx: number, cy: number, a: number, spin: number): Face[] {
  const [cs, sn, cz, sz, ct, st] = [Math.cos(spin), Math.sin(spin), Math.cos(0.2), Math.sin(0.2), Math.cos(0.32), Math.sin(0.32)];
  const place = ([x, y, z]: V3): V3 => {
    const [x1, z1] = [x * cs + z * sn, z * cs - x * sn];
    const [x2, y2] = [x1 * cz - y * sz, x1 * sz + y * cz];
    return [x2, y2 * ct - z1 * st, y2 * st + z1 * ct];
  };
  const ring = (y: number): V3[] => [...Array(6).keys()].map((i): V3 => [0.52 * Math.cos((i / 6) * TAU), y, 0.52 * Math.sin((i / 6) * TAU)]);
  const [top, low] = [ring(-0.8), ring(0.8)];
  const shapes: V3[][] = [];
  for (let i = 0; i < 6; i++) shapes.push([[0, -1.5, 0], top[i], top[(i + 1) % 6]], [top[i], top[(i + 1) % 6], low[(i + 1) % 6], low[i]], [[0, 1.5, 0], low[(i + 1) % 6], low[i]]);
  return shapes.map((shape, index) => {
    const seen = shape.map(place);
    const [e, f] = [[seen[1][0] - seen[0][0], seen[1][1] - seen[0][1], seen[1][2] - seen[0][2]], [seen[2][0] - seen[0][0], seen[2][1] - seen[0][1], seen[2][2] - seen[0][2]]];
    const cross: V3 = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
    const middle = seen.reduce((sum, v): V3 => [sum[0] + v[0] / seen.length, sum[1] + v[1] / seen.length, sum[2] + v[2] / seen.length], [0, 0, 0] as V3);
    const size = (Math.hypot(cross[0], cross[1], cross[2]) || 1) * (cross[0] * middle[0] + cross[1] * middle[1] + cross[2] * middle[2] < 0 ? -1 : 1);
    return { points: seen.map(([x, y, z]): Pt => [cx + (x * a * 6) / (6 + z), cy + (y * a * 6) / (6 + z)]), normal: [cross[0] / size, cross[1] / size, cross[2] / size], mid: [cx + middle[0] * a, cy + middle[1] * a], index };
  });
}

function wallArt(p: Pen, mesh: Shard[], u: number): Sprite | undefined {
  return p.sheet('prisma-abre-parede', p.w, p.h, (q) => {
    tones.forEach((tone, index) => {
      const build = (shape: Shape) => {
        for (const shard of mesh) if (shard.tone === index) shape.points(shard.points, true);
      };
      q.fill(build, solid(tone, 1));
      q.outline(build, 1.2, solid(tone, 1));
    });
    q.outline((shape) => mesh.forEach((shard) => shape.points(shard.points, true)), Math.max(0.7 * u, 0.5), solid(0xa5b4fc, 0.16));
  });
}

function veinArt(p: Pen, mesh: Shard[], u: number): Sprite | undefined {
  return p.sheet('prisma-abre-veios', p.w, p.h, (q) => q.outline((shape) => mesh.forEach((shard) => shape.points(shard.points, true)), Math.max(0.7 * u, 0.5), solid(0xffffff, 1)));
}

function edgeHit(w: number, h: number, [x, y]: Pt, turn: number): Pt {
  const [c, sn] = [Math.cos(turn), Math.sin(turn)];
  const far = Math.min(c > 1e-6 ? (w - x) / c : c < -1e-6 ? -x / c : 1e9, sn > 1e-6 ? (h - y) / sn : sn < -1e-6 ? -y / sn : 1e9);
  return [x + c * far, y + sn * far];
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const m = Math.min(w, h);
  const [cx, cy] = [w / 2, h * 0.46];
  const reach = Math.hypot(Math.max(cx, w - cx), Math.max(cy, h - cy));
  const mesh = meshFor(w, h, cx, cy, reach);
  const grown = span(s, 0.08, 0.5);
  const a = m * 0.15 * (1 + 2.2 * (grown - 1) ** 3 + 1.2 * (grown - 1) ** 2);
  const exit: Pt = [cx + m * 0.054, cy];
  const flood = smooth(span(s, floodAt, burstAt - 0.05));
  const spread = 0.74 + (TAU - 0.74) * flood;
  const aim = 0.28 + 0.1 * Math.sin(s * 2.1);
  const long = Math.max(w, h) * 1.5 * (1 - (1 - span(s, fanAt, fanAt + 0.3)) ** 2);
  const stain = span(s, fanAt, fanAt + 0.12);
  const power = stain * (1 - span(s, burstAt, burstAt + 0.2));
  const heat = smooth(span(s, floodAt - 0.3, burstAt));
  const blast = span(s, burstAt, burstAt + 0.5);
  const placeAt = (turn: number) => (turn - aim - TAU * Math.round((turn - aim) / TAU)) / spread + 0.5;
  const toneAt = (v: number) => cycle(spectrum, (clamp(v, 0, 1) * (6 + flood)) / 7);
  const whole: Shard[] = [];
  const loose: [Shard, number][] = [];
  const young: [Shard, number][] = [];
  let shown = 0;
  for (const shard of mesh) {
    if (shard.points.every(([x]) => x < 0) || shard.points.every(([x]) => x > w) || shard.points.every(([, y]) => y < 0) || shard.points.every(([, y]) => y > h)) continue;
    shown++;
    const formed = span(s, 0.04 + 0.3 * shard.far, 0.2 + 0.3 * shard.far);
    const tau = (s - burstAt - 0.03 - 0.42 * shard.far ** 0.9 - 0.05 * hash(shard.salt, 5)) / 0.75;
    if (formed <= 0 || tau >= 1) continue;
    if (tau > 0) loose.push([shard, tau]);
    else if (formed < 1) young.push([shard, formed]);
    else whole.push(shard);
  }
  const [wall, veins] = [wallArt(p, mesh, u), veinArt(p, mesh, u)];
  const paint = (q: Pen) => {
    q.stamp(wall, 0, 0, 1);
    q.add((z) => z.stamp(veins, 0, 0, 0.3 * flood));
  };
  if (s < 0.1) for (const art of [wall, veins]) p.stamp(art, 0, 0, 0.004);
  if (whole.length === shown) paint(p);
  else if (whole.length) p.clip((shape) => whole.forEach((shard) => shape.points(shard.points, true)), paint);
  for (const [shard, formed] of young) {
    const points = shard.points.map(([x, y]): Pt => [shard.mid[0] + (x - shard.mid[0]) * (0.6 + 0.4 * formed), shard.mid[1] + (y - shard.mid[1]) * (0.6 + 0.4 * formed)]);
    p.poly(points, solid(tones[shard.tone], formed));
    p.add((q) => q.poly(points, solid(cycle(pastel, hash(shard.salt, 6)), 0.7 * (1 - formed))));
  }
  const shimmer = 1 - span(s, fanAt, fanAt + 0.3);
  const lights = new Map<number, Shard[]>();
  for (const shard of whole) {
    const v = placeAt(Math.atan2(shard.mid[1] - exit[1], shard.mid[0] - exit[0]));
    const near = Math.hypot(shard.mid[0] - exit[0], shard.mid[1] - exit[1]);
    if (v < 0 || v > 1 || near > long || stain <= 0) continue;
    const level = Math.round((Math.min(Math.min(v, 1 - v) * 8 + flood, 1) * stain * ((near < reach * 0.5 ? 0.46 : 0.32) + 0.2 * flood)) / 0.08);
    const slot = Math.min(Math.floor(v * 18), 17) * 32 + level;
    if (level > 0) lights.set(slot, [...(lights.get(slot) ?? []), shard]);
  }
  p.add((q) => {
    if (shimmer > 0) q.fill((shape) => {
      for (const shard of whole) if (Math.sin(s * 1.7 + shard.mid[0] * 0.021 - shard.mid[1] * 0.014 + hash(shard.salt, 7) * 5) > 0.93) shape.points(shard.points, true);
    }, solid(cycle(pastel, s * 0.3), 0.16 * shimmer));
    for (const [slot, list] of lights) q.fill((shape) => list.forEach((shard) => shape.points(shard.points, true)), solid(toneAt((Math.floor(slot / 32) + 0.5) / 18), (slot % 32) * 0.08));
  });
  const spin = s * 1.6 + 7 * Math.max(s - floodAt + 0.3, 0) ** 2;
  const faces = gemFaces(cx, cy, a, spin);
  const facet = (face: Face, front: boolean) => {
    const { points, normal, mid, index } = face;
    const shine = Math.max(normal[0] * -0.206 + normal[1] * -0.326 + normal[2] * -0.923, 0) ** 14;
    const tone = mix(cycle(pastel, 0.5 + 0.5 * normal[0] + 0.25 * normal[1] + index * 0.07 + s * 0.08 + heat * 0.6), 0xffffff, shine);
    const moved = blast > 0 ? points.map(([x, y]): Pt => [x + normal[0] * a * 3.4 * blast - (x - mid[0]) * 0.5 * blast, y + normal[1] * a * 3.4 * blast - (y - mid[1]) * 0.5 * blast]) : points;
    const seen = (1 - blast) ** 1.5;
    p.poly(moved, solid(mix(tone, 0x6366f1, front ? 0.16 : 0.4), (front ? 0.36 + 0.3 * heat + 0.4 * (1 - Math.abs(normal[2])) ** 1.5 + 0.3 * shine : 0.22 + 0.2 * heat) * seen));
    p.add((q) => q.poly(moved, solid(tone, (front ? 0.14 : 0.07) * seen)));
    p.line([...moved, moved[0]], (front ? 1 : 0.7) * u, solid(0xffffff, (front ? 0.9 : 0.35) * seen));
  };
  const from: Pt = [-4 * u, cy + h * 0.2];
  const into: Pt = [cx - m * 0.06, cy + m * 0.018];
  const shot = span(s, beamAt, fanAt);
  const beam = (shot > 0 ? 1 : 0) * (1 - span(s, burstAt, burstAt + 0.15)) * (0.85 + 0.15 * wave(s * 31));
  const tip: Pt = [from[0] + (into[0] - from[0]) * shot, from[1] + (into[1] - from[1]) * shot];
  p.add((q) => {
    if (beam > 0) {
      q.line([from, tip], 9 * u, solid(0xbfdbfe, 0.2 * beam));
      q.line([from, tip], 4 * u, solid(0xe0e7ff, 0.4 * beam));
      q.line([from, tip], 1.5 * u, solid(0xffffff, beam));
      q.glow(tip[0], tip[1], 11 * u, 0xffffff, 0.9 * beam);
      if (shot < 1) q.glint(tip[0], tip[1], 13 * u, 0xffffff, 1, s * 3);
      for (let i = 0; i < 5; i++) {
        const v = (s * 1.9 + i / 5) % 1;
        if (v < shot) q.glow(from[0] + (into[0] - from[0]) * v, from[1] + (into[1] - from[1]) * v, 4 * u, 0xffffff, 0.6 * beam);
      }
    }
    if (power > 0) {
      for (let i = 0; i < rays; i++) {
        const [t0, t1] = [aim - spread / 2 + (spread * i) / rays, aim - spread / 2 + (spread * (i + 1)) / rays];
        const edge = Math.min(Math.min(i + 0.5, rays - i - 0.5) / 3 + flood, 1);
        const streak = 0.75 + 0.5 * wave(s * (1.4 + hash(i, 21) * 2) + i * 1.3) ** 2;
        q.poly([polar(exit[0], exit[1], t0, a * 0.5), polar(exit[0], exit[1], t0, long), polar(exit[0], exit[1], t1, long), polar(exit[0], exit[1], t1, a * 0.5)], solid(cycle(spectrum, (((i + 0.5) / rays) * (6 + flood)) / 7), 0.26 * power * edge * streak * (0.74 / spread) ** 0.55));
      }
      q.glow(exit[0], exit[1], a * 0.9, 0xffffff, 0.4 * power * (1 - 0.5 * flood));
      for (let i = 0; i < 26; i++) {
        const turn = aim + (hash(i, 22) - 0.5) * spread * 0.94;
        const far = long * (0.06 + 0.72 * ((hash(i, 23) + s * 0.1 * (0.5 + hash(i, 24))) % 1));
        const [x, y] = polar(exit[0], exit[1], turn, far);
        q.glint(x, y, (2.5 + 4.5 * hash(i, 25)) * u * wave(s * 3.1 + i * 2.3) ** 2, mix(toneAt(placeAt(turn)), 0xffffff, 0.5), power, 0);
      }
      for (let i = 0; i < 7; i++) {
        const turn = aim + ((i + 0.5) / 7 - 0.5) * spread;
        const [x, y] = edgeHit(w, h, exit, turn);
        if (Math.hypot(x - exit[0], y - exit[1]) > long) continue;
        q.glow(x, y, 16 * u, spectrum[i], 0.7 * power);
        q.glint(x, y, (7 + 5 * wave(s * 5 + i)) * u, 0xffffff, 0.9 * power, 0);
      }
    }
  });
  if (grown > 0 && blast < 1) {
    p.add((q) => {
      q.glow(cx, cy, a * 2.6, 0xc4b5fd, 0.28 * grown * (1 - blast));
      q.glow(cx, cy, a * (1.5 + heat), 0xffffff, (0.14 + 0.4 * heat) * grown * (1 - blast));
    });
    for (const face of faces) if (face.normal[2] >= 0) facet(face, false);
    p.add((q) => {
      q.glow(cx, cy, a * 0.6, 0xffffff, 0.4 * (1 - blast));
      if (shot >= 1) q.line([into, exit], 2.4 * u, solid(0xffffff, 0.9 * beam));
    });
    for (const face of faces) if (face.normal[2] < 0) facet(face, true);
    for (const [x, y] of [faces[0].points[0], faces[2].points[0]]) p.glint(x, y, (5 + 11 * heat) * u * (0.7 + 0.3 * wave(s * 9)) * (1 - blast), 0xffffff, grown * (1 - blast), s * 0.6);
  }
  for (const [shard, tau] of loose) {
    const spinAxis = hash(shard.salt, 11) * PI;
    const [ax, ay] = [Math.cos(spinAxis), Math.sin(spinAxis)];
    const flip = Math.cos(tau * PI * (2 + 5 * hash(shard.salt, 12)));
    const push = (70 + 150 * hash(shard.salt, 13)) * u * (1 - (1 - tau) ** 2);
    const [ox, oy] = [Math.cos(shard.turn) * push, Math.sin(shard.turn) * push + 70 * u * tau * tau];
    const points = shard.points.map(([x, y]): Pt => {
      const [dx, dy] = [(x - shard.mid[0]) * (1 + 0.9 * tau), (y - shard.mid[1]) * (1 + 0.9 * tau)];
      const along = dx * ax + dy * ay;
      return [shard.mid[0] + ox + ax * along + (dx - ax * along) * flip, shard.mid[1] + oy + ay * along + (dy - ay * along) * flip];
    });
    const seen = (1 - tau) ** 1.3;
    const tint = cycle(spectrum, (shard.turn - aim) / TAU + 0.5);
    p.poly(points, solid(mix(tones[shard.tone], tint, 0.5), seen));
    const glint = Math.max(Math.cos(tau * PI * (2 + 5 * hash(shard.salt, 12)) + hash(shard.salt, 14) * TAU), 0) ** 16;
    p.add((q) => q.poly(points, solid(mix(tint, 0xffffff, glint), (0.3 + 0.6 * glint) * seen)));
    p.line([...points, points[0]], Math.max(0.8 * u, 0.5), solid(0xffffff, 0.5 * seen));
  }
  if (s >= burstAt) {
    const boom = Math.exp(-(s - burstAt) / 0.12);
    p.add((q) => {
      q.rect(0, 0, w, h, 0, solid(0xffffff, 0.2 * boom));
      q.glow(cx, cy, reach * 0.55, 0xffffff, 0.8 * boom);
      for (let i = 0; i < 2; i++) {
        const e = span(s, burstAt + i * 0.08, burstAt + 0.55 + i * 0.08);
        if (e > 0 && e < 1) q.ring(cx, cy, reach * 1.1 * (1 - (1 - e) ** 2), (7 - 5 * e) * u, i ? 0xc4b5fd : 0xffffff, 0.6 * (1 - e) ** 2);
      }
      for (let i = 0; i < 36; i++) {
        const age = (s - burstAt - 0.1 - 0.5 * hash(i, 31)) / (0.7 + 0.5 * hash(i, 32));
        if (age <= 0 || age >= 1) continue;
        q.glint(w * hash(i, 33) + Math.sin(age * 4 + i) * 6 * u, h * (hash(i, 34) * 0.9 + 0.25 * age), (3 + 5 * hash(i, 35)) * u * Math.sin(age * PI), cycle(pastel, hash(i, 36)), Math.sin(age * PI), age * 2);
      }
      for (let i = 0; i < 6; i++) {
        const pop = span(s, 3.05 + i * 0.07, 3.5 + i * 0.07);
        if (pop > 0 && pop < 1) q.glint(i % 2 ? w - (10 + hash(i, 37) * 30) * u : (10 + hash(i, 37) * 40) * u, h - (12 + hash(i, 38) * 28) * u, 13 * u * Math.sin(pop * PI), 0xffffff, Math.sin(pop * PI), pop);
      }
    });
  }
  edgeFlash(p, r, span(s, 2.9, entranceTime), 0xe0e7ff, 1);
}
