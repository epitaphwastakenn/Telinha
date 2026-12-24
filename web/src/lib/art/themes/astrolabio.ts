import { Pen, clamp, hash, linear, polar, solid, wave, PI, TAU, type Pt, type Sprite } from '../pen';
import { cardEdge, edgeSweep, glowRing, plate, shade, starfield, twinkles } from '../kit';

const gold = 0xfcd34d;
const pale = 0xfff7d6;
const cyan = 0x67e8f9;
const lilac = 0xc4b5fd;
const iris = [0xfde68a, 0x67e8f9, 0xc4b5fd, 0xf0abfc, 0xfde68a, 0x5eead4];

function dial(p: Pen, key: string, r: number, ticks: number): Sprite | undefined {
  const span = r * 2.2;
  return p.sprite(key, span, span, (q) => {
    const m = span / 2;
    const thin = clamp(r * 0.012, 0.5, 1.1);
    q.add(() => q.ring(m, m, r * 0.93, r * 0.16, gold, 0.08));
    q.ring(m, m, r, thin, pale, 0.7);
    q.ring(m, m, r * 0.86, thin, gold, 0.45);
    for (let i = 0; i < ticks; i++) {
      const a = (i / ticks) * TAU;
      const major = i % 5 === 0;
      q.line([polar(m, m, a, r * (major ? 0.87 : 0.93)), polar(m, m, a, r * 0.995)], thin * (major ? 1.5 : 1), solid(major ? pale : gold, major ? 0.9 : 0.55));
    }
  });
}

function hoop(p: Pen, cx: number, cy: number, rx: number, ry: number, tilt: number, from: number, to: number, width: number, color: number, alpha: number): void {
  p.strokes(Pen.ellipsePoints(cx, cy, rx, ry, tilt, from, to, 28), [[width * 3.2, solid(color, alpha * 0.22), 'lighter'], [width, linear(120, [[0, pale, alpha], [0.5, color, alpha], [1, pale, alpha * 0.8]])]]);
}

function fixedHoop(p: Pen, key: string, cx: number, cy: number, rx: number, ry: number, tilt: number, from: number, to: number, width: number, color: number, alpha: number): void {
  const m = Math.max(rx, ry) + width * 2 + 1;
  const points = () => Pen.ellipsePoints(cx, cy, rx, ry, tilt, from, to, 28);
  p.add((q) => q.still(`${key}|luz`, cx - m, cy - m, m * 2, m * 2, (z) => z.line(points(), width * 3.2, solid(color, alpha * 0.22))));
  p.still(key, cx - m, cy - m, m * 2, m * 2, (q) => q.line(points(), width, linear(120, [[0, pale, alpha], [0.5, color, alpha], [1, pale, alpha * 0.8]])));
}

function bead(p: Pen, at: Pt, r: number, color: number): void {
  p.add((q) => q.glow(at[0], at[1], r * 3, color, 0.8));
  p.ball(at[0], at[1], r, [[0, 0xffffff, 1], [0.5, color, 1], [1, color, 1]]);
}

function sphere(p: Pen, x: number, y: number, r: number, t: number): void {
  p.add((q) => {
    q.glow(x, y, r * 1.6, 0x6366f1, 0.4);
    q.glow(x, y, r * 0.7, gold, 0.5 + 0.2 * wave(t * 1.2));
  });
  const width = Math.max(r * 0.05, 0.6);
  const hoops: [number, number, number, number][] = [[0.45, 0.5, 0.35, cyan], [-0.5, -0.37, 0.6, lilac], [1.3, 0.28, 0.2, gold]];
  for (const [tilt, speed, squash, color] of hoops) hoop(p, x, y, r, r * Math.abs(Math.cos(t * speed + tilt)) * 0.9 + r * squash * 0.12, tilt + t * speed * 0.2, 0, TAU, width, color, 0.9);
  fixedHoop(p, 'astrolabio-aro', x, y, r * 1.12, r * 1.12, 0, 0, TAU, width * 0.8, gold, 0.7);
  p.glint(x, y, r * 0.5, pale, 1, t * 0.2);
  bead(p, Pen.ellipsePoint(x, y, r * 1.12, r * 1.12, 0, t * 0.6), r * 0.07, cyan);
}

function chart(p: Pen, x: number, y: number, w: number, h: number, salt: number, alpha: number): void {
  const stars: Pt[] = [];
  for (let i = 0; i < 6; i++) stars.push([x + w * ((i + hash(i, salt) * 0.7) / 6), y + h * hash(i, salt + 1)]);
  p.line(stars, Math.max(h * 0.012, 0.5), solid(cyan, alpha * 0.4));
  for (const [sx, sy] of stars) {
    p.add((q) => q.glow(sx, sy, h * 0.1, cyan, alpha * 0.7));
    p.circle(sx, sy, Math.max(h * 0.025, 0.6), solid(0xffffff, alpha));
  }
}

