import { Pen, PI, TAU, clamp, hash, linear, mix, polar, radial, solid, wave, type Paint, type Pt, type Sprite } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.7;

const green = 0x4ade80;
const mint = 0xbbf7d0;
const deep = 0x16a34a;
const pitch = 0x020a05;
const alert = 0xff4d6a;
const font = [0x7b6f, 0x2c97, 0x73e7, 0x73cf, 0x5bc9, 0x79cf, 0x79ef, 0x7249, 0x7bef, 0x7bcf, 0x7bed, 0x6bae, 0x7927, 0x6b6e, 0x79e7, 0x79e4];
const percent = 0x52a5;
const secret = [12, 0, 15, 15, 14, 14];
const bootAt = 0.3;
const crackAt = 1.46;
const waveFrom = 1.95;
const waveSpan = 1.0;

type V3 = [number, number, number];

interface Pose {
  spin: number;
  lift: number;
  swing: number;
  cut: number;
}

interface Desk {
  cell: number;
  tall: number;
  cols: number;
  seen: number;
  total: number;
  chars: number;
  page: Sprite | undefined;
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function glyph(p: Pen, x: number, y: number, cell: number, seed: number, paint: Paint) {
  const bit = cell / 4;
  for (let j = 0; j < 4; j++) {
    for (let i = 0; i < 3; i++) if (hash(seed * 12 + j * 3 + i, 91) < 0.48) p.rect(x + i * bit + bit * 0.5, y + j * bit, bit * 0.86, bit * 0.86, 0, paint);
  }
}

function char(p: Pen, x: number, y: number, px: number, bits: number, paint: Paint) {
  for (let j = 0; j < 5; j++) {
    for (let i = 0; i < 3; i++) if ((bits >> (14 - j * 3 - i)) & 1) p.rect(x + i * px, y + j * px, px * 0.9, px * 0.9, 0, paint);
  }
}

function below(points: Pt[], cut: number): Pt[][] {
  const runs: Pt[][] = [];
  let run: Pt[] = [];
  for (let i = 0; i < points.length; i++) {
    const [x, y] = points[i];
    const prev = points[i - 1];
    if (prev && prev[1] >= cut !== y >= cut) {
      const hit: Pt = [prev[0] + ((x - prev[0]) * (cut - prev[1])) / (y - prev[1]), cut];
      if (y < cut) runs.push([...run, hit]);
      run = y < cut ? [] : [hit];
    }
    if (y >= cut) run.push([x, y]);
  }
  if (run.length > 1) runs.push(run);
  return runs;
}

function lineSize(i: number, cols: number): [number, number] {
  if (hash(i, 31) < 0.1) return [0, 0];
  const indent = Math.floor(hash(i, 32) * 3.4) * 2;
  return [indent, Math.min(indent + 5 + Math.floor(hash(i, 33) ** 1.5 * (cols - 12)), cols)];
}

function deskFor(p: Pen, u: number): Desk {
  const cell = clamp(Math.min(p.w, p.h) * 0.02, 3.5, 7);
  const tall = cell * 1.7;
  const cols = Math.max(Math.floor((p.w - 20 * u) / cell), 14);
  const seen = Math.max(Math.floor((p.h - 40 * u) / tall), 4);
  const total = seen * 2 + 6;
  let chars = 0;
  for (let i = 0; i < total; i++) chars += lineSize(i, cols)[1] + 1;
  const write = (q: Pen) => {
    for (let i = 0; i < total; i++) {
      const [indent, end] = lineSize(i, cols);
      let at = indent;
      for (let word = 0; at < end; word++) {
        const long = Math.min(2 + Math.floor(hash(i * 17 + word, 34) * 7), end - at);
        const kind = hash(i * 17 + word, 35);
        const paint = hash(i, 36) < 0.14 ? solid(deep, 0.5) : kind < 0.16 ? solid(mint, 0.62) : kind < 0.26 ? solid(0xf0fdf4, 0.6) : solid(green, 0.42);
        for (let c = 0; c < long; c++) glyph(q, (at + c) * cell, i * tall, cell, i * 97 + at + c, paint);
        at += long + 1;
      }
    }
  };
  const page = p.sheet('hacker-abre-codigo', cols * cell, tall * total, write) ?? p.sheet('hacker-abre-codigo', cols * cell, tall * total, write, 0.7) ?? p.sheet('hacker-abre-codigo', cols * cell, tall * total, write, 0.5);
  return { cell, tall, cols, seen, total, chars, page };
}

function backArt(p: Pen): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('hacker-abre-fundo', w, h, (q) => {
    q.rect(0, 0, w, h, 0, solid(pitch, 1));
    q.add(() => {
      q.blob(w * 0.5, h * 0.44, w * 0.75, h * 0.55, deep, 0.22);
      const step = clamp(w * 0.08, 14, 36);
      for (let x = step * 0.5; x < w; x += step) q.rect(x, 0, 0.6, h, 0, solid(green, 0.07));
      for (let y = step * 0.5; y < h; y += step) q.rect(0, y, w, 0.6, 0, solid(green, 0.07));
    });
  });
}

