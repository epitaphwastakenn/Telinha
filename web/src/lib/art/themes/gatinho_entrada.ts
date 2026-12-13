import { Pen, PI, TAU, bezier, clamp, hash, linear, mix, polar, radial, solid, wave, type Pt, type Sprite } from '../pen';
import { cardUnit, curve, edgeFlash, span, starfield } from '../kit';

export const entranceTime = 3.6;

const ink = 0x0b0614;
const leapAt = 1.95;
const darkAt = 2.16;
const slashAt = 2.2;
const tearAt = 2.38;
const marks = 4;
const slant = 1.955;
const teeth = 150;

interface Look {
  open: number;
  gaze: number;
  wide: number;
  shine: number;
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function track(s: number, keys: [number, number][]): number {
  if (s <= keys[0][0]) return keys[0][1];
  for (let i = 1; i < keys.length; i++) {
    if (s < keys[i][0]) return keys[i - 1][1] + (keys[i][1] - keys[i - 1][1]) * smooth((s - keys[i - 1][0]) / (keys[i][0] - keys[i - 1][0]));
  }
  return keys[keys.length - 1][1];
}

function headArt(p: Pen, f: number): Sprite | undefined {
  return p.sheet('gatinho-abre-rosto', f * 2.9, f * 3.6, (q) => {
    const [ox, oy] = [f * 1.45, f * 1.58];
    const half: Pt[] = [[0, -0.88], [0.18, -0.87], [0.34, -0.86], [0.5, -1.14], [0.66, -1.38], [0.78, -1.2], [0.92, -0.78], [0.99, -0.42], [1.04, -0.05], [1.1, 0.26], [0.95, 0.58], [0.62, 0.82], [0.28, 0.94]];
    const edge = curve([...half, [0, 0.97] as Pt, ...half.slice(1).reverse().map(([x, y]): Pt => [-x, y])].map(([x, y]): Pt => [ox + x * f, oy + y * f]), true, 6);
    const n = edge.length;
    const at = edge.map(([x, y], i): [number, number, number] => {
      const [a, b] = [edge[(i + n - 1) % n], edge[(i + 1) % n]];
      const len = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      return [(b[1] - a[1]) / len, -(b[0] - a[0]) / len, 0.14 + 0.86 * smooth(clamp(1.3 - Math.hypot(x - ox, y - (oy - f * 0.42)) / (f * 1.2), 0, 1))];
    });
    const strand = (i: number, j: number, salt: number): [Pt, number] => {
      const [[x, y], [nx, ny]] = [edge[i], at[i]];
      const cheek = clamp((y - oy) / f + 0.3, 0, 1);
      const turn = (hash(i * 4 + j, salt) - 0.5) * 0.8 + (nx > 0 ? 0.5 : -0.5) * cheek;
      return [[nx * Math.cos(turn) - ny * Math.sin(turn), nx * Math.sin(turn) + ny * Math.cos(turn)], 1 + 0.8 * cheek];
    };
    const body: Pt[] = [];
    for (let i = 0; i <= 40; i++) body.push([ox - Math.cos((i / 40) * PI) * f * 1.4, oy + f * 2.5 - Math.sin((i / 40) * PI) * f * 1.9]);
    q.add(() => {
      for (let i = 4; i <= 36; i++) {
        const [x, y] = body[i];
        if (Math.abs(x - ox) < f * 0.86) continue;
        const a = Math.atan2(y - (oy + f * 2.5), (x - ox) * 1.36) + (hash(i, 16) - 0.5) * 0.7;
        q.taper([[x, y], [x + Math.cos(a) * f * 0.07, y + Math.sin(a) * f * 0.07]], f * 0.012, 0, solid(0xc4b5fd, 0.3));
      }
    });
    q.poly(body, solid(ink, 1));
    for (let i = 0; i < n; i++) {
      for (let j = 0; j < 3; j++) {
        const [[dx, dy], more] = strand(i, j, 14);
        const long = f * (0.012 + 0.03 * hash(i * 4 + j, 15)) * more ** 2;
        q.taper([[edge[i][0] - at[i][0] * f * 0.03, edge[i][1] - at[i][1] * f * 0.03], [edge[i][0] + dx * long, edge[i][1] + dy * long]], f * 0.022, 0, solid(ink, 1));
      }
    }
    q.poly(edge, solid(ink, 1));
    const bright = [...Array(n).keys()].map((i) => (i + Math.floor(n / 2)) % n).filter((i) => at[i][2] > 0.3).map((i) => edge[i]);
    q.clip((shape) => shape.points(edge, true), () => {
      q.layer({ blend: 'lighter', shadow: [0xc4b5fd, 0.75, f * 0.1] }, () => q.line(bright, f * 0.02, solid(0xf5e8ff, 0.22)));
      for (const side of [-1, 1]) {
        q.blob(ox + side * f * 0.66, oy - f * 1.0, f * 0.11, f * 0.27, 0xf7a8d8, 0.5, side * 0.3);
        for (let j = 0; j < 7; j++) q.taper([[ox + side * f * (0.4 + 0.035 * j), oy - f * (0.86 + 0.04 * j)], [ox + side * f * (0.62 + 0.03 * j), oy - f * (1.06 + 0.04 * j)]], f * 0.03, 0, solid(ink, 0.85));
      }
    });
    for (let i = 0; i < 620; i++) {
      const [x, y] = [(hash(i, 21) - 0.5) * 2, -0.84 + hash(i, 22) * 1.76];
      if ((x / 1.0) ** 2 + ((y - 0.06) / 0.9) ** 2 > 1) continue;
      const a = Math.atan2(y - 0.3, x) + (hash(i, 23) - 0.5) * 0.5;
      const long = f * (0.07 + 0.08 * hash(i, 24));
      q.taper([[ox + x * f, oy + y * f], [ox + x * f + Math.cos(a) * long, oy + y * f + Math.sin(a) * long]], f * 0.009, 0, solid(0x2e2050, (0.15 + 0.25 * hash(i, 25)) * clamp(0.8 - y * 0.6, 0.25, 1)));
    }
    for (const side of [-1, 1]) q.blob(ox + side * f * 0.15, oy + f * 0.48, f * 0.2, f * 0.13, 0x2a1c4a, 0.45);
    q.blob(ox, oy + f * 0.1, f * 0.08, f * 0.24, 0x271944, 0.4);
    q.blob(ox, oy + f * 0.33, f * 0.07, f * 0.045, 0xc77aa8, 0.6);
    q.add(() => {
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < 4; j++) {
          const [[dx, dy], more] = strand(i, j, 11);
          const long = f * (0.03 + 0.08 * hash(i * 4 + j, 12)) * (0.6 + 0.6 * at[i][2]) * more;
          q.taper([[edge[i][0] - at[i][0] * f * 0.01, edge[i][1] - at[i][1] * f * 0.01], [edge[i][0] + dx * long, edge[i][1] + dy * long]], f * 0.011, 0, solid(mix(0xc4b5fd, 0xffffff, at[i][2] * 0.6), (0.2 + 0.5 * hash(i * 4 + j, 13)) * at[i][2]));
        }
      }
      q.line(bright, f * 0.012, solid(0xf5e8ff, 0.5));
      q.glow(ox - f * 0.015, oy + f * 0.318, f * 0.03, 0xfbcfe8, 0.5);
      for (const side of [-1, 1]) {
        for (let j = 0; j < 5; j++) {
          const from: Pt = [ox + side * f * 0.22, oy + f * (0.45 + j * 0.028)];
          const to: Pt = [ox + side * f * (1.2 + 0.2 * hash(j, 31 + side)), oy + f * (0.16 + j * 0.15)];
          q.taper(bezier(from, [from[0] + side * f * 0.4, from[1] - f * 0.06], [to[0] - side * f * 0.3, to[1] - f * 0.1], to, 12), f * 0.011, 0, solid(0xf5e8ff, 0.5));
        }
        for (let j = 0; j < 2; j++) q.taper(bezier([ox + side * f * (0.3 + j * 0.1), oy - f * 0.42], [ox + side * f * (0.34 + j * 0.1), oy - f * 0.7], [ox + side * f * (0.46 + j * 0.14), oy - f * 0.9], [ox + side * f * (0.58 + j * 0.2), oy - f * (1 - j * 0.08)], 10), f * 0.008, 0, solid(0xf5e8ff, 0.28));
      }
    });
  });
}

