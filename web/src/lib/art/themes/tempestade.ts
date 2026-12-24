import { Pen, TAU, grad, hash, linear, mix, polar, solid, wave, type Pt } from '../pen';
import { cardEdge, cardUnit, each, glowRing, plate, shade, spark, zigzag } from '../kit';

const night = 0x070d26;
const violet = 0x956aff;
const blue = 0x40caff;
const ice = 0xdafaff;

function rain(p: Pen, count: number, salt: number, t: number, w: number, h: number, len: number, alpha: number, fade: (x: number) => number = () => 1): void {
  each(count, salt, t, 0.85, (life, i, seed) => {
    const x = w * (hash(seed, 1) * 1.15) - life * len * 1.4;
    const y = -len + life * (h + len * 2);
    p.line([[x, y], [x - len * 0.28, y + len]], Math.max(len * 0.055, 0.5), solid(0xbfdbfe, alpha * (0.3 + hash(seed, 2) * 0.6) * fade(x)));
  });
}

// Leave a gap between the towers for the lightning channel.
function skyline(p: Pen, focus: number, base: number, size: number) {
  const colors = [0x48408b, 0x202457, night];
  for (let layer = 0; layer < 3; layer++) {
    const step = size * (0.06 + layer * 0.038);
    for (let i = 0; i * step < p.w; i++) {
      const seed = i + layer * 179;
      const x = i * step;
      const bank = Math.min(Math.abs(x + step / 2 - focus) / size, 1);
      const height = size * (0.045 + (0.11 + 0.46 * bank) * hash(seed, 6) ** 2) * (1 - layer * 0.1);
      const y = base - height;
      const color = colors[layer];
      const neon = hash(seed, 7) > 0.56 ? 0xff82bf : blue;
      p.rect(x, y, step + 0.4, height, 0, solid(color, 1));
      if (layer === 0) continue;
      p.rect(x, y, step * 0.22, height, 0, solid(0x878aff, 0.18));
      if (height > size * 0.22) {
        p.rect(x + step * 0.22, y - step * 0.33, step * 0.56, step * 0.35, 0, solid(color, 1));
        p.line([[x + step / 2, y], [x + step / 2, y - step]], 0.85, solid(color, 1));
        p.circle(x + step / 2, y - step, size * 0.009, solid(0xff667d, 1));
        p.rect(x, y, step, size * 0.011, 0, solid(neon, 1));
      }
      for (let j = 1; j * size * 0.036 < height; j++) {
        for (let k = 0; k < 3; k++) {
          if (hash(seed, 51 + j * 3 + k) < 0.46) continue;
          p.rect(x + step * (0.13 + 0.27 * k), y + j * size * 0.036, step * 0.15, size * 0.014, 0,
            solid(k === 1 ? 0xffda91 : neon, 0.85));
        }
      }
    }
  }
}

function city(p: Pen, x: number) {
  const { w, h } = p;
  p.rect(0, 0, w, h, 0, linear(180, [[0, night, 1], [0.42, 0x4937ae, 1], [0.78, 0xd893fa, 1], [1, night, 1]]));
  p.add(() => {
    p.blob(x, h * 0.58, h * 0.93, h * 0.63, 0x188aff, 0.64);
    p.blob(x, h * 0.74, h * 0.39, h * 0.26, ice, 0.44);
  });
  for (let i = 0; i < 46; i++) {
    const r = h * (0.12 + hash(i, 9) * 0.26);
    const cx = w * hash(i, 3);
    const cy = h * (hash(i, 2) * 0.23 - 0.05);
    p.fill((s) => s.ellipse(cx, cy, r, r * 0.48), grad(180, night, 0.94, 0x231b58, 0.51));
  }
  const edge = h * 0.82;
  skyline(p, x, edge, h);
  p.rect(0, edge, w, h - edge, 0, grad(180, 0x313478, 1, night, 1));
  for (let i = 0; i < 80; i++) {
    const u = w * hash(i, 1);
    const tint = i % 3 === 0 ? 0xff76d3 : blue;
    p.rect(u, edge, h * 0.023, h * 0.18, 0, grad(180, tint, 0.5, tint, 0));
    p.circle(u, edge, h * 0.007, solid(i % 3 ? ice : 0xffdd93, 0.86));
  }
  for (let i = 0; i < 90; i++) {
    p.rect(w * hash(i, 6), edge + h * 0.18 * hash(i, 4), h * 0.23, h * 0.008, 0, solid(night, 0.54));
  }
}

// Keep a bolt fixed during its afterglow. Advance the channel only while dark.
function discharge(t: number) {
  const cycle = (t + 0.6) / 2.85;
  const n = Math.floor(cycle);
  const age = (cycle - n) * 2.85;
  const position = ((n - 1) * 0.618 + 0.5) % 1;
  const power = age >= 1.25 ? 0 : Math.min(1, age / 0.12) * (1 - (age / 1.25) ** 0.85);
  return { seed: n * 13, offset: (position < 0 ? position + 1 : position) * 2 - 1, power };
}

function lightning(p: Pen, x: number, h: number, seed: number, power: number) {
  if (power <= 0.01) return;
  const [left, right] = [Math.max(x - h * 1.2, 0), Math.min(x + h * 1.2, p.w)];
  p.add((q) => {
    for (const layer of glare) q.still(`tempestade-clarao|${layer}|${seed}`, left, 0, right - left, h, (z) => bolt(z, x, h, seed, layer), power);
  });
  p.still(`tempestade-raio|${seed}`, left, 0, right - left, h, (z) => bolt(z, x, h, seed, null), power);
}

