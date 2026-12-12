import { Pen, PI, TAU, bezier, clamp, cssAngle, hash, linear, mix, polar, radial, solid, wave, type Pt, type Shape } from '../pen';
import { bloom, bucket, burst, cardEdge, cardUnit, each, edgeFlash, glitter, plate, ridge, ripple, shade, starfield, sweep } from '../kit';

const crimson = 0xe0244a;
const blush = 0xffd9cc;
const pink = 0xff8fa3;
const lightAngle = -0.75;

function rose(p: Pen, x: number, y: number, size: number, variant = 0, alpha = 1) {
  if (!(size > 0.6)) return;
  const base = bucket(size);
  const span = base * 2.8;
  const art = p.sprite(`rosas-flor-${variant}`, span, span, (q) => {
    const m = span / 2;
    for (const a of [2.4 + variant, 0.6 + variant, -1.5 + variant]) {
      const [lx, ly] = polar(m, m, a, base * 0.55);
      const lit = clamp(Math.cos(a - lightAngle) * 0.5 + 0.5, 0, 1);
      q.leaf(lx, ly, base * 0.8, base * 0.27, a, linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, 0x04140b, 1], [0.7, 0x0f3d22, 1], [1, mix(0x1f6b3a, 0x8fe0a8, lit), 1]]));
    }
    const rings: [number, number, number][] = [[5, 0.6, 0.5], [5, 0.41, 0.42], [4, 0.25, 0.32], [3, 0.11, 0.22]];
    for (const [ring, [n, dist, r]] of rings.entries()) {
      const turn = variant * 0.7 + ring * 0.55;
      for (let i = 0; i < n; i++) {
        const a = (i / n) * TAU + turn;
        const [px, py] = polar(m, m, a, base * dist);
        const lit = clamp(Math.cos(a - lightAngle) * 0.5 + 0.5, 0, 1);
        const tone = linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, mix(0x24040d, 0x4a0818, ring / 3), 1], [0.55, mix(0x5c0a1c, 0xc81a3e, lit * 0.85), 1], [1, mix(0x8a1028, 0xf2506a, lit), 1]]);
        q.fill((s) => s.ellipse(px, py, base * r, base * r * 0.82, a), tone);
        q.add(() => q.line(Pen.ellipsePoints(px, py, base * r, base * r * 0.82, a, -1.15, 1.15, 10), Math.max(base * 0.04, 0.35), solid(blush, 0.06 + 0.8 * lit ** 2.4)));
      }
    }
    q.circle(m, m, base * 0.11, radial(0.5, 0.5, 1, [[0, 0x1c0309, 1], [1, 0x4a0818, 1]]));
    q.add(() => q.blob(m + Math.cos(lightAngle) * base * 0.5, m + Math.sin(lightAngle) * base * 0.5, base * 0.62, base * 0.4, pink, 0.28, lightAngle + PI / 2));
  });
  p.stampAt(art, x, y, size / base, 0, alpha);
}

function stem(p: Pen, points: Pt[], width: number, salt = 0) {
  p.taper(points, width, width * 0.5, linear(120, [[0, 0x07170d, 1], [0.5, 0x165030, 1], [1, 0x07170d, 1]]));
  for (let i = 2; i < points.length - 2; i += 3) {
    const [a, b] = [points[i], points[i + 1]];
    const side = (i + salt) % 2 === 0 ? 1 : -1;
    const rot = Math.atan2(b[1] - a[1], b[0] - a[0]) + side * 1.1;
    const lit = clamp(Math.cos(rot - lightAngle) * 0.5 + 0.5, 0, 1);
    p.leaf(a[0], a[1], width * 5, width * 1.7, rot, linear(cssAngle(Math.cos(rot), Math.sin(rot)), [[0, 0x04140b, 1], [0.7, 0x0f3d22, 1], [1, mix(0x1f6b3a, 0x8fe0a8, lit), 1]]));
  }
}

