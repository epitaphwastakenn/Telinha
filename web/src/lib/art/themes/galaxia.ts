import { Pen, circlePoints, clamp, cycle, hash, linear, polar, radial, solid, wave, PI, TAU, type Paint, type Pt, type Shape } from '../pen';
import { cloud, fadeLeft, meteor, reveal, starfield, twinkles } from '../kit';

const open = 0.32;
const tilt = -0.34;
const ink = 0x1b0b40;

function ringHalf(p: Pen, cx: number, cy: number, inner: number, outer: number, near: boolean, bg: Paint): void {
  const [from, to] = near ? [0, PI] : [PI, TAU];
  const points = Pen.ellipsePoints(cx, cy, outer, outer * open, tilt, from, to, 26);
  points.push(...Pen.ellipsePoints(cx, cy, inner, inner * open, tilt, to, from, 26));
  p.poly(points, bg);
}

function rings(p: Pen, cx: number, cy: number, r: number, near: boolean): void {
  const deg = 90 + (tilt * 180) / PI;
  const edge = r * 0.1;
  ringHalf(p, cx, cy, r * 1.26 - edge, r * 2.3 + edge, near, solid(ink, 1));
  ringHalf(p, cx, cy, r * 1.74, r * 2.3, near, linear(deg, [[0, 0xfff4e6, 1], [0.45, 0xfbb6e4, 1], [1, 0xb48cf7, 1]]));
  ringHalf(p, cx, cy, r * 1.3, r * 1.6, near, linear(deg, [[0, 0xa5f3fc, 1], [0.5, 0x7c9cf8, 1], [1, 0x6d4bd8, 1]]));
  if (near) {
    const shine = Pen.ellipsePoints(cx, cy, r * 2.14, r * 2.14 * open, tilt, 0.3, PI - 0.7, 18);
    p.line(shine, r * 0.07, linear(deg, [[0, 0xffffff, 0], [0.3, 0xffffff, 0.95], [1, 0xffffff, 0]]));
  } else {
    ringHalf(p, cx, cy, r * 1.3, r * 2.3, near, solid(ink, 0.3));
  }
}

function globe(p: Pen, cx: number, cy: number, r: number, detail: boolean): void {
  p.circle(cx, cy, r * 1.1, solid(ink, 1));
  p.ball(cx, cy, r, [[0, 0xfff3fd, 1], [0.34, 0xf6b9ff, 1], [0.7, 0xa866f5, 1], [1, 0x5b27b0, 1]], 0.3, 0.26);
  const disc = (s: Shape) => s.circle(cx, cy, r);
  p.clip(disc, (q) => {
    if (detail) {
      const bands: [number, number, number, number][] = [[-0.52, 0.15, 0xffffff, 0.4], [-0.14, 0.2, 0xe04ff5, 0.42], [0.24, 0.13, 0x6d28d9, 0.45], [0.56, 0.22, 0x4c1d95, 0.42]];
      for (const [lat, width, color, alpha] of bands) {
        const [bx, by] = [cx - Math.sin(tilt) * lat * r, cy + Math.cos(tilt) * lat * r - r * 0.16];
        const wide = r * Math.sqrt(1 - lat * lat) * 1.12;
        q.outline((s) => s.ellipse(bx, by, wide, wide * open, tilt, 0, PI), r * width, solid(color, alpha));
      }
      q.fill((s) => s.ellipse(cx + r * 0.2, cy + r * 0.36, r * 0.22, r * 0.09, tilt), solid(0xfde3f3, 0.8));
    }
    q.fill(disc, radial(0.2, 0.16, 1.6, [[0, 0x12063a, 0], [0.55, 0x12063a, 0.03], [0.84, 0x12063a, 0.42], [1, 0x12063a, 0.78]]));
    q.outline((s) => s.ellipse(cx, cy, r * 0.93, r * 0.93, 0, 0.15, 1.25), r * 0.1, solid(0x67e8f9, 0.5));
  });
  p.arc(cx, cy, r * 0.88, PI * 1.08, PI * 1.46, r * 0.1, solid(0xffffff, 0.8));
  p.add((q) => q.glowBox(cx - r * 0.36, cy - r * 0.4, r * 0.44, r * 0.32, 0xffffff, 0.5));
  p.circle(cx - r * 0.46, cy - r * 0.48, Math.max(r * 0.09, 0.35), solid(0xffffff, 0.95));
}