function glassArt(p: Pen): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('hacker-abre-vidro', w, h, (q) => {
    for (let y = 0; y < h; y += 3) q.rect(0, y, w, 1, 0, solid(0x000000, 0.22));
    q.rect(0, 0, w, h, 0, radial(0.5, 0.5, 1.3, [[0, 0x000000, 0], [0.6, 0x000000, 0], [1, 0x000000, 0.66]]));
  });
}

function strandArt(p: Pen, unit: number, n: number, salt: number): Sprite | undefined {
  return p.sheet(`hacker-abre-fio-${salt}`, unit, unit * n * 1.25, (q) => {
    for (let j = 0; j < n; j++) glyph(q, 0, j * unit * 1.25, unit, salt * 31 + j, j === n - 1 ? solid(0xf0fdf4, 1) : solid(mix(deep, green, (j + 1) / n), ((j + 1) / n) ** 1.6 * 0.9));
    q.add(() => q.blob(unit / 2, unit * (n - 0.5) * 1.25, unit * 1.4, unit * 1.6, green, 0.55));
  });
}

function scanArt(p: Pen, u: number): Sprite | undefined {
  const w = p.w;
  return p.sheet('hacker-abre-varredura', w, 30 * u, (q) => {
    q.rect(0, 0, w, 28 * u, 0, linear(180, [[0, green, 0], [1, green, 0.34]]));
    q.rect(0, 27 * u, w, 2 * u, 0, solid(mint, 0.95));
  });
}