function petal(p: Pen, x: number, y: number, len: number, rot: number, k: number) {
  if (!(k > 0.02)) return;
  p.leaf(x - Math.cos(rot) * len * 0.5, y - Math.sin(rot) * len * 0.5, len, len * 0.36, rot, linear(cssAngle(Math.cos(rot), Math.sin(rot)), [[0, 0x4a0818, k], [0.6, crimson, k], [1, 0xffa3b1, k]]));
}

function petalFall(p: Pen, t: number, count: number, size: number, salt: number, fade: (x: number) => number = () => 1) {
  each(count, salt, t, 0.09, (life, i, seed) => {
    const x = p.w * hash(seed, 1) * 1.1 - life * p.w * 0.08 + Math.sin(life * 6 + i) * size * 2;
    const y = -size + life * (p.h + size * 2);
    const rot = life * (3 + hash(seed, 3) * 4) * (i % 2 ? -1 : 1) + i;
    petal(p, x, y, size * (0.7 + hash(seed, 2) * 0.6), rot, Math.min(life * 6, 1) * Math.min((1 - life) * 5, 1) * fade(x));
  });
}

function motes(p: Pen, t: number, count: number, size: number, fade: (x: number) => number = () => 1) {
  each(count, 83, t, 0.07, (life, i, seed) => {
    const x = p.w * hash(seed, 2) + size * 5 * Math.sin(i + life * 5);
    const y = p.h * (1 - life);
    const a = Math.sin(life * PI) * (0.45 + 0.55 * wave(t * 2 + i)) * fade(x);
    p.add(() => p.glow(x, y, size * 4, pink, a * 0.5));
    p.circle(x, y, size * (0.4 + hash(i, 4) * 0.6), solid(blush, a * 0.9));
  });
}

function moth(p: Pen, x: number, y: number, s: number, t: number) {
  const flap = 0.25 + 0.75 * Math.abs(Math.sin(t * 7));
  p.add(() => p.glow(x, y, s * 2.6, pink, 0.35));
  p.placed(x, y, s, -0.5 + Math.sin(t * 1.3) * 0.2, (q) => {
    const wing = (sh: Shape) => {
      sh.moveTo([0, 0]);
      sh.cubicTo([0.3, -1.2], [1.3, -1.0], [1.05, -0.15]);
      sh.cubicTo([1.2, 0.55], [0.4, 0.8], [0, 0.2]);
      sh.close();
    };
    for (const side of [-1, 1]) {
      q.placed(0, 0, side * flap, 0, (z) => {
        z.fill(wing, linear(60, [[0, 0x24040d, 1], [0.6, 0x8f1230, 1], [1, pink, 1]]));
        z.outline(wing, 0.08, solid(blush, 0.9));
      }, 1);
    }
    q.rect(-0.07, -0.35, 0.14, 0.75, 0.07, solid(0x14040a, 1));
  });
}

