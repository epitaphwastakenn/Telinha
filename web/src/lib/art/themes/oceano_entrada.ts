import { Pen, PI, bezier, grad, hash, linear, solid, wave, type Pt, type Shape, type Sprite } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.7;

const mint = 0x63ffe6;
const ice = 0xc6ffff;
const violet = 0xba88ff;
const rayWide = 60;
const rayTall = 200;
const rayCount = 12;
const snowCount = 80;
const fishCount = 54;
const wakeCount = 110;
const plungeCount = 54;
const rushCount = 46;
const diveEnd = 0.62;
const riseFrom = 2.8;
const riseTo = 3.42;
const mantaFrom = 0.9;
const mantaTo = 2.7;

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function wrap(x: number, size: number): number {
  return ((x % size) + size) % size;
}

function depthAt(s: number): number {
  return smooth(span(s, 0.3, 1.3)) * (1 - smooth(span(s, 2.25, 3.05)));
}

function rayArt(p: Pen): Sprite | undefined {
  return p.sheet('oceano-feixe', rayWide, rayTall, (q) => {
    for (let n = 0; n < 10; n++) {
      const f = 1 - n / 10;
      q.poly([[rayWide / 2 - rayWide * 0.1 * f, 0], [rayWide / 2 + rayWide * 0.1 * f, 0], [rayWide / 2 + rayWide * 0.5 * f, rayTall], [rayWide / 2 - rayWide * 0.5 * f, rayTall]], solid(0xa8fff2, 0.12));
    }
    q.layer({ blend: 'destination-in' }, () => q.rect(0, 0, rayWide, rayTall, 0, linear(180, [[0, 0xffffff, 0.85], [0.2, 0xffffff, 1], [0.65, 0xffffff, 0.4], [1, 0xffffff, 0]])));
  });
}

function seaArt(p: Pen): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('oceano-agua', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x1cc9dc, 0.97], [0.3, 0x0b86bd, 0.97], [0.7, 0x07448a, 0.98], [1, 0x061f5c, 0.98]]));
    q.add(() => {
      q.blob(w * 0.2, h * 0.9, w * 0.7, h * 0.4, 0x0a3fa0, 0.4);
      q.blob(w * 0.9, h * 0.5, w * 0.5, h * 0.5, 0x0c6fb5, 0.3);
    });
  });
}

function bubble(q: Pen, x: number, y: number, r: number, a: number) {
  if (r < 1.3) {
    q.circle(x, y, r, solid(ice, a * 0.75));
    return;
  }
  q.glow(x, y, r * 1.7, 0x16ddff, a * 0.4);
  q.ring(x, y, r, Math.max(0.5, r * 0.17), ice, a * 0.8);
  q.circle(x - r * 0.36, y - r * 0.38, r * 0.24, solid(0xffffff, a * 0.95));
}

function fish(q: Pen, x: number, y: number, len: number, tilt: number, beat: number, flash: number) {
  q.placed(x, y, len, tilt, (z) => {
    const spine: Pt[] = [];
    for (let n = 0; n <= 7; n++) spine.push([n / 7 - 0.5, 0.1 * Math.sin(beat - (n / 7) * 3.2) * (n / 7)]);
    z.ribbon(spine, (v) => (v < 0.74 ? 0.02 + 0.3 * Math.sin((v / 0.74) * PI) ** 0.75 : 0.03 + 0.38 * ((v - 0.74) / 0.26) ** 1.4), linear(180, [[0, 0x1670a8, 0.92], [1, 0x07356e, 0.92]]));
    if (flash > 0.05) z.add(() => z.ribbon(spine.slice(1, 5), () => 0.09, solid(ice, flash)));
  });
}

function manta(q: Pen, s: number) {
  const beat = Math.sin(s * 3.3);
  q.add(() => q.glowBox(0, 0, 66, 58, 0x00c8ff, 0.3));
  const sway = Math.sin(s * 2.3);
  q.taper(bezier([-24, 0], [-50, 2 * sway], [-64, 8 * sway], [-100, 6 * Math.sin(s * 2.3 - 1.1)], 18), 4.2, 0.3, linear(90, [[0, mint, 0.85], [0.5, 0x0a3d7a, 0.97], [1, 0x03102e, 0.97]]));
  for (const side of [-1, 1]) {
    const tip: Pt = [-12 + beat * 8, side * (55 - 8 * beat * beat)];
    const [leadA, leadB]: Pt[] = [[17, side * 25], [5 + beat * 4, side * 45]];
    const [trailA, trailB]: Pt[] = [[-10 + beat * 3, side * 34], [-21, side * 13]];
    q.taper(bezier([19, side * 8], [26, side * 9.5], [30, side * (9.5 - beat)], [33, side * (6.5 + beat * 0.6)], 10), 7.5, 3, solid(0x041743, 0.97));
    q.fill((shape: Shape) => {
      shape.moveTo([25, 0]);
      shape.quadTo([26, side * 7], [20, side * 9.5]);
      shape.cubicTo(leadA, leadB, tip);
      shape.cubicTo(trailA, trailB, [-28, side * 3]);
      shape.lineTo([-28, 0]);
      shape.close();
    }, linear(side > 0 ? 180 : 0, [[0, 0x04153f, 0.97], [0.45, 0x082a63, 0.97], [0.85, 0x0f4f93, 0.97], [1, 0x1a7cc2, 0.97]]));
    q.blob(2, side * 15, 17, 12, 0x4aa3d8, 0.2, side * 0.5);
    const lead = bezier([20, side * 9.5], leadA, leadB, tip, 20);
    q.add(() => {
      q.taper(lead, 0.3, 1.4, solid(mint, 0.75));
      q.taper(bezier(tip, trailA, trailB, [-28, side * 3], 20), 1.1, 0.2, solid(violet, 0.6));
      q.glow(tip[0], tip[1], 6, mint, 0.5);
      for (let i = 3; i < 19; i += 2) q.glow(lead[i][0] - 5 - hash(i, 71) * 7, lead[i][1] - side * (3 + hash(i, 72) * 6), 1.3 + hash(i, 73), ice, 0.35 + 0.6 * wave(s * 6 + i * 1.7 + side));
    });
  }
  q.blob(-2, 0, 30, 6.5, 0x08285e, 0.95);
  q.blob(5, 0, 19, 8, 0x6cc4ea, 0.3);
}

