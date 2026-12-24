import { Pen, circlePoints, clamp, hash, linear, mix, polar, solid, wave, PI, TAU, type Paint, type Pt } from '../pen';
import { cardEdge, each, edgeSweep, plate, spun, starfield, twinkles } from '../kit';

const pink = 0xff2bd6;
const cyan = 0x22e5ff;

function flicker(t: number, salt: number): number {
  const beat = Math.floor(t * 14);
  return hash(beat, salt) < 0.05 ? 0.5 : 0.9 + 0.1 * Math.sin(t * 9 + salt);
}

function arcPoints(cx: number, cy: number, r: number, from: number, to: number): Pt[] {
  const n = clamp(Math.ceil(Math.abs(to - from) * r * 0.4), 6, 40);
  return Array.from({ length: n + 1 }, (_, i) => polar(cx, cy, from + ((to - from) * i) / n, r));
}

function glass(width: number, color: number, alpha: number): [number, Paint][] {
  const hot = mix(color, 0xffffff, 0.75);
  return [[width * 5, solid(color, alpha * 0.08)], [width * 2.6, solid(color, alpha * 0.2)], [width, solid(color, alpha)], [width * 0.4, solid(hot, alpha)]];
}

function grid(p: Pen, x0: number, x1: number, top: number, bottom: number, vx: number, lines: number, alpha: number): void {
  p.add((q) => {
    for (let i = 0; i <= lines; i++) {
      const u = i / lines;
      const end = vx + (u - 0.5) * (x1 - x0) * 3.2;
      const near = vx + (u - 0.5) * (x1 - x0) * 0.16;
      q.line([[near, top], [end, bottom]], 1, linear(180, [[0, pink, alpha * 0.2], [1, pink, alpha]]));
    }
  });
}

function rungs(p: Pen, x0: number, x1: number, top: number, bottom: number, t: number, count: number, alpha: number, width: number): void {
  const rows: [number, number, number][] = [];
  for (let k = 0; k < count; k++) {
    const f = ((k + t * 0.45) % count) / count;
    rows.push([top + (bottom - top) * f * f, width * (0.5 + f), alpha * (0.25 + 0.75 * f)]);
  }
  p.add((q) => q.bars(x0, x1 - x0, rows, linear(90, [[0, pink, 0], [0.35, pink, 1], [1, 0xff8be9, 1]])));
}

function sun(p: Pen, x: number, y: number, r: number): void {
  p.add((q) => {
    q.blob(x, y, r * 3, r * 2.4, 0xc026d3, 0.55);
    q.blob(x, y, r * 1.7, r * 1.7, 0xfb7185, 0.45);
  });
  p.clip((s) => s.circle(x, y, r), (q) => {
    q.rect(x - r, y - r, r * 2, r * 2, 0, linear(180, [[0, 0xfff27a, 1], [0.5, 0xff7a9c, 1], [1, 0xd026d6, 1]]));
    for (let k = 0; k < 5; k++) {
      const band = r * (0.06 + k * 0.035);
      q.rect(x - r, y + r * (0.08 + k * 0.2), r * 2, band, 0, solid(0x1a0838, 0.92));
    }
  });
  p.add((q) => q.ring(x, y, r * 1.04, r * 0.08, 0xffd6f5, 0.5));
}