function garden(p: Pen, focus: number, size: number, light = 1) {
  const { w, h } = p;
  const [mx, my, mr] = [focus, h * 0.5 - size * 0.14, size * 0.33];
  p.rect(0, 0, w, h, 0, linear(180, [[0, 0x6b1230, 1], [0.45, 0x2e0a1a, 1], [1, 0x0d0306, 1]]));
  p.add(() => {
    p.blob(mx, my, size * 1.8, size * 1.15, 0xff4d6d, 0.6 * light);
    p.blob(mx, my, size * 0.85, size * 0.62, blush, 0.5 * light);
    for (let i = 0; i < 18; i++) {
      const a = PI * (0.08 + hash(i, 1) * 0.84);
      const spread = 0.02 + hash(i, 2) * 0.07;
      const far = size * (1.6 + hash(i, 3) * 1.2);
      p.poly([[mx, my], polar(mx, my, a - spread, far), polar(mx, my, a + spread, far)], radial(0.5, 0, 1, [[0, blush, 0.2 * light], [1, crimson, 0]]));
    }
  });
  p.circle(mx, my, mr, radial(0.4, 0.34, 1.1, [[0, 0xffffff, 1], [0.6, 0xffeae2, 1], [1, 0xffc4ba, 1]]));
  p.add(() => {
    p.blob(mx - mr * 0.3, my + mr * 0.25, mr * 0.3, mr * 0.22, 0xff9d8f, 0.22);
    p.blob(mx + mr * 0.35, my - mr * 0.2, mr * 0.2, mr * 0.16, 0xff9d8f, 0.18);
  });
  starfield(p, 60, 0, 0, w, h * 0.7, 48, 0.6, [blush, pink, 0xffffff]);
  for (const [layer, color] of [0x4a0d22, 0x270713, 0x10030a].entries()) {
    const top = (x: number) => h * (0.66 + layer * 0.12) - size * (0.11 * Math.abs(Math.sin(x / size * (2.3 - layer * 0.4) + layer * 1.7)) + 0.03 * Math.sin(x / size * 9 + layer) + 0.012 * Math.sin(x / size * 31));
    ridge(p, 0, w, top, h * 1.2, solid(color, 0.94), 2);
    for (let i = 0; i < 20; i++) {
      const x = w * hash(i, 14 + layer);
      p.kelp(x, top(x) + size * 0.04, size * (0.07 + hash(i, 8) * 0.2), size * 0.018, i, color, 0.9);
    }
    for (let i = 0; i < 16; i++) {
      const x = w * hash(i, 30 + layer);
      const y = top(x) + size * (0.01 + hash(i, 40 + layer) * 0.1);
      const near = clamp(1 - Math.abs(x - mx) / (size * 2.4), 0, 1);
      const r = size * (0.02 + layer * 0.009);
      p.circle(x, y, r, solid(mix(0x7d0f26, crimson, 0.25 + near * 0.6), 0.9));
      p.add(() => p.arc(x, y, r, lightAngle - 1, lightAngle + 1, Math.max(r * 0.4, 0.3), solid(blush, 0.15 + near * 0.6)));
    }
  }
  const [hx, hy] = [mx - size * 0.3, h * 0.5 + size * 0.12];
  stem(p, bezier([hx + size * 0.1, hy + size * 0.2], [hx + size * 0.34, hy + size * 0.3], [hx + size * 0.14, hy + size * 0.5], [hx + size * 0.36, h + size * 0.1], 16), Math.max(size * 0.03, 0.8));
  stem(p, bezier([mx + size * 0.44, h * 0.5 + size * 0.34], [mx + size * 0.6, h * 0.5 + size * 0.4], [mx + size * 0.5, h * 0.5 + size * 0.5], [mx + size * 0.66, h + size * 0.1], 12), Math.max(size * 0.022, 0.7), 1);
  rose(p, mx - size * 1.32, h * 0.5 + size * 0.3, size * 0.14, 2);
  rose(p, mx + size * 1.18, h * 0.5 + size * 0.24, size * 0.12, 1);
  rose(p, mx + size * 0.44, h * 0.5 + size * 0.3, size * 0.17, 1);
  p.add(() => p.glow(hx, hy, size * 0.6, crimson, 0.3));
  rose(p, hx, hy, size * 0.34);
}

export function nameplate(p: Pen, r: number, t: number) {
  const { w, h } = p;
  const size = Math.min(h, w * 0.34);
  const x = p.flat ? w * 0.64 : w - size * 1.15;
  let fade = (_: number) => 1;
  if (p.flat) p.stamp(p.sprite('rosas-jardim', w, h, (q) => garden(q, x, size)), 0, 0);
  else {
    const roomy = w / h >= 6.4;
    fade = shade(plate(p, 'rosas-roseiral', [[0, 0x0d0306, 0.45], [1, 0x2a0812, 1]], (q) => garden(q, x, size, roomy ? 1 : 0.75), roomy ? [4, 2] : [3.3, 1.5]));
  }
  p.add(() => p.glow(x, h * 0.5 - size * 0.14, size * 0.85, 0xff6f86, 0.1 + 0.1 * wave(t * 0.8)));
  moth(p, x - size * (0.82 + 0.16 * Math.sin(t * 0.5)), h * 0.5 - size * (0.16 + 0.1 * Math.sin(t * 0.9)), size * 0.085, t);
  petalFall(p, t, p.flat ? 7 : 4, size * 0.12, 30, fade);
  motes(p, t, 10, size * 0.016, fade);
}

