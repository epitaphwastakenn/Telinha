import { Pen, PI, clamp, hash, linear, solid, type Pt, type Shape, type Sprite } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.4;

const ember = 0xf97316;
const flameGold = 0xfbbf24;
const hot = 0xfff3c4;
const blood = 0xdc2626;
const cellSize = 5;
const sparkCount = 110;
const flakeCount = 30;
const puffCount = 14;
const fountainCount = 70;
const burnFrom = 0.42;
const burnTo = 2.62;
const sources: [number, number, number][] = [[0.28, 0.78, 0], [0.84, 0.27, 0.6], [0.14, 0.08, 1.15]];
const scenes = new Map<string, Scene>();

interface Crack {
  points: Pt[];
  heat: number;
  fine: boolean;
}

interface Scene {
  cols: number;
  rows: number;
  step: number;
  at: Float32Array;
  starts: [number, number, number][];
  cracks: Crack[];
}

interface Edge {
  cool: number[];
  warm: number[];
  white: number[];
  spots: number[];
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function burnRaw(x: number, y: number, w: number, h: number, u: number): number {
  const reach = Math.hypot(w, h) * 0.34;
  let soon = Infinity;
  for (const [fx, fy, wait] of sources) soon = Math.min(soon, wait + Math.hypot(x - w * fx, y - h * fy) / reach);
  const [a, b] = [x / u, y / u];
  return soon + 0.3 * Math.sin(a * 0.029 + 1.3) * Math.sin(b * 0.025 + 0.7) + 0.13 * Math.sin(a * 0.066 - b * 0.049 + 2.1) + 0.04 * Math.sin(a * 0.15 + b * 0.11) * Math.sin(b * 0.17 - a * 0.09 + 1.9);
}

function jagged(from: Pt, to: Pt, piece: number, sway: number, seed: number): Pt[] {
  const len = Math.hypot(to[0] - from[0], to[1] - from[1]);
  const pieces = Math.max(Math.round(len / piece), 1);
  const [nx, ny] = [-(to[1] - from[1]) / (len || 1), (to[0] - from[0]) / (len || 1)];
  const points: Pt[] = [from];
  for (let n = 1; n < pieces; n++) {
    const off = (hash(seed, n) - 0.5) * sway;
    points.push([from[0] + ((to[0] - from[0]) * n) / pieces + nx * off, from[1] + ((to[1] - from[1]) * n) / pieces + ny * off]);
  }
  points.push(to);
  return points;
}

function cracksFor(w: number, h: number, u: number): Crack[] {
  const [across, down] = [Math.max(Math.round(w / (64 * u)), 3), Math.max(Math.round(h / (56 * u)), 3)];
  const seeds: Pt[] = [];
  for (let j = 0; j < down; j++) {
    for (let i = 0; i < across; i++) seeds.push([((i + 0.5 + (hash(i, 31 + j) - 0.5) * 0.9) / across) * w, ((j + 0.5 + (hash(j, 57 + i) - 0.5) * 0.9) / down) * h]);
  }
  const cracks: Crack[] = [];
  const far = 40 * u;
  for (let i = 0; i < seeds.length; i++) {
    let plate: Pt[] = [[-far, -far], [w + far, -far], [w + far, h + far], [-far, h + far]];
    let tags = [-1, -1, -1, -1];
    for (let j = 0; j < seeds.length && plate.length; j++) {
      if (j === i) continue;
      const [nx, ny] = [seeds[j][0] - seeds[i][0], seeds[j][1] - seeds[i][1]];
      const [mx, my] = [(seeds[j][0] + seeds[i][0]) / 2, (seeds[j][1] + seeds[i][1]) / 2];
      const cutPlate: Pt[] = [];
      const cutTags: number[] = [];
      for (let k = 0; k < plate.length; k++) {
        const [a, b] = [plate[k], plate[(k + 1) % plate.length]];
        const [da, db] = [(a[0] - mx) * nx + (a[1] - my) * ny, (b[0] - mx) * nx + (b[1] - my) * ny];
        const t = da / (da - db || 1);
        const cut: Pt = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        if (da <= 0) {
          cutPlate.push(a);
          cutTags.push(tags[k]);
          if (db > 0) {
            cutPlate.push(cut);
            cutTags.push(j);
          }
        } else if (db <= 0) {
          cutPlate.push(cut);
          cutTags.push(tags[k]);
        }
      }
      [plate, tags] = [cutPlate, cutTags];
    }
    for (let k = 0; k < plate.length; k++) {
      if (tags[k] <= i) continue;
      const seed = i * 97 + tags[k];
      const points = jagged(plate[k], plate[(k + 1) % plate.length], 9 * u, 5 * u, seed);
      const heat = 0.25 + 0.75 * hash(seed, 9) ** 2;
      cracks.push({ points, heat, fine: false });
      if (points.length < 3 || hash(seed, 11) < 0.35) continue;
      const root = points[1 + Math.floor(hash(seed, 12) * (points.length - 2))];
      const toward = seeds[hash(seed, 13) < 0.5 ? i : tags[k]];
      const reach = 0.3 + 0.4 * hash(seed, 14);
      cracks.push({ points: jagged(root, [root[0] + (toward[0] - root[0]) * reach, root[1] + (toward[1] - root[1]) * reach], 7 * u, 4 * u, seed + 5000), heat: heat * 0.7, fine: true });
    }
  }
  return cracks;
}

function sceneFor(w: number, h: number, u: number): Scene {
  const key = `${Math.round(w)}|${Math.round(h)}`;
  const known = scenes.get(key);
  if (known) return known;
  const step = cellSize * u;
  const [cols, rows] = [Math.ceil(w / step), Math.ceil(h / step)];
  const at = new Float32Array((cols + 1) * (rows + 1));
  let [low, high] = [Infinity, -Infinity];
  for (let j = 0; j <= rows; j++) {
    for (let i = 0; i <= cols; i++) {
      const raw = burnRaw(i * step, j * step, w, h, u);
      at[j * (cols + 1) + i] = raw;
      [low, high] = [Math.min(low, raw), Math.max(high, raw)];
    }
  }
  for (let n = 0; n < at.length; n++) at[n] = burnFrom + ((at[n] - low) / (high - low || 1)) * (burnTo - burnFrom);
  const starts: [number, number, number][] = [];
  for (const [fx, fy] of sources) {
    let best: [number, number, number] = [w * fx, h * fy, Infinity];
    const [ci, cj] = [Math.round((w * fx) / step), Math.round((h * fy) / step)];
    for (let j = Math.max(cj - 9, 0); j <= Math.min(cj + 9, rows); j++) {
      for (let i = Math.max(ci - 9, 0); i <= Math.min(ci + 9, cols); i++) {
        if (at[j * (cols + 1) + i] < best[2]) best = [i * step, j * step, at[j * (cols + 1) + i]];
      }
    }
    starts.push(best);
  }
  const made = { cols, rows, step, at, starts, cracks: cracksFor(w, h, u) };
  if (scenes.size > 5) scenes.clear();
  scenes.set(key, made);
  return made;
}

function sample(f: Scene, x: number, y: number): number {
  return f.at[clamp(Math.round(y / f.step), 0, f.rows) * (f.cols + 1) + clamp(Math.round(x / f.step), 0, f.cols)];
}

function trace(f: Scene, level: number, edge?: Edge, s = 0, u = 1): number[] {
  const { cols, rows, step, at } = f;
  const wide = cols + 1;
  const cells: number[] = [];
  for (let j = 0; j < rows; j++) {
    let run = -1;
    const [y0, y1, row] = [j * step, (j + 1) * step, j * wide];
    for (let i = 0; i <= cols; i++) {
      let full = false;
      if (i < cols) {
        const a = at[row + i] - level;
        const b = at[row + i + 1] - level;
        const c = at[row + wide + i + 1] - level;
        const d = at[row + wide + i] - level;
        const inside = (a > 0 ? 1 : 0) + (b > 0 ? 1 : 0) + (c > 0 ? 1 : 0) + (d > 0 ? 1 : 0);
        full = inside === 4;
        if (inside > 0 && inside < 4) {
          const vals = [a, b, c, d];
          const corners = [i * step, y0, (i + 1) * step, y0, (i + 1) * step, y1, i * step, y1];
          const cuts: number[] = [];
          const head = cells.length;
          cells.push(0);
          for (let k = 0; k < 4; k++) {
            const n = (k + 1) % 4;
            if (vals[k] > 0) cells.push(corners[k * 2], corners[k * 2 + 1]);
            if (vals[k] > 0 !== vals[n] > 0) {
              const t = vals[k] / (vals[k] - vals[n]);
              const [x, y] = [corners[k * 2] + (corners[n * 2] - corners[k * 2]) * t, corners[k * 2 + 1] + (corners[n * 2 + 1] - corners[k * 2 + 1]) * t];
              cells.push(x, y);
              cuts.push(x, y);
            }
          }
          cells[head] = (cells.length - head - 1) / 2;
          if (edge) {
            for (let k = 0; k + 3 < cuts.length; k += 4) {
              const [mx, my] = [(cuts[k] + cuts[k + 2]) / 2, (cuts[k + 1] + cuts[k + 3]) / 2];
              const glow = Math.sin((mx / u) * 0.047 + s * 2.3) + Math.sin((my / u) * 0.055 - s * 1.9 + 1.3) + Math.sin(((mx + my) / u) * 0.023 + 4 + s * 0.7);
              const into = glow < -0.7 ? edge.cool : glow < 0.8 ? edge.warm : edge.white;
              into.push(cuts[k], cuts[k + 1], cuts[k + 2], cuts[k + 3]);
              edge.spots.push(mx, my, row + i, glow);
            }
          }
        }
      }
      if (full && run < 0) run = i;
      if (!full && run >= 0) {
        cells.push(-1, run * step, y0, (i - run) * step);
        run = -1;
      }
    }
  }
  return cells;
}

function region(shape: Shape, f: Scene, cells: number[]) {
  for (let i = 0; i < cells.length; ) {
    const n = cells[i];
    if (n < 0) {
      shape.rect(cells[i + 1], cells[i + 2], cells[i + 3], f.step);
      i += 4;
      continue;
    }
    shape.moveTo([cells[i + 1], cells[i + 2]]);
    for (let k = 1; k < n; k++) shape.lineTo([cells[i + 1 + k * 2], cells[i + 2 + k * 2]]);
    shape.close();
    i += 1 + n * 2;
  }
}

function veinsArt(p: Pen, f: Scene, u: number): Sprite | undefined {
  return p.sheet('brasas-veias', p.w, p.h, (q) => {
    q.add(() => {
      for (const crack of f.cracks) {
        q.line(crack.points, (crack.fine ? 5 : 9) * u, solid(blood, 0.1 * crack.heat));
        q.line(crack.points, (crack.fine ? 2.2 : 4) * u, solid(blood, 0.3 * crack.heat));
        q.line(crack.points, (crack.fine ? 0.9 : 1.7) * u, solid(0xff8a3c, 0.45 + 0.5 * crack.heat));
        if (!crack.fine && crack.heat > 0.5) q.line(crack.points, 0.7 * u, solid(0xffe0a0, crack.heat));
        if (!crack.fine && crack.heat > 0.6) q.glow(crack.points[0][0], crack.points[0][1], 9 * u, ember, 0.4 * crack.heat);
      }
    });
  });
}

function crustArt(p: Pen, f: Scene, u: number, veins: Sprite | undefined): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('brasas-crosta', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x140605, 0.98], [0.6, 0x1b0806, 0.98], [1, 0x260a06, 0.98]]));
    for (let i = 0; i < 46; i++) {
      const r = (16 + 40 * hash(i, 61)) * u;
      q.blob(w * hash(i, 62), h * hash(i, 63), r, r * (0.5 + 0.4 * hash(i, 64)), i % 3 ? 0x070201 : 0x3a241c, 0.3 + 0.3 * hash(i, 65), hash(i, 66) * PI);
    }
    for (let i = 0; i < 180; i++) q.circle(w * hash(i, 67), h * hash(i, 68), (0.4 + 0.9 * hash(i, 69)) * u, solid(i % 4 ? 0x9a7563 : 0x000000, 0.06 + 0.16 * hash(i, 70)));
    for (const crack of f.cracks) {
      q.line(crack.points.map(([x, y]): Pt => [x + 1.1 * u, y + 1.3 * u]), (crack.fine ? 0.8 : 1.3) * u, solid(0x6b3320, crack.fine ? 0.2 : 0.34));
      q.line(crack.points, (crack.fine ? 1.8 : 3.4) * u, solid(0x030100, 0.85));
    }
    q.add(() => q.stamp(veins, 0, 0, 0.42));
  });
}

