import { Pen, PI, TAU, bezier, clamp, grad, hash, linear, mix, polar, radial, solid, wave, type Pt } from '../pen';
import { bloom, burst, cardEdge, cardUnit, each, edgeFlash, glitter, plate, ridge, ripple, shade, starfield, sweep } from '../kit';

const lime = 0xc8f56a;
const pale = 0xf4ffd6;
const teal = 0x34d3a0;

function fly(p: Pen, x: number, y: number, size: number, a: number) {
  if (!(a > 0.02)) return;
  p.add(() => {
    p.glow(x, y, size * 5, lime, a * 0.55);
    p.glow(x, y, size * 1.8, pale, a);
  });
  p.circle(x, y, size * 0.55, solid(0xffffff, a));
}

function flies(p: Pen, t: number, count: number, size: number, salt = 83, fade: (x: number) => number = () => 1) {
  each(count, salt, t, 0.06, (life, i, seed) => {
    const x = p.w * hash(seed, 2) + size * 9 * Math.sin(i + life * 7);
    const y = p.h * (0.95 - life * 0.8) + size * 6 * Math.cos(i * 2 + life * 11);
    fly(p, x, y, size * (0.6 + hash(i, 4) * 0.6), Math.sin(life * PI) * (0.25 + 0.75 * wave(t * 1.6 + i) ** 2) * fade(x));
  });
}

function comet(p: Pen, at: (v: number) => Pt, width: number, a: number) {
  const points = Array.from({ length: 22 }, (_, j) => at(j / 21));
  p.add(() => {
    p.taper(points, width * 2.6, 0, solid(lime, a * 0.22));
    p.taper(points, width, 0, solid(lime, a * 0.7));
    p.taper(points.slice(0, 9), width * 0.4, 0, solid(pale, a));
  });
}

function bug(p: Pen, t: number, pulse: number) {
  const flap = Math.sin(t * 24);
  p.add(() => {
    p.glow(19, 5, 85, lime, 0.7 * pulse);
    p.glow(19, 5, 34, pale, 0.8 * pulse);
  });
  for (const [rot, alpha] of [[-1.05 + flap * 0.4, 0.5], [-0.55 - flap * 0.4, 0.7]]) {
    p.placed(-4, -6, 1, rot, (q) => {
      q.fill((s) => s.ellipse(22, 0, 24, 8), grad(90, pale, alpha * 0.15, pale, alpha * 0.6));
      q.outline((s) => s.ellipse(22, 0, 24, 8), 0.9, solid(pale, alpha));
    });
  }
  p.fill((s) => s.ellipse(18, 4, 21, 10, 0.15), radial(0.55, 0.5, 1, [[0, 0xffffff, 1], [0.35, pale, 1], [0.75, lime, 1], [1, 0x4d9a2a, 1]]));
  for (const x of [8, 16, 24]) p.line([[x, -4], [x + 2, 13]], 1, solid(0x3d7a22, 0.55));
  p.fill((s) => s.ellipse(-6, 0, 12, 9.5), solid(0x06170f, 1));
  p.circle(-19, -1, 6.5, solid(0x06170f, 1));
  p.add(() => {
    p.arc(-6, 0, 10.5, -2.6, -0.6, 1.3, solid(lime, 0.8));
    p.arc(-19, -1, 5.6, -2.8, -0.8, 1.1, solid(lime, 0.7));
  });
  p.taper(bezier([-23, -5], [-28, -14], [-36, -15], [-41, -9], 10), 1.4, 0.3, solid(0x06170f, 1));
  p.taper(bezier([-24, -2], [-32, -8], [-40, -5], [-43, 1], 10), 1.4, 0.3, solid(0x06170f, 1));
}

