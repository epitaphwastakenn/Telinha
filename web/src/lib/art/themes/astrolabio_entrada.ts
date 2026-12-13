import { Pen, PI, TAU, clamp, hash, linear, mix, polar, solid, wave, type Pt, type Sprite } from '../pen';
import { cardUnit, edgeFlash, span, starfield } from '../kit';

export const entranceTime = 3.8;

const gold = 0xfcd34d;
const pale = 0xfff7d6;
const cyan = 0x67e8f9;
const lilac = 0xc4b5fd;
const diveAt = 2.34;
const thick = 0.05;
const rings: [number, number, number, number, number, number][] = [[1, 0.1, 3, 1.72, 72, gold], [0.82, 0.075, -4, 1.86, 48, 0xfde9a8], [0.66, 0.09, 5, 2.0, 24, 0xf5b942]];
const hoops: [number, number, number, number][] = [[0.5, cyan, -6, 2.1], [0.38, lilac, 7, 2.18]];
const charts: [number, number, number, number, number][] = [[0.05, 0.05, 0.3, 0.13, 6], [0.66, 0.07, 0.29, 0.14, 5], [0.05, 0.82, 0.33, 0.12, 6], [0.62, 0.8, 0.33, 0.13, 5]];

type V3 = [number, number, number];
type M3 = number[];
type Eye = (x: number, y: number, z: number) => V3;

interface Run {
  front: boolean;
  from: number;
  to: number;
  outer: Pt[];
  inner: Pt[];
  mid: Pt[];
  wall: Pt[];
}