function irisArt(p: Pen, round: number): Sprite | undefined {
  return p.sheet('gatinho-abre-iris', round * 2, round * 2, (q) => {
    q.circle(round, round, round, radial(0.5, 0.5, 1, [[0, 0xf7fbb0, 1], [0.3, 0xfde047, 1], [0.66, 0xf59e0b, 1], [0.9, 0x9a4a0a, 1], [1, 0x2a1204, 1]]));
    for (let i = 0; i < 80; i++) {
      const a = (i / 80) * TAU + hash(i, 41) * 0.08;
      q.taper([polar(round, round, a, round * (0.16 + 0.1 * hash(i, 42))), polar(round, round, a, round * (0.6 + 0.34 * hash(i, 43)))], round * (0.02 + 0.03 * hash(i, 44)), 0, solid(i % 2 ? 0xfffbd0 : 0x8a4a06, 0.3));
    }
    q.add(() => q.ring(round, round, round * 0.42, round * 0.2, 0xd9f99d, 0.35));
    q.ring(round, round, round, round * 0.09, 0x1a0b02, 0.7);
  }, 2);
}

function lidArt(p: Pen, wide: number, tall: number): Sprite | undefined {
  return p.sheet('gatinho-abre-palpebra', wide * 2, tall * 2.6, (q) => {
    q.rect(0, 0, wide * 2, tall * 2.6, 0, linear(180, [[0, 0x05020a, 0.85], [0.3, 0x05020a, 0.45], [0.55, 0x05020a, 0]]));
    q.blob(0, tall * 1.3, wide * 0.5, tall * 1.3, 0x05020a, 0.5);
    q.blob(wide * 2, tall * 1.3, wide * 0.5, tall * 1.3, 0x05020a, 0.5);
  });
}