function trunk(p: Pen, x: number, width: number, color: number, focus: number, reach: number) {
  const { h } = p;
  p.poly([[x - width * 0.4, 0], [x + width * 0.4, 0], [x + width * 0.62, h], [x - width * 0.62, h]], solid(color, 0.96));
  const lean = x < focus ? 1 : -1;
  const near = clamp(1 - Math.abs(x - focus) / reach, 0, 1);
  p.add(() => p.poly([[x + lean * width * 0.4, 0], [x + lean * width * 0.2, 0], [x + lean * width * 0.38, h], [x + lean * width * 0.62, h]], grad(180, lime, 0.3 * near, lime, 0)));
  for (let i = 0; i < 2; i++) {
    const y = h * (0.12 + hash(Math.round(x) + i, 3) * 0.4);
    const side = hash(Math.round(x) + i, 5) > 0.5 ? 1 : -1;
    p.taper(bezier([x, y + width], [x + side * width * 1.5, y + width * 0.4], [x + side * width * 2.6, y - width * 0.6], [x + side * width * 4, y - width * 2.4], 10), width * 0.34, 0, solid(color, 0.96));
  }
}

function woods(p: Pen, focus: number, size: number, light = 1) {
  const { w, h } = p;
  p.rect(0, 0, w, h, 0, linear(180, [[0, 0x12604b, 1], [0.45, 0x0a3026, 1], [1, 0x03100c, 1]]));
  p.add(() => {
    p.blob(focus, 0, size * 2.3, size * 1.05, 0x5ff0a0, 0.6 * light);
    p.blob(focus, 0, size * 0.85, size * 0.24, pale, 0.8 * light);
    for (let i = 0; i < 20; i++) {
      const x = focus + (hash(i, 1) - 0.5) * size * 1.7;
      const bottom = x + (x - focus) * 0.7 - size * 0.2;
      const width = size * (0.02 + hash(i, 2) * 0.13);
      p.poly([[x, 0], [x + width * 0.4, 0], [bottom + width, h], [bottom, h]], grad(180, pale, 0.2 * light, teal, 0));
    }
    p.blob(focus - size * 0.6, h * 0.78, size * 2.2, size * 0.22, teal, 0.16);
  });
  starfield(p, 60, 0, 0, w, h, 48, 0.5, [lime, pale, teal]);
  for (const [layer, color] of [0x0f4233, 0x08251a, 0x030f0a].entries()) {
    for (let i = 0; i < 6 - layer; i++) {
      const x = w * hash(i, 20 + layer * 7);
      if (layer === 0 || Math.abs(x - focus) > size * (0.75 + layer * 0.25)) trunk(p, x, size * (0.035 + layer * 0.03 + hash(i, 9 + layer) * 0.02), color, focus, size * 2.6);
    }
    const top = (x: number) => h * (0.8 + layer * 0.08) - size * (0.04 * Math.sin(x / size * 3.1 + layer * 2) + 0.02 * Math.sin(x / size * 11 + layer));
    ridge(p, 0, w, top, h * 1.2, solid(color, 0.96), 2);
    for (let i = 0; i < 26; i++) {
      const x = w * hash(i, 14 + layer);
      p.kelp(x, top(x) + size * 0.03, size * (0.05 + hash(i, 8) * 0.14), size * 0.016, i, color, 0.9);
    }
  }
  const canopy: Pt[] = [[0, 0], [w, 0]];
  for (let x = w; x >= 0; x -= 3) {
    const gap = Math.exp(-(((x - focus) / (size * 0.55)) ** 2));
    canopy.push([x, size * (0.2 + 0.05 * Math.sin(x / size * 7) + 0.03 * Math.sin(x / size * 19)) * (1 - gap)]);
  }
  p.poly(canopy, solid(0x04140d, 0.94));
}

function hero(p: Pen, x: number, y: number, size: number, t: number) {
  const cx = x + size * 0.08 * Math.sin(t * 0.5);
  const cy = y + size * 0.05 * Math.sin(t * 1.1);
  p.placed(cx, cy, size * 0.0095, -0.25 + Math.sin(t * 0.6) * 0.1, (q) => bug(q, t, 0.7 + 0.3 * wave(t * 1.3)));
}

