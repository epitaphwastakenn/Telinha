import { Pen, PI, clamp, hash, linear, mix, radial, solid, type Paint, type Pt, type Sprite } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.6;

const night = 0x070d26;
const violet = 0x956aff;
const blue = 0x40caff;
const ice = 0xdafaff;
const leaderFrom = 0.95;
const strikeAt = 1.78;
const leaderSteps = 13;
const flashes: [number, number][] = [[1.78, 1], [1.95, 0.55], [2.09, 0.8], [2.32, 0.4]];
const flickers: [number, number, number][] = [[0.36, 0.24, 0.7], [0.48, 0.3, 0.4], [0.8, 0.74, 0.8], [0.9, 0.7, 0.45], [1.2, 0.4, 0.6], [1.5, 0.8, 0.7], [1.58, 0.76, 0.4]];
const cloudTones = [[0x7466d8, 0x3a3794, 0x1d1c58], [0x5346b0, 0x24236a, 0x10123c], [0x30297c, 0x151646, 0x080a24]];
const windowTones = [0xffda91, 0xff82bf, blue, 0xffda91];
const scenes = new Map<string, Scene>();

interface Limb {
  points: Pt[];
  marks: number[];
  start: number;
  weight: number;
}

interface Scene {
  limbs: Limb[];
  reach: number;
  rim: Pt[];
  gap: number;
  origin: Pt;
  target: Pt;
  band: number;
  towers: number[];
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function jag(a: Pt, b: Pt, depth: number, sway: number, salt: number): Pt[] {
  if (depth === 0) return [a, b];
  const off = (hash(salt, depth) - 0.5) * sway;
  const mid: Pt = [(a[0] + b[0]) / 2 - (b[1] - a[1]) * off, (a[1] + b[1]) / 2 + (b[0] - a[0]) * off];
  return [...jag(a, mid, depth - 1, sway * 0.88, salt * 2 + 1).slice(0, -1), ...jag(mid, b, depth - 1, sway * 0.88, salt * 2 + 2)];
}

function powerAt(s: number): number {
  let peak = 0;
  for (const [at, amp] of flashes) {
    if (s >= at) peak = Math.max(peak, amp * Math.exp(-(s - at) / 0.075));
  }
  return peak;
}

function sceneFor(w: number, h: number, u: number, r: number): Scene {
  const key = `${Math.round(w)}|${Math.round(h)}|${Math.round(r)}`;
  const known = scenes.get(key);
  if (known) return known;
  const origin: Pt = [w * 0.5, h * 0.17];
  const target: Pt = [w * 0.6, h * 0.76];
  const limbs: Limb[] = [];
  const limb = (from: Pt, to: Pt, depth: number, salt: number, start: number, weight: number) => {
    const points = jag(from, to, depth, 0.36, salt);
    const marks = [0];
    for (let i = 1; i < points.length; i++) marks.push(marks[i - 1] + Math.hypot(points[i][0] - points[i - 1][0], points[i][1] - points[i - 1][1]));
    const made = { points, marks, start, weight };
    limbs.push(made);
    return made;
  };
  const main = limb(origin, target, 5, 7, 0, 1);
  [[5, -1, 0.3], [9, 1, 0.36], [14, -1, 0.26], [19, 1, 0.3], [24, -1, 0.2], [27, 1, 0.14]].forEach(([at, side, size], i) => {
    const from = main.points[at];
    const long = h * size * (0.8 + 0.4 * hash(i, 31));
    const fork = limb(from, [from[0] + side * long * (0.55 + 0.35 * hash(i, 32)), Math.min(from[1] + long * (0.75 + 0.3 * hash(i, 33)), h * 0.74)], 4, 40 + i * 9, main.marks[at], 0.55);
    if (size <= 0.25) return;
    const mid = 6 + Math.floor(hash(i, 34) * 5);
    const twig = h * size * 0.45;
    limb(fork.points[mid], [fork.points[mid][0] - side * twig * 0.5, Math.min(fork.points[mid][1] + twig, h * 0.72)], 3, 90 + i * 5, fork.start + fork.marks[mid], 0.32);
  });
  const inset = 2.5 * u;
  const round = Math.max(r - inset, 2);
  const [x0, y0, x1, y1] = [inset, inset, w - inset, h - inset];
  const outline: Pt[] = [[target[0], y1]];
  const corner = (cx: number, cy: number, from: number) => {
    for (let i = 0; i <= 8; i++) outline.push([cx + Math.cos(from - (i * PI) / 16) * round, cy + Math.sin(from - (i * PI) / 16) * round]);
  };
  corner(x1 - round, y1 - round, PI / 2);
  corner(x1 - round, y0 + round, 0);
  corner(x0 + round, y0 + round, -PI / 2);
  corner(x0 + round, y1 - round, -PI);
  outline.push([target[0], y1]);
  const gap = 3 * u;
  const rim: Pt[] = [];
  let carry = 0;
  for (let i = 1; i < outline.length; i++) {
    const [a, b] = [outline[i - 1], outline[i]];
    const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
    for (let d = carry; d < len; d += gap) rim.push([a[0] + ((b[0] - a[0]) * d) / len, a[1] + ((b[1] - a[1]) * d) / len]);
    carry = (carry - len) % gap;
    if (carry < 0) carry += gap;
  }
  const band = h * 0.4;
  const towers: number[] = [];
  for (const layer of [0, 2]) {
    for (let x = -4 * u, i = 0; x < w; i++) {
      const wide = (layer ? 18 + 20 * hash(i, 41) : 14 + 16 * hash(i, 42)) * u;
      towers.push(x, wide, band - h * (layer ? 0.035 + 0.08 * hash(i, 43) : 0.07 + 0.14 * hash(i, 44) ** 1.5), layer, i + layer * 50);
      x += wide + 3 * u * hash(i, 45);
    }
  }
  towers.push(target[0] - 13 * u, 26 * u, target[1] + 32 * u - (h - band), 1, 200);
  const made = { limbs, reach: main.marks[main.marks.length - 1], rim, gap, origin, target, band, towers };
  if (scenes.size > 5) scenes.clear();
  scenes.set(key, made);
  return made;
}

function cloudArt(p: Pen, layer: number, lit: boolean): Sprite | undefined {
  const [w, h] = [p.w * 1.5, p.h * 0.56];
  return p.sheet(`tempestade-abre-nuvem-${layer}${lit ? '-luz' : ''}`, w, h, (q) => {
    const [light, body, dark] = cloudTones[layer];
    const low = [0.56, 0.42, 0.28][layer];
    if (!lit) q.rect(0, 0, w, h * low * 0.75, 0, linear(180, [[0, dark, 1], [0.6, dark, 0.95], [1, dark, 0]]));
    const puffs: number[][] = [];
    for (let i = 0; i < 58; i++) {
      const small = i >= 32;
      const depth = small ? 0.62 + 0.42 * hash(i, layer * 7 + 2) : hash(i, layer * 7 + 2);
      puffs.push([w * (((i % 32) + hash(i, layer * 7 + 1)) / (small ? 26 : 32)), depth, h * (small ? 0.06 + 0.05 * hash(i, layer * 7 + 3) : 0.14 + 0.12 * hash(i, layer * 7 + 3))]);
    }
    puffs.sort((a, b) => a[1] - b[1]);
    for (const [x, depth, size] of puffs) {
      const y = h * (0.02 + low * depth);
      const near = Math.exp(-(((x - w * 0.5) / (w * 0.22)) ** 2));
      if (lit) {
        q.blob(x, y + size * 0.2, size * 1.1, size * 0.8, mix(0x9d96ff, 0xffffff, near), 0.9 * (0.15 + 0.85 * near));
        continue;
      }
      q.fill((shape) => shape.circle(x, y, size * 1.12), radial(0.5, 0.5, 1, [[0, mix(body, dark, 0.3), 1], [0.66, mix(body, dark, 0.55), 1], [1, dark, 0]]));
      q.blob(x, y + size * 0.5, size * 0.85, size * 0.42, light, 0.42 * (0.4 + 0.6 * depth));
    }
  }, 0.6);
}

function cityArt(p: Pen, scene: Scene, u: number, lit: boolean): Sprite | undefined {
  const [w, h, band] = [p.w, p.h, scene.band];
  const towers = scene.towers;
  return p.sheet(`tempestade-abre-cidade-${lit ? 'luz' : 'noite'}`, w, band, (q) => {
    const tip = scene.target[1] - (h - band);
    for (const layer of [0, 1, 2]) {
      if (!lit && layer === 2) q.add(() => {
        q.glowBox(w * 0.5, band, w * 0.7, band * 0.34, 0x4b45ce, 0.5);
        q.glowBox(w * 0.3, band, w * 0.3, band * 0.2, 0xff5fb0, 0.16);
      });
      for (let i = 0; i < towers.length; i += 5) {
        if (towers[i + 3] !== layer) continue;
        const [x, wide, top] = [towers[i], towers[i + 1], towers[i + 2]];
        const right = x + wide / 2 < scene.target[0];
        const paint = lit
          ? linear(right ? 270 : 90, [[0, ice, layer === 2 ? 0.3 : 0.5], [0.5, 0x8f97e8, 0.1], [1, 0x8f97e8, 0]])
          : linear(180, [[0, [0x23215f, 0x1a1a4e, 0x0e1236][layer], 1], [1, [0x0d1030, 0x0a0d2a, 0x060920][layer], 1]]);
        q.rect(x, top, wide, band - top, 0, paint);
        if (layer === 1) {
          q.rect(x + wide * 0.2, top - 12 * u, wide * 0.6, 12 * u, 0, paint);
          q.taper([[x + wide / 2, top - 12 * u], [x + wide / 2, tip]], 2.8 * u, 0.7 * u, lit ? solid(0xffffff, 0.9) : solid(0x1a1a4e, 1));
        }
        if (lit) {
          const rim = linear(180, [[0, 0xffffff, layer === 2 ? 0.5 : 0.95], [1, ice, 0.2]]);
          if (right || layer === 1) q.rect(x + wide - 1.3 * u, top, 1.3 * u, band - top, 0, rim);
          if (!right || layer === 1) q.rect(x, top, 1.3 * u, band - top, 0, rim);
          q.rect(x, top, wide, 1.1 * u, 0, solid(ice, layer === 2 ? 0.35 : 0.7));
        }
        if (lit || layer === 2) continue;
        for (let row = 0; top + (4 + row * 5.5) * u < band - 3 * u; row++) {
          for (let col = 0; (2.5 + col * 4.6) * u < wide - 3 * u; col++) {
            if (hash(towers[i + 4] * 53 + row * 7 + col, 46) < 0.64) continue;
            const tone = windowTones[Math.floor(hash(towers[i + 4] + row, 47) * 4)];
            const [wx, wy] = [x + (2.5 + col * 4.6) * u, top + (4 + row * 5.5) * u];
            q.add(() => q.glow(wx + u, wy + 1.3 * u, 3.4 * u, tone, 0.3));
            q.rect(wx, wy, 2 * u, 2.6 * u, 0, solid(tone, 0.9));
          }
        }
      }
    }
  });
}

function cut(limb: Limb, dist: number): Pt[] {
  const local = dist - limb.start;
  const { points, marks } = limb;
  if (local <= 0) return [];
  if (local >= marks[marks.length - 1]) return points;
  const out: Pt[] = [];
  for (let i = 0; i < points.length; i++) {
    if (marks[i] <= local) {
      out.push(points[i]);
      continue;
    }
    const f = (local - marks[i - 1]) / (marks[i] - marks[i - 1]);
    out.push([points[i - 1][0] + (points[i][0] - points[i - 1][0]) * f, points[i - 1][1] + (points[i][1] - points[i - 1][1]) * f]);
    break;
  }
  return out;
}

function bolt(q: Pen, points: Pt[], width: number, power: number) {
  if (points.length < 2 || power <= 0.01) return;
  q.line(points, width * 13, solid(violet, 0.06 * power));
  q.line(points, width * 7.5, solid(violet, 0.13 * power));
  q.line(points, width * 4, solid(blue, 0.28 * power));
  q.line(points, width * 2, solid(ice, 0.8 * power));
  q.line(points, width * 0.9, solid(0xffffff, Math.min(power * 1.4, 1)));
}

function rain(q: Pen, count: number, salt: number, s: number, len: number, width: number, paint: Paint) {
  const [w, h] = [q.w, q.h];
  q.outline((shape) => {
    for (let i = 0; i < count; i++) {
      const life = (s * (1.5 + 0.9 * hash(i, salt)) + hash(i, salt + 1) * 7) % 1;
      const [x, y] = [w * hash(i, salt + 2) * 1.3 - life * h * 0.3, -len + life * (h + len * 2)];
      shape.moveTo([x, y]);
      shape.lineTo([x - len * 0.28, y + len]);
    }
  }, width, paint);
}

function storm(q: Pen, scene: Scene, s: number, u: number) {
  const [w, h] = [q.w, q.h];
  const { origin, target, band } = scene;
  const power = powerAt(s);
  const since = s - strikeAt;
  const lift = -h * 0.6 * (1 - smooth(span(s, 0, 0.6))) - h * 0.62 * smooth(span(s, 2.45, 3.4));
  const sink = band * 1.05 * (1 - smooth(span(s, 0.05, 0.6)) + smooth(span(s, 2.7, 3.4)));
  const wet = smooth(span(s, 0.15, 0.7)) * (1 - smooth(span(s, 2.9, 3.5)));
  const clouds = [0, 1, 2].map((layer) => cloudArt(q, layer, false));
  const lights = [0, 1, 2].map((layer) => cloudArt(q, layer, true));
  const drift = (layer: number) => -w * 0.25 + [9, -15, 24][layer] * u * (s - 1.6);
  const flicker = (layer: number, strength: number) => q.add((z) => {
    for (const [at, x, amp] of flickers) {
      if (s < at) continue;
      const glow = amp * Math.exp(-(s - at) / 0.08);
      z.stamp(lights[layer], drift(layer) + (x - 0.5) * w, lift, glow * strength);
      if (layer === 0) z.glowBox(w * x, h * 0.16 + lift, w * 0.3, h * 0.12, 0x8f8cff, glow * 0.7);
    }
    z.stamp(lights[layer], drift(layer), lift, power * strength);
  });
  q.stamp(clouds[0], drift(0), lift);
  q.add((z) => {
    z.glowBox(w * 0.5, h * 0.2 + lift, w * 0.8, h * 0.14, 0x6d5fd0, 0.22 + 0.08 * Math.sin(s * 2.3));
    z.glowBox(origin[0], h * 0.15 + lift, w * 0.6, h * 0.22, 0xb8b5ff, 0.85 * power);
    z.glowBox(origin[0], h * 0.15 + lift, w * 0.22, h * 0.09, 0xffffff, 0.9 * power);
  });
  flicker(0, 1);
  q.stamp(clouds[1], drift(1), lift);
  flicker(1, 0.75);
  rain(q, 44, 20, s, 16 * u, 0.7 * u, solid(mix(0xbfdbfe, 0xffffff, power), wet * (0.26 + 0.5 * power)));
  q.stamp(cityArt(q, scene, u, false), 0, h - band + sink);
  q.stamp(cityArt(q, scene, u, true), 0, h - band + sink, Math.min(power * 0.9, 1));
  q.add((z) => {
    if (since < 0) z.glow(target[0], target[1] + sink, 4.5 * u, 0xff3355, (Math.sin(s * 9) > 0.2 ? 0.9 : 0.15) * smooth(span(s, 0.4, 0.7)));
    if (since < 0 && s > leaderFrom) {
      const x = span(s, leaderFrom, strikeAt) * leaderSteps;
      const move = Math.min((x % 1) / 0.3, 1);
      const front = scene.reach * Math.min((Math.floor(x) + move) / leaderSteps, 1);
      const bright = 0.45 + 0.55 * Math.exp(-(x % 1) * 5);
      for (const limb of scene.limbs) {
        const points = cut(limb, front);
        if (points.length < 2) continue;
        bolt(z, points, 0.5 * u * (0.6 + 0.4 * limb.weight), 0.55 * bright * (0.5 + 0.5 * limb.weight));
        if (points.length === limb.points.length) continue;
        const [tx, ty] = points[points.length - 1];
        z.glow(tx, ty, 9 * u * limb.weight, violet, 0.8 * bright);
        z.glow(tx, ty, 3.5 * u * limb.weight, 0xffffff, bright);
      }
      const rise = span(s, strikeAt - 0.3, strikeAt);
      for (let i = 0; i < 3; i++) {
        const from: Pt = i ? [target[0] + (i === 1 ? -46 : 38) * u, h - h * 0.13] : target;
        const up = jag(from, [from[0] + (hash(i, 61) - 0.5) * 16 * u, from[1] - h * (i ? 0.06 : 0.09) * rise], 3, 0.4, 70 + i);
        bolt(z, up, 0.4 * u, 0.5 * rise * (0.6 + 0.4 * Math.sin(s * 60 + i)));
      }
    }
    if (since >= 0) {
      const ghost = 0.24 * (1 - span(since, 0, 1.1));
      for (const limb of scene.limbs) bolt(z, limb.points, 1.5 * u * (0.45 + 0.55 * limb.weight) * (1 + 0.6 * power), Math.max(limb.weight === 1 ? power : power * limb.weight * (since < 0.15 ? 1 : 0.4), ghost * limb.weight));
      bolt(z, [target, [target[0], h]], 0.8 * u, power * 0.7);
    }
  });
  q.stamp(clouds[2], drift(2), lift);
  flicker(2, 0.4);
  if (since >= 0) q.add((z) => {
    z.glow(target[0], target[1], 26 * u * (0.5 + power), 0xffffff, power);
    z.glint(target[0], target[1], 30 * u * power, 0xffffff, power);
    z.glowBox(target[0], h, 90 * u, 16 * u, blue, 0.8 * power);
    for (let i = 0; i < 36; i++) {
      const aim = -PI / 2 + (hash(i, 51) - 0.5) * 2.8;
      const far = (70 + 220 * hash(i, 52)) * u * since;
      z.glow(target[0] + Math.cos(aim) * far, target[1] + Math.sin(aim) * far + 260 * u * since * since, (1.4 + 1.8 * hash(i, 53)) * u, i % 2 ? ice : violet, 1 - span(since, 0.15, 0.3 + 0.4 * hash(i, 54)));
    }
  });
  rain(q, 26, 30, s * 1.25, 30 * u, 1.1 * u, solid(mix(0xdbeafe, 0xffffff, power), wet * (0.4 + 0.5 * power)));
}

function arcs(p: Pen, scene: Scene, s: number, u: number) {
  const since = s - strikeAt;
  if (since <= 0.02 || since > 1.3) return;
  const { rim, gap } = scene;
  const count = rim.length;
  const half = count / 2;
  const head = half * smooth(span(since, 0.02, 0.85));
  const tail = half * smooth(span(since, 0.32, 1.15));
  const tick = Math.floor(s * 45);
  const at = (i: number): Pt => rim[((Math.round(i) % count) + count) % count];
  const [mx, my] = [p.w / 2, p.h / 2];
  p.add((q) => {
    for (const dir of [1, -1]) {
      const points: Pt[] = [];
      for (let i = Math.ceil(tail / 2) * 2; i <= head; i += 2) {
        const [a, b, c] = [at(dir * (i - 1)), at(dir * i), at(dir * (i + 1))];
        const len = Math.hypot(c[0] - a[0], c[1] - a[1]) || 1;
        const off = (hash(i * 2 + (dir > 0 ? 0 : 1), tick) - 0.5) * 8 * u;
        points.push([b[0] - ((c[1] - a[1]) / len) * off, b[1] + ((c[0] - a[0]) / len) * off]);
      }
      const third = Math.ceil(points.length / 3);
      for (let part = 0; part < 3 && points.length > 1; part++) bolt(q, points.slice(Math.max(part * third - 1, 0), (part + 1) * third), 0.8 * u, [0.3, 0.65, 1][part]);
      const tip = at(dir * head);
      if (head < half - 1) {
        q.glow(tip[0], tip[1], 16 * u, blue, 0.85);
        q.glow(tip[0], tip[1], 6 * u, 0xffffff, 1);
        q.glint(tip[0], tip[1], 13 * u, ice, 1, s * 4);
        for (let i = 0; i < 2; i++) {
          const aim = Math.atan2(my - tip[1], mx - tip[0]) + (hash(i + (dir > 0 ? 0 : 2), tick) - 0.5) * 2.2;
          const far = (12 + 16 * hash(i, tick + 3)) * u;
          bolt(q, jag(tip, [tip[0] + Math.cos(aim) * far, tip[1] + Math.sin(aim) * far], 2, 0.5, tick + i), 0.45 * u, 0.8);
        }
      }
      for (let i = 0; i < 40; i++) {
        const born = half * hash(i, 71 + (dir > 0 ? 0 : 5));
        const age = ((head - born) / half) * 0.83;
        if (age <= 0 || age >= 0.45 || head >= half) continue;
        const from = at(dir * born);
        const aim = Math.atan2(my - from[1], mx - from[0]) + (hash(i, 72) - 0.5) * 1.6;
        const far = (20 + 60 * hash(i, 73)) * u * age;
        q.glow(from[0] + Math.cos(aim) * far, from[1] + Math.sin(aim) * far + 130 * u * age * age, (1 + 1.4 * hash(i, 74)) * u, i % 2 ? ice : blue, 1 - age / 0.45);
      }
    }
    const meet = span(since, 0.8, 1.15);
    if (meet > 0 && meet < 1) {
      const top = at(half);
      q.glint(top[0], top[1], 34 * u * (1 - meet) ** 0.6, 0xffffff, 1 - meet);
      q.glow(top[0], top[1], 50 * u * meet ** 0.5, violet, 0.8 * (1 - meet) ** 1.5);
      for (let i = 0; i < 18; i++) {
        const aim = PI / 2 + (hash(i, 81) - 0.5) * 2.6;
        const far = (30 + 110 * hash(i, 82)) * u * meet;
        q.glow(top[0] + Math.cos(aim) * far, top[1] + Math.sin(aim) * far, (1.2 + 1.6 * hash(i, 83)) * u, ice, (1 - meet) ** 1.3);
      }
    }
  });
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const scene = sceneFor(w, h, u, r);
  const power = powerAt(s);
  const veil = smooth(span(s, 0, 0.42)) * (1 - smooth(span(s, strikeAt + 0.05, 2.9)));
  const jolt = clamp(1 - (s - strikeAt) / 0.3, 0, 1) * (s >= strikeAt ? 1 : 0);
  p.rect(0, 0, w, h, 0, linear(180, [[0, night, 0.95 * veil], [0.6, 0x101238, 0.92 * veil], [1, 0x1b1650, 0.9 * veil]]));
  if (power > 0.01) p.add((q) => {
    q.rect(0, 0, w, h, 0, solid(0x8f97ff, 0.13 * power));
    q.glowBox(scene.target[0], h * 0.46, w * 0.8, h * 0.62, 0xb4bcff, 0.5 * power);
    q.rect(0, 0, w, h, 0, solid(0xffffff, 0.34 * Math.exp(-Math.max(s - strikeAt, 0) / 0.03)));
  });
  p.translated(Math.sin(s * 90) * 3 * u * jolt, Math.cos(s * 70) * 2 * u * jolt, (q) => storm(q, scene, s, u));
  arcs(p, scene, s, u);
  edgeFlash(p, r, span(s, strikeAt, strikeAt + 1), blue, 0.7);
  edgeFlash(p, r, span(s, strikeAt + 0.82, entranceTime), violet, 1);
}