function moonArt(p: Pen, round: number): Sprite | undefined {
  return p.sheet('gatinho-abre-lua', round * 2 + 4, round * 2 + 4, (q) => {
    const m = round + 2;
    q.circle(m, m, round, radial(0.42, 0.38, 1.2, [[0, 0xffffff, 1], [0.6, 0xfaf0ff, 1], [1, 0xdcc4ff, 1]]));
    q.clip((shape) => shape.circle(m, m, round), () => {
      for (let i = 0; i < 12; i++) q.blob(m + (hash(i, 51) - 0.5) * round * 1.6, m + (hash(i, 52) - 0.5) * round * 1.6, round * (0.1 + 0.26 * hash(i, 53)), round * (0.08 + 0.2 * hash(i, 54)), 0xb9a3f0, 0.26);
    });
  }, 0.8);
}

function furArt(p: Pen, u: number): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('gatinho-abre-pelo', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(170, [[0, 0x0a0513, 1], [0.5, 0x130a22, 1], [1, 0x0c0618, 1]]));
    for (let i = 0; i < 520; i++) {
      const [x, y] = [w * (hash(i, 61) * 1.1 - 0.05), h * (hash(i, 62) * 1.1 - 0.05)];
      const a = 1.25 + (hash(i, 63) - 0.5) * 0.7 + 0.5 * Math.sin(x / (w * 0.3));
      const long = (10 + 22 * hash(i, 64)) * u;
      q.taper([[x, y], [x + Math.cos(a) * long, y + Math.sin(a) * long]], (0.8 + 1.4 * hash(i, 65)) * u, 0, solid(i % 3 === 0 ? 0x34205a : i % 3 === 1 ? 0x05020a : 0x22143c, 0.34));
    }
    q.add(() => q.blob(w * 0.5, h * 0.4, w * 0.7, h * 0.5, 0x4c2f7a, 0.16));
  }, 0.75);
}