function underwater(q: Pen, s: number, u: number, surface: Pt[], ray: Sprite | undefined, sea: Sprite | undefined) {
  const [w, h] = [q.w, q.h];
  const depth = depthAt(s);
  const camY = depth * h * 1.3;
  const sunX = w * (0.62 + 0.03 * Math.sin(s * 0.8));
  q.stamp(sea, 0, 0, 1);
  q.rect(0, 0, w, h, 0, linear(180, [[0, 0x04477c, 0.8 * depth], [0.5, 0x051a4a, 0.94 * depth], [1, 0x050a2a, depth]]));
  q.add(() => {
    q.blob(sunX, -h * 0.08, w * 0.95, h * 0.55, 0x2ff5e6, 0.55 - 0.3 * depth);
    for (let i = 0; i < rayCount; i++) {
      const lean = (i / (rayCount - 1) - 0.5) * 1.5 + 0.1 * Math.sin(s * 0.9 + i * 1.7);
      const a = (0.2 + 0.5 * wave(s * 1.4 + i * 2.3)) * (1 - 0.45 * depth) * (0.5 + 0.5 * hash(i, 12));
      q.placed(sunX + lean * w * 0.28, -h * 0.14, ((0.5 + 1.5 * hash(i, 11)) * h * 0.42) / rayTall, -lean * 0.6, (z) => z.stamp(ray, -rayWide / 2, 0, a), (h * 1.55) / rayTall);
    }
    q.line(surface, 46 * u, solid(0x7ffcff, 0.1));
    q.line(surface, 20 * u, solid(ice, 0.14));
    for (let i = 0; i < 24; i++) {
      const at = surface[Math.floor(hash(i, 21) * (surface.length - 1))];
      q.glowBox(at[0] + Math.sin(s * 1.3 + i) * 10 * u, at[1] + (5 + 44 * hash(i, 23) ** 2) * u, (9 + 16 * hash(i, 24)) * u, 1.5 * u, ice, 0.55 * wave(s * 3 + i * 2.1));
    }
    for (let i = 0; i < snowCount; i++) {
      const par = 0.35 + 0.9 * hash(i, 31);
      const x = w * hash(i, 32) + Math.sin(s * 0.7 + i) * 6 * u;
      const y = wrap(h * 1.2 * hash(i, 33) - camY * par - s * 7 * u * par, h * 1.2) - h * 0.1;
      const a = (0.25 + 0.6 * wave(s * 2 + i * 1.3)) * par;
      q.glow(x, y, (1.1 + 2.1 * par) * u, i % 5 ? mint : ice, a * 0.6);
    }
  });
  const run = span(s, 0.5, 2.35);
  if (run > 0 && run < 1) {
    const course = (along: number): Pt => [w + 40 * u - (w + 80 * u) * along, h * (0.74 - 0.22 * along) + Math.sin(along * 6.5 + 1) * h * 0.07];
    for (let i = 0; i < fishCount; i++) {
      const along = run * 1.55 - hash(i, 41) * 0.55;
      if (along <= 0 || along >= 1) continue;
      const [x, y] = course(along);
      const [bx, by] = course(along - 0.01);
      const spread = (hash(i, 42) - 0.5) * 84 * u * (0.65 + 0.35 * Math.sin(along * 5 + i));
      fish(q, x + (hash(i, 44) - 0.5) * 30 * u, y + spread, (10 + 8 * hash(i, 43)) * u, Math.atan2(y - by, x - bx) + PI, s * 12 + i * 2.4, Math.max(Math.sin(s * 5 + i * 0.9 + along * 9), 0) ** 4 * 0.85);
    }
  }
  const glide = span(s, mantaFrom, mantaTo);
  const [pathA, pathB, pathC, pathD]: Pt[] = [[w * 1.34, h * 1.02], [w * 0.92, h * 0.62], [w * 0.36, h * 0.66], [-w * 0.42, h * 0.1]];
  const path = (v: number): Pt => {
    const o = 1 - v;
    const [a, b, c, d] = [o * o * o, 3 * o * o * v, 3 * o * v * v, v * v * v];
    return [a * pathA[0] + b * pathB[0] + c * pathC[0] + d * pathD[0], a * pathA[1] + b * pathB[1] + c * pathC[1] + d * pathD[1]];
  };
  const size = (Math.min(w, h * 1.1) / 110) * 0.7;
  q.add(() => {
    for (let j = 0; j < wakeCount; j++) {
      const v = (j + hash(j, 51)) / wakeCount;
      const age = (s - mantaFrom - v * (mantaTo - mantaFrom) - 0.1) / (0.8 + 0.8 * hash(j, 52));
      if (age <= 0 || age >= 1) continue;
      const [x0, y0] = path(v);
      const [x1, y1] = path(v + 0.01);
      const len = Math.hypot(x1 - x0, y1 - y0) || 1;
      const side = (hash(j, 53) - 0.5) * 100 * size;
      const x = x0 - ((y1 - y0) / len) * side + Math.sin(age * 5 + j) * 7 * u;
      const y = y0 + ((x1 - x0) / len) * side + Math.cos(age * 4 + j * 1.7) * 7 * u - 10 * u * age;
      const a = Math.min(age * 7, 1) * (1 - age) ** 1.3 * (0.55 + 0.45 * Math.sin(s * 13 + j));
      q.glow(x, y, (3 + 5 * hash(j, 54)) * u, j % 4 ? mint : j % 8 ? ice : violet, a * 0.85);
      q.glow(x, y, 1.4 * u, 0xffffff, a);
    }
  });
  if (glide > 0 && glide < 1) {
    const [x, y] = path(glide);
    const [bx, by] = path(glide - 0.01);
    q.placed(x, y, size * (0.88 + 0.2 * Math.sin(glide * PI)), Math.atan2(y - by, x - bx), (z) => manta(z, s));
  }
  for (let i = 0; i < plungeCount; i++) {
    const y0 = h * (0.08 + 0.98 * hash(i, 61));
    const age = (s - 0.04 - diveEnd * 0.86 * (1 - y0 / h)) / (0.9 + 0.9 * hash(i, 62));
    if (age <= 0 || age >= 1) continue;
    bubble(q, w * hash(i, 63) + Math.sin(age * 9 + i) * 5 * u, y0 + 14 * u - (50 + 100 * hash(i, 64)) * u * age, (0.9 + 3.8 * hash(i, 65) ** 2) * u, Math.sin(age * PI) ** 0.6);
  }
  for (let i = 0; i < rushCount; i++) {
    const age = (s - 2.15 - 0.85 * hash(i, 66)) / (0.5 + 0.4 * hash(i, 67));
    if (age <= 0 || age >= 1) continue;
    bubble(q, w * hash(i, 68) + Math.sin(age * 8 + i) * 6 * u, h * (1.05 - 1.25 * age * (0.6 + 0.4 * hash(i, 69))), (1 + 4.4 * hash(i, 70) ** 2) * u, Math.sin(age * PI) ** 0.5);
  }
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const margin = 30 * u;
  const [dive, rise] = [span(s, 0, diveEnd), span(s, riseFrom, riseTo)];
  const level = h + margin - (h + margin * 2) * (smooth(dive) - smooth(rise));
  if (level < h + margin - 0.5) {
    const rough = 1 + 1.7 * (Math.sin(PI * dive) + Math.sin(PI * rise));
    const surface: Pt[] = [];
    for (let x = -8 * u; x <= w + 15 * u; x += 7 * u) {
      const a = x / u;
      surface.push([x, level + rough * u * (4 * Math.sin(a * 0.045 + s * 5.2) + 2.6 * Math.sin(a * 0.094 - s * 7.1 + 1) + 1.8 * Math.sin(a * 0.021 + s * 3.3))]);
    }
    const [ray, sea] = [rayArt(p), seaArt(p)];
    p.clip((shape) => shape.points([...surface, [w + 15 * u, h + 8 * u], [-8 * u, h + 8 * u]]), (q) => underwater(q, s, u, surface, ray, sea));
    if (level > -margin + 1) {
      p.add((q) => {
        q.line(surface, 18 * u, solid(0x21ddff, 0.14));
        q.line(surface, 7 * u, solid(mint, 0.32));
        q.line(surface, 2 * u, solid(0xffffff, 0.92));
        for (let i = 2; i < surface.length; i += 4) q.glow(surface[i][0], surface[i][1], 6 * u, ice, 0.7 * wave(s * 9 + i * 1.9));
      });
    }
  }
  edgeFlash(p, r, span(s, 3.05, entranceTime), mint, 1);
  edgeFlash(p, r, span(s, 3.2, entranceTime), violet, 0.5);
}