function planet(p: Pen, x: number, y: number, r: number, rot = 0): void {
  const [sw, sh] = [r * 5.4, r * 3.7];
  const art = p.sprite('galaxia-planeta', sw, sh, (q) => {
    const [cx, cy] = [sw / 2, sh / 2];
    rings(q, cx, cy, r, false);
    globe(q, cx, cy, r, r >= 5);
    rings(q, cx, cy, r, true);
  });
  p.stampAt(art, x, y, 1, rot);
}

function moon(p: Pen, x: number, y: number, r: number): void {
  p.circle(x, y, r * 1.22, solid(ink, 1));
  p.ball(x, y, r, [[0, 0xffffff, 1], [0.5, 0xd9ceff, 1], [1, 0x6f5fb4, 1]]);
}

function spiral(p: Pen, x: number, y: number, size: number, lean: number, turn: number, alpha: number): void {
  const art = p.sprite('galaxia-espiral', size * 2, size * 2, (q) => {
    const c = size;
    q.add(() => {
      q.blob(c, c, size * 0.95, size * 0.95, 0x6d28d9, 0.3);
      for (let arm = 0; arm < 2; arm++) {
        const tint = arm === 0 ? 0x93c5fd : 0xe0b3ff;
        for (let i = 0; i < 46; i++) {
          const u = i / 45;
          const a = arm * PI + u * 4.6;
          const [bx, by] = polar(c, c, a, size * (0.1 + 0.82 * u));
          const blob = size * (0.2 - 0.13 * u);
          q.blob(bx, by, blob * 1.7, blob, tint, 0.34 * (1 - u * 0.7), a + PI / 2 + 0.35);
          if (i % 4 === 1) q.circle(bx + (hash(i, 23 + arm) - 0.5) * blob, by + (hash(i, 24 + arm) - 0.5) * blob, Math.max(size * 0.016, 0.35), solid(0xffffff, 0.9 - u * 0.4));
        }
      }
      q.blob(c, c, size * 0.44, size * 0.44, 0xfbcfe8, 0.85);
      q.blob(c, c, size * 0.2, size * 0.2, 0xffffff, 1);
    });
  });
  p.add((q) => q.placed(x, y, 1, lean, (k) => k.stampAt(art, 0, 0, 1, turn), 0.48), alpha);
}