function eye(p: Pen, x: number, y: number, side: number, f: number, look: Look) {
  const [a, b, round] = [f * 0.33, f * 0.215, f * 0.235];
  const [iris, lid] = [irisArt(p, round), lidArt(p, a, b)];
  if (look.open < 0.02) return;
  p.placed(x, y, 1, -side * 0.2, (q) => {
    q.add(() => q.glow(0, 0, a * 1.9, 0xfde68a, 0.3 * look.open * look.shine));
    q.clip((shape) => {
      shape.moveTo([-side * a, a * 0.05]);
      shape.quadTo([-side * a * 0.1, -b * 2.1 * look.open], [side * a, -a * 0.02]);
      shape.quadTo([side * a * 0.1, b * 1.5 * look.open], [-side * a, a * 0.05]);
      shape.close();
    }, (z) => {
      z.rect(-a, -b * 1.3, a * 2, b * 2.6, 0, solid(0x1a0b02, 1));
      z.stamp(iris, look.gaze - round, b * 0.04 - round, 1);
      z.fill((shape) => shape.ellipse(look.gaze, b * 0.04, f * (0.03 + 0.15 * look.wide), f * (0.17 + 0.03 * look.wide)), solid(0x05020a, 1));
      z.add(() => z.glow(look.gaze, b * 0.04, round * 1.15, 0xfff7b0, 0.22 * look.shine));
      z.circle(look.gaze * 0.5 - round * 0.36, -round * 0.4, round * 0.17, solid(0xffffff, 0.92));
      z.circle(look.gaze * 0.5 + round * 0.3, round * 0.34, round * 0.08, solid(0xffffff, 0.55));
      z.stamp(lid, -a, -b * 1.3, 1);
    });
  });
}

function markPoints(w: number, h: number, i: number, from: number, to: number, count: number): Pt[] {
  const m = Math.min(w, h);
  const [dx, dy] = [Math.cos(slant), Math.sin(slant)];
  const long = (h / dy) * 1.15;
  const out: Pt[] = [];
  for (let j = 0; j <= count; j++) {
    const v = from + ((to - from) * j) / count;
    const off = (i - 1.5) * m * (0.17 + 0.05 * (v - 0.5)) - m * 0.045 * Math.sin(v * PI);
    out.push([w / 2 + dy * off + dx * (v - 0.5) * long, h / 2 - dx * off + dy * (v - 0.5) * long]);
  }
  return out;
}