function lick(q: Pen, x: number, y: number, tall: number, wide: number, s: number, seed: number, heat: number) {
  for (let k = 0; k < 5; k++) {
    const phase = (s * (1.5 + hash(seed, 1)) + hash(seed, 2) + k / 5) % 1;
    q.glow(x + Math.sin(phase * 5 + seed + s * 3) * wide * 0.7 * phase, y - phase * tall, wide * (1 - 0.72 * phase), phase < 0.18 ? hot : phase < 0.45 ? flameGold : phase < 0.75 ? ember : blood, heat * (1 - phase) ** 1.2 * 0.5);
  }
}

function spark(q: Pen, i: number, x0: number, y0: number, age: number, life: number, u: number, lift: number) {
  if (!(age > 0 && age < life)) return;
  const dir = -PI / 2 + (hash(i, 705) - 0.5) * 1.7;
  const speed = (50 + 130 * hash(i, 706)) * u * lift;
  const at = (t: number): Pt => {
    const slow = (1 - Math.exp(-t * 2.4)) / 2.4;
    return [x0 + Math.cos(dir) * speed * slow + Math.sin(t * 8 + i) * 5 * u * t, y0 + Math.sin(dir) * speed * slow - 80 * u * t * t * lift];
  };
  const [x, y] = at(age);
  const a = (1 - age / life) ** 1.2 * Math.min(age * 14, 1) * (0.6 + 0.4 * Math.sin(age * 30 + i));
  const big = 0.6 + 0.8 * hash(i, 707);
  q.line([at(Math.max(age - 0.04, 0)), [x, y]], 1.1 * u * big, solid(flameGold, a * 0.8));
  q.glow(x, y, 3.4 * u * big, ember, a * 0.7);
  q.glow(x, y, 1.3 * u * big, hot, a);
}

