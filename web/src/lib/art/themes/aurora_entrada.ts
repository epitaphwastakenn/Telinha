import { Pen, PI, TAU, clamp, hash, linear, radial, solid, type Pt, type Sprite, type Stop } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.8;

const mint = 0x7dffb5;
const frost = 0xeafff3;
const teal = 0x2dd4bf;
const violet = 0x8b5cf6;
const pink = 0xe879f9;
const bandCount = 3;
const rayCount = 192;
const starCount = 360;
const rayWide = 12;
const rayTall = 160;
const rayGirth = 0.08;
const taper = 0.5;
const shaftLayers = 10;
const eye = 0.08;
const lookFrom = 0.34;
const lookTo = 1.5;
const night = 0x030c18;
const reaches = [3.2, 4.6, 8];
const farAt = [2.2, 4.4, 8.5];
const lifts = [1, 1.15, 1.3];
const talls = [1.5, 1.9, 3.2];
const folds = [7, 5, 6];
const drifts = [2.2, -1.7, 1.3];
const shines = [1.1, 0.9, 0.8];
const unrolls = [[0.4, 1.2], [0.28, 0.95], [0.12, 0.8]];
const planX = new Float32Array(rayCount * bandCount);
const planZ = new Float32Array(rayCount * bandCount);
const footX = new Float32Array(rayCount);
const footY = new Float32Array(rayCount);
const footDepth = new Float32Array(rayCount);
const tints: Stop[][] = [
  [[0, pink, 0], [0.1, pink, 0.1], [0.3, violet, 0.24], [0.5, 0x22d3ee, 0.36], [0.72, 0x34d399, 0.7], [0.9, 0x4ade80, 0.95], [0.955, mint, 1], [1, mint, 0]],
  [[0, violet, 0], [0.14, violet, 0.12], [0.4, 0x38bdf8, 0.3], [0.66, teal, 0.56], [0.88, 0x5eead4, 0.9], [0.955, 0x99f6e4, 1], [1, 0x99f6e4, 0]],
  [[0, 0xf472b6, 0], [0.16, pink, 0.18], [0.42, 0xa855f7, 0.38], [0.7, violet, 0.55], [0.9, 0x818cf8, 0.8], [0.955, 0xc4b5fd, 0.95], [1, 0xc4b5fd, 0]],
  [[0, pink, 0], [0.6, pink, 0], [0.84, 0xf472b6, 0.3], [0.955, 0xff7ad9, 0.85], [1, 0xff7ad9, 0]],
  [[0, violet, 0], [0.4, 0x22d3ee, 0.2], [0.75, 0x34d399, 0.5], [0.9, 0x4ade80, 0.55], [1, 0x4ade80, 0]],
  [[0, violet, 0], [0.4, 0x38bdf8, 0.18], [0.75, teal, 0.45], [0.9, 0x5eead4, 0.55], [1, 0x5eead4, 0]],
  [[0, pink, 0], [0.4, 0xa855f7, 0.22], [0.75, violet, 0.42], [0.9, 0x818cf8, 0.5], [1, 0x818cf8, 0]],
];

type Arts = (Sprite | undefined)[];