export function decoration(p: Pen, front: boolean, s: number, t: number) {
  const c = s / 2;
  const small = s < 40;
  if (!front) {
    p.glow(c, c, s * 0.9, 0xc2183d, 0.75);
    p.add(() => p.glow(c + s * 0.3, c - s * 0.3, s * 0.5, pink, 0.2 + 0.1 * wave(t * 0.8)));
    p.ring(c, c, s * 0.6, s * 0.1, 0x33060f, 1);
    const span = s * 1.9;
    const bramble = p.sprite('rosas-coroa', span, span, (q) => {
      const m = span / 2;
      for (const phase of [0, PI]) {
        const points: Pt[] = [];
        for (let j = 0; j <= 84; j++) {
          const a = (j * TAU) / 84;
          points.push(polar(m, m, a, s * (0.6 + 0.035 * Math.sin(5 * a + phase) + 0.012 * Math.cos(13 * a + phase))));
        }
        q.add(() => q.line(points, s * 0.07, solid(0x14532d, 0.18)));
        q.line(points, Math.max(s * 0.024, 0.9), solid(0x0b2a16, 1));
        q.add(() => q.line(points, Math.max(s * 0.007, 0.3), solid(0x8fe0a8, 0.45)));
        for (let j = 3; j < 84; j += small ? 12 : 6) {
          const a = (j * TAU) / 84;
          const rot = a + (j % 12 === 3 ? 0.9 : -0.9) + (phase ? PI * 0.1 : 0);
          const lit = clamp(Math.cos(rot - lightAngle) * 0.5 + 0.5, 0, 1);
          q.leaf(points[j][0], points[j][1], s * 0.12, s * 0.04, rot, linear(cssAngle(Math.cos(rot), Math.sin(rot)), [[0, 0x04140b, 1], [0.7, 0x0f3d22, 1], [1, mix(0x1f6b3a, 0x8fe0a8, lit), 1]]));
        }
      }
    });
    p.stampAt(bramble, c, c);
    return;
  }
  p.ring(c, c, s * 0.536, s * 0.036, 0xff9fb0, 1);
  const sizes = small ? [0.2, 0.14, 0] : [0.19, 0.14, 0.115];
  for (let i = 0; i < 3; i++) {
    const angle = (i * TAU) / 3 + 0.16 * Math.sin(t * 0.8) + 0.35;
    const trail = (v: number): Pt => polar(c, c, angle - v * 1.5, s * (0.63 + 0.03 * Math.sin(v * 9 + t * 1.6 + i) + 0.05 * v));
    const points = Array.from({ length: 20 }, (_, j) => trail(j / 19));
    p.add(() => p.ribbon(points, (v) => s * 0.11 * Math.sin((1 - v) * PI * 0.6), solid(crimson, 0.22)));
    for (let j = small ? 2 : 1; j <= (small ? 4 : 7); j++) {
      const v = j / 8 + 0.04 * Math.sin(t * 2 + j + i);
      const [x, y] = trail(v);
      petal(p, x, y, s * (0.11 - v * 0.06), angle - v * 1.5 + PI / 2 + Math.sin(t * 2.4 + j * 1.7 + i) * 0.7, 1 - v * 0.5);
    }
    if (!sizes[i]) continue;
    const [x, y] = polar(c, c, angle, s * 0.63);
    p.add(() => p.glow(x, y, s * sizes[i] * 1.8, crimson, 0.4));
    rose(p, x, y, s * sizes[i], i);
    if (i === 0 || !small) p.glint(x + s * sizes[i] * 0.6, y - s * sizes[i] * 0.7, s * (0.05 + 0.07 * wave(t * 2 + i * 2)), blush, 0.95);
  }
}