export function nameplate(p: Pen, r: number, t: number): void {
  const horizon = 0.62;
  const at = plate(p, 'neon-placa', [[0, 0x12062b, 0.3], [0.5, 0x1d0a45, 0.9], [1, 0x2a0d5c, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h * horizon, 0, linear(180, [[0, 0x12062b, 1], [0.6, 0x3d0c70, 1], [1, 0xb41fc4, 1]]));
    starfield(q, 18, X(5), 0, h * 5, h * 0.4, 9, 0.9, [0xffffff, 0xfbcfe8, 0xa5f3fc]);
    sun(q, X(1.35), h * (horizon - 0.1), h * 0.4);
    const peaks: Pt[] = [[X(4.9), horizon], [X(4.3), 0.36], [X(3.9), 0.5], [X(3.4), 0.28], [X(2.8), horizon], [X(2.4), horizon]].map(([x, v]) => [x, h * v]);
    const right: Pt[] = [[X(0.75), horizon], [X(0.4), 0.4], [X(0.1), 0.52], [X(-0.2), 0.3]].map(([x, v]) => [x, h * v]);
    for (const peak of [peaks, right]) {
      q.poly([...peak, [peak[peak.length - 1][0], h * horizon], [peak[0][0], h * horizon]], linear(180, [[0, 0x2a0d5c, 1], [1, 0x12062b, 1]]));
      q.neon([peak], Math.max(h * 0.022, 0.8), cyan, 0.95);
    }
    q.rect(0, h * horizon, w, h * (1 - horizon), 0, linear(180, [[0, 0x2f0b5e, 1], [1, 0x0b0420, 1]]));
    grid(q, X(5), w, h * horizon, h, X(1.35), 26, 0.75);
    q.add(() => {
      q.rect(0, h * horizon - 1, w, 2, 0, solid(0xffb3f1, 0.95));
      q.blob(X(1.35), h * horizon, h * 3.4, h * 0.14, pink, 0.8);
    });
  }, [5, 2.7]);
  const { w, h, X } = at;
  rungs(p, X(5), w, h * horizon, h, t, 6, 0.85, Math.max(h * 0.02, 0.8));
  p.add((q) => q.blob(X(1.35), h * (horizon - 0.1), h * (1 + 0.1 * wave(t * 1.3)), h * 0.9, 0xff7a9c, 0.14 + 0.1 * wave(t * 1.3)));
  twinkles(p, 2, (i, n) => [X(0.3 + hash(i * 5 + n, 7) * 4), h * (0.08 + hash(i * 5 + n, 8) * 0.26)], h * 0.16, 20, t, 0xa5f3fc, 0.5);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.7);
  const small = s < 40;
  const tube = Math.max(w * 0.55, 1);
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x7c3aed, 0.5);
      q.blob(c, c, c * 1.5, c * 1.5, pink, 0.16 + 0.06 * wave(t * 2));
    });
    const spin = t * 0.5;
    const arcs = [0, 1, 2].map((i) => arcPoints(c, c, c + w * 2.5, spin + (i * TAU) / 3, spin + (i * TAU) / 3 + 1.5));
    p.tubes(arcs, glass(tube * 0.8, cyan, flicker(t, 3)));
    if (!small) p.tubes([arcPoints(c, c, c + w * 3.7, -spin * 0.7, -spin * 0.7 + 0.8), arcPoints(c, c, c + w * 3.7, -spin * 0.7 + PI, -spin * 0.7 + PI + 0.8)], glass(tube * 0.55, 0xfde047, 0.85));
    const reach = c + w * 0.7 + tube * 2.5 + 1;
    const lit = flicker(t, 7);
    glass(tube, pink, 1).forEach(([width, bg], i) => p.still(`neon-anel|${i}`, c - reach, c - reach, reach * 2, reach * 2, (q) => q.line(circlePoints(c, c, c + w * 0.7, 56), width, bg), lit));
    return;
  }
  for (let k = 0; k < (small ? 1 : 2); k++) {
    const head = t * 1.6 + k * PI;
    p.add((q) => {
      if (s < 80) spun(q, 'neon-rastro', c, c, c + w * 0.7 + tube * 1.5 + 1, head, (z, m) => z.add(() => z.trail(m, m, c + w * 0.7, 0, 1.3, tube * 1.5, 0xffffff, 0.8)));
      else q.trail(c, c, c + w * 0.7, head, 1.3, tube * 1.5, 0xffffff, 0.8);
      const [x, y] = polar(c, c, head, c + w * 0.7);
      q.glow(x, y, w * 2.2, 0xffd6f5, 0.9);
    });
  }
  each(small ? 2 : 5, 30, t, 0.3, (life, i, seed) => {
    const a = hash(seed, 1) * TAU;
    const [x, y] = polar(c, c, a, c + w * (3.2 + life * 2.4));
    const k = Math.sin(life * PI);
    const size = s * 0.03;
    p.add((q) => q.glow(x, y, size * 2.6, i % 2 === 0 ? cyan : pink, k * 0.8));
    p.rect(x - size / 2, y - size / 2, size, size, 0, solid(0xffffff, k));
  });
  twinkles(p, small ? 1 : 2, (i, n) => polar(c, c, hash(i * 3 + n, 5) * TAU, c * (1.36 + hash(n + i, 6) * 0.36)), s * (small ? 0.18 : 0.12), 40, t, 0xa5f6ff, 0.5);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const top = h * 0.7;
  const back = p.sprite('neon-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.5, top, w * 0.9, h * 0.1, pink, 0.4);
      q.blob(w * 0.85, h * 0.3, w * 0.4, h * 0.2, 0x7c3aed, 0.3);
    });
    q.rect(0, top, w, h - top, 0, linear(180, [[0, 0x2f0b5e, 0.6], [1, 0x0b0420, 0.75]]));
    grid(q, -w * 0.2, w * 1.2, top, h, w * 0.5, 22, 0.4);
    q.add(() => q.rect(0, top - 0.75, w, 1.5, 0, linear(90, [[0, cyan, 0.2], [0.5, 0xffb3f1, 0.85], [1, cyan, 0.2]])));
  }, 0.75);
  p.stamp(back, 0, 0);
  rungs(p, 0, w, top, h, t, 7, 0.42, 1);
  each(12, 50, t, 0.07, (life, i, seed) => {
    const x = w * hash(seed, 1);
    const y = top - life * h * 0.5 * (0.4 + hash(seed, 2) * 0.6);
    const k = Math.sin(life * PI);
    p.add((q) => q.glow(x, y, 2.5 + hash(seed, 3) * 2.5, i % 2 === 0 ? cyan : pink, k * 0.55));
  });
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(135, [[0, 0xff7ae6, 1], [0.5, pink, 0.9], [1, 0xff7ae6, 1]]);
  const u = cardEdge(p, 'neon-moldura', radius, tone, pink, (q, k) => {
    const inset = 5 * k;
    q.add(() => {
      q.layer({ shadow: [cyan, 1, 5] }, () => {
        const corner = 26 * k;
        const marks: Pt[][] = [
          [[inset, inset + corner], [inset, inset + 6 * k], [inset + 6 * k, inset], [inset + corner, inset]],
          [[w - inset, h - inset - corner], [w - inset, h - inset - 6 * k], [w - inset - 6 * k, h - inset], [w - inset - corner, h - inset]],
        ];
        for (const mark of marks) q.line(mark, 1.3 * k, solid(0xa5f6ff, 0.95));
      });
    });
  });
  const art = p.sprite('neon-moldura', w, h, () => undefined);
  p.add((q) => q.stamp(art, 0, 0, 0.35 * flicker(t, 11)));
  edgeSweep(p, t, 0.09, 0xa5f6ff, u);
  edgeSweep(p, t + 5.5, 0.09, 0xffd6f5, u);
}

export { entrance, entranceTime } from './neon_entrada';