function charm(p: Pen, x: number, y: number, r: number, rot: number, glow: number): void {
  const tips: Pt[] = [0, 1, 2, 3].map((i) => polar(x, y, rot - PI / 2 + (i * PI) / 2, r));
  const star = (s: Shape) => {
    s.moveTo(tips[0]);
    for (let i = 0; i < 4; i++) {
      const [a, b] = [tips[i], tips[(i + 1) % 4]];
      s.quadTo([x + (a[0] + b[0] - 2 * x) * 0.2, y + (a[1] + b[1] - 2 * y) * 0.2], b);
    }
    s.close();
  };
  p.add((q) => q.glow(x, y, r * 2.1, 0xc084fc, glow));
  p.outline(star, r * 0.34, solid(ink, 1));
  p.fill(star, radial(0.42, 0.36, 1.05, [[0, 0xffffff, 1], [0.45, 0xfde3f6, 1], [1, 0xb69cff, 1]]));
  p.circle(x - r * 0.1, y - r * 0.12, r * 0.1, solid(0xffffff, 0.95));
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const X = (u: number) => w - u * h;
  const [from, to] = [Math.max(1 - (4.7 * h) / w, 0.1), Math.max(1 - (2.5 * h) / w, 0.5)];
  const back = p.sprite('galaxia-placa', w, h, (q) => {
    cloud(q, X(5.6), -h * 0.2, h * 5.8, h * 1.4, [0x4c1d95, 0x6d28d9, 0x1d4ed8, 0xbe185d], 28, 41, 0.3);
    q.add(() => {
      q.blob(X(3.1), h * 0.55, h * 2.3, h * 0.85, 0x7c3aed, 0.5, -0.25);
      q.blob(X(1.3), h * 1.0, h * 1.7, h * 0.65, 0xdb2777, 0.5, 0.1);
      q.blob(X(0.5), h * 0.0, h * 1.4, h * 0.7, 0x2563eb, 0.6, 0);
      q.blob(X(2.1), h * 0.16, h * 0.9, h * 0.32, 0x22d3ee, 0.3, -0.3);
    });
    starfield(q, Math.round(24 + (w / h) * 5), X(5.6), 0, h * 5.6, h, 51);
    fadeLeft(q, from, to, 0.1);
    q.layer({ blend: 'destination-over' }, () => q.plate(r, linear(90, [[0, 0x130a33, 0.28], [0.5, 0x1b0d4c, 0.9], [1, 0x270d5e, 1]])));
  });
  p.stamp(back, 0, 0);
  const breathe = wave(t * 0.5);
  p.add((q) => {
    q.blob(X(3.1) + Math.sin(t * 0.13) * h * 0.3, h * 0.5, h * 1.5, h * 0.55, 0xc026d3, 0.1 + 0.16 * breathe, -0.25);
    q.blob(X(1.0), h * 0.3, h * 1.1, h * 0.5, 0x38bdf8, 0.08 + 0.12 * (1 - breathe));
  });
  const roomy = w / h >= 6.4;
  spiral(p, X(roomy ? 3.0 : 2.5), h * 0.52, h * (roomy ? 0.66 : 0.5), -0.3, t * 0.1, roomy ? 0.95 : 0.8);
  for (let i = 0; i < 12; i++) {
    const x = w * (from + hash(i, 1) * (0.98 - from));
    const y = h * (0.08 + hash(i, 2) * 0.84);
    const k = wave(t * (0.9 + hash(i, 3) * 2.2) + i * 1.7) ** 3 * reveal(x, w, from, to);
    const color = [0xffffff, 0xdbeafe, 0xfbcfe8][i % 3];
    p.add((q) => q.glow(x, y, h * 0.09, color, k * 0.7));
    p.circle(x, y, 0.5 + k * 0.5, solid(0xffffff, k));
  }
  const shot = t * 0.16 + 0.3;
  const k = (shot - Math.floor(shot)) / 0.2;
  if (k < 1) {
    const n = Math.floor(shot);
    meteor(p, [X(1.2 + hash(n, 9) * 1.6), h * (0.02 + hash(n, 10) * 0.2)], [-0.92, 0.39], h * 1.8, h * 1.2, Math.max(h * 0.05, 1), k, 0xc4b5fd, 0.95);
  }
  const pr = h * 0.29;
  const [px, py] = [X(0.92), h * 0.52 + Math.sin(t * 0.7) * h * 0.03];
  p.add((q) => {
    q.glow(px, py, pr * 3.2, 0x7c3aed, 0.5);
    q.glow(px, py, pr * 1.8, 0xf0abfc, 0.3 + 0.1 * wave(t * 0.8));
  });
  const m = t * 0.45;
  const [mx, my] = Pen.ellipsePoint(px, py, pr * 2.75, pr * 2.75 * 0.42, tilt, m);
  const near = Math.sin(m) > 0;
  const mr = pr * 0.19 * (0.9 + 0.12 * Math.sin(m));
  if (!near) moon(p, mx, my, mr);
  planet(p, px, py, pr, Math.sin(t * 0.25) * 0.03);
  if (near) moon(p, mx, my, mr);
  const spots: Pt[] = [[X(1.42), h * 0.24], [X(2.1), h * 0.8], [X(3.9), h * 0.3], [X(0.3), h * 0.82]];
  twinkles(p, 3, (i, n) => spots[(i + n) % spots.length], h * 0.22, 30, t, 0xe9d5ff);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.085, 2);
  const span = s * 1.9;
  const small = s < 40;
  const ringR = c + w * 0.5;
  const pr = s * (small ? 0.13 : 0.15);
  const [px, py] = polar(c, c, 0.74, c + w * 0.8);
  const bob = Math.sin(t * 0.9) * s * 0.012;
  if (!front) {
    const halo = p.sprite('galaxia-halo', span, span, (q) => {
      const m = span / 2;
      q.add(() => {
        q.blob(m, m, c * 1.8, c * 1.8, 0x4c1d95, 0.6);
        const tints = [0xa855f7, 0x38bdf8, 0xf472b6];
        for (let arm = 0; arm < 3; arm++) {
          for (let i = 0; i < 22; i++) {
            const u = i / 21;
            const a = (arm * TAU) / 3 + u * 2.3;
            const [bx, by] = polar(m, m, a, c * (1.04 + 0.72 * u));
            const size = c * (0.4 - 0.28 * u);
            q.blob(bx, by, size * 1.9, size, tints[arm], 0.44 * (1 - u * 0.7), a + PI / 2 + 0.3);
            if (i % 2 === 0) q.blob(bx, by, size * 0.9, size * 0.4, 0xffffff, 0.3 * (1 - u), a + PI / 2 + 0.3);
          }
        }
      });
      for (let i = 0; i < (small ? 8 : 18); i++) {
        const [sx, sy] = polar(m, m, hash(i, 14) * TAU, c * (1.2 + hash(i, 15) * 0.62));
        q.circle(sx, sy, Math.max(s * (0.006 + hash(i, 16) * 0.009), 0.4), solid(0xffffff, 0.5 + hash(i, 17) * 0.5));
      }
    });
    p.stampAt(halo, c, c, 1, t * 0.1);
    p.ring(c, c, c + w * 1.16, w * 1.34, ink, 1);
    p.conicRing(c, c, ringR, w, (u) => [cycle([0x22d3ee, 0x6366f1, 0xa855f7, 0xf0abfc, 0x8b5cf6, 0x3b82f6], u + t * 0.06), 1]);
    p.line(circlePoints(c, c, ringR, 56), w, linear(135, [[0, 0xffffff, 0.55], [0.42, 0xffffff, 0], [0.62, ink, 0], [1, ink, 0.55]]));
    p.arc(c, c, ringR + w * 0.16, PI * 1.1, PI * 1.44, Math.max(w * 0.22, 0.6), solid(0xffffff, 0.9));
    p.arc(c, c, ringR - w * 0.2, PI * 0.12, PI * 0.36, Math.max(w * 0.16, 0.5), solid(0xa5f3fc, 0.6));
    return;
  }
  const head = -t * 0.8;
  const orbit = c + w * 2.1;
  p.add((q) => {
    q.trail(c, c, orbit, head, -1.5, Math.max(w * 0.5, 1), 0xc4b5fd, 0.85);
    const [hx, hy] = polar(c, c, head, orbit);
    q.glow(hx, hy, w * 1.5, 0xe9d5ff, 0.9);
    q.circle(hx, hy, Math.max(w * 0.26, 0.6), solid(0xffffff, 1));
    q.glow(px, py + bob, pr * 2.6, 0x8b5cf6, 0.55);
  });
  const m = t * 0.6;
  const [mx, my] = Pen.ellipsePoint(px, py + bob, pr * 2.8, pr * 2.8 * 0.42, tilt, m);
  const near = Math.sin(m) > 0;
  const mr = pr * 0.2;
  if (!small && !near) moon(p, mx, my, mr);
  planet(p, px, py + bob, pr, Math.sin(t * 0.5) * 0.04);
  if (!small && near) moon(p, mx, my, mr);
  const spots = [3.5, 4.5, 5.6, 2.4, 1.75];
  twinkles(p, small ? 2 : 4, (i, n) => polar(c, c, spots[(i * 2 + n) % spots.length], c * (1.34 + hash(n + i * 5, 62) * 0.34)), s * (small ? 0.2 : 0.14), 60, t, 0xe9d5ff);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('galaxia-fundo', w, h, (q) => {
    cloud(q, w * 0.4, -h * 0.08, w * 0.75, h * 0.42, [0x6d28d9, 0x1d4ed8, 0xbe185d, 0x7c3aed], 18, 71, 0.2);
    cloud(q, -w * 0.2, h * 0.62, w * 0.9, h * 0.45, [0xbe185d, 0x6d28d9, 0x0e7490], 18, 81, 0.17);
    starfield(q, clamp(Math.round((w * h) / 1300), 40, 220), 0, 0, w, h, 91, 0.75);
  }, 0.75);
  p.stamp(back, 0, 0);
  const breathe = wave(t * 0.35);
  p.add((q) => {
    q.blob(w * 0.82, h * 0.4, w * 0.36, h * 0.2, 0x7c3aed, 0.08 + 0.1 * breathe, -0.4);
    q.blob(w * 0.16, h * 0.86, w * 0.4, h * 0.14, 0xdb2777, 0.06 + 0.08 * (1 - breathe), 0.2);
  });
  spiral(p, w * 0.8, h * 0.5, clamp(Math.min(w, h) * 0.15, 8, 64), -0.5, t * 0.07, 0.5);
  for (let i = 0; i < 22; i++) {
    const [x, y] = [w * hash(i, 1), h * hash(i, 2)];
    const k = wave(t * (0.7 + hash(i, 3) * 2) + i * 1.7) ** 3;
    p.add((q) => q.glow(x, y, 3.2, [0xdbeafe, 0xfbcfe8, 0xc4b5fd][i % 3], k * 0.6));
    p.circle(x, y, 0.5 + k * 0.6, solid(0xffffff, k * 0.9));
  }
  const shot = t * 0.11 + 0.6;
  const k = (shot - Math.floor(shot)) / 0.14;
  if (k < 1) {
    const n = Math.floor(shot);
    meteor(p, [w * (0.6 + hash(n, 31) * 0.35), h * (0.26 + hash(n, 32) * 0.2)], [-0.9, 0.44], w * 0.45, w * 0.24, 1.8, k, 0xc4b5fd, 0.6);
  }
  twinkles(p, 3, (i, n) => [w * (0.08 + hash(i * 3 + n, 37) * 0.84), h * (0.3 + hash(i * 3 + n, 38) * 0.66)], clamp(w * 0.03, 5, 12), 36, t, 0xe9d5ff, 0.3);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const u = clamp(Math.min(w, h) / 320, 0.5, 1.6);
  const edge = (s: Shape) => s.rect(1, 1, w - 2, h - 2, Math.max(radius - 1, 0));
  const border = p.sprite('galaxia-moldura', w, h, (q) => {
    const tone = linear(150, [[0, 0x67e8f9, 0.95], [0.3, 0xa78bfa, 0.55], [0.62, 0xf0abfc, 0.7], [1, 0x7dd3fc, 0.95]]);
    q.layer({ shadow: [0xa855f7, 1, 7] }, () => q.outline(edge, 1.6, tone));
    q.outline(edge, 1.2, tone);
    const lines: [Pt, Pt][] = [
      [[w - 24 * u, h - 24 * u], [w - 54 * u, h - 13 * u]], [[w - 54 * u, h - 13 * u], [w - 86 * u, h - 20 * u]], [[w - 24 * u, h - 24 * u], [w - 14 * u, h - 56 * u]],
      [[w - 14 * u, h - 56 * u], [w - 22 * u, h - 84 * u]], [[20 * u, h - 20 * u], [44 * u, h - 12 * u]], [[20 * u, h - 20 * u], [12 * u, h - 44 * u]],
    ];
    for (const [a, b] of lines) q.line([a, b], 1, solid(0xe9d5ff, 0.55));
    for (const [x, y] of [[w - 86 * u, h - 20 * u], [w - 22 * u, h - 84 * u], [44 * u, h - 12 * u], [12 * u, h - 44 * u]] as Pt[]) {
      q.add(() => q.glow(x, y, 4 * u, 0xc4b5fd, 0.8));
      q.circle(x, y, 1.5 * u, solid(0xffffff, 1));
    }
  });
  p.stamp(border, 0, 0);
  const lap = (t * 0.07) % 1;
  const sweep = lap * (w + h) * 2;
  const [sx, sy] = sweep < w ? [sweep, 1] : sweep < w + h ? [w - 1, sweep - w] : sweep < w * 2 + h ? [w * 2 + h - sweep, h - 1] : [1, (w + h) * 2 - sweep];
  p.add((q) => {
    q.glow(sx, sy, 16 * u, 0xe9d5ff, 0.7);
    q.glow(sx, sy, 5 * u, 0xffffff, 0.9);
  });
  const stars: [number, number, number, number][] = [[w - 24 * u, h - 24 * u, 11 * u, 0], [w - 54 * u, h - 13 * u, 6 * u, 1], [w - 14 * u, h - 56 * u, 5 * u, 2], [20 * u, h - 20 * u, 8 * u, 3]];
  for (const [x, y, size, i] of stars) {
    const k = wave(t * (1.1 + i * 0.23) + i * 1.9);
    charm(p, x, y, size * (0.88 + 0.16 * k), Math.sin(t * 0.6 + i) * 0.12, 0.35 + 0.5 * k);
  }
}