function debris(p: Pen, f: Scene, s: number, u: number) {
  const [w, h] = [p.w, p.h];
  for (let i = 0; i < puffCount; i++) {
    const [x, y] = [w * hash(i, 501), h * hash(i, 502)];
    const age = (s - sample(f, x, y)) / 1.2;
    if (!(age > 0 && age < 1)) continue;
    const r = (10 + 26 * age) * u;
    p.blob(x + Math.sin(age * 3 + i) * 8 * u + 14 * u * age, y - (30 + 60 * hash(i, 503)) * u * age, r, r * 0.8, 0x1a0d0a, 0.22 * Math.sin(age * PI));
  }
  for (let i = 0; i < flakeCount; i++) {
    const [x0, y0] = [w * hash(i, 601), h * hash(i, 602)];
    const age = (s - sample(f, x0, y0)) / (0.9 + 0.6 * hash(i, 603));
    if (!(age > 0 && age < 1)) continue;
    const x = x0 + (20 + 50 * hash(i, 604)) * u * age + Math.sin(age * 6 + i) * 7 * u;
    const y = y0 - (40 + 90 * hash(i, 605)) * u * age ** 1.3;
    const size = (1.8 + 2.8 * hash(i, 606)) * u;
    const a = Math.min(age * 10, 1) * (1 - age) ** 0.7;
    p.placed(x, y, size, age * (4 + 6 * hash(i, 607)) + i, (q) => q.poly([[-1, -0.5], [0.3, -0.9], [1, 0.2], [0.1, 0.8], [-0.8, 0.5]], solid(0x1c100c, 0.85 * a)), size * (0.4 + 0.6 * Math.abs(Math.sin(age * 9 + i))));
    p.add((q) => q.glow(x, y, size * 1.5, ember, 0.7 * a * (1 - age)));
  }
  p.add((q) => {
    for (let i = 0; i < sparkCount; i++) {
      const [x0, y0] = [w * hash(i, 701), h * hash(i, 702)];
      spark(q, i, x0, y0, s - sample(f, x0, y0) - 0.05 * hash(i, 704), 0.55 + 0.6 * hash(i, 703), u, 1);
    }
    for (let i = 0; i < fountainCount; i++) spark(q, i + 900, w * hash(i, 721), h + 2 * u, s - 2.45 - 0.5 * hash(i, 722), 0.7 + 0.5 * hash(i, 723), u, 2.1);
  });
}

