import { Pen, PI, TAU, clamp, hash, linear, mix, solid, type Pt, type Sprite } from '../pen';
import { cardUnit, span, starfield } from '../kit';

export const entranceTime = 3.6;

const pink = 0xff2bd6;
const cyan = 0x22e5ff;
const lemon = 0xfde047;
const far = 12;
const gap = 1.3;
const gateCount = 9;
const laneCount = 17;
const streakCount = 80;
const rideFrom = 0.25;
const horizon = 0.5;
const leapAt = 2.62;

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function wrap(x: number, size: number): number {
  return ((x % size) + size) % size;
}

function travelAt(s: number): number {
  const tau = Math.max(s - rideFrom, 0);
  return 1.3 * tau + 0.75 * tau ** 3;
}

function center(z: number, s: number, w: number, h: number): Pt {
  const away = (1 - 1 / z) ** 2 * (1 - smooth(span(s, 1.85, 2.55)));
  return [w / 2 + w * 0.42 * Math.sin(s * 1.9 + 0.5) * away, h * horizon + h * 0.045 * Math.sin(s * 1.3 + 2) * away];
}

function skyArt(p: Pen, u: number): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  const hz = h * horizon;
  return p.sheet('neon-abre-ceu', w, h, (q) => {
    q.rect(0, 0, w, hz, 0, linear(180, [[0, 0x0b0420, 1], [0.55, 0x3d0c70, 1], [1, 0xb41fc4, 1]]));
    starfield(q, 46, 0, 0, w, hz * 0.8, 9, 0.9, [0xffffff, 0xfbcfe8, 0xa5f3fc]);
    q.rect(0, hz, w, h - hz, 0, linear(180, [[0, 0x2f0b5e, 1], [1, 0x0b0420, 1]]));
    const ranges: [number, number][][] = [
      [[-0.05, 0], [0.04, 0.13], [0.1, 0.07], [0.19, 0.19], [0.27, 0.06], [0.33, 0.1], [0.4, 0]],
      [[0.6, 0], [0.68, 0.09], [0.74, 0.05], [0.83, 0.17], [0.9, 0.08], [0.97, 0.14], [1.05, 0]],
    ];
    for (const range of ranges) {
      const peak = range.map(([fx, up]): Pt => [w * fx, hz - h * up]);
      q.poly(peak, linear(180, [[0, 0x2a0d5c, 1], [1, 0x12062b, 1]]));
      q.add(() => q.neon([peak], Math.max(1.1 * u, 0.8), cyan, 0.9));
    }
    q.add(() => {
      q.rect(0, hz - 1, w, 2, 0, solid(0xffb3f1, 0.95));
      q.blob(w / 2, hz, w * 0.8, h * 0.05, pink, 0.8);
    });
  });
}

function linesArt(p: Pen, u: number): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('neon-abre-linhas', w, h, (q) => {
    for (let y = 0; y < h; y += 3 * u) q.rect(0, y, w, u, 0, solid(0x05010f, 0.2));
  });
}

function sun(q: Pen, x: number, y: number, r: number, s: number) {
  q.add(() => {
    q.blob(x, y, r * 3, r * 2.4, 0xc026d3, 0.55);
    q.blob(x, y, r * 1.7, r * 1.7, 0xfb7185, 0.45);
  });
  q.clip((shape) => shape.circle(x, y, r), (z) => {
    z.rect(x - r, y - r, r * 2, r * 2, 0, linear(180, [[0, 0xfff27a, 1], [0.5, 0xff7a9c, 1], [1, 0xd026d6, 1]]));
    for (let k = 0; k < 6; k++) {
      const f = ((k + s * 0.8) % 6) / 6;
      z.rect(x - r, y - r * 0.05 + r * 1.1 * f, r * 2, r * (0.02 + 0.13 * f), 0, solid(0x1a0838, 0.92));
    }
  });
  q.add(() => q.ring(x, y, r * 1.04, r * 0.08, 0xffd6f5, 0.5));
}

function gate(q: Pen, z: number, s: number, r: number, u: number, color: number, alpha: number) {
  const [w, h] = [q.w, q.h];
  const k = 1 / z;
  const [cx, cy] = center(z, s, w, h);
  const [x, y] = [cx - (w * k) / 2, cy - (h * k) / 2];
  if (k > 0.16) {
    q.frame(x - 5 * k * u, y - 5 * k * u, w * k + 10 * k * u, h * k + 10 * k * u, (r + 5 * u) * k, 13 * k * u, color, alpha * 0.14);
    q.frame(x - 2 * k * u, y - 2 * k * u, w * k + 4 * k * u, h * k + 4 * k * u, (r + 2 * u) * k, 6.5 * k * u, color, alpha * 0.3);
  }
  q.frame(x, y, w * k, h * k, r * k, Math.max(2.6 * k * u, 0.7), color, alpha);
  q.frame(x + 0.8 * k * u, y + 0.8 * k * u, w * k - 1.6 * k * u, h * k - 1.6 * k * u, r * k, Math.max(1 * k * u, 0.4), mix(color, 0xffffff, 0.75), alpha);
}