function padlock(p: Pen, cx: number, cy: number, a: number, pose: Pose, tone: number, alpha: number) {
  if (alpha <= 0.01) return;
  const [cs, sn, ct, st] = [Math.cos(pose.spin), Math.sin(pose.spin), Math.cos(0.2), Math.sin(0.2)];
  const [oc, os] = [Math.cos(pose.swing), Math.sin(pose.swing)];
  const view = ([x, y, z]: V3): V3 => {
    const [x1, z1] = [x * cs + z * sn, z * cs - x * sn];
    const [y2, z2] = [y * ct - z1 * st, z1 * ct + y * st];
    return [cx + (x1 * a * 5) / (5 + z2), cy + (y2 * a * 5) / (5 + z2), z2];
  };
  const open = ([x, y, z]: V3): V3 => [-0.45 + (x + 0.45) * oc + z * os, y - pose.lift * 0.3, z * oc - (x + 0.45) * os];
  const loop = (z: number, hw: number, hh: number, cr: number): V3[] => {
    const out: V3[] = [];
    for (let c = 0; c < 4; c++) {
      const [sx, sy] = [c < 2 ? 1 : -1, c === 1 || c === 2 ? 1 : -1];
      for (let n = 0; n <= 5; n++) out.push([sx * (hw - cr) + Math.cos((c - 1 + n / 5) * PI * 0.5) * cr, 0.44 + sy * (hh - cr) + Math.sin((c - 1 + n / 5) * PI * 0.5) * cr, z]);
    }
    out.push(out[0]);
    return out;
  };
  const [front, back] = [loop(-0.3, 0.78, 0.56, 0.2), loop(0.3, 0.78, 0.56, 0.2)];
  const wires: V3[][] = [front, back, loop(-0.3, 0.6, 0.4, 0.12)];
  for (const n of [0, 5, 6, 11, 12, 17, 18, 23]) wires.push([front[n], back[n]]);
  const hole: V3[] = [];
  for (let n = 0; n <= 14; n++) hole.push([Math.cos((n / 14) * TAU) * 0.15, 0.32 + Math.sin((n / 14) * TAU) * 0.15, -0.3]);
  wires.push(hole, [[-0.06, 0.45, -0.3], [-0.1, 0.74, -0.3], [0.1, 0.74, -0.3], [0.06, 0.45, -0.3]]);
  const path: Pt[] = [[-0.45, 0.1], [-0.45, -0.3]];
  for (let n = 0; n <= 12; n++) path.push([-Math.cos((n / 12) * PI) * 0.45, -0.55 - Math.sin((n / 12) * PI) * 0.45]);
  path.push([0.45, -0.34], [0.45, -0.12]);
  const rails: V3[][] = [[], [], [], []];
  for (let k = 0; k < path.length; k++) {
    const [before, after] = [path[Math.max(k - 1, 0)], path[Math.min(k + 1, path.length - 1)]];
    const len = Math.hypot(after[0] - before[0], after[1] - before[1]) || 1;
    const [nx, ny] = [(-(after[1] - before[1]) / len) * 0.1, ((after[0] - before[0]) / len) * 0.1];
    const [x, y] = path[k];
    rails[0].push(open([x + nx, y + ny, 0]));
    rails[1].push(open([x - nx, y - ny, 0]));
    rails[2].push(open([x, y, 0.1]));
    rails[3].push(open([x, y, -0.1]));
    if (k % 2 === 0) continue;
    const ring: V3[] = [];
    for (let n = 0; n <= 8; n++) ring.push(open([x + nx * Math.cos((n / 8) * TAU), y + ny * Math.cos((n / 8) * TAU), 0.1 * Math.sin((n / 8) * TAU)]));
    wires.push(ring);
  }
  wires.push(...rails);
  p.add((q) => {
    for (const face of below(front.map(view).map(([x, y]): Pt => [x, y]), pose.cut)) q.poly(face, solid(tone, 0.08 * alpha));
    for (const wire of wires) {
      const seen = wire.map(view);
      const depth = clamp(0.62 - (seen.reduce((sum, v) => sum + v[2], 0) / seen.length) * 0.9, 0.22, 1) * alpha;
      for (const points of below(seen.map(([x, y]): Pt => [x, y]), pose.cut)) {
        q.line(points, a * 0.085, solid(tone, 0.15 * depth));
        q.line(points, Math.max(a * 0.026, 0.8), solid(mix(tone, 0xffffff, 0.5), 0.9 * depth));
      }
    }
  });
}

function slots(p: Pen, s: number, cx: number, y: number, size: number, show: number) {
  const gap = size * 0.24;
  const pulse = s >= crackAt ? Math.exp(-(s - crackAt) / 0.2) : 0;
  for (let i = 0; i < 6; i++) {
    const lockAt = 0.56 + i * 0.175;
    const locked = s >= lockAt;
    const hit = locked ? Math.exp(-(s - lockAt) / 0.07) : 0;
    const tone = locked ? green : alert;
    const x = cx - (6 * size + 5 * gap) / 2 + i * (size + gap);
    p.rect(x, y, size, size * 1.3, size * 0.12, solid(0x010503, 0.85 * show));
    p.add((q) => {
      q.glowBox(x + size / 2, y + size * 0.65, size * 0.9, size * 1.1, tone, (0.16 + 0.6 * hit + 0.35 * pulse) * show);
      q.frame(x, y, size, size * 1.3, size * 0.12, Math.max(size * 0.05, 0.7), tone, (0.55 + 0.45 * hit) * show);
    });
    const bits = font[locked ? secret[i] : Math.floor(hash(Math.floor(s / 0.045) * 7 + i, 41) * 16)];
    char(p, x + size * 0.23, y + size * 0.2, size * 0.18, bits, solid(locked ? mix(mint, 0xffffff, Math.max(hit, pulse)) : alert, (locked ? 1 : 0.75) * show));
  }
  const tick = span(s, crackAt + 0.04, crackAt + 0.2);
  if (tick <= 0) return;
  const [tx, ty] = [cx + (6 * size + 5 * gap) / 2 + size * 0.55, y + size * 0.7];
  const mark: Pt[] = [[tx, ty], [tx + size * 0.3, ty + size * 0.3], [tx + size * 0.3 + size * 0.55 * span(tick, 0.4, 1), ty + size * 0.3 - size * 0.75 * span(tick, 0.4, 1)]];
  const drawn = tick < 0.4 ? [mark[0], [tx + size * 0.3 * (tick / 0.4), ty + size * 0.3 * (tick / 0.4)] as Pt] : mark;
  p.add((q) => q.line(drawn, size * 0.3, solid(green, 0.35)));
  p.line(drawn, Math.max(size * 0.11, 1), solid(mint, 1));
}