export function nameplate(p: Pen, r: number, t: number) {
  const { w, h } = p;
  const size = Math.min(h, w * 0.34);
  const x = p.flat ? w * 0.62 : w - size * 1.3;
  let fade = (_: number) => 1;
  if (p.flat) p.stamp(p.sprite('vagalumes-bosque', w, h, (q) => woods(q, x, size)), 0, 0);
  else {
    const roomy = w / h >= 6.4;
    fade = shade(plate(p, 'vagalumes-clareira', [[0, 0x03100c, 0.45], [1, 0x0a3026, 1]], (q) => woods(q, x, size, roomy ? 1 : 0.75), roomy ? [4, 2] : [3.3, 1.5]));
  }
  hero(p, x - size * 0.05, h * 0.5, size, t);
  flies(p, t, p.flat ? 14 : 8, size * 0.02, 83, fade);
}

export function decoration(p: Pen, front: boolean, s: number, t: number) {
  const c = s / 2;
  const small = s < 40;
  if (!front) {
    p.glow(c, c, s * 0.9, 0x1f9d6b, 0.7);
    p.add(() => p.glow(c, c, s * 0.75, lime, 0.1 + 0.08 * wave(t * 1.1)));
    p.ring(c, c, s * 0.6, s * 0.1, 0x06201a, 1);
    const span = s * 1.9;
    const nest = p.sprite('vagalumes-ninho', span, span, (q) => {
      const m = span / 2;
      const n = small ? 34 : 64;
      for (let j = 0; j < n; j++) {
        const a = (j / n) * TAU + hash(j, 1) * 0.08;
        const low = Math.max(0, Math.sin(a));
        const len = s * (0.07 + hash(j, 2) * 0.07 + low * 0.08);
        const from = polar(m, m, a, s * 0.555);
        const lean = (hash(j, 3) - 0.5) * 0.7;
        const tip = polar(m, m, a + lean * 0.3, s * 0.555 + len);
        const lit = clamp(Math.cos(a + 0.75) * 0.5 + 0.5, 0, 1);
        q.taper([from, polar(m, m, a + lean * 0.12, s * 0.555 + len * 0.55), tip], s * 0.034, 0, linear(0, [[0, 0x06201a, 1], [1, mix(0x1f6b3a, lime, lit * 0.8), 1]]));
      }
    });
    p.stampAt(nest, c, c);
    return;
  }
  p.ring(c, c, s * 0.536, s * 0.036, lime, 1);
  for (let i = 0; i < (small ? 2 : 3); i++) {
    const dir = i === 1 ? -1 : 1;
    const angle = dir * t * (0.5 + i * 0.13) + (i * TAU) / 3;
    const orbit = (v: number): Pt => polar(c, c, angle - dir * v * 1.7, s * (0.66 + 0.035 * Math.sin(v * 7 + t * 1.8 + i) + i * 0.02));
    const blink = 0.55 + 0.45 * wave(t * 1.7 + i * 2);
    comet(p, orbit, s * 0.045, blink);
    const [x, y] = orbit(0);
    fly(p, x, y, s * 0.028, blink);
    if (!small) p.glint(x, y, s * (0.06 + 0.07 * blink), pale, 0.9 * blink);
  }
  flies(p, t, small ? 2 : 6, s * 0.012, 31);
}