export function nameplate(p: Pen, r: number, t: number): void {
  const roomy = p.w / p.h >= 6.4;
  const at = plate(p, 'astrolabio-placa', [[0, 0x0c1030, 0.3], [0.5, 0x13193b, 0.9], [1, 0x1f1a4a, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(100, [[0, 0x0c1030, 1], [0.55, 0x1b2060, 1], [1, 0x3b2a78, 1]]));
    q.add(() => {
      q.blob(X(1.1), h * 0.5, h * 1.7, h * 1.1, 0x6366f1, 0.35);
      q.blob(X(3.4), h * 0.2, h * 1.8, h * 0.6, 0x22d3ee, 0.16);
      q.blob(X(0.3), h * 0.9, h * 1.2, h * 0.6, 0xf0abfc, 0.2);
    });
    starfield(q, 40, X(5.2), 0, h * 5.2, h, 5, 0.8, [0xffffff, 0xfde68a, 0xa5f3fc]);
    chart(q, X(4.6), h * 0.2, h * 2.3, h * 0.55, 11, 0.9);
    q.stampAt(dial(q, 'astrolabio-placa-mostrador', h * 1.25, 60), X(1.1), h * 0.5, 1, 0, 0.5);
  });
  const { w, h, X } = at;
  const fade = shade(at);
  sphere(p, X(roomy ? 1.1 : 0.95), h * 0.5, h * (roomy ? 0.36 : 0.32), t);
  twinkles(p, 3, (i, n) => [X(2 + hash(i * 5 + n, 7) * 2.4), h * (0.14 + hash(i * 5 + n, 8) * 0.7)], h * 0.16, 30, t, pale, 0.5);
  for (let i = 0; i < 4; i++) {
    const sx = X(2.2 + hash(i, 11) * 2.4);
    p.circle(sx, h * (0.12 + hash(i, 12) * 0.76), Math.max(h * 0.014, 0.4), solid(0xffffff, wave(t * (1 + hash(i, 13) * 2) + i * 2) * 0.8 * fade(sx)));
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.7);
  const small = s < 40;
  const width = Math.max(s * 0.014, 0.7);
  const orbits: [number, number, number][] = [[0.42, 0.55, cyan], [-0.5, -0.4, lilac]];
  const [rx, ry] = [c * 1.46, c * 0.46];
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x4338ca, 0.45);
      q.blob(c, c, c * 1.4, c * 1.4, cyan, 0.08 + 0.05 * wave(t));
    });
    p.stampAt(dial(p, 'astrolabio-mostrador', c + w * 3.3, small ? 30 : 60), c, c, 1, t * 0.06, 0.9);
    for (const [tilt, , color] of orbits) fixedHoop(p, `astrolabio-tras|${tilt}`, c, c, rx, ry, tilt, PI, TAU, width, color, 0.55);
    glowRing(p, c, c, c + w * 0.5, w, iris, t * 0.05, 0.9);
    return;
  }
  for (const [tilt, speed, color] of orbits) {
    fixedHoop(p, `astrolabio-frente|${tilt}`, c, c, rx, ry, tilt, 0, PI, width, color, 0.9);
    const a = (((t * speed) % TAU) + TAU) % TAU;
    if (a < PI) bead(p, Pen.ellipsePoint(c, c, rx, ry, tilt, a), s * (small ? 0.06 : 0.045), color);
  }
  const [gx, gy] = polar(c, c, -PI / 2, c + w * 3.3);
  p.glint(gx, gy, s * (small ? 0.2 : 0.15) * (0.8 + 0.2 * wave(t * 1.5)), pale, 1, 0);
  twinkles(p, small ? 1 : 2, (i, n) => polar(c, c, hash(i * 3 + n, 5) * TAU, c * (1.35 + hash(n + i, 6) * 0.4)), s * (small ? 0.16 : 0.1), 40, t, pale, 0.5);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('astrolabio-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.88, h * 0.3, w * 0.5, h * 0.22, 0x6366f1, 0.22);
      q.blob(w * 0.1, h * 0.98, w * 0.6, h * 0.2, 0x22d3ee, 0.14);
    });
    starfield(q, 46, 0, h * 0.24, w, h * 0.76, 7, 0.6, [0xffffff, 0xfde68a, 0xa5f3fc]);
    chart(q, w * 0.08, h * 0.42, w * 0.5, h * 0.14, 17, 0.5);
  });
  p.stamp(back, 0, 0);
  const size = Math.min(w, h) * 0.62;
  p.stampAt(dial(p, 'astrolabio-fundo-mostrador', size, 120), w, h, 1, t * 0.03, 0.32);
  p.stampAt(dial(p, 'astrolabio-fundo-menor', size * 0.62, 60), w, h, 1, -t * 0.05, 0.28);
  twinkles(p, 3, (i, n) => [w * (0.08 + hash(i * 3 + n, 37) * 0.84), h * (0.3 + hash(i * 3 + n, 38) * 0.64)], clamp(w * 0.03, 5, 12), 36, t, pale, 0.35);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(150, [[0, pale, 0.95], [0.35, gold, 0.6], [0.65, cyan, 0.5], [1, lilac, 0.9]]);
  const u = cardEdge(p, 'astrolabio-moldura', radius, tone, 0x6366f1, (q, k) => {
    for (const y of [4 * k, h - 4 * k]) {
      const n = Math.floor((w * 0.5) / (6 * k));
      for (let i = 0; i <= n; i++) {
        const major = i % 5 === 0;
        const len = (major ? 6 : 3) * k * (y < h / 2 ? 1 : -1);
        q.line([[w * 0.25 + i * 6 * k, y], [w * 0.25 + i * 6 * k, y + len]], (major ? 1 : 0.7) * k, solid(major ? pale : gold, major ? 0.8 : 0.5));
      }
    }
    for (const [x, y] of [[12 * k, 12 * k], [w - 12 * k, h - 12 * k]]) {
      q.add(() => q.glow(x, y, 10 * k, gold, 0.5));
      q.star(x, y, 6 * k, 0.4, 4, PI / 4, solid(pale, 1));
    }
  });
  edgeSweep(p, t, 0.05, pale, u);
  for (const [x, y, phase] of [[12 * u, 12 * u, 0], [w - 12 * u, h - 12 * u, 2]]) p.glint(x, y, 10 * u * wave(t * 1.2 + phase) ** 3, pale, wave(t * 1.2 + phase) ** 3);
}

export { entrance, entranceTime } from './astrolabio_entrada';