function meter(p: Pen, s: number, x: number, y: number, wide: number, u: number) {
  const prog = s >= crackAt ? 1 : span(s, 0.36, 1.44) ** 0.85;
  const count = Math.max(Math.floor(wide / (7 * u)), 6);
  const full = Math.floor(prog * count + 0.001);
  const pulse = s >= crackAt ? Math.exp(-(s - crackAt) / 0.25) : 0;
  for (let i = 0; i < count; i++) p.rect(x + (i * wide) / count, y, wide / count - 1.5 * u, 5 * u, 0, i < full ? solid(mix(green, 0xffffff, i === full - 1 && prog < 1 ? 0.7 : pulse * 0.7), 0.9) : solid(deep, 0.3));
  const value = Math.floor(prog * 100);
  const digits = value >= 100 ? [1, 0, 0] : [Math.floor(value / 10), value % 10];
  digits.forEach((d, i) => char(p, x + wide + (5 + i * 5.5) * u, y - u, 1.35 * u, font[d], solid(mint, 0.95)));
  char(p, x + wide + (5 + digits.length * 5.5) * u, y - u, 1.35 * u, percent, solid(mint, 0.95));
}

function status(p: Pen, s: number, u: number) {
  const cracked = s >= crackAt;
  p.add((q) => q.glow(15 * u, 10 * u, 6 * u, cracked ? green : alert, 0.5 + 0.5 * wave(s * 9)));
  p.circle(15 * u, 10 * u, 1.6 * u, solid(cracked ? mint : alert, Math.floor(s * 6) % 2 ? 1 : 0.5));
  for (let i = 0; i < 8; i++) char(p, (22 + i * 4.6 + (i > 3 ? 3 : 0)) * u, 7.3 * u, 1.1 * u, font[Math.floor(hash(Math.floor(s * (cracked ? 5 : 22)) * 9 + i, 43) * 16)], solid(green, 0.8));
  for (let i = 0; i < 5; i++) {
    const tall = (2 + 6 * hash(Math.floor(s * 14) * 5 + i, 44)) * u;
    p.rect(p.w - (16 + i * 4) * u, 13 * u - tall, 2.6 * u, tall, 0, solid(i < 3 ? green : mint, 0.8));
  }
}

