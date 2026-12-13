import { Pen, PI, TAU, clamp, hash, linear, mix, radial, solid, wave, type Paint, type Pt, type Shape, type Stop } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.7;

const ice = 0xbae6fd;
const frost = 0xe0f2fe;
const fogFrom = 0.45;
const fogTo = 2.0;
const flakeFrom = 1.2;
const frozenAt = 2.14;
const crackAt = 2.46;
const fallFrom = 2.56;
const rayCount = 11;
const rings = [0.13, 0.31, 0.55, 0.82, 1.3];
const paces = [235, 170, 120];
const fogStops: Stop[] = [[0, 0x123a72, 0.8], [0.35, 0x1f5596, 0.84], [0.65, 0x5f9fd8, 0.9], [0.88, 0xbfe0f8, 0.93], [1, 0xeef8ff, 0.95]];
const scenes = new Map<string, Scene>();
const from: Pt = [0, 0];
const to: Pt = [0, 0];

interface Shard {
  points: Pt[];
  local: Pt[];
  cx: number;
  cy: number;
  dx: number;
  dy: number;
  at: number;
}

interface Scene {
  frost: number[];
  bodies: number[];
  flake: number[];
  clouds: number[];
  stems: number[][];
  shards: Shard[];
  reach: number;
  size: number;
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function fogAt(at: number): [number, number] {
  for (let i = 1; i < fogStops.length; i++) {
    const [a, b] = [fogStops[i - 1], fogStops[i]];
    if (at <= b[0]) {
      const f = (at - a[0]) / (b[0] - a[0]);
      return [mix(a[1], b[1], f), a[2] + (b[2] - a[2]) * f];
    }
  }
  const last = fogStops[fogStops.length - 1];
  return [last[1], last[2]];
}

function fog(hole: number, reach: number): Paint {
  const marks = [...fogStops.map((stop) => stop[0]), clamp(hole, 0, 1), clamp(hole + 0.25, 0, 1)].sort((a, b) => a - b);
  return radial(0.5, 0.5, reach, marks.map((at): Stop => {
    const [color, alpha] = fogAt(at);
    return [at, color, alpha * clamp((at - hole) / 0.25, 0, 1)];
  }));
}

function sceneFor(w: number, h: number, u: number): Scene {
  const key = `${Math.round(w)}|${Math.round(h)}`;
  const known = scenes.get(key);
  if (known) return known;
  const size = Math.min(w, h);
  const lines: number[] = [];
  const bodies: number[] = [];
  const stems: number[][] = [];
  const fern = (at: Pt, angle: number, length: number, start: number, depth: number, salt: number, stem?: number[]) => {
    const step = depth === 2 ? length : (depth === 0 ? 6 : 4.5) * u;
    const count = Math.max(Math.round(length / step), 1);
    const curl = depth === 2 ? 0 : (hash(salt, 1) - 0.5) * (depth === 0 ? 0.06 : 0.1);
    const nodes = [at[0], at[1], start, angle];
    for (let i = 0; i < count; i++) {
      const [px, py, t, dir] = nodes.slice(-4);
      const until = Math.min(t + step / (paces[depth] * u), frozenAt - 0.04);
      nodes.push(px + Math.cos(dir + curl) * step, py + Math.sin(dir + curl) * step, until, dir + curl);
      lines.push(px, py, nodes[i * 4 + 4], nodes[i * 4 + 5], Math.min(t, until - 0.01), until, depth);
    }
    for (let i = 0; i <= count; i++) stem?.push(nodes[i * 4], nodes[i * 4 + 1], nodes[i * 4 + 2]);
    if (depth === 2) return;
    const piece = depth === 0 ? 3 : count;
    for (let i = 0; i < count; i += piece) {
      const j = Math.min(i + piece, count);
      bodies.push(nodes[i * 4], nodes[i * 4 + 1], nodes[j * 4], nodes[j * 4 + 1], nodes[i * 4 + 2], nodes[j * 4 + 2], depth);
    }
    for (let i = 0; i < count; i++) {
      const left = 1 - (i + 1) / count;
      if ((depth === 0 && i % 2 === 0) || left <= 0.04) continue;
      for (const side of [-1, 1]) {
        const barb = length * (depth === 0 ? 0.36 : 0.42) * left ** 0.75 * (0.55 + 0.45 * hash(salt * 13 + i * 2 + side, 2));
        if (barb > 3.4 * u) fern([nodes[i * 4 + 4], nodes[i * 4 + 5]], nodes[i * 4 + 7] + side * (0.95 + 0.14 * hash(salt + i, 3)), barb, nodes[i * 4 + 6], depth + 1, salt * 7 + i * 2 + side + 3);
      }
    }
  };
  const seed = (x: number, y: number, angle: number, length: number, start: number) => {
    const stem: number[] = [];
    fern([x, y], angle, length, start, 0, (stems.length + 1) * 97, stem);
    stems.push(stem);
  };
  [[0, 0], [w, 0], [w, h], [0, h]].forEach(([x, y], i) => seed(x, y, Math.atan2(h / 2 - y, w / 2 - x) + (hash(i, 51) - 0.5) * 0.5, size * 0.62 * (0.85 + 0.3 * hash(i, 52)), 0.05 + 0.1 * i));
  for (let i = 0; i < 16; i++) {
    const [side, late] = [i % 4, i >= 8];
    const along = ([0, 2, 1, 3][Math.floor(i / 4)] + 0.15 + 0.7 * hash(i, 53)) / 4;
    const [x, y] = side % 2 ? [side === 1 ? w : 0, along * h] : [along * w, side === 0 ? 0 : h];
    seed(x, y, [PI / 2, PI, -PI / 2, 0][side] + (hash(i, 54) - 0.5), size * (late ? 0.28 : 0.42) * (0.8 + 0.4 * hash(i, 55)), late ? 0.6 + 0.35 * hash(i, 56) : 0.2 + 0.35 * hash(i, 56));
  }
  for (let i = 0; i < 420; i++) {
    const [x, y] = [w * hash(i, 71), h * hash(i, 72)];
    const inner = Math.min(x, w - x, y, h - y) / (size / 2);
    if (hash(i, 73) > (1 - inner) ** 1.3 + 0.2) continue;
    const len = (1.3 + 2.2 * hash(i, 75)) * u;
    const born = fogFrom + (fogTo - fogFrom - 0.3) * inner ** 0.8 + 0.2 * hash(i, 76);
    for (let arm = 0; arm < 3; arm++) {
      const [ax, ay] = [Math.cos((arm * PI) / 3 + 0.2) * len, Math.sin((arm * PI) / 3 + 0.2) * len];
      lines.push(x - ax, y - ay, x + ax, y + ay, born, born + 0.15, 3);
    }
  }
  const clouds: number[] = [];
  for (let i = 0; i < 30; i++) {
    const [x, y] = [w * hash(i, 131), h * hash(i, 132)];
    const inner = Math.min(x, w - x, y, h - y) / (size / 2);
    if (inner > 0.75) continue;
    clouds.push(x, y, size * (0.1 + 0.16 * hash(i, 133)), size * (0.07 + 0.12 * hash(i, 134)), (0.1 + 0.14 * hash(i, 135)) * (1 - inner), fogFrom + (fogTo - fogFrom - 0.5) * inner + 0.1 * hash(i, 136));
  }
  const flake: number[] = [];
  const [cx, cy, reach] = [w / 2, h / 2, Math.hypot(w, h) / 2];
  const long = size * 0.33;
  for (let i = 0; i < 6; i++) {
    const a = -PI / 2 + (i * TAU) / 6;
    const out = (d: number, turn = 0): Pt => [cx + Math.cos(a + turn) * d, cy + Math.sin(a + turn) * d];
    for (let j = 0; j < 8; j++) flake.push(...out((long * j) / 8), ...out((long * (j + 1)) / 8), flakeFrom + j * 0.06, flakeFrom + (j + 1) * 0.06, j < 3 ? 0 : j < 6 ? 1 : 2);
    flake.push(...out(0, PI / 6), ...out(long * 0.24, PI / 6), flakeFrom + 0.05, flakeFrom + 0.3, 3);
    for (const ring of [0.15, 0.3]) flake.push(...out(long * ring), ...out(long * ring, TAU / 6), flakeFrom + 0.48 * ring, flakeFrom + 0.48 * ring + 0.25, ring < 0.2 ? 3 : 4);
    for (const [along, len] of [[0.34, 0.2], [0.48, 0.34], [0.63, 0.26], [0.77, 0.18], [0.89, 0.1]]) {
      const [bx, by] = out(long * along);
      const born = flakeFrom + 0.48 * along;
      for (const side of [-1, 1]) {
        const b = a + (side * PI) / 3;
        flake.push(bx, by, bx + Math.cos(b) * long * len, by + Math.sin(b) * long * len, born, born + 0.3, 3);
        if (len < 0.19) continue;
        for (const spot of [0.45, 0.75]) {
          const [tx, ty] = [bx + Math.cos(b) * long * len * spot, by + Math.sin(b) * long * len * spot];
          const twig = long * len * 0.36 * (1.2 - spot);
          for (const turn of [a, b + (side * PI) / 3]) flake.push(tx, ty, tx + Math.cos(turn) * twig, ty + Math.sin(turn) * twig, born + 0.3 * spot, born + 0.3 * spot + 0.2, 4);
        }
      }
    }
  }
  const node = (ring: number, ray: number): Pt => {
    const j = ray % rayCount;
    const a = ((j + (hash(j, 61) - 0.5) * 0.5 + (ring < 4 ? (hash(j * 7 + ring, 62) - 0.5) * 0.3 : 0)) / rayCount) * TAU;
    const d = reach * rings[ring] * (ring < 4 ? 0.86 + 0.28 * hash(j * 5 + ring, 63) : 1);
    return [cx + Math.cos(a) * d, cy + Math.sin(a) * d];
  };
  const shards: Shard[] = [];
  const put = (points: Pt[]) => {
    if (!points.some(([x, y]) => x > 0 && x < w && y > 0 && y < h)) return;
    const [mx, my] = [points.reduce((sum, pt) => sum + pt[0], 0) / points.length, points.reduce((sum, pt) => sum + pt[1], 0) / points.length];
    const far = Math.hypot(mx - cx, my - cy);
    const n = shards.length;
    shards.push({ points, local: points.map(([x, y]): Pt => [x - mx, y - my]), cx: mx, cy: my, dx: (mx - cx) / (far || 1), dy: (my - cy) / (far || 1), at: fallFrom + 0.36 * Math.min(far / reach, 1) ** 0.8 + 0.07 * hash(n, 65) });
  };
  for (let j = 0; j < rayCount; j++) {
    put([[cx, cy], node(0, j), node(0, j + 1)]);
    for (let ring = 0; ring < 4; ring++) {
      const quad = [node(ring, j), node(ring + 1, j), node(ring + 1, j + 1), node(ring, j + 1)];
      if (ring > 0 && hash(j * 9 + ring, 64) < 0.45) {
        put([quad[0], quad[1], quad[2]]);
        put([quad[0], quad[2], quad[3]]);
      } else put(quad);
    }
  }
  const made = { frost: lines, bodies, flake, clouds, stems, shards, reach, size: long };
  if (scenes.size > 5) scenes.clear();
  scenes.set(key, made);
  return made;
}

function strokes(q: Pen, lines: number[], s: number, low: number, high: number, width: number, paint: Paint) {
  q.outline((shape) => {
    let [ex, ey] = [NaN, NaN];
    for (let i = 0; i < lines.length; i += 7) {
      const kind = lines[i + 6];
      if (kind < low || kind > high || s <= lines[i + 4]) continue;
      const f = s >= lines[i + 5] ? 1 : (s - lines[i + 4]) / (lines[i + 5] - lines[i + 4]);
      if (lines[i] !== ex || lines[i + 1] !== ey) {
        from[0] = lines[i];
        from[1] = lines[i + 1];
        shape.moveTo(from);
      }
      to[0] = lines[i] + (lines[i + 2] - lines[i]) * f;
      to[1] = lines[i + 1] + (lines[i + 3] - lines[i + 1]) * f;
      shape.lineTo(to);
      ex = f < 1 ? NaN : lines[i + 2];
      ey = lines[i + 3];
    }
  }, width, paint);
}

function pane(q: Pen, scene: Scene, s: number, u: number) {
  const [w, h] = [q.w, q.h];
  q.rect(0, 0, w, h, 0, fog(1.05 - 1.35 * smooth(span(s, fogFrom, fogTo)), Math.hypot(w, h) / Math.max(w, h)));
  const clouds = scene.clouds;
  for (let i = 0; i < clouds.length; i += 6) q.glowBox(clouds[i], clouds[i + 1], clouds[i + 2], clouds[i + 3], 0xffffff, clouds[i + 4] * 1.5 * smooth(span(s, clouds[i + 5], clouds[i + 5] + 0.5)));
  strokes(q, scene.bodies, s, 0, 1, 10 * u, solid(0xffffff, 0.06));
  strokes(q, scene.bodies, s, 0, 1, 4.4 * u, solid(0xffffff, 0.09));
  strokes(q, scene.frost, s, 0, 0, 1.5 * u, solid(0xffffff, 0.95));
  strokes(q, scene.frost, s, 1, 2, 0.9 * u, solid(0xffffff, 0.8));
  strokes(q, scene.frost, s, 3, 3, 0.7 * u, solid(0xffffff, 0.5));
  const grown = span(s, flakeFrom, flakeFrom + 0.7);
  if (grown <= 0) return;
  const [cx, cy, long] = [w / 2, h / 2, scene.size];
  const out = (i: number, d: number): Pt => [cx + Math.cos(-PI / 2 + (i * PI) / 6) * d, cy + Math.sin(-PI / 2 + (i * PI) / 6) * d];
  q.add((z) => {
    z.blob(cx, cy, long * 1.35, long * 1.35, 0x7dd3fc, 0.3 * grown);
    for (let i = 0; i < 12; i += 2) {
      for (const along of [0.35, 0.65, 0.92]) z.glow(...out(i, long * along), long * 0.2, ice, 0.2 * span(s, flakeFrom + 0.48 * along, flakeFrom + 0.48 * along + 0.25));
    }
    strokes(z, scene.flake, s, 0, 4, 7 * u, solid(0x7dd3fc, 0.07));
  });
  const star: Pt[] = [];
  for (let i = 0; i < 12; i++) star.push(out(i, long * (i % 2 ? 0.4 : 0.97) * smooth(grown)));
  q.fill((shape) => shape.points(star, true), radial(0.5, 0.5, 1, [[0, 0xffffff, 0.2], [1, 0xffffff, 0.03]]));
  const plate: Pt[] = [];
  for (let i = 0; i < 12; i += 2) plate.push(out(i, long * 0.15 * smooth(grown)));
  q.fill((shape) => shape.points(plate, true), solid(0xffffff, 0.24));
  strokes(q, scene.flake, s, 0, 0, 4.2 * u, solid(0xffffff, 1));
  strokes(q, scene.flake, s, 1, 1, 3.1 * u, solid(0xffffff, 1));
  strokes(q, scene.flake, s, 2, 3, 2.1 * u, solid(0xffffff, 1));
  strokes(q, scene.flake, s, 4, 4, 1.3 * u, solid(0xf0f9ff, 0.95));
}

function growth(p: Pen, scene: Scene, s: number, u: number) {
  const [w, h] = [p.w, p.h];
  const hole = 1.05 - 1.35 * smooth(span(s, fogFrom, fogTo));
  p.add((q) => {
    for (const stem of scene.stems) {
      const last = stem.length - 3;
      if (s <= stem[2] || s >= stem[last + 2] + 0.12) continue;
      let i = 0;
      while (i < last && stem[i + 5] < s) i += 3;
      const f = i >= last ? 0 : clamp((s - stem[i + 2]) / (stem[i + 5] - stem[i + 2] || 1), 0, 1);
      const [x, y] = i >= last ? [stem[last], stem[last + 1]] : [stem[i] + (stem[i + 3] - stem[i]) * f, stem[i + 1] + (stem[i + 4] - stem[i + 1]) * f];
      q.glow(x, y, 9 * u, frost, 0.7);
      q.glow(x, y, 3.5 * u, 0xffffff, 0.9);
    }
    for (let i = 0; i < 14; i++) {
      const [x, y] = [w * hash(i, 91), h * hash(i, 92)];
      const here = clamp((Math.hypot(x - w / 2, y - h / 2) / scene.reach - hole) / 0.25, 0, 1);
      q.glint(x, y, 8 * u * wave(s * 1.3 + hash(i, 93)) ** 6, 0xffffff, here);
    }
    const lit = span(s, flakeFrom + 0.5, flakeFrom + 0.8);
    for (let i = 0; i < 6; i++) {
      const a = -PI / 2 + (i * TAU) / 6;
      q.glint(w / 2 + Math.cos(a) * scene.size, h / 2 + Math.sin(a) * scene.size, 11 * u * lit * (0.55 + 0.45 * wave(s * 1.7 + i / 6)), 0xffffff, lit);
    }
    q.glint(w / 2, h / 2, 16 * u * lit * (0.7 + 0.3 * wave(s * 1.2)), 0xffffff, lit);
  });
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const scene = sceneFor(w, h, u);
  const glass = p.sheet('neve-abre-vidro', w, h, (q) => pane(q, scene, 9, u)) ?? p.sheet('neve-abre-vidro-leve', w, h, (q) => pane(q, scene, 9, u), 0.5);
  const [cx, cy] = [w / 2, h / 2];
  if (s < crackAt) {
    if (s < frozenAt) pane(p, scene, s, u);
    else p.stamp(glass, 0, 0);
    growth(p, scene, s, u);
    const shine = span(s, frozenAt - 0.04, crackAt - 0.02);
    if (shine > 0 && shine < 1) p.add((q) => q.placed(w * (-0.3 + 1.6 * shine), cy, 1, 0.38, (z) => z.rect(-w * 0.16, -h, w * 0.32, h * 2, 0, linear(90, [[0, 0xffffff, 0], [0.5, 0xffffff, 0.26], [1, 0xffffff, 0]]))));
    return;
  }
  const boom = s - crackAt;
  const jolt = 1 - span(boom, 0, 0.2);
  const held = scene.shards.filter((shard) => s < shard.at);
  if (held.length) {
    p.translated(Math.sin(boom * 70) * 3 * u * jolt, Math.cos(boom * 55) * 2 * u * jolt, (q) => {
      const build = (shape: Shape) => {
        for (const shard of held) shape.points(shard.points, true);
      };
      q.clip(build, (z) => z.stamp(glass, 0, 0));
      q.clip((shape) => shape.circle(cx, cy, scene.reach * 1.15 * span(boom, 0, 0.11) ** 0.8), (z) => {
        z.translated(0.9 * u, 0.9 * u, (v) => v.outline(build, 1.8 * u, solid(0x0b2a52, 0.4)));
        z.outline(build, 4.5 * u, solid(0xffffff, 0.12));
        z.outline(build, 1.1 * u, solid(0xffffff, 0.95));
      });
    });
  }
  scene.shards.forEach((shard, j) => {
    const age = s - shard.at;
    if (age < 0) return;
    const fade = 1 - smooth(span(age, 0.3, 0.72));
    const lean = age * (3 + 6 * hash(j, 83));
    const tilt = Math.cos(lean);
    if (fade <= 0.01 || Math.abs(tilt) < 0.03) return;
    const push = (50 + 130 * hash(j, 81)) * u * age;
    const axis = hash(j, 82) * PI;
    const size = 1 + age * (hash(j, 85) - 0.35) * 0.5;
    p.layer({ alpha: fade }, (a) => a.placed(shard.cx + shard.dx * push, shard.cy + shard.dy * push + 760 * u * age * age, size, age * (hash(j, 84) - 0.5) * 5 + axis, (b) => b.placed(0, 0, 1, -axis, (c) => {
      const build = (shape: Shape) => shape.points(shard.local, true);
      c.clip(build, (d) => d.stamp(glass, -shard.cx, -shard.cy));
      c.fill(build, solid(0xffffff, 0.08 + 0.6 * Math.max(Math.cos(lean + axis), 0) ** 6));
      c.outline(build, 1.2 * u, solid(0xffffff, 0.8));
    }), size * tilt));
  });
  p.add((q) => {
    const flash = 1 - span(boom, 0, 0.18);
    q.glow(cx, cy, 80 * u * (0.4 + boom * 4), 0xffffff, flash ** 2);
    q.glint(cx, cy, 46 * u * flash, 0xffffff, flash);
    for (let i = 0; i < 8; i++) {
      const aim = hash(i, 121) * TAU;
      const puff = (30 + 90 * span(boom, 0, 0.9) ** 0.6) * u * (0.7 + 0.6 * hash(i, 122));
      q.blob(cx + Math.cos(aim) * 70 * u * boom, cy + Math.sin(aim) * 50 * u * boom + 40 * u * boom * boom, puff, puff, 0xffffff, 0.055 * span(boom, 0, 0.08) * (1 - span(boom, 0.1, 0.85)));
    }
    for (let i = 0; i < 90; i++) {
      const aim = hash(i, 101) * TAU;
      const dist = (40 + 260 * hash(i, 102)) * u * (1 - Math.exp(-boom * 3.2));
      q.glow(cx + Math.cos(aim) * dist, cy + Math.sin(aim) * dist * 0.85 + 240 * u * boom * boom * (0.4 + hash(i, 103)), (1 + 2 * hash(i, 104)) * u, i % 3 ? ice : 0xffffff, 1 - span(boom, 0.25, 0.6 + 0.6 * hash(i, 105)));
    }
  });
  const drift = span(boom, 0.1, 0.4) * (1 - span(s, entranceTime - 0.35, entranceTime));
  for (let i = 0; i < 7; i++) {
    const size = (4 + 5 * hash(i, 111)) * u;
    const [x, y] = [w * hash(i, 112) + Math.sin(s * 2 + i) * 10 * u, h * (0.62 * hash(i, 113) + boom * (0.18 + 0.2 * hash(i, 114))) - 10 * u];
    p.add((q) => q.glow(x, y, size * 1.5, 0x7dd3fc, 0.45 * drift));
    p.snowflake(x, y, size, s * (hash(i, 115) - 0.5) * 2, Math.max(size * 0.12, 0.6), 0xf0f9ff, 0.95 * drift);
  }
  edgeFlash(p, r, span(s, crackAt, entranceTime), ice, 1);
  edgeFlash(p, r, span(s, crackAt + 0.1, entranceTime), 0xffffff, 0.5);
}