function strokes(lines: number[]): (shape: Shape) => void {
  return (shape) => {
    for (let i = 0; i < lines.length; i += 4) {
      shape.moveTo([lines[i], lines[i + 1]]);
      shape.lineTo([lines[i + 2], lines[i + 3]]);
    }
  };
}

function burn(p: Pen, f: Scene, s: number, u: number, crust: Sprite | undefined, veins: Sprite | undefined) {
  const cover = span(s, 0, 0.1);
  const edge: Edge = { cool: [], warm: [], white: [], spots: [] };
  const breath = 0.35 + 0.2 * Math.sin(s * 4.6);
  const live = trace(f, s, edge, s, u);
  p.clip((shape) => region(shape, f, live), (q) => {
    q.stamp(crust, 0, 0, cover);
    q.add(() => {
      q.stamp(veins, 0, 0, cover * breath);
      for (let i = 0; i < edge.spots.length; i += 8) {
        q.glow(edge.spots[i], edge.spots[i + 1], 30 * u, blood, 0.2);
        q.glow(edge.spots[i], edge.spots[i + 1], 15 * u, ember, 0.16);
      }
      for (const [x, y, at] of f.starts) {
        const near = span(s, at - 0.38, at);
        if (near > 0 && near < 1) {
          q.glow(x, y, (10 + 26 * near) * u, blood, 0.7 * near);
          q.glow(x, y, (4 + 12 * near) * u, flameGold, near ** 2);
        }
      }
    });
  });
  for (const [ahead, shine] of [[0.42, 0.7], [0.16, 1]]) {
    const cold = trace(f, s + ahead);
    p.clip((shape) => {
      region(shape, f, live);
      region(shape, f, cold);
    }, (q) => q.add(() => q.stamp(veins, 0, 0, cover * shine)));
  }
  if (!edge.spots.length) return;
  p.add((q) => {
    for (let i = 0; i < edge.spots.length; i += 8) q.glow(edge.spots[i], edge.spots[i + 1], 12 * u, ember, 0.3);
    const [cool, warm, white] = [strokes(edge.cool), strokes(edge.warm), strokes(edge.white)];
    q.outline(cool, 2 * u, solid(0xe8401a, 0.85));
    q.outline(warm, 3 * u, solid(0xf2551c, 0.8));
    q.outline(warm, 1.1 * u, solid(flameGold, 0.9));
    q.outline(white, 4.6 * u, solid(ember, 0.6));
    q.outline(white, 2.4 * u, solid(flameGold, 0.95));
    q.outline(white, 1.1 * u, solid(hot, 1));
    for (let i = 0; i < edge.spots.length; i += 4) {
      const seed = edge.spots[i + 2];
      if (seed % 3 || edge.spots[i + 3] < -0.2) continue;
      lick(q, edge.spots[i], edge.spots[i + 1], (20 + 34 * hash(seed, 3)) * u, 8 * u, s, seed, clamp(0.5 + edge.spots[i + 3] * 0.4, 0, 1));
    }
  });
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const f = sceneFor(w, h, u);
  const veins = veinsArt(p, f, u);
  const crust = crustArt(p, f, u, veins);
  if (s < burnTo + 0.02) burn(p, f, s, u, crust, veins);
  const fall = span(s, 0.1, burnFrom);
  const [toX, toY] = f.starts[0];
  if (fall > 0 && s < burnFrom + 0.35) {
    const landed = span(s, burnFrom, burnFrom + 0.35);
    p.add((q) => {
      if (fall < 1) {
        for (let n = 0; n < 9; n++) {
          const at = clamp(fall - n * 0.028, 0, 1);
          const [x, y] = [toX + w * 0.46 * (1 - at), toY - h * 0.82 * (1 - at) ** 1.7];
          q.glow(x, y, (11 - n) * u, n ? ember : flameGold, (1 - n / 9) * 0.9);
          if (!n) q.glow(x, y, 3.4 * u, 0xffffff, 1);
        }
      }
      q.blob(toX, toY, 80 * u * (0.3 + landed), 80 * u * (0.3 + landed), flameGold, 0.75 * Math.min(landed * 8, 1) * (1 - landed) ** 1.5);
    });
  }
  debris(p, f, s, u);
  const surge = smooth(span(s, 2.25, 2.75)) * (1 - smooth(span(s, 2.9, 3.4)));
  if (surge > 0.01) {
    p.add((q) => {
      q.glowBox(w / 2, h, w * 0.75, 60 * u, ember, 0.55 * surge);
      q.glowBox(w / 2, h, w * 0.6, 24 * u, flameGold, 0.4 * surge);
      const count = Math.round(w / (5 * u));
      for (let i = 0; i < count; i++) lick(q, ((i + 0.5 + (hash(i, 811) - 0.5) * 0.6) / count) * w, h + 2 * u, (36 + 96 * hash(i, 812) ** 1.5) * u * surge, 11 * u, s, i + 4000, surge);
    });
  }
  edgeFlash(p, r, span(s, 2.6, 3.4), 0xfb923c, 1);
  edgeFlash(p, r, span(s, 2.75, 3.4), flameGold, 0.6);
}