export function ambience(p: Pen, radius: number, t: number) {
  const { w, h } = p;
  const u = cardUnit(p);
  const back = p.sprite('rosas-noite', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(155, [[0, 0x5a1029, 1], [0.42, 0x1f0710, 1], [0.84, 0x0d0306, 1], [1, 0x3a0a24, 1]]));
    q.add(() => {
      q.blob(w, h * 0.34, w * 0.56, h * 0.42, 0xa3152f, 0.5);
      q.blob(0, h, w * 0.5, h * 0.32, 0x7d0f26, 0.4);
    });
    starfield(q, 46, 0, 0, w, h, 56, 0.45, [blush, pink, 0xffffff]);
    for (let i = 0; i < 30; i++) {
      const x = w * hash(i, 4);
      const tall = u * (9 + 66 * Math.abs((2 * x) / w - 1) ** 5) * (0.5 + hash(i, 2));
      q.kelp(x, h, tall, u * 3.4, i, i % 2 ? 0x15462a : 0x5a1029, 0.62);
    }
    stem(q, bezier([w + 4 * u, h * 0.86], [w - 60 * u, h * 0.74], [w + 6 * u, h * 0.6], [w - 50 * u, h * 0.44], 30), 2.6 * u);
    stem(q, bezier([w - 22 * u, h * 0.66], [w - 60 * u, h * 0.64], [w - 70 * u, h * 0.6], [w - 84 * u, h * 0.585], 12), 1.8 * u, 1);
    rose(q, w - 84 * u, h * 0.575, 13 * u, 1);
    rose(q, w - 16 * u, h * 0.52, 11 * u, 2);
    rose(q, w - 52 * u, h * 0.43, 24 * u);
  });
  p.stamp(back, 0, 0);
  p.add(() => p.glow(w - 52 * u, h * 0.43, 58 * u, crimson, 0.2 + 0.14 * wave(t * 0.8)));
  petalFall(p, t * 0.7, 8, clamp(w * 0.036, 6, 14), 70);
  motes(p, t * 0.6, 18, 1.5 * u);
}

export function frame(p: Pen, radius: number, t: number) {
  const { w, h } = p;
  const tone = linear(160, [[0, blush, 1], [0.3, pink, 0.8], [0.75, 0x99132c, 0.7], [1, blush, 1]]);
  const u = cardEdge(p, 'rosas-borda', radius, tone, crimson, (q, k) => {
    stem(q, bezier([4 * k, h - 78 * k], [24 * k, h - 44 * k], [-2 * k, h - 24 * k], [22 * k, h - 8 * k], 20), 2 * k);
    stem(q, bezier([14 * k, h - 9 * k], [44 * k, h - 22 * k], [60 * k, h + 2 * k], [90 * k, h - 7 * k], 20), 2 * k, 1);
    rose(q, 50 * k, h - 13 * k, 8 * k, 1);
    rose(q, 11 * k, h - 46 * k, 7 * k, 2);
    rose(q, 20 * k, h - 18 * k, 14 * k);
  });
  each(10, 41, t, 0.14, (life, i, seed) => {
    const dx = u * (5 + hash(seed, 1) * 8 + Math.sin(life * 6 + i) * 3);
    const y = u * (16 + life * (70 + hash(i, 2) * 70));
    petal(p, i % 2 ? dx : w - dx, y, u * (4 + hash(i, 4) * 4), life * 5 + i, Math.sin(life * PI));
  });
}

export function entrance(p: Pen, r: number, k: number) {
  const { w, h } = p;
  const u = cardUnit(p);
  const reach = Math.max(w, h);
  sweep(p, r, k, pink, 0.4);
  bloom(p, w * 0.64, h * 0.08, reach * 0.8, k, 0xff4d6d, 0.4);
  ripple(p, w * 0.64, h * 0.08, reach * 0.9, k, [blush, pink, crimson]);
  burst(k, () => each(40, 111, 0, 1, (life, i, seed) => {
    const x = w * hash(seed, 1) * 1.1 - life * w * 0.1 + Math.sin(life * 6 + i) * 20 * u;
    const y = -12 * u + life * (h + 24 * u) * (0.5 + hash(seed, 4) * 0.6);
    petal(p, x, y, u * (8 + hash(seed, 2) * 9), life * (3 + hash(seed, 3) * 4) + i, Math.sin(life * PI));
  }), 0.35);
  glitter(p, k, 12, 53, 11 * u, [blush, pink, 0xffffff]);
  edgeFlash(p, r, k, pink);
}