function terminal(p: Pen, s: number, u: number, desk: Desk) {
  const [w, h] = [p.w, p.h];
  const m = Math.min(w, h);
  const [cx, cy, a] = [w / 2, h * 0.43, m * 0.165];
  const key = cy + a * 0.39;
  const cracked = s >= crackAt;
  const tone = cracked ? green : alert;
  const hit = cracked ? Math.exp(-(s - crackAt) / 0.12) : 0;
  const { cell, tall, cols, seen, total, chars, page } = desk;
  p.stamp(backArt(p), 0, 0, 1);
  const unit = Math.max(Math.round(cell * 1.3), 2);
  for (let i = 0; i < 9; i++) {
    const n = 5 + (i % 3);
    const life = (s * (0.34 + 0.2 * hash(i, 51)) + hash(i, 52)) % 1;
    p.stamp(strandArt(p, unit, n, i % 4), Math.floor((hash(i, 53) * w) / (unit * 1.6)) * unit * 1.6, Math.floor((life * (h + unit * n * 1.25) - unit * n * 1.25) / (unit * 0.625)) * unit * 0.625, 0.4);
  }
  let [typed, line] = [(Math.max(s - bootAt, 0) * chars) / 2.3, 0];
  while (line < total - 1 && typed >= lineSize(line, cols)[1] + 1) typed -= lineSize(line++, cols)[1] + 1;
  const scroll = Math.max(line + 2 - seen, 0) * tall;
  const top = 18 * u;
  const tip = 10 * u + Math.min(typed, lineSize(line, cols)[1]) * cell;
  p.clip((shape) => {
    if (line * tall - scroll > 0) shape.rect(0, top, w, line * tall - scroll);
    shape.rect(0, top + line * tall - scroll, tip, tall);
  }, (q) => q.stamp(page, 10 * u, top - scroll, 1));
  p.rect(tip + cell * 0.3, top + line * tall - scroll, cell * 0.7, cell, 0, solid(mint, Math.floor(s * 11) % 2 ? 0.9 : 0.35));
  p.glowBox(cx, cy + a * 0.6, a * 3, a * 3.4, pitch, 0.88);
  const built = span(s, 0.4, 0.74);
  const flicker = 0.88 + 0.12 * hash(Math.floor(s * 30), 7);
  const base = cy + a * 1.42;
  p.add((q) => {
    q.glowBox(cx, base, a * 1.5, a * 0.5, tone, 0.4 * built);
    q.glowBox(cx, cy + a * 0.3, a * 1.1, a * 1.5, tone, 0.1 * built * flicker);
    for (let i = 0; i < 12; i++) q.line(Pen.ellipsePoints(cx, base, a * 1.12, a * 0.25, 0, (i / 12) * TAU + s * 0.9, (i / 12) * TAU + s * 0.9 + 0.3, 4), Math.max(a * 0.03, 0.8), solid(tone, 0.8 * built));
    q.line(Pen.ellipsePoints(cx, base, a * 0.8, a * 0.18, 0, 0, TAU, 30), Math.max(a * 0.02, 0.6), solid(tone, 0.45 * built));
  });
  const pop = span(s, crackAt, crackAt + 0.22);
  const edge = cy + a * 1.2 - built * a * 2.45;
  const pose: Pose = { spin: 0.42 * Math.sin(s * 2.3) + TAU * (1 - (1 - span(s, crackAt, waveFrom)) ** 3), lift: 1 + 2.2 * (pop - 1) ** 3 + 1.2 * (pop - 1) ** 2, swing: 1.15 * smooth(span(s, crackAt + 0.1, crackAt + 0.4)), cut: built < 1 ? edge : -1e6 };
  if (built > 0) padlock(p, cx, cy, a, pose, mix(tone, 0xffffff, hit), flicker);
  if (built > 0 && built < 1) {
    p.add((q) => {
      q.glowBox(cx, edge, a * 1.4, a * 0.16, mint, 0.9);
      q.rect(cx - a * 1.1, edge - 0.5 * u, a * 2.2, u, 0, solid(0xffffff, 0.9));
    });
  }
  if (hit > 0.05) for (const side of [-1, 1]) padlock(p, cx + side * 9 * u * hit, cy, a, pose, mint, 0.4 * hit);
  const burst = smooth(span(s, crackAt + 0.2, waveFrom + 0.05));
  if (burst > 0) {
    p.add((q) => {
      q.glow(cx, key, a * (0.5 + 2.6 * burst), mint, 0.7 * burst);
      q.glow(cx, key, a * (0.2 + 0.7 * burst), 0xffffff, burst);
      for (let i = 0; i < 12; i++) {
        const turn = (i / 12) * TAU + s * 0.8 + hash(i, 81);
        q.taper([polar(cx, key, turn, a * 0.12), polar(cx, key, turn, a * (0.5 + (1.6 + 1.6 * hash(i, 82)) * burst))], a * 0.07, 0, solid(mint, 0.5 * burst));
      }
    });
  }
  if (cracked) {
    p.add((q) => {
      for (let i = 0; i < 2; i++) {
        const e = span(s, crackAt + i * 0.09, crackAt + 0.5 + i * 0.09);
        if (e > 0 && e < 1) q.ring(cx, cy + a * 0.2, a * (1 + 4.5 * (1 - (1 - e) ** 2)), (5 - 3.5 * e) * u, i ? green : mint, 0.7 * (1 - e) ** 2);
      }
    });
  }
  slots(p, s, cx, cy + a * 1.95, m * 0.07, span(s, 0.42, 0.52) * flicker);
  meter(p, s, 14 * u, h - 15 * u, w - 56 * u, u);
  status(p, s, u);
  p.add((q) => {
    q.glowBox(w / 2, ((s * 0.35) % 1) * h * 1.3 - h * 0.15, w, h * 0.08, green, 0.07);
    for (let i = 0; i < 4; i++) q.rect(0, h * hash(Math.floor(s * 40) * 4 + i, 45), w, (1.5 + 4 * hash(i, 46)) * u, 0, solid(i % 2 ? mint : 0xffffff, 0.3 * hit));
    q.rect(0, 0, w, h, 0, solid(mint, 0.3 * hit));
  });
  p.stamp(glassArt(p), 0, 0, 1);
}