interface Scene {
  p: Pen;
  s: number;
  w: number;
  h: number;
  u: number;
  cx: number;
  cy: number;
  focal: number;
  sinP: number;
  cosP: number;
  world: number;
  horizon: number;
  open: number;
  hole: number;
  zx: number;
  zy: number;
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function bell(x: number): number {
  return (1 - x * x) ** 2;
}

function rayArts(p: Pen): Arts {
  const mid = rayWide / 2;
  const shaft = p.sheet('aurora-feixe', rayWide, rayTall, (q) => q.add(() => {
    for (let k = 1; k <= shaftLayers; k++) {
      const half = mid * (k / shaftLayers);
      const foot = rayTall * (1 - 0.05 * (k / shaftLayers) ** 2);
      q.poly([[mid - half, foot], [mid + half, foot], [mid + half * taper, 0], [mid - half * taper, 0]], solid(0xffffff, bell((k - 1) / shaftLayers) - bell(k / shaftLayers)));
    }
  }));
  return tints.map((stops, variant) => p.sheet(`aurora-raio-${variant}`, rayWide, rayTall, (q) => {
    q.rect(0, 0, rayWide, rayTall, 0, linear(180, stops));
    q.layer({ blend: 'destination-in' }, () => q.stamp(shaft, 0, 0));
  }));
}

function project(scene: Scene, x: number, y: number, z: number): [number, number, number] {
  const depth = y * scene.sinP + z * scene.cosP;
  const safe = Math.max(depth, 0.02);
  return [scene.cx + (scene.focal * x) / safe, scene.cy - (scene.focal * (y * scene.cosP - z * scene.sinP)) / safe, depth];
}

function bandAt(j: number, v: number, s: number, surge: number, swirl: number, open: number): [number, number] {
  const along = reaches[j] * (2 * v - 1);
  const fold = v * folds[j] * TAU - s * drifts[j] + j * 2.1;
  const deep = (0.34 + 0.14 * Math.sin(along * 0.9 + s * 0.6 + j)) * (1 - 0.6 * surge);
  const lineZ = farAt[j] + 0.035 * along * along + 0.3 * Math.sin(0.8 * along + j * 2.1 + s * 0.7);
  const turn = j * (TAU / 3) + swirl + v * 0.92 * TAU;
  const reach = (0.46 + 1.22 * v) * (1 + 5 * open) * (1 + 0.05 * Math.sin(s * 5 + j * 2));
  return [along + (Math.sin(turn) * reach - along) * surge - 0.36 * deep * Math.sin(2 * fold), lineZ + (-Math.cos(turn) * reach - lineZ) * surge + deep * Math.sin(fold)];
}

function ray(q: Pen, art: Sprite | undefined, x0: number, y0: number, x1: number, y1: number, wide: number, alpha: number) {
  const long = Math.hypot(x1 - x0, y1 - y0);
  if (long < 1.5 || alpha < 0.004) return;
  q.placed(x0, y0, wide / rayWide, Math.atan2(x1 - x0, y0 - y1), (z) => z.stamp(art, -rayWide / 2, -rayTall, alpha), long / rayTall);
}

function sky(scene: Scene) {
  const { p, s, w, h, u, world, hole, zx, zy } = scene;
  if (!(world > 0.004)) return;
  const dim = 0.9 * world;
  const soft = 40 * u + hole * 0.35;
  const far = Math.max(w, h) * 1.6;
  const core = dim * (1 - span(hole, 0, 24 * u));
  p.rect(0, 0, w, h, 0, radial(zx / w, zy / h, 3.2, [[0, night, core], [clamp(hole / far, 0, 0.97), night, core], [clamp((hole + soft) / far, 0.01, 0.99), night, dim], [1, night, dim]]));
  const floor = Math.min(h, scene.horizon) + 4;
  p.add((q) => {
    q.glowBox(w / 2, h, w * 0.9, h * 0.4, 0x0d9488, 0.16 * world * (1 - span(scene.open, 0, 0.2)));
    for (let i = 0; i < starCount; i++) {
      const turn = hash(i, 601) * TAU;
      const rise = Math.asin(hash(i, 602) ** 0.85);
      const flat = Math.cos(rise) * 60;
      const [x, y, depth] = project(scene, flat * Math.sin(turn), Math.sin(rise) * 60, flat * Math.cos(turn));
      if (depth < 1 || x < -4 || x > w + 4 || y < -4 || y > floor) continue;
      const veil = hole > 0 ? clamp((Math.hypot(x - zx, y - zy) - hole) / soft, 0, 1) : 1;
      const big = hash(i, 603) ** 4;
      const a = world * veil * (0.35 + 0.65 * hash(i, 604)) * (0.6 + 0.4 * Math.sin(s * (3 + hash(i, 605) * 6) + i));
      q.glow(x, y, u * (1.6 + big * 3.4), i % 3 ? 0xccfbf1 : 0xddd6fe, a * 0.6);
      q.circle(x, y, u * (0.45 + big * 0.7), solid(0xffffff, a));
    }
  });
}

function drape(scene: Scene, arts: Arts, mirror: boolean) {
  const { p, s, w, h, u, focal, open } = scene;
  if (mirror && scene.horizon > h) return;
  const surge = smooth(span(s, 1.2, 2.1));
  const swirl = 1.25 * smooth(span(s, 1.5, 3.5));
  const energy = smooth(span(s, 1.5, 2.15));
  const water = 0.5 * (1 - span(s, 1.2, 1.6));
  const leave = 1 - span(open, 0.7, 1);
  p.add((q) => {
    for (let j = bandCount - 1; j >= 0; j--) {
      const low = lifts[j];
      const first = j * rayCount;
      for (let i = 0; i < rayCount; i++) {
        if (!mirror) [planX[first + i], planZ[first + i]] = bandAt(j, i / (rayCount - 1), s, surge, swirl, open);
        const [fx, fy, depth] = project(scene, planX[first + i], mirror ? -2 * eye - low : low, planZ[first + i]);
        footX[i] = fx;
        footY[i] = fy;
        footDepth[i] = depth;
      }
      const [from, to] = unrolls[j];
      const head = -0.12 + 1.3 * span(s, from, to);
      const flare = 1 - span(s, to - 0.05, to + 0.12);
      const tone = j === 2 ? 0xc4b5fd : mint;
      for (let i = 0; i < rayCount; i++) {
        const v = i / (rayCount - 1);
        const gap = head - (j === 0 ? v : j === 1 ? 1 - v : Math.abs(2 * v - 1));
        const front = clamp(gap / 0.1, 0, 1);
        if (front <= 0) continue;
        const [x, z] = [planX[first + i], planZ[first + i]];
        const bundle = 0.72 + 0.34 * Math.sin(v * 31 + j * 3 + s * 0.8) * Math.sin(v * 13 - s * 0.5 + j) + (hash(i, 7 + j) > 0.9 ? 0.4 : 0);
        const tall = talls[j] * bundle * (0.3 + 0.7 * front) * (1 + 0.3 * energy);
        const [x0, y0, depth] = [footX[i], footY[i], footDepth[i]];
        if (depth < 0.2) continue;
        const [x1, y1] = project(scene, x, mirror ? -2 * eye - low - tall : low + tall, z);
        const wide = clamp((focal * rayGirth) / depth, 2.4 * u, 16 * u);
        if (Math.max(x0, x1) < -wide || Math.min(x0, x1) > w + wide || Math.min(y0, y1) > h + wide || Math.max(y0, y1) < -wide) continue;
        const [prev, next] = [Math.max(i - 1, 0), Math.min(i + 1, rayCount - 1)];
        const room = Math.hypot(footX[next] - footX[prev], footY[next] - footY[prev]) / (next - prev);
        const cover = Math.min(room / (wide * 0.45), 1.6) ** 0.75;
        const patch = 0.5 + 0.5 * Math.sin(v * 23 - s * 3.4 + j * 1.7) * Math.sin(v * 9 + s * 1.3 + j);
        const grain = 0.5 + 0.5 * Math.sin(i * 12.9898 + j * 78.233 + s * (2.5 + 4 * hash(i, 3 + j)));
        const ends = Math.min(1, v / 0.07, (1 - v) / 0.07);
        const lead = Math.exp(-((gap / 0.05) ** 2)) * flare;
        const a = shines[j] * front * ends * leave * clamp((depth - 0.2) / 0.35, 0, 1) * (0.3 + 0.7 * patch) * (j === 2 ? 0.6 + 0.4 * grain : 0.35 + 0.65 * grain * grain) * cover * (1 + 1.2 * lead) * (1 + 0.28 * energy * (0.6 + 0.4 * Math.sin(s * 7.5 - v * 6)));
        const variant = j === 2 ? 2 : Math.sin(v * 9 + j * 2 + s * 0.5) + (hash(i, 41 + j) - 0.5) * 1.2 + (j ? -0.4 : 0.4) > 0 ? 0 : 1;
        if (a < 0.012) continue;
        if (mirror) {
          if (i % 2 === 0) ray(q, arts[4 + variant], x0, y0, x1 + Math.sin(s * 3 + i * 1.7) * 2 * u, y1, wide * 3.4, a * water * 1.5);
          continue;
        }
        const long = Math.hypot(x1 - x0, y1 - y0);
        ray(q, arts[variant], x0, y0, x1, y1, wide, a);
        if (j === 0 && i % 3 === 0) ray(q, arts[variant], x0, y0, x1, y1, wide * 0.4, a * 0.4);
        const blush = j < 2 ? a * energy * (0.5 + 0.5 * Math.sin(v * 15 - s * 5 + j * 2)) ** 2 : 0;
        if (blush > 0.05) ray(q, arts[3], x0, y0, x1, y1, wide, blush);
        if (i % 2 === 0) q.glow(x0, y0, wide * 1.4, tone, a * 0.13);
        if (i % 25 === 0) q.glow((x0 + x1) / 2, (y0 + y1) / 2, long * 0.55, j === 2 ? violet : 0x34d399, a * 0.14);
        if (i % 5 === 0) {
          const at = 1 - ((s * (0.7 + hash(i, 21 + j) * 0.8) + hash(i, 22 + j)) % 1);
          q.placed(x0 + (x1 - x0) * at, y0 + (y1 - y0) * at, 1, Math.atan2(x1 - x0, y0 - y1), (z2) => z2.glowBox(0, 0, wide * 0.3, long * 0.09, frost, a * Math.sin(at * PI) * (0.4 + 0.6 * energy)));
        }
      }
      if (mirror || !(flare > 0 && head > 0 && head < 1)) continue;
      for (const v of j === 0 ? [head] : j === 1 ? [1 - head] : [0.5 - head / 2, 0.5 + head / 2]) {
        const [x, z] = bandAt(j, v, s, surge, swirl, open);
        const [hx, hy, depth] = project(scene, x, low, z);
        if (depth < 0.3) continue;
        q.glow(hx, hy, 15 * u, tone, 0.7 * flare);
        q.glow(hx, hy, 5 * u, 0xffffff, 0.9 * flare);
      }
    }
  });
}

function lake(scene: Scene, lit: number) {
  const { p, w, h, u, cx, horizon, world } = scene;
  if (horizon > h + 2 || !(world > 0.004)) return;
  p.rect(-2, horizon, w + 4, h - horizon + 4, 0, linear(180, [[0, 0x08303a, world], [0.3, 0x041722, world], [1, 0x010a11, world]]));
  p.add((q) => q.glowBox(cx, horizon, w * 0.8, 22 * u, teal, 0.3 * world * lit));
}

function shore(scene: Scene, lit: number) {
  const { p, s, w, h, u, horizon, world } = scene;
  if (horizon > h + 30 * u || !(world > 0.004)) return;
  for (const [far, base, tall, salt, top, low] of [[60, 0.01, 0.1, 1.3, 0x0e3444, 0x04141d], [38, -0.006, 0.07, 4.1, 0x071d2a, 0x020a10]]) {
    const points: Pt[] = [];
    const echo: Pt[] = [];
    for (let i = 0; i <= 72; i++) {
      const turn = -1.2 + (2.4 * i) / 72;
      const peak = Math.max(base + tall * (0.5 + 0.5 * Math.sin(turn * 5.1 + salt)) * (0.55 + 0.45 * Math.sin(turn * 13.7 + salt * 2)) + tall * 0.22 * Math.abs(Math.sin(turn * 31 + salt)), 0);
      const [x, y] = project(scene, Math.sin(turn) * far, peak * far, Math.cos(turn) * far);
      points.push([x, Math.min(y, horizon)]);
      echo.push([x, horizon + (horizon - Math.min(y, horizon)) * 0.9]);
    }
    p.poly([...points, [points[72][0], horizon + 1], [points[0][0], horizon + 1]], linear(180, [[0, top, world], [0.5, low, world], [1, low, world]]));
    p.poly([...echo, [echo[72][0], horizon], [echo[0][0], horizon]], solid(0x010709, 0.6 * world));
  }
  if (horizon > h) return;
  for (let i = 0; i < 26; i++) {
    const t = hash(i, 811) ** 1.6;
    p.blob(w * hash(i, 812) + Math.sin(s * 0.7 + i) * 6 * u, horizon + (h - horizon) * (0.04 + 0.96 * t), u * (10 + 30 * t), u * (0.8 + 2.2 * t), 0x010a10, 0.3 * world);
  }
  p.add((q) => {
    for (let i = 0; i < 14; i++) {
      const t = hash(i, 821) ** 1.4;
      q.glowBox(w * hash(i, 822) + Math.sin(s * 0.9 + i * 2) * 5 * u, horizon + (h - horizon) * (0.05 + 0.95 * t), u * (8 + 30 * t), u * (0.4 + 1.1 * t), mint, 0.2 * world * lit * (0.5 + 0.5 * Math.sin(s * 2.3 + i)));
    }
  });
}

function pool(scene: Scene, arts: Arts) {
  const { p, s, w, h, u } = scene;
  const swell = smooth(span(s, 3.28, 3.5)) * (1 - smooth(span(s, 3.52, 3.8)));
  if (!(swell > 0.01)) return;
  const high = 1.5 - 0.5 * span(s, 3.4, 3.75);
  const step = 3 * u;
  p.add((q) => {
    for (let x = 0, i = 0; x < w; x += step, i++) {
      const fold = 0.5 + 0.5 * Math.sin((x * 0.045) / u + s * 2.2) * Math.sin((x * 0.017) / u - s * 1.1 + 1);
      const tall = u * (22 + 30 * fold) * (0.75 + 0.25 * hash(i, 711)) * high;
      ray(q, arts[i % 3 === 2 ? 2 : i % 2], x, h + u, x, h - tall, step * 2.6, 0.55 * swell * (0.4 + 0.6 * fold));
    }
    q.glowBox(w / 2, h, w * 0.6, 26 * u, mint, 0.2 * swell);
    for (let i = 0; i < 46; i++) {
      const age = (s - 3.34 - 0.14 * hash(i, 701)) / (0.22 + 0.1 * hash(i, 702));
      if (!(age > 0 && age < 1)) continue;
      const x = w * hash(i, 703) + Math.sin(age * 5 + i) * 5 * u;
      const y = h - u * (6 + (30 + 70 * hash(i, 704)) * (1 - (1 - age) ** 2.2));
      const a = Math.sin(age * PI) ** 0.8 * (0.5 + 0.5 * Math.sin(age * 20 + i) ** 2);
      q.glow(x, y, u * 4, [mint, 0x99f6e4, 0xf0abfc, 0xc4b5fd][i % 4], a * 0.6);
      q.glow(x, y, u * 1.3, 0xffffff, a);
    }
  });
}

function rim(scene: Scene, r: number) {
  const { p, s, w, h, u } = scene;
  const run = smooth(span(s, 3, 3.42));
  const reach = w + h;
  const gone = 1 - span(s, 3.42, 3.56);
  if (run > 0 && gone > 0) {
    p.add((q) => {
      for (let n = 0; n < 16; n++) {
        const d = (run - n * 0.018) * reach;
        if (d < 0) break;
        const fade = (1 - n / 16) ** 1.6 * gone;
        for (const side of [-1, 1]) {
          const [x, y] = d < w / 2 ? [w / 2 + side * d, 1] : d < w / 2 + h ? [side < 0 ? 1 : w - 1, d - w / 2] : [w / 2 + side * (reach - d), h - 1];
          q.glow(x, y, (n ? 9 : 16) * u, n ? teal : mint, fade * 0.75);
          if (!n) q.glow(x, y, 5 * u, 0xffffff, fade);
        }
      }
    });
  }
  const meet = span(s, 3.4, 3.8);
  const flash = Math.sin(Math.min(meet * 2.4, 1) * PI);
  p.glint(w / 2, h - 1.5, 20 * u * flash, frost, flash);
  edgeFlash(p, r, meet, teal, 0.9);
  edgeFlash(p, r, span(s, 3.44, 3.8), violet, 0.5);
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h] = [p.w, p.h];
  const pitch = lookFrom + 0.03 * span(s, 0, 1.15) + (lookTo - lookFrom - 0.03) * smooth(span(s, 1.15, 2));
  const focal = 0.5 * Math.max(h, w * 0.75);
  const cy = h * 0.47;
  const open = span(s, 2.8, 3.45) ** 1.8;
  const world = span(s, 0.02, 0.3) * (1 - span(s, 3.4, 3.5));
  const hole = focal * 0.13 * (1 + 5 * open) * span(open, 0, 0.1) + Math.hypot(w, h) * 1.3 * span(open, 0.55, 1) ** 2;
  const scene: Scene = { p, s, w, h, u: cardUnit(p), cx: w / 2, cy, focal, sinP: Math.sin(pitch), cosP: Math.cos(pitch), world, horizon: cy + focal * Math.tan(pitch), open, hole, zx: w / 2, zy: cy - focal / Math.tan(pitch) };
  const arts = rayArts(p);
  const lit = span(s, 0.2, 1);
  sky(scene);
  drape(scene, arts, false);
  lake(scene, lit);
  drape(scene, arts, true);
  shore(scene, lit);
  pool(scene, arts);
  rim(scene, r);
}