interface Band {
  runs: Run[];
  outer: Pt[];
  inner: Pt[];
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function turnX(a: number): M3 {
  return [1, 0, 0, 0, Math.cos(a), -Math.sin(a), 0, Math.sin(a), Math.cos(a)];
}

function turnY(a: number): M3 {
  return [Math.cos(a), 0, Math.sin(a), 0, 1, 0, -Math.sin(a), 0, Math.cos(a)];
}

function times(a: M3, b: M3): M3 {
  const out: M3 = [];
  for (let i = 0; i < 3; i++) {
    for (let j = 0; j < 3; j++) out.push(a[i * 3] * b[j] + a[i * 3 + 1] * b[3 + j] + a[i * 3 + 2] * b[6 + j]);
  }
  return out;
}

function angleAt(s: number, turns: number, lockAt: number): number {
  const settle = s >= lockAt ? 0.06 * Math.exp(-(s - lockAt) / 0.07) * Math.sin((s - lockAt) * 44) : 0;
  return turns * PI * (1 - (1 - span(s, 0, lockAt - 0.08)) ** 1.7) - Math.sign(turns) * 0.24 * (1 - span(s, lockAt - 0.08, lockAt) ** 2) + settle;
}

function bandOf(at: Eye, r: number, wide: number, lift: number, sweep: number, start: number): Band {
  const n = 56;
  const last = clamp(sweep, 0, 1) * n;
  const count = Math.ceil(last);
  const rows: [Pt, Pt, Pt, Pt, Pt, number][] = [];
  for (let j = 0; j <= count; j++) {
    const turn = start + (Math.min(j, last) / n) * TAU;
    const [c, sn] = [Math.cos(turn), Math.sin(turn)];
    const [mx, my, mz] = at(r * c, r * sn, 0);
    const [ox, oy] = at((r + wide / 2) * c, (r + wide / 2) * sn, lift);
    const [ix, iy] = at((r - wide / 2) * c, (r - wide / 2) * sn, lift);
    const [ax, ay] = at((r + wide / 2) * c, (r + wide / 2) * sn, 0);
    const [bx, by] = at((r - wide / 2) * c, (r - wide / 2) * sn, 0);
    rows.push([[ox, oy], [ix, iy], [mx, my], [ax, ay], [bx, by], mz]);
  }
  const runs: Run[] = [];
  let run: Run | undefined;
  for (let j = 0; j < count; j++) {
    const front = (rows[j][5] + rows[j + 1][5]) / 2 < -1e-6;
    if (!run || run.front !== front) {
      run = { front, from: start + (j / n) * TAU, to: 0, outer: [rows[j][0]], inner: [rows[j][1]], mid: [rows[j][2]], wall: [rows[j][front ? 3 : 4]] };
      runs.push(run);
    }
    run.to = start + (Math.min(j + 1, last) / n) * TAU;
    run.outer.push(rows[j + 1][0]);
    run.inner.push(rows[j + 1][1]);
    run.mid.push(rows[j + 1][2]);
    run.wall.push(rows[j + 1][front ? 3 : 4]);
  }
  return { runs, outer: rows.map((row) => row[0]), inner: rows.map((row) => row[1]) };
}

function metal(lit: number, shine: number, tint: number, shade: number): number {
  return mix(mix(mix(mix(0x9a6418, gold, lit), tint, 0.25), 0xffffff, 0.4 * shine), 0x2a1c4a, 0.3 * shade);
}

function skyArt(p: Pen, cx: number, cy: number, unit: number): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('astrolabio-abre-ceu', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(160, [[0, 0x070a22, 1], [0.5, 0x141a4e, 1], [1, 0x2c1f63, 1]]));
    q.add(() => {
      q.blob(w * 0.85, h * 0.2, w * 0.55, h * 0.3, 0x6366f1, 0.3);
      q.blob(w * 0.1, h * 0.95, w * 0.6, h * 0.28, 0x22d3ee, 0.16);
      q.blob(w * 0.2, h * 0.15, w * 0.4, h * 0.2, 0xf0abfc, 0.12);
      for (let i = 1; i <= 6; i++) q.ring(cx, cy, unit * 0.4 * i, 0.6, cyan, 0.1);
      for (let i = 0; i < 12; i++) q.line([polar(cx, cy, (i / 12) * TAU, unit * 0.4), polar(cx, cy, (i / 12) * TAU, unit * 2.4)], 0.6, solid(cyan, 0.07));
    });
    starfield(q, 110, 0, 0, w, h, 9, 0.9, [0xffffff, 0xfde68a, 0xa5f3fc]);
  });
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const m = Math.min(w, h);
  const [cx, cy, unit] = [w / 2, h * 0.47, m * 0.36];
  const veil = smooth(span(s, 0, 0.3));
  const sky = skyArt(p, cx, cy, unit);
  const zoomOf = (i: number) => 1 + 9 * span(s, diveAt + 0.07 * i, diveAt + 0.07 * i + 0.78) ** 2.6;
  const gap = (rings[2][0] - rings[2][1] / 2) * unit * zoomOf(2);
  const dive = span(s, diveAt, 3.2);
  const reach = Math.hypot(Math.max(cx, w - cx), Math.max(cy, h - cy));
  const locks = [...rings.map((ring) => [ring[2], ring[3]]), ...hoops.map((hoop) => [hoop[2], hoop[3]])];
  const jolt = locks.reduce((sum, [, lockAt]) => sum + (s >= lockAt ? Math.exp(-(s - lockAt) / 0.05) : 0), 0);
  const [jx, jy] = [Math.sin(s * 130) * 1.6 * u * jolt, Math.cos(s * 117) * 1.2 * u * jolt];
  const heaven = (q: Pen) => q.placed(cx, cy, 1 + 0.5 * dive ** 2, 0, (z) => z.translated(-cx, -cy, (y) => {
    y.stamp(sky, 0, 0, veil);
    charts.forEach(([x0, y0, wide, tall, n], c) => {
      const stars: Pt[] = [];
      for (let j = 0; j < n; j++) stars.push([w * (x0 + wide * ((j + hash(j, 40 + c) * 0.7) / n)), h * (y0 + tall * hash(j, 50 + c))]);
      const drawn = span(s, 0.2 + c * 0.22, 1 + c * 0.22) * (n - 1);
      const whole = Math.min(Math.floor(drawn), n - 2);
      const path = [...stars.slice(0, whole + 1), [stars[whole][0] + (stars[whole + 1][0] - stars[whole][0]) * (drawn - whole), stars[whole][1] + (stars[whole + 1][1] - stars[whole][1]) * (drawn - whole)] as Pt];
      y.line(path, Math.max(0.8 * u, 0.6), solid(cyan, 0.45 * veil));
      stars.forEach(([sx, sy], j) => {
        const lit = span(drawn, j - 0.25, j + 0.05) * veil;
        const pop = drawn >= j ? Math.exp(-(drawn - j) * 2.2) : 0;
        y.add((a) => a.glow(sx, sy, (5 + 6 * pop) * u, cyan, 0.7 * lit));
        y.circle(sx, sy, (1.1 + 0.9 * pop) * u, solid(0xffffff, lit));
        y.glint(sx, sy, 9 * u * pop, 0xffffff, pop * lit, 0);
      });
    });
    for (let i = 0; i < 7; i++) y.glint(w * (0.06 + 0.88 * hash(i, 61)), h * (0.05 + 0.9 * hash(i, 62)), (4 + 5 * hash(i, 63)) * u * wave(s * 2.1 + i * 1.7) ** 3, pale, veil, 0);
  }));
  if (s < 0.1) for (const tone of [cyan, lilac, gold, pale, 0x6366f1, 0xffffff]) p.glow(0, 0, u, tone, 0.004);
  const shut = 1 - smooth(span(s, 2.26, 2.52));
  if (shut >= 1) heaven(p);
  else if (gap < reach) {
    p.clip((shape) => {
      shape.rect(0, 0, w, h);
      shape.circle(cx, cy, gap);
    }, heaven);
    p.clip((shape) => shape.circle(cx, cy, gap), (q) => q.stamp(sky, 0, 0, shut));
  }
  const flare = smooth(span(s, 2.2, 2.4)) * (1 - smooth(span(s, 2.4, 2.8)));
  if (flare > 0) {
    p.add((q) => {
      q.glow(cx, cy, gap * 1.25, pale, 0.75 * flare);
      q.glow(cx, cy, gap * 1.9, gold, 0.5 * flare);
      q.glow(cx, cy, gap * 3, 0x6366f1, 0.3 * flare);
    });
  }
  const spin: M3[] = [];
  locks.forEach(([turns, lockAt], i) => {
    const own = i % 2 ? turnX(angleAt(s, turns, lockAt)) : turnY(angleAt(s, turns, lockAt));
    spin.push(i ? times(spin[i - 1], own) : own);
  });
  const eye = (i: number): Eye => (x, y, z) => {
    const [mm, zoom] = [spin[i], unit * zoomOf(i)];
    const deep = mm[6] * x + mm[7] * y + mm[8] * z;
    return [cx + jx + ((mm[0] * x + mm[1] * y + mm[2] * z) * zoom * 3.4) / (3.4 + deep), cy + jy + ((mm[3] * x + mm[4] * y + mm[5] * z) * zoom * 3.4) / (3.4 + deep), deep];
  };
  const parts = rings.map(([rad, wide], i) => {
    const drawn = span(s, 0.35 + i * 0.1, 0.8 + i * 0.1);
    const facing = spin[i][8] < 0 ? 1 : -1;
    const normal: V3 = [spin[i][2] * facing, spin[i][5] * facing, spin[i][8] * facing];
    const start = drawn >= 1 ? Math.atan2(-spin[i][6], spin[i][7]) : i * 1.3;
    const lit = clamp(0.25 + 0.75 * Math.max(normal[0] * -0.38 + normal[1] * -0.6 + normal[2] * -0.7, 0), 0, 1);
    const shine = Math.max(normal[0] * -0.206 + normal[1] * -0.326 + normal[2] * -0.923, 0) ** 18;
    return { at: eye(i), lift: (thick / 2) * facing, band: bandOf(eye(i), rad, wide, (thick / 2) * facing, drawn, start), tilt: Math.sqrt(Math.max(1 - normal[2] ** 2, 0)), lit, shine, drawn };
  });
  const forge = (i: number, front: boolean) => {
    const [rad, wide, , , count, tint] = rings[i];
    const { at, lift, band, tilt, lit, shine } = parts[i];
    const zoom = zoomOf(i);
    if (band.outer.length < 2) return;
    const glare = Math.atan2(spin[i][1] * -0.206 + spin[i][4] * -0.326 + spin[i][7] * -0.923, spin[i][0] * -0.206 + spin[i][3] * -0.326 + spin[i][6] * -0.923);
    const slice = (from: number, to: number): Pt[] => {
      const n = Math.max(Math.ceil((to - from) / 0.13), 1);
      const [outer, inner]: [Pt[], Pt[]] = [[], []];
      for (let j = 0; j <= n; j++) {
        const turn = from + ((to - from) * j) / n;
        const [a, b] = [at((rad + wide / 2) * Math.cos(turn), (rad + wide / 2) * Math.sin(turn), lift), at((rad - wide / 2) * Math.cos(turn), (rad - wide / 2) * Math.sin(turn), lift)];
        outer.push([a[0], a[1]]);
        inner.push([b[0], b[1]]);
      }
      return [...outer, ...inner.reverse()];
    };
    const face = (points: Pt[], from: number, to: number) => {
      p.poly(points, solid(metal(lit, shine, tint, front ? 0 : clamp(tilt * 2.5, 0, 1)), 1));
      for (let lobe = 0; lobe < 4; lobe++) {
        for (const reach of lobe % 2 ? [0.7, 0.48, 0.28] : [1, 0.78, 0.58, 0.4, 0.25, 0.12]) {
          for (const shift of [-TAU, 0, TAU]) {
            const [a, b] = [Math.max(from, glare + (lobe * PI) / 2 - reach + shift), Math.min(to, glare + (lobe * PI) / 2 + reach + shift)];
            if (b - a > 0.01) p.poly(slice(a, b), solid(lobe % 2 ? 0x3b2208 : 0xfffbe6, (lobe % 2 ? 0.13 : 0.1) * (front ? 1 : 1 - 0.4 * clamp(tilt * 2.5, 0, 1))));
          }
        }
      }
    };
    for (const run of band.runs) if (!front && !run.front) p.line(run.wall, thick * unit * zoom * tilt, solid(0x4a2f0a, 1));
    if (!front) face([...band.outer, ...band.inner.slice().reverse()], band.runs[0].from, band.runs[band.runs.length - 1].to);
    for (const run of band.runs) {
      if (run.front !== front) continue;
      if (front) p.line(run.wall, thick * unit * zoom * tilt, solid(0x8a5a14, 1));
      if (front) p.line(run.wall, thick * unit * zoom * tilt * 0.3, solid(0xffe9a8, 0.6));
      if (front) face([...run.outer, ...run.inner.slice().reverse()], run.from, run.to);
      p.line(run.outer, 0.9 * u, solid(pale, front ? 0.85 : 0.85 - 0.45 * clamp(tilt * 2.5, 0, 1)));
      p.line(run.inner, 0.8 * u, solid(0x6b4410, 0.6));
      const step = TAU / count;
      if (Math.ceil(run.from / step) * step > run.to) continue;
      p.outline((shape) => {
        for (let t = Math.ceil(run.from / step); t * step <= run.to; t++) {
          const [c, sn, inset] = [Math.cos(t * step), Math.sin(t * step), t % 6 === 0 ? 0.3 : 0];
          const [a, b] = [at((rad - inset * wide) * c, (rad - inset * wide) * sn, lift), at((rad + 0.34 * wide) * c, (rad + 0.34 * wide) * sn, lift)];
          shape.moveTo([a[0], a[1]]);
          shape.lineTo([b[0], b[1]]);
        }
      }, Math.max(0.7 * u, 0.006 * unit * zoom), solid(0x5c3a0c, front ? 0.8 : 0.55));
      if (i !== 2) continue;
      for (let t = Math.ceil(run.from / (PI / 4)); (t * PI) / 4 <= run.to; t++) {
        const turn = (t * PI) / 4;
        const tips = [at((rad - wide / 2) * Math.cos(turn - 0.09), (rad - wide / 2) * Math.sin(turn - 0.09), lift), at((rad - wide / 2 - 0.13) * Math.cos(turn), (rad - wide / 2 - 0.13) * Math.sin(turn), lift), at((rad - wide / 2) * Math.cos(turn + 0.09), (rad - wide / 2) * Math.sin(turn + 0.09), lift)];
        p.poly(tips.map(([x, y]): Pt => [x, y]), solid(mix(mix(0x9a6418, gold, lit), 0x2a1c4a, front ? 0 : 0.3 * clamp(tilt * 2.5, 0, 1)), 1));
      }
    }
  };
  const lines = hoops.map(([rad], i) => bandOf(eye(3 + i), rad, 0, 0, span(s, 0.66 + i * 0.08, 1.05 + i * 0.08), i * 2.1).runs);
  const orbit = (i: number, front: boolean) => {
    const [rad, tone] = hoops[i];
    const seen = span(s, 0.66 + i * 0.08, 0.8 + i * 0.08) * (1 - smooth(span(s, 2.7, 3.1)));
    for (const run of lines[i]) {
      if (run.front !== front) continue;
      p.add((q) => q.line(run.mid, 4.5 * u, solid(tone, (front ? 0.26 : 0.14) * seen)));
      p.line(run.mid, Math.max(1.3 * u, 0.8), solid(mix(tone, 0xffffff, 0.4), (front ? 1 : 0.5) * seen));
    }
    const turn = s * (2.4 - i * 0.7) + i * 2;
    const [bx, by, bz] = eye(3 + i)(rad * Math.cos(turn), rad * Math.sin(turn), 0);
    if (bz < -1e-6 !== front || seen <= 0) return;
    p.add((q) => q.glow(bx, by, 7 * u, tone, 0.85 * seen));
    p.circle(bx, by, 2.1 * u, solid(0xffffff, seen));
  };
  for (let i = 0; i < 3; i++) forge(i, false);
  for (let i = 0; i < 2; i++) orbit(i, false);
  const core = smooth(span(s, 0.2, 0.6)) * (1 - smooth(span(s, 2.4, 2.72)));
  const swell = 1 + 0.9 * smooth(span(s, 2.1, 2.4));
  if (core > 0) {
    p.add((q) => {
      q.glow(cx + jx, cy + jy, unit * 0.36 * swell * (1 + 0.12 * wave(s * 3)), 0x6366f1, 0.55 * core);
      q.glow(cx + jx, cy + jy, unit * 0.2 * swell, gold, 0.85 * core);
      q.glow(cx + jx, cy + jy, unit * 0.09 * swell, 0xffffff, core);
    });
    p.glint(cx + jx, cy + jy, unit * 0.34 * swell * core * (0.85 + 0.15 * wave(s * 5)), pale, core, s * 0.4);
  }
  for (let i = 1; i >= 0; i--) orbit(i, true);
  for (let i = 2; i >= 0; i--) forge(i, true);
  p.add((q) => {
    rings.forEach(([rad, wide, , lockAt], i) => {
      const { drawn, band: { runs } } = parts[i];
      if (drawn > 0 && drawn < 1 && runs.length) {
        const [hx, hy] = runs[runs.length - 1].mid[runs[runs.length - 1].mid.length - 1];
        q.glow(hx, hy, 12 * u, pale, 0.9);
        q.glint(hx, hy, 11 * u, 0xffffff, 1, s * 3);
      }
      if (s < lockAt) return;
      const flash = Math.exp(-(s - lockAt) / 0.16);
      const size = unit * zoomOf(i);
      q.ring(cx + jx, cy + jy, (rad + wide / 2) * size, wide * size, pale, 0.7 * flash);
      q.ring(cx + jx, cy + jy, (rad + wide * 1.2) * size, wide * size * 2.4, gold, 0.22 * flash);
      for (let j = 0; j < 9; j++) {
        const age = (s - lockAt) / (0.3 + 0.25 * hash(j, 71 + i));
        if (age >= 1) continue;
        const [gx, gy] = polar(cx, cy, hash(j, 72 + i) * TAU, rad * size + (4 + 14 * hash(j, 73 + i)) * u * age);
        q.glint(gx, gy, (3 + 5 * hash(j, 74 + i)) * u * (1 - age), pale, 1 - age, age * 2);
      }
      const lap = (s - lockAt) / 0.5;
      if (lap >= 1) return;
      const turn = -PI / 2 + lap * TAU * (i % 2 ? -1 : 1);
      q.arc(cx, cy, rad * size, turn - (i % 2 ? -1 : 1) * 1.1 * Math.sin(lap * PI), turn, Math.max(wide * size * 0.5, u), solid(0xffffff, 0.55 * Math.sin(lap * PI)));
      q.glow(...polar(cx, cy, turn, rad * size), 11 * u, pale, Math.sin(lap * PI));
    });
    for (let i = 0; i < 30; i++) {
      const turn = hash(i, 81) * TAU + s * 0.3 * (hash(i, 82) - 0.5);
      const far = unit * (1.14 + 0.6 * hash(i, 83)) * (1 + 6 * dive ** 2.2);
      const seen = span(s, 0.4 + hash(i, 84) * 0.6, 0.9 + hash(i, 84) * 0.6) * (1 - dive);
      if (dive > 0) q.taper([polar(cx, cy, turn, far * (1 - 0.3 * dive)), polar(cx, cy, turn, far)], 1.8 * u, 0, solid(pale, 0.7 * seen));
      else q.glint(...polar(cx, cy, turn, far), (2.5 + 4 * hash(i, 85)) * u * wave(s * 2.6 + i) ** 2, i % 3 ? pale : cyan, seen, 0);
    }
    for (let i = 0; i < 2; i++) {
      const fly = span(s, 2.86 + i * 0.06, 3.3 + i * 0.06);
      if (fly <= 0) continue;
      const [tx, ty] = i ? [w - 12 * u, h - 12 * u] : [12 * u, 12 * u];
      const along = (v: number): Pt => {
        const e = smooth(v);
        return [cx + (tx - cx) * e + (i ? 1 : -1) * Math.sin(v * PI) * w * 0.12, cy + (ty - cy) * e - (i ? 1 : -1) * Math.sin(v * PI) * h * 0.1];
      };
      if (fly < 1) {
        const tail: Pt[] = [];
        for (let j = 0; j <= 8; j++) tail.push(along(Math.max(fly - 0.2 * (1 - j / 8), 0)));
        q.taper(tail, 0, 3 * u, solid(pale, 0.8));
        q.glow(...along(fly), 12 * u, gold, 0.9);
        q.glint(...along(fly), 10 * u, 0xffffff, 1, s * 4);
        continue;
      }
      const land = Math.exp(-(s - 3.3 - i * 0.06) / 0.16);
      q.glow(tx, ty, 18 * u, gold, 0.8 * land);
      q.glint(tx, ty, 22 * u * land, 0xffffff, land, PI / 4);
    }
    const run = span(s, 3, 3.5);
    if (run > 0 && run < 1) {
      q.glowBox(w * (0.25 + 0.5 * run), 6 * u, 20 * u, 6 * u, pale, Math.sin(run * PI));
      q.glowBox(w * (0.75 - 0.5 * run), h - 6 * u, 20 * u, 6 * u, pale, Math.sin(run * PI));
    }
  });
  edgeFlash(p, r, span(s, 2.95, entranceTime), gold, 1);
}