const glare = [[5, 0.2, 0], [2.4, 0.5, 0.45], [1, 1, 1]];

function bolt(p: Pen, x: number, h: number, seed: number, layer: number[] | null) {
  const points = [[0.23, 0], [0.02, 0.27], [0.115, 0.25], [-0.095, 0.53], [0.045, 0.49], [0, 0.77]];
  const path: Pt[] = [];
  for (let i = 1; i < points.length; i++) {
    const at = (j: number): Pt => [x + points[j][0] * h, points[j][1] * h];
    const segment = zigzag(at(i - 1), at(i), 5, seed + i, 0.15);
    path.push(...(i === 1 ? segment : segment.slice(1)));
  }
  const width = Math.max(0.8, h * 0.017);
  for (const [j, dir] of [[3, -1], [5, 1], [13, -1], [16, 1]]) {
    const [a, b] = path[j];
    const end: Pt = [a + dir * h * (0.32 + hash(j, seed) * 0.33), b + h * 0.24];
    const fork = zigzag(path[j], end, 10, seed + j, 0.16);
    if (layer) p.line(fork, width * 0.38 * layer[0], solid(mix(violet, 0xffffff, layer[2]), layer[1] * 0.78));
    else p.taper(zigzag(fork[4], [end[0] - dir * 0.14 * h, end[1] + 0.14 * h], 6, j, 0.18), width * 0.5, 0, solid(ice, 0.78));
  }
  if (layer) p.line(path, width * layer[0], solid(mix(blue, 0xffffff, layer[2]), layer[1]));
  else p.taper(path, width * 1.8, width * 0.36, solid(0xffffff, 1));
}

export function nameplate(p: Pen, r: number, t: number) {
  const { w, h } = p;
  const center = p.flat ? w * 0.61 : w - Math.min(w * 0.28, h * 1.27);
  const scene = (q: Pen) => city(q, center);
  let fade: (x: number) => number = () => 1;
  if (p.flat) {
    p.stamp(p.sprite('tempestade-cidade', w, h, scene), 0, 0);
  } else {
    fade = shade(plate(p, 'tempestade-rio', [[0, night, 0.45], [1, night, 1]], scene, [3.9, 1.9]));
  }
  const { seed, offset, power: flash } = discharge(t);
  const x = center + offset * (p.flat ? w * 0.24 : Math.min(h * 0.64, w * 0.13));
  p.add(() => {
    p.blob(x, h * 0.31, h * 0.73, h * 0.57, 0x7a80ff, 0.62 * flash);
    p.glow(x, h * 0.76, h * 0.28, blue, 0.68 * flash);
    for (let i = 0; i < 9; i++) {
      const dx = Math.sin(t * 3 + i * 2) * h * 0.055;
      p.blob(x + dx, h * (0.83 + i * 0.02), h * (0.15 - i * 0.01), h * 0.012, ice, (1 - i / 10) * flash);
    }
  });
  lightning(p, x, h, seed, flash);
  rain(p, p.flat ? 46 : 20, 20, t * 1.45, w, h, h * 0.21, 0.62, fade);
}

const ringColors = [blue, violet, 0x3940dc, ice];

export function decoration(p: Pen, front: boolean, s: number, t: number) {
  const c = s / 2;
  if (!front) {
    p.glow(c, c, s * 0.87, 0x393eff, 0.93);
    glowRing(p, c, c, s * 0.554, s * 0.085, ringColors, t * 0.08);
    return;
  }
  for (let i = 0; i < 3; i++) {
    const angle = i * TAU / 3 + t * 0.34;
    const path = Array.from({ length: 25 }, (_, j) => {
      const a = angle + j * 0.094;
      const offset = (hash(j, i + 1) - 0.4) * 0.1 + 0.025 * Math.sin(j + t * 5);
      return polar(c, c, a, s * (0.582 + offset * 0.85));
    });
    spark(p, path, Math.max(0.6, s * 0.014), i === 1 ? violet : blue, 0.85);
    p.glint(...path[10], s * (0.065 + wave(t * 3 + i * 2) * 0.068), ice, 0.93);
  }
}

export function ambience(p: Pen, radius: number, t: number) {
  const { w, h } = p;
  const u = cardUnit(p);
  const back = p.sprite('tempestade-noite', w, h, (q) => {
    q.rect(0, 0, w, h, 0, grad(150, 0x252353, 1, night, 1));
    q.add(() => q.blob(w, h * 0.35, w * 0.52, h * 0.45, 0x4b45ce, 0.46));
    skyline(q, w / 2, h, Math.min(56 * u, h * 0.16));
  });
  p.stamp(back, 0, 0);
  const { seed, offset, power } = discharge(t);
  const y = h * (0.42 + offset * 0.1);
  p.add(() => p.glow(w, y, 110 * u, violet, power * 0.64));
  const reach = Math.min(86 * u, h * 0.3) * (1 + offset * 0.2);
  p.placed(w - reach * 0.16, y, 1, 0.48 + offset * 0.25, (q) =>
    lightning(q, 0, reach, seed, 0.68 * power));
  rain(p, 23, 60, t, w, h, 21 * u, 0.42);
}

export function frame(p: Pen, radius: number) {
  cardEdge(p, 'tempestade-aro', radius, grad(140, violet, 0.94, blue, 0.65), blue);
}

export { entrance, entranceTime } from './tempestade_entrada';