function night(p: Pen, s: number, u: number, f: number, veil: number) {
  const [w, h] = [p.w, p.h];
  const [cx, cy] = [w / 2, h * 0.55];
  const round = f * 1.2;
  const [mx, my] = [cx, cy - f * 0.42];
  const leap = span(s, leapAt, darkAt + 0.04) ** 2.2;
  p.rect(0, 0, w, h, 0, linear(180, [[0, 0x0e0822, 0.96 * veil], [0.5, 0x2a1650, 0.96 * veil], [1, 0x7a3f96, 0.96 * veil]]));
  p.stamp(p.sheet('gatinho-abre-ceu', w, h, (q) => starfield(q, 70, 0, 0, w, h * 0.75, 5, 1, [0xffffff, 0xf5d0fe, 0xddd6fe]), 0.8), 0, 0, veil);
  p.add((q) => {
    for (let i = 0; i < 6; i++) q.glint(w * (0.06 + 0.88 * hash(i, 71)), h * (0.05 + 0.5 * hash(i, 72)), (4 + 5 * hash(i, 73)) * u * wave(s * 2.4 + i * 1.9) ** 3, 0xf5d0fe, veil);
    q.glow(mx, my, round * 2.3, 0xc084fc, 0.34 * veil);
    q.glow(mx, my, round * 1.5, 0xf5e8ff, 0.4 * veil);
    q.glowBox(w * 0.5, h, w * 0.9, h * 0.22, 0xf472b6, 0.4 * veil);
  });
  p.stampAt(moonArt(p, round), mx, my, 1 + 0.25 * leap, 0, veil);
  p.add((q) => {
    for (let i = 0; i < 4; i++) q.glowBox(((w * (0.2 + 0.3 * i) + s * (9 + 5 * i) * u) % (w * 1.4)) - w * 0.2, my + round * (0.5 - 0.42 * i) + 6 * u * Math.sin(s * 0.7 + i), round * (0.9 + 0.3 * hash(i, 74)), round * 0.1, i % 2 ? 0xe9d5ff : 0xf0abfc, 0.2 * veil);
  });
  const crouch = smooth(span(s, 1.68, 1.9)) * (1 - span(s, leapAt, leapAt + 0.08));
  const gaze = track(s, [[0.9, 0], [1.08, -1], [1.3, -1], [1.52, 1], [1.64, 1], [1.76, 0]]);
  const blink = 1 - Math.sin(PI * span(s, 1.34, 1.5)) ** 2;
  const look: Look = { open: (1 - (1 - span(s, 0.64, 0.9)) ** 3) * blink, gaze: gaze * f * 0.065, wide: track(s, [[0.64, 0.6], [1.02, 0.1], [1.62, 0.12], [1.84, 1]]), shine: 0.75 + 0.25 * wave(s * 3) + 0.5 * crouch };
  const wiggle = Math.sin(s * 56) * f * 0.014 * crouch;
  const up = 1 + 2.2 * (span(s, 0.1, 0.66) - 1) ** 3 + 1.2 * (span(s, 0.1, 0.66) - 1) ** 2;
  const head = headArt(p, f);
  if (s < 0.14) for (const art of [head, irisArt(p, f * 0.235), lidArt(p, f * 0.33, f * 0.215)]) p.stamp(art, 0, 0, 0.004);
  if (s <= 0.1) return;
  p.placed(cx + wiggle, cy + f * 3.2 * (1 - up) + f * 0.07 * crouch - f * 0.5 * leap, (1 - 0.03 * crouch) * (1 + 5 * leap), gaze * 0.03, (q) => {
    q.rect(-f * 1.4, f * 1.98, f * 2.8, h, 0, solid(ink, 1));
    q.stamp(head, -f * 1.45, -f * 1.58, 1);
    for (const side of [-1, 1]) eye(q, side * f * 0.45, -f * 0.03, side, f, look);
  });
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const m = Math.min(w, h);
  const f = m * 0.3;
  const fur = furArt(p, u);
  const [dx, dy] = [Math.cos(slant), Math.sin(slant)];
  const long = (h / dy) * 1.15;
  if (s < darkAt + 0.06) night(p, s, u, f, smooth(span(s, 0, 0.35)));
  const jolt = s >= slashAt ? Math.exp(-(s - slashAt) / 0.09) : 0;
  const [jx, jy] = [Math.sin(s * 95) * 3.5 * u * jolt, Math.cos(s * 83) * 3 * u * jolt];
  const tear = span(s, tearAt, tearAt + 0.74);
  if (s < tearAt) p.stamp(fur, jx, jy, smooth(span(s, leapAt + 0.06, darkAt)));
  else if (tear < 1) {
    const seen = 1 - smooth(span(tear, 0.6, 1));
    const lit = (1 - tear) ** 1.5;
    const side = (i: number, way: number): [Pt[], Pt[]] => {
      const [out, rim]: [Pt[], Pt[]] = [[], []];
      const outer = way < 0 ? i === 0 : i === marks - 1;
      const line = markPoints(w, h, i, 0, 1, teeth);
      for (let n = 0; n <= teeth; n++) {
        const v = n / teeth;
        const g = 1 - (1 - clamp(tear * 1.6 - v * 0.6, 0, 1)) ** 2.4;
        const half = outer ? (m * 0.085 + (w * 0.62 + m * 0.1) * g * g) * g : m * (0.085 + 0.025 * (v - 0.5)) * g;
        const hair = n % 2 ? (2.5 + 7 * hash(n, 90 + i * 2 + way) ** 2) * u * clamp(g * 6, 0, 1) : 0;
        const lean = hair * (0.5 + 0.8 * hash(n, 95 + i * 2 + way));
        out.push([line[n][0] + way * dy * (half - hair) + dx * lean, line[n][1] - way * dx * (half - hair) + dy * lean]);
        if (n % 6 === 0) rim.push([line[n][0] + way * dy * half, line[n][1] - way * dx * half]);
      }
      return [out, rim];
    };
    const far = ([x, y]: Pt, way: number): Pt => [x + way * dy * (w + h), y - way * dx * (w + h)];
    const sides = [...Array(marks).keys()].map((i) => [side(i, -1), side(i, 1)]);
    for (let j = 0; j <= marks; j++) {
      const [left, right] = [j > 0 ? sides[j - 1][1][0] : undefined, j < marks ? sides[j][0][0] : undefined];
      const shape = left && right ? [...left, ...right.slice().reverse()] : left ? [...left, far(left[teeth], 1), far(left[0], 1)] : right ? [...right, far(right[teeth], -1), far(right[0], -1)] : [];
      p.clip((path) => path.points(shape, true), (z) => z.stamp(fur, 0, 0, seen));
    }
    p.add((q) => {
      for (const pair of sides) {
        for (const [, rim] of pair) {
          q.line(rim, 7 * u, solid(0xa855f7, 0.3 * lit));
          q.line(rim, 2 * u, solid(0xfbcfe8, 0.9 * lit));
        }
      }
    });
  }
  if (s >= slashAt && s < tearAt + 0.2) {
    const fade = 1 - smooth(span(s, tearAt - 0.02, tearAt + 0.18));
    p.translated(jx, jy, (q) => {
      for (let i = 0; i < marks; i++) {
        const grown = 1 - (1 - span(s, slashAt + i * 0.018, slashAt + i * 0.018 + 0.12)) ** 3;
        if (grown <= 0) continue;
        const points = markPoints(w, h, i, 0.1, 0.1 + 0.8 * grown, 16);
        const wide = (v: number) => (i === 0 || i === marks - 1 ? 5 : 6.5) * u * Math.sin(PI * clamp(v * grown, 0, 1)) ** 0.55;
        q.add((z) => {
          z.ribbon(points, (v) => wide(v) * 3.6 + 2 * u, solid(0xa855f7, 0.3 * fade));
          z.ribbon(points, (v) => wide(v) * 1.9 + u, solid(0xf0abfc, 0.6 * fade));
        });
        q.ribbon(points, wide, solid(0xfff5fb, fade));
        if (grown < 1) {
          const [hx, hy] = points[16];
          q.add((z) => z.glow(hx, hy, 16 * u, 0xf0abfc, 0.9));
          q.glint(hx, hy, 12 * u, 0xffffff, 1, 0.4);
        }
      }
    });
    p.add((q) => q.rect(0, 0, w, h, 0, solid(0xf0abfc, 0.22 * jolt)));
  }
  p.add((q) => {
    for (let i = 0; i < 34; i++) {
      const [line, v] = [i % marks, 0.15 + 0.7 * hash(i, 81)];
      const age = (s - slashAt - 0.02 * line - 0.1 * v) / (0.4 + 0.3 * hash(i, 82));
      if (age <= 0 || age >= 1) continue;
      const [x, y] = markPoints(w, h, line, v, v, 1)[0];
      const push = (i % 2 ? 1 : -1) * (18 + 40 * hash(i, 83)) * u * (1 - (1 - age) ** 2);
      const fall = (20 + 50 * hash(i, 84)) * u * age * age;
      q.glint(x + dy * push - dx * 26 * u * age, y - dx * push + fall, (2.5 + 4 * hash(i, 85)) * u * (1 - age), i % 3 ? 0xfbcfe8 : 0xffffff, 1 - age, age * 3);
    }
  });
  const steps = clamp(Math.floor((w * 0.6) / (22 * u)), 2, 7);
  const leave = 1 - smooth(span(s, 3.26, 3.58));
  for (let i = 0; i < steps; i++) {
    const age = (s - tearAt - 0.3 - i * 0.1) / 0.16;
    if (age <= 0) continue;
    const pop = 1 + 0.7 * (1 - clamp(age, 0, 1)) ** 2;
    const [x, y] = [(16 + i * 22) * u, h - (11 + (i % 2) * 8) * u];
    p.add((q) => q.glow(x, y, 13 * u * pop, 0xf472b6, 0.6 * clamp(age * 2, 0, 1) * leave));
    p.paw(x, y, 7.5 * u * pop, PI / 2, 0xfbcfe8, clamp(age * 2, 0, 1) * leave);
  }
  edgeFlash(p, r, span(s, tearAt + 0.35, entranceTime), 0xf0abfc, 1);
}