function road(q: Pen, s: number, u: number, travel: number) {
  const [w, h] = [q.w, q.h];
  for (let j = 0; j < laneCount; j++) {
    const side = (j / (laneCount - 1) - 0.5) * w * 3.4;
    const points: Pt[] = [];
    for (let m = 0; m <= 12; m++) {
      const z = far ** (m / 12);
      const [cx, cy] = center(z, s, w, h);
      points.push([cx + side / z, cy + h / 2 / z]);
    }
    q.line(points, 1 * u, linear(180, [[0, pink, 0.06], [1, 0xff8be9, 0.6]]));
  }
  for (let n = 0; n < gateCount * 2; n++) {
    const z = 1 + wrap((n * gap) / 2 - travel, gateCount * gap);
    const y = center(z, s, w, h)[1] + h / 2 / z;
    const fog = clamp((far - z) / (far - 1), 0, 1) ** 2.4;
    q.rect(0, y - (1.1 * u) / z, w, (2.2 * u) / z + 0.4, 0, solid(0xff8be9, 0.75 * fog));
    q.rect(0, y - (4.5 * u) / z, w, (9 * u) / z, 0, solid(pink, 0.2 * fog));
  }
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const hz = h * horizon;
  const [sky, lines] = [skyArt(p, u), linesArt(p, u)];
  const cover = smooth(span(s, 0, 0.3));
  const scene = cover * (1 - smooth(span(s, leapAt + 0.02, leapAt + 0.24)));
  const travel = travelAt(s);
  const speed = (travelAt(s + 0.01) - travelAt(s - 0.01)) / 0.02;
  const leap = span(s, leapAt - 0.3, leapAt + 0.55);
  if (scene > 0.004) {
    p.stamp(sky, 0, 0, scene);
    const grow = 0.18 + 0.05 * span(s, rideFrom, leapAt) + 0.12 * span(s, leapAt - 0.3, leapAt + 0.25) ** 2;
    p.layer({ alpha: scene }, (q) => q.clip((shape) => shape.rect(0, 0, w, hz), (z) => sun(z, w / 2, hz - Math.min(w, h) * grow * 0.3, Math.min(w, h) * grow, s)));
    p.add((q) => {
      q.glowBox(w / 2, hz + 14 * u, w * 0.3, h * 0.22, 0xff7a9c, 0.3);
      road(q, s, u, travel);
      const order: [number, number][] = [];
      for (let n = 0; n < gateCount; n++) order.push([1 + wrap(n * gap - travel, gateCount * gap), n]);
      order.sort((a, b) => b[0] - a[0]);
      for (const [z, n] of order) {
        const color = n % 6 === 3 ? lemon : n % 2 ? cyan : pink;
        const fog = clamp((far - z) / (far - 1), 0, 1) ** 1.7;
        const flick = hash(Math.floor(s * 22), n) < 0.06 ? 0.45 : 1;
        if (speed > 4) {
          gate(q, z + speed * 0.024, s, r, u, color, fog * 0.16);
          gate(q, z + speed * 0.012, s, r, u, color, fog * 0.3);
        }
        gate(q, z, s, r, u, color, fog * flick);
      }
      for (let i = 0; i < streakCount; i++) {
        const z = 1 + wrap(i * 0.37 + hash(i, 3) - travel, far - 1);
        const turn = hash(i, 1) * TAU;
        const reach = (0.5 + 0.8 * hash(i, 2)) * Math.max(w, h) * 0.6;
        const at = (depth: number): Pt => {
          const [cx, cy] = center(depth, s, w, h);
          return [cx + (Math.cos(turn) * reach) / depth, cy + (Math.sin(turn) * reach * 0.8) / depth];
        };
        const fog = clamp((far - z) / (far - 1), 0, 1) ** 1.5;
        const [x, y] = at(z);
        q.line([at(z + 0.06 + speed * 0.03), [x, y]], Math.max((1.5 * u) / z, 0.5), solid(i % 3 ? (i % 2 ? cyan : pink) : 0xffffff, 0.75 * fog));
        q.glow(x, y, (3 * u) / z + 0.6, i % 2 ? cyan : pink, 0.6 * fog);
      }
    }, scene);
    p.stamp(lines, 0, 0, scene * 0.8);
  }
  if (leap > 0 && leap < 1) {
    p.add((q) => {
      const size = Math.max(w, h) * (0.12 + 2.1 * leap ** 1.3);
      const a = Math.sin(PI * leap ** 0.8) ** 2;
      q.blob(w / 2, hz, size * 1.5, size * 1.5, 0xff5fe0, a * 0.8);
      q.blob(w / 2, hz, size, size, 0xffffff, a);
      q.blob(w / 2, hz, size * 0.6, size * 0.6, 0xffffff, a);
      q.glowBox(w / 2, hz, w * (0.3 + 1.4 * leap), 4 * u * (1 - leap), 0xa5f6ff, a);
    });
  }
  const on = span(s, 0, 0.42);
  const off = span(s, leapAt + 0.05, entranceTime);
  const lit = on < 1 ? (hash(Math.floor(s * 34), 81) > 0.42 ? on : 0.12 * on) * (1 - span(s, 0.36, 0.6)) : 0;
  const tube = lit + (off > 0 ? Math.min(off * 12, 1) * (1 - off) ** 1.2 * (hash(Math.floor(s * 26), 83) < 0.14 ? 0.5 : 1) : 0);
  if (tube > 0.004) {
    p.add((q) => {
      q.frame(0, 0, w, h, r, 12, pink, tube * 0.2);
      q.frame(0, 0, w, h, r, 4.5, pink, tube * 0.5);
      q.frame(0, 0, w, h, r, 1.6, 0xffd6f7, tube);
      q.frame(5, 5, w - 10, h - 10, Math.max(r - 5, 0), 5, cyan, tube * 0.3);
      q.frame(5, 5, w - 10, h - 10, Math.max(r - 5, 0), 1.2, 0xd5faff, tube * 0.9);
    });
  }
}
