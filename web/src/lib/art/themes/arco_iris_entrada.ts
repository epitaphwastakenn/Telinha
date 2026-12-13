import { Pen, PI, TAU, clamp, hash, linear, mix, solid, wave, type Pt, type Sprite, type Stop } from '../pen';
import { cardUnit, span } from '../kit';

export const entranceTime = 3.8;

const bands = [0xff5a6e, 0xff9f43, 0xffe14d, 0x5ce08a, 0x38c8ff, 0x6c7cff, 0xc77dff];
const samples = 60;
const tuck = 0.14;
const dusk = 0x241a5e;
const power = 1.5;

type Quad = [number, Pt[], number, number, Pt[], number, Pt[]];

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function cloudArt(p: Pen, size: number, salt: number): Sprite | undefined {
  return p.sheet(`arco-iris-abre-nuvem-${salt}`, size * 3.2, size * 2.3, (q) => {
    const [x, y] = [size * 1.6, size * 1.25];
    q.blob(x, y + size * 0.22, size * 1.3, size * 0.42, 0xc4b5fd, 0.3);
    for (let i = 0; i < 11; i++) {
      const round = size * (0.3 + hash(i, salt) * 0.26);
      q.blob(x + (i / 10 - 0.5) * size * 1.9, y - Math.sin((i / 10) * PI) * size * 0.36 + hash(i, salt + 1) * size * 0.12, round * 1.3, round, 0xffffff, 0.95);
    }
    for (let i = 0; i < 6; i++) q.blob(x + (i / 5 - 0.5) * size * 1.3, y + size * 0.06, size * 0.42, size * 0.32, 0xffffff, 0.92);
    q.layer({ blend: 'source-atop' }, () => q.blob(x + size * 0.1, y + size * 0.36, size * 1.3, size * 0.4, 0xb8a6f5, 0.34));
    q.add(() => q.blob(x - size * 0.15, y - size * 0.3, size * 0.95, size * 0.42, 0xfff1f9, 0.32));
  });
}

function seaArt(p: Pen, wide: number, tall: number, salt: number, tint: number, shade: number): Sprite | undefined {
  return p.sheet(`arco-iris-abre-mar-${salt}`, wide, tall, (q) => {
    q.rect(0, tall * 0.44, wide, tall * 0.56, 0, linear(180, [[0, tint, 0], [0.3, tint, 0.92], [1, tint, 0.97]]));
    for (let row = 0; row < 3; row++) {
      const count = 13 - row * 3;
      for (let i = 0; i <= count; i++) {
        const round = tall * (0.13 + 0.07 * row + 0.08 * hash(i, salt + row * 7));
        const [x, y] = [((i + 0.6 * hash(i, salt + 1 + row * 7) - 0.3) / count) * wide, tall * (0.36 + 0.19 * row + 0.08 * hash(i, salt + 2 + row * 7))];
        q.blob(x, y, round * 1.7, round, tint, 0.95);
        q.blob(x + round * 0.1, y + round * 0.5, round * 1.5, round * 0.6, shade, 0.26);
        q.blob(x - round * 0.25, y - round * 0.34, round * 0.95, round * 0.5, 0xffffff, 0.6);
      }
    }
    q.layer({ blend: 'source-atop' }, () => {
      q.rect(0, 0, wide, tall, 0, linear(180, [[0, 0xffffff, 0], [0.5, shade, 0.1], [1, shade, 0.46]]));
      bands.forEach((color, i) => q.blob(wide * ((i + 0.5) / bands.length), tall * 0.86, wide * 0.16, tall * 0.3, color, 0.08));
    });
  }, 0.7);
}