function bracket(p: Pen, x: number, y: number, sx: number, sy: number, len: number, width: number, tone: number, alpha: number) {
  const points: Pt[] = [[x + sx * len, y], [x, y], [x, y + sy * len]];
  p.add((q) => q.line(points, width * 3.4, solid(tone, alpha * 0.3)));
  p.line(points, width, solid(mix(tone, 0xffffff, 0.6), alpha));
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const m = Math.min(w, h);
  const [cx, cy, a] = [w / 2, h * 0.43, m * 0.165];
  const key = cy + a * 0.39;
  const desk = deskFor(p, u);
  const size = Math.round(clamp(m * 0.052, 9, 24));
  const [cols, rows] = [Math.ceil(w / size), Math.ceil(h / size)];
  const reach = Math.hypot(Math.max(cx, w - cx), Math.max(key, h - key));
  const openAt = (i: number, j: number) => waveFrom + waveSpan * (0.86 * (Math.hypot((i + 0.5) * size - cx, (j + 0.5) * size - key) / reach) ** 1.15 + 0.14 * hash(i * 53 + j, 61));
  const jolt = s >= crackAt ? Math.exp(-(s - crackAt) / 0.08) : 0;
  const scan = scanArt(p, u);
  const scene = (q: Pen) => {
    if (jolt > 0.01) q.rect(0, 0, w, h, 0, solid(pitch, 1));
    q.translated(Math.sin(s * 140) * 4 * u * jolt, 0, (z) => terminal(z, s, u, desk));
  };
  if (s < 0.1) for (const art of [backArt(p), glassArt(p), scan, desk.page]) p.stamp(art, 0, 0, 0.004);
  if (s < bootAt) {
    p.rect(0, 0, w, h, 0, solid(0x010503, smooth(span(s, 0, 0.08))));
    const wide = smooth(span(s, 0.05, 0.15));
    const tall = 1 - (1 - span(s, 0.13, bootAt)) ** 3;
    const half = Math.max(h * 0.5 * tall, 1.2 * u);
    if (wide > 0) {
      p.clip((shape) => shape.rect(cx - (w / 2) * wide, h / 2 - half, w * wide, half * 2), scene);
      p.add((q) => {
        q.rect(cx - (w / 2) * wide, h / 2 - half, w * wide, half * 2, 0, solid(mint, 0.7 * (1 - tall) ** 2));
        q.glowBox(cx, h / 2, w * 0.7 * wide, 10 * u + half * 0.5, mint, 0.8 * (1 - tall));
        for (const side of [-1, 1]) q.rect(cx - (w / 2) * wide, h / 2 + side * half - u, w * wide, 2 * u, 0, solid(0xffffff, (1 - tall) ** 0.5));
      });
    }
  } else if (s < waveFrom) scene(p);
  else if (s < waveFrom + waveSpan) {
    p.clip((shape) => {
      for (let j = 0; j < rows; j++) {
        let from = -1;
        for (let i = 0; i <= cols; i++) {
          const shut = i < cols && s < openAt(i, j);
          if (shut && from < 0) from = i;
          if (shut || from < 0) continue;
          shape.rect(from * size, j * size, (i - from) * size, size);
          from = -1;
        }
      }
    }, scene);
  }
  if (s > waveFrom - 0.22) {
    const tick = Math.floor(s * 26);
    const unit = Math.max(Math.round(size * 0.5), 2);
    const flashes: [number, number, number][] = [];
    for (let j = 0; j < rows; j++) {
      for (let i = 0; i < cols; i++) {
        const age = s - openAt(i, j);
        if (age < -0.2 || age > 0.9) continue;
        const [x, y] = [i * size, j * size];
        if (age < 0) {
          p.rect(x, y, size, size, 0, solid(0x03140a, 0.92));
          char(p, x + size * 0.275, y + size * 0.125, size * 0.15, font[Math.floor(hash(tick * 13 + i * 7 + j, 62) * 16)], solid(mix(green, 0xffffff, (1 + age / 0.2) ** 2), 0.95));
          continue;
        }
        if (age < 0.16) flashes.push([x, y, (1 - age / 0.16) ** 2]);
        if (hash(i * 131 + j, 63) > 0.1) continue;
        const n = 4 + ((i + j) % 3);
        const fall = (50 + 110 * hash(i * 131 + j, 64)) * u * (age / 0.9);
        p.stamp(strandArt(p, unit, n, (i + j) % 4), x + (size - unit) / 2, Math.floor((y + size - unit * n * 1.25 + fall) / (unit * 0.625)) * unit * 0.625, (1 - age / 0.9) ** 1.3 * 0.9);
      }
    }
    const front = span(s, waveFrom, waveFrom + waveSpan * 0.86);
    p.add((q) => {
      for (const [x, y, lit] of flashes) q.rect(x, y, size, size, 0, solid(mint, 0.6 * lit));
      if (front > 0 && front < 1) {
        q.ring(cx, key, reach * front ** (1 / 1.15) + size, 9 * u, green, 0.12 * (1 - front));
        q.ring(cx, key, reach * front ** (1 / 1.15) + size, 2.2 * u, mint, 0.4 * (1 - front));
      }
    });
  }
  const seek = smooth(span(s, 0.34, 0.86));
  const near = seek * (1 - smooth(span(s, waveFrom, waveFrom + waveSpan)));
  const shown = span(s, bootAt, bootAt + 0.1) * (1 - smooth(span(s, 3.02, 3.34)));
  const swell = 1 + 0.3 * (s >= crackAt ? Math.exp(-(s - crackAt) / 0.14) : 0);
  const dock = s >= waveFrom + waveSpan ? Math.exp(-(s - waveFrom - waveSpan) / 0.14) : 0;
  for (let c = 0; c < 4; c++) {
    const [sx, sy] = [c % 2 ? 1 : -1, c < 2 ? -1 : 1];
    const hunt = 12 * u * seek * (1 - span(s, 0.5, 1.02));
    const x = mix(sx < 0 ? 7 * u : w - 7 * u, cx + sx * a * 1.22 * swell, near) + (hash(Math.floor(s / 0.05) * 4 + c, 71) - 0.5) * hunt;
    const y = mix(sy < 0 ? 7 * u : h - 7 * u, cy + (sy < 0 ? -1.24 : 1.2) * a * swell, near) + (hash(Math.floor(s / 0.05) * 4 + c, 72) - 0.5) * hunt;
    bracket(p, x, y, -sx, -sy, mix(16, 10, near) * u, 1.4 * u, s < crackAt ? alert : green, shown);
    p.add((q) => q.glow(x, y, 16 * u, mint, 0.8 * dock));
  }
  const sweep = span(s, 2.9, 3.42);
  if (sweep > 0 && sweep < 1) p.add((q) => q.stamp(scan, 0, (h + 30 * u) * sweep - 30 * u, Math.sin(sweep * PI) ** 0.6));
  edgeFlash(p, r, span(s, 2.85, entranceTime), green, 1);
}