export function ambience(p: Pen, radius: number, t: number) {
  const { w, h } = p;
  const u = cardUnit(p);
  const back = p.sprite('vagalumes-noite', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(155, [[0, 0x105140, 1], [0.44, 0x06221b, 1], [0.84, 0x03100c, 1], [1, 0x123c1c, 1]]));
    q.add(() => {
      q.blob(w, h * 0.36, w * 0.56, h * 0.42, 0x0f7a55, 0.5);
      q.blob(0, h, w * 0.5, h * 0.32, 0x1c6b2c, 0.4);
    });
    starfield(q, 50, 0, 0, w, h, 56, 0.45, [lime, pale, teal]);
    trunk(q, w - 56 * u, 7 * u, 0x0a2c20, w * 0.5, w);
    trunk(q, 5 * u, 9 * u, 0x061c14, w * 0.5, w);
    trunk(q, w - 14 * u, 22 * u, 0x04130d, w * 0.5, w);
    for (const [k, [y, size]] of [[0.5, 15], [0.565, 10], [0.63, 12]].entries()) {
      const [x, cy] = [w - (23 + k * 1.5) * u, h * y];
      q.add(() => q.glow(x - size * u * 0.5, cy, size * u * 1.8, teal, 0.4));
      const cap = Pen.ellipsePoints(x, cy, size * u, size * u * 0.42, 0, PI, TAU, 16);
      cap.push([x, cy + size * u * 0.14]);
      q.poly(cap, grad(180, pale, 0.95, teal, 0.75));
    }
    for (let i = 0; i < 32; i++) {
      const x = w * hash(i, 4);
      const tall = u * (8 + 58 * Math.abs((2 * x) / w - 1) ** 5) * (0.5 + hash(i, 2));
      q.kelp(x, h, tall, u * 3.2, i, i % 2 ? 0x1a6b3c : 0x0f4a3a, 0.6);
    }
  });
  p.stamp(back, 0, 0);
  for (const [k, [ox, oy, rx, ry, speed]] of [[78, 0.46, 46, 0.1, 0.5], [60, 0.56, 34, 0.07, -0.62], [100, 0.4, 26, 0.06, 0.8]].entries()) {
    const at = (v: number): Pt => {
      const a = (t - v * 0.9) * speed + k * 2;
      return [w - u * (ox + rx * Math.sin(a) * Math.cos(a * 0.37)), h * (oy + ry * Math.sin(a * 1.6 + k))];
    };
    const blink = 0.5 + 0.5 * wave(t * 1.4 + k * 2);
    comet(p, at, 2.6 * u, blink);
    fly(p, ...at(0), 2 * u, blink);
  }
  flies(p, t * 0.6, 20, 1.4 * u);
}

export function frame(p: Pen, radius: number, t: number) {
  const { w, h } = p;
  const tone = linear(160, [[0, pale, 1], [0.3, lime, 0.85], [0.75, 0x1f9d6b, 0.65], [1, pale, 1]]);
  const u = cardEdge(p, 'vagalumes-borda', radius, tone, 0x7ee35a);
  each(10, 41, t, 0.16, (life, i, seed) => {
    const dx = u * (5 + hash(seed, 1) * 8 + Math.sin(life * 6 + i) * 4);
    const y = h - u * (6 + life * (60 + hash(i, 2) * 50));
    fly(p, i % 2 ? dx : w - dx, y, u * (0.9 + hash(i, 4) * 0.9), Math.sin(life * PI) * (0.4 + 0.6 * wave(t * 2 + i)));
  });
}

export function entrance(p: Pen, r: number, k: number) {
  const { w, h } = p;
  const u = cardUnit(p);
  const reach = Math.max(w, h);
  sweep(p, r, k, lime, 0.4);
  bloom(p, w * 0.62, 0, reach * 0.8, k, 0x5ff0a0, 0.4);
  ripple(p, w * 0.62, h * 0.1, reach * 0.9, k, [pale, lime, teal]);
  burst(k, () => each(40, 97, 0, 1, (life, i, seed) => {
    const x = w * hash(seed, 2) + u * 14 * Math.sin(life * 7 + i);
    const y = h * (1.04 - life * (0.45 + hash(seed, 3) * 0.6));
    fly(p, x, y, u * (1 + hash(seed, 5) * 1.6), Math.sin(life * PI));
  }));
  glitter(p, k, 12, 53, 11 * u, [pale, lime, teal]);
  edgeFlash(p, r, k, lime);
}