function skyArt(p: Pen, u: number): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('arco-iris-abre-ceu', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x171040, 0.94], [0.45, 0x2a2f8c, 0.92], [0.8, 0x4f8fdc, 0.9], [1, 0x8ec5f2, 0.9]]));
    q.add(() => {
      q.blob(w * 0.2, h * 0.86, w * 0.7, h * 0.3, 0xf9a8d4, 0.4);
      q.blob(w * 0.85, h * 0.2, w * 0.5, h * 0.3, 0x7c6cff, 0.25);
      for (let i = 0; i < 40; i++) {
        const size = (0.6 + 1.1 * hash(i, 13)) * u;
        q.glow(w * hash(i, 11), h * 0.62 * hash(i, 12), size * 2.2, 0xffffff, 0.3 + 0.5 * hash(i, 14));
      }
    });
  });
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const m = Math.min(w, h);
  const [cx, cy] = [w / 2, h * 0.74];
  const outer = Math.min(w * 0.46, h * 0.5);
  const band = outer * 0.05;
  const thick = band * bands.length;
  const [turnAt, blendLen] = [m * 3.2, m * 0.9];
  const on = smooth(span(s, 0, 0.4)) * (1 - smooth(span(s, 3.34, 3.78)));
  p.stamp(skyArt(p, u), 0, 0, on);
  p.add((q) => {
    for (let i = 0; i < 12; i++) q.glint(w * hash(i, 21), h * 0.7 * hash(i, 22), 7 * u * wave(s * 0.9 + hash(i, 23)) ** 5, 0xffffff, on);
    for (let i = 0; i < 12; i++) {
      const life = (s * (0.12 + 0.1 * hash(i, 31)) + hash(i, 32)) % 1;
      const size = (5 + 8 * hash(i, 33)) * u;
      q.blob(w * hash(i, 34) + Math.sin(life * 4 + i) * 10 * u, h * (1.05 - life * 1.1), size, size, bands[i % bands.length], 0.4 * on * Math.sin(life * PI));
    }
  });
  const leave = smooth(span(s, 3.42, 3.8));
  const settle = smooth(span(s, 0, 0.7));
  const seaTall = h * 0.36;
  const seaAt = cy - seaTall * 0.36 + (1 - settle) * h * 0.2 + leave * h * 0.3;
  const far = smooth(span(s, 2.3, 2.7)) * (1 - smooth(span(s, 2.8, 3.15)));
  const dawn = smooth(span(s, 1.9, 2.5)) * (1 - smooth(span(s, 2.85, 3.3)));
  p.add((q) => {
    q.glowBox(cx, cy, outer * 0.95, outer * 0.8, 0xfff1c9, 0.3 * dawn);
    q.glowBox(cx, cy + h * 0.02, outer * 0.5, outer * 0.34, 0xffffff, 0.3 * dawn);
  });
  if (far > 0.01) bands.forEach((color, i) => p.arc(cx, cy, outer * 1.24 - (bands.length - 1 - i + 0.5) * band * 0.5, PI, TAU, band * 0.57, solid(color, 0.22 * far)));
  p.stamp(seaArt(p, w * 1.3, seaTall, 61, 0xd9d2ff, 0x7f8ee8), -w * 0.26 + w * 0.2 * k, seaAt - h * 0.035, 0.75 * settle * (1 - leave));
  const quads: Quad[] = [];
  const heads: [number, number, number][] = [];
  for (let i = 0; i < bands.length; i++) {
    const radius = outer - (i + 0.5) * band;
    const long = (PI + 2 * tuck) * radius;
    const endAt = turnAt + long;
    const [t0, land, go] = [0.06 + 0.06 * i, 2.1 + 0.05 * i, 2.76 + 0.03 * i];
    if (s <= t0 || s >= go + 0.54) continue;
    const head = s < go ? endAt * (1 - (1 - clamp((s - t0) / (land - t0), 0, 1)) ** power) : endAt + long * ((s - go) / 0.54) ** 2;
    const aim = hash(i, 1) * TAU;
    const pts: number[][] = [];
    for (let j = 0; j <= samples; j++) {
      const at = head - (long * j) / samples;
      const q = at / m;
      const blend = smooth(clamp((at - (turnAt - blendLen)) / blendLen, 0, 1));
      const entry = 1 - smooth(clamp(at / (0.7 * m), 0, 1));
      const fx = w / 2 + m * (0.42 * Math.sin(q * 2.1 + hash(i, 2) * TAU) + 0.12 * Math.sin(q * 4.3 + hash(i, 3) * TAU)) + Math.cos(aim) * m * 1.3 * entry;
      const fy = h * 0.45 + m * (0.36 * Math.sin(q * 1.7 + hash(i, 4) * TAU) + 0.1 * Math.cos(q * 3.9 + hash(i, 5) * TAU)) + Math.sin(aim) * m * 1.3 * entry;
      const a = PI - tuck + (at - turnAt) / radius;
      const z = 0.9 * Math.sin(q * 1.3 + hash(i, 6) * TAU) * (1 - blend) - 0.01 * i * blend;
      const scale = 1 / (1 - 0.28 * z);
      const [x, y] = [fx + (cx + Math.cos(a) * radius - fx) * blend, fy + (cy + Math.sin(a) * radius - fy) * blend];
      const [sx, sy] = [w / 2 + (x - w / 2) * scale, h / 2 + (y - h / 2) * scale];
      const turn = Math.cos(q * 2.6 + hash(i, 7) * TAU);
      const face = Math.sign(turn) * Math.abs(turn) ** 0.55 * (1 - blend) + blend;
      const seen = at > endAt ? 0 : 1 - smooth(span(blend, 0.1, 0.5)) * smooth(span(sy, cy + h * 0.01, cy + h * 0.06));
      pts.push([sx, sy, z, Math.abs(face) < 0.14 ? (face < 0 ? -0.14 : 0.14) : face, (m * 0.036 + (band * 0.56 - m * 0.036) * blend) * scale * smooth(Math.min(j / 5, (samples - j) / 3, 1)), seen]);
    }
    const edges: Pt[][] = pts.map((pt, j) => {
      const [a, b] = [pts[Math.max(j - 1, 0)], pts[Math.min(j + 1, samples)]];
      const len = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      const [nx, ny] = [-(b[1] - a[1]) / len, (b[0] - a[0]) / len];
      const [tx, ty] = [((b[0] - a[0]) / len) * 0.5, ((b[1] - a[1]) / len) * 0.5];
      const wide = pt[4] * pt[3];
      return [[pt[0] + nx * wide + tx, pt[1] + ny * wide + ty], [pt[0] - nx * wide + tx, pt[1] - ny * wide + ty], [pt[0] + nx * wide * 0.55 + tx, pt[1] + ny * wide * 0.55 + ty], [pt[0] + nx * wide * 0.1 + tx, pt[1] + ny * wide * 0.1 + ty], [pt[0] - nx * wide * 0.5 + tx, pt[1] - ny * wide * 0.5 + ty]];
    });
    const part = (from: number, to: number, a: number, b: number): Pt[] => {
      const out: Pt[] = [];
      for (let j = from; j <= to; j++) out.push(edges[j][a]);
      for (let j = to; j >= from; j--) out.push(edges[j][b]);
      return out;
    };
    const flush = (from: number, to: number) => {
      const mid = pts[(from + to) >> 1];
      const front = (pts[from][3] + pts[from + 1][3]) / 2 > 0;
      const seen = to - from === 1 ? Math.min(pts[from][5], pts[to][5]) : 1;
      quads.push([mid[2] + i * 0.0001, part(from, to, 0, 1), front ? mix(bands[i], 0xffffff, 0.2) : mix(bands[i], dusk, 0.3), seen, part(from, to, 2, 3), front ? 0.3 : 0.08, part(from, to, 4, 1)]);
    };
    let [start, last] = [0, -1];
    for (let j = 0; j <= samples; j++) {
      let key = -1;
      if (j < samples) {
        const [a, b] = [pts[j], pts[j + 1]];
        const seen = Math.min(a[5], b[5]);
        const out = Math.max(a[0], b[0]) < -30 * u || Math.min(a[0], b[0]) > w + 30 * u || Math.max(a[1], b[1]) < -30 * u || Math.min(a[1], b[1]) > h + 30 * u;
        if (seen >= 0.02 && !out) key = seen < 0.98 ? 1000 + j : ((a[3] + b[3]) / 2 > 0 ? 100 : 0) + Math.floor((a[2] + b[2]) / 0.24) + 20;
      }
      if (key !== last) {
        if (last >= 0) flush(start, j);
        [start, last] = [j, key];
      }
    }
    if (s < land && pts[0][5] > 0.5 && pts[0][1] < cy + h * 0.01) heads.push([pts[0][0], pts[0][1], i]);
  }
  quads.sort((a, b) => a[0] - b[0]);
  for (const [, points, tone, alpha, gloss, shine, rim] of quads) {
    p.poly(points, solid(tone, alpha));
    p.poly(rim, solid(dusk, 0.16 * alpha));
    p.poly(gloss, solid(0xffffff, shine * alpha));
  }
  const shimmer = span(s, 2.36, 2.8);
  if (shimmer > 0 && shimmer < 1) {
    const ring: Pt[] = [];
    for (let i = 0; i <= 32; i++) ring.push([cx - Math.cos((i / 32) * PI) * outer, cy - Math.sin((i / 32) * PI) * outer]);
    for (let i = 32; i >= 0; i--) ring.push([cx - Math.cos((i / 32) * PI) * (outer - thick), cy - Math.sin((i / 32) * PI) * (outer - thick)]);
    const a = PI + shimmer * PI;
    p.clip((shape) => shape.points(ring, true), (q) => q.add((z) => {
      z.glowBox(cx + Math.cos(a) * (outer - thick / 2), cy + Math.sin(a) * (outer - thick / 2), thick * 2.2, thick * 2.2, 0xffffff, 0.5 * Math.sin(shimmer * PI));
      z.glowBox(cx + Math.cos(a) * (outer - thick / 2), cy + Math.sin(a) * (outer - thick / 2), thick * 0.9, thick * 0.9, 0xffffff, 0.6 * Math.sin(shimmer * PI));
    }));
  }
  p.add((q) => {
    for (let i = 0; i < 80; i++) {
      const age = s - (2.2 + 0.7 * hash(i, 41));
      if (age <= 0 || age >= 0.95) continue;
      const a = PI + hash(i, 42) * PI;
      const lane = Math.floor(hash(i, 43) * bands.length);
      const [x, y] = [cx + Math.cos(a) * (outer - (lane + 0.5) * band) + Math.sin(age * 5 + i) * 5 * u, cy + Math.sin(a) * (outer - (lane + 0.5) * band) + (40 * age + 80 * age * age) * u];
      const fade = Math.sin((age / 0.95) * PI) * wave(s * 3 + hash(i, 44));
      q.glow(x, y, (1.4 + 1.8 * hash(i, 45)) * u, mix(bands[lane], 0xffffff, 0.35), fade);
      if (i % 5 === 0) q.glint(x, y, 6 * u * fade, 0xffffff, fade);
    }
  });
  p.stamp(seaArt(p, w * 1.3, seaTall, 67, 0xffffff, 0xc9b8f5), -w * 0.04 - w * 0.2 * k, seaAt + h * 0.035, settle * (1 - leave));
  const rise = smooth(span(s, 0.9, 1.4));
  const size = outer * 0.3;
  for (const side of [-1, 1]) {
    const art = cloudArt(p, size, side < 0 ? 3 : 7);
    const [x, y] = [cx + side * (outer - thick / 2), cy + h * 0.045 + (1 - rise) * h * 0.3 + leave * h * 0.3 + Math.sin(s * 1.6 + side) * 2 * u];
    p.stamp(art, x - size * 1.6, y - size * 1.25, rise * (1 - leave));
  }
  p.add((q) => {
    for (let i = 0; i < bands.length; i++) {
      const radius = outer - (i + 0.5) * band;
      const [t0, land] = [0.06 + 0.06 * i, 2.1 + 0.05 * i];
      const out = t0 + (land - t0) * (1 - (1 - (turnAt + tuck * radius) / (turnAt + (PI + 2 * tuck) * radius)) ** (1 / power));
      for (const [at, side] of [[out, -1], [land - 0.08, 1], [2.76 + 0.03 * i + 0.3, 1]]) {
        const age = (s - at) / 0.4;
        if (age <= 0 || age >= 1) continue;
        q.blob(cx + side * radius, cy - h * 0.01, size * (0.3 + 0.5 * age), size * (0.22 + 0.36 * age), mix(bands[i], 0xffffff, 0.6), 0.4 * (1 - age) ** 1.5);
        q.glint(cx + side * radius + (hash(i, 51) - 0.5) * 14 * u, cy - h * 0.03 - 26 * u * age, 9 * u * (1 - age), 0xffffff, 1 - age);
      }
    }
    for (const [x, y, i] of heads) {
      q.glow(x, y, 12 * u, mix(bands[i], 0xffffff, 0.4), 0.8);
      q.glint(x, y, 10 * u, 0xffffff, 0.9, s * 3 + i);
    }
  });
  const flash = span(s, 3.05, entranceTime);
  const lit = Math.min(flash * 6, 1) * (1 - flash) ** 1.3;
  if (lit > 0.01) {
    const cycle = [...bands, bands[0]];
    const rim = (width: number, alpha: number, pale: number) => {
      const stops: Stop[] = cycle.map((color, i) => [i / bands.length, mix(color, 0xffffff, pale), alpha * lit]);
      p.outline((shape) => shape.rect(width / 2, width / 2, w - width, h - width, Math.max(r - width / 2, 0)), width, linear(s * 260, stops));
    };
    p.add(() => {
      rim(22, 0.12, 0);
      rim(12, 0.24, 0);
      rim(5, 0.55, 0.1);
      rim(1.8, 1, 0.6);
    });
  }
}
