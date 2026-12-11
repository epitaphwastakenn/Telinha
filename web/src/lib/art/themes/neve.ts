import { Pen, clamp, cycle, hash, linear, mix, polar, radial, solid, wave, PI, TAU } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, plate, ridge, shade, twinkles } from '../kit';
import { burst, cardUnit, edgeFlash, glitter, sweep } from '../kit';

function snow(p: Pen, count: number, salt: number, t: number, w: number, h: number, size: number, rate: number, alpha: number, fade: (x: number) => number = () => 1): void {
  each(count, salt, t, rate, (life, i, seed) => {
    const x = w * hash(seed, 1) + Math.sin(life * 5 + i) * size * 5;
    const y = -size * 2 + life * (h + size * 4);
    const r = size * (0.5 + hash(seed, 3));
    const k = alpha * (0.45 + hash(seed, 2) * 0.55) * fade(x);
    if (r > size) p.add((q) => q.glow(x, y, r * 3, 0xbae6fd, k * 0.5));
    p.circle(x, y, r, solid(0xffffff, k));
  });
}

function pine(p: Pen, x: number, base: number, height: number, tone: number): void {
  for (let i = 3; i >= 0; i--) {
    const top = base - height + i * height * 0.2;
    const half = height * (0.12 + i * 0.065);
    p.poly([[x, top], [x + half, top + height * 0.4], [x - half, top + height * 0.4]], linear(180, [[0, 0xf0f9ff, 1], [0.38, mix(tone, 0xe0f2fe, 0.5), 1], [1, tone, 1]]));
  }
}

function forest(p: Pen, x0: number, x1: number, base: number, tall: number, salt: number, tone: number): void {
  const n = Math.max(Math.round((x1 - x0) / (tall * 0.52)), 2);
  for (let i = 0; i < n; i++) pine(p, x0 + ((i + hash(i, salt) * 0.7) / n) * (x1 - x0), base + hash(i, salt + 2) * tall * 0.06, tall * (0.55 + hash(i, salt + 1) * 0.45), tone);
}

function icicles(p: Pen, x0: number, x1: number, y: number, long: number, salt: number): void {
  const n = Math.max(Math.round((x1 - x0) / (long * 0.42)), 2);
  for (let i = 0; i < n; i++) {
    const x = x0 + ((i + 0.5) / n) * (x1 - x0);
    const len = long * (0.35 + hash(i, salt) * 0.65);
    p.taper([[x, y], [x, y + len]], long * 0.26, long * 0.02, linear(180, [[0, 0xffffff, 0.95], [0.5, 0xbae6fd, 0.8], [1, 0x7dd3fc, 0.35]]));
  }
}

function crystal(p: Pen, x: number, y: number, r: number, rot: number, alpha: number): void {
  p.add((q) => q.glow(x, y, r * 1.5, 0x7dd3fc, alpha * 0.5));
  p.snowflake(x, y, r, rot, Math.max(r * 0.11, 0.5), 0xf0f9ff, alpha);
  p.circle(x, y, r * 0.14, solid(0xffffff, alpha));
}

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'neve-placa', [[0, 0x08142e, 0.3], [0.5, 0x0e2552, 0.9], [1, 0x163a7a, 1]], (q, { w, h, X }) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x0b1f4a, 1], [0.55, 0x1e4b8f, 1], [1, 0x6aaee6, 1]]));
    q.add(() => {
      q.blob(X(0.95), h * 0.3, h * 1.3, h * 0.9, 0xbae6fd, 0.4);
      q.blob(X(3.2), h * 0.9, h * 2.4, h * 0.5, 0x93c5fd, 0.3);
    });
    q.circle(X(0.95), h * 0.3, h * 0.2, radial(0.4, 0.36, 1.2, [[0, 0xffffff, 1], [0.7, 0xe0f2fe, 1], [1, 0xbfdbfe, 1]]));
    ridge(q, X(5.2), w, (x) => h * (0.62 + 0.08 * Math.sin(x / (h * 0.9) + 1)), h, linear(180, [[0, 0x6ea5de, 1], [1, 0x3b6fb0, 1]]), 3);
    forest(q, X(5.1), w, h * 0.8, h * 0.5, 4, 0x3f74b8);
    forest(q, X(5.0), w + h * 0.2, h * 0.93, h * 0.74, 9, 0x1e3f7a);
    ridge(q, X(5.2), w, (x) => h * (0.86 + 0.045 * Math.sin(x / (h * 0.6))), h, linear(180, [[0, 0xffffff, 1], [1, 0xa9cbee, 1]]), 3);
  });
  const { w, h, X } = at;
  const fade = shade(at);
  snow(p, 9, 20, t, w, h, Math.max(h * 0.022, 0.6), 0.16, 0.7, fade);
  snow(p, 7, 30, t, w, h, Math.max(h * 0.04, 0.9), 0.24, 0.95, fade);
  twinkles(p, 3, (i, n) => [X(0.2 + hash(i * 5 + n, 7) * 3.6), h * (0.84 + hash(i * 5 + n, 8) * 0.12)], h * 0.16, 30, t, 0xe0f2fe, 0.5);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x1d4ed8, 0.45);
      q.blob(c, c, c * 1.4, c * 1.4, 0xbae6fd, 0.1 + 0.07 * wave(t * 0.9));
    });
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle([0xffffff, 0xbae6fd, 0x60a5fa, 0xe0f2fe, 0x38bdf8, 0xdbeafe], u + t * 0.03));
    return;
  }
  const span = s * 1.9;
  const cap = p.sprite('neve-capa', span, span, (q) => {
    const m = span / 2;
    const rr = c + w * 1.0;
    const white = linear(180, [[0, 0xffffff, 1], [1, 0xc9e2fa, 1]]);
    q.add(() => q.arc(m, m, rr, -PI * 0.8, -PI * 0.2, w * 2.6, solid(0xbae6fd, 0.16)));
    q.arc(m, m, rr, -PI * 0.8, -PI * 0.2, w * 1.3, white);
    const lumps = small ? 6 : 11;
    for (let i = 0; i < lumps; i++) {
      const a = -PI * (0.76 - (0.52 * i) / (lumps - 1));
      const size = w * (0.62 + hash(i, 3) * 0.3) * (0.7 + 0.3 * Math.sin((i / (lumps - 1)) * PI));
      const [x, y] = polar(m, m, a, rr + size * 0.3);
      q.circle(x, y, size, radial(0.4, 0.3, 1.2, [[0, 0xffffff, 1], [0.7, 0xf0f9ff, 1], [1, 0xcfe4f8, 1]]));
    }
    for (let i = 0; i < (small ? 3 : 6); i++) {
      const a = PI * (0.5 + ((i + 0.5) / (small ? 3 : 6) - 0.5) * 0.62);
      const [x, y] = polar(m, m, a, c + w * 0.8);
      const len = s * (0.06 + hash(i, 5) * 0.11) * (1 - Math.abs(a - PI / 2) * 0.6);
      q.taper([[x, y], [x, y + len]], w * 0.62, w * 0.06, linear(180, [[0, 0xffffff, 0.95], [0.5, 0xbae6fd, 0.8], [1, 0x7dd3fc, 0.35]]));
    }
  });
  p.stampAt(cap, c, c);
  const [fx, fy] = polar(c, c, 2.5, c * 1.2);
  crystal(p, fx, fy, s * (small ? 0.17 : 0.13), t * 0.3, 1);
  if (!small) {
    const [gx, gy] = polar(c, c, -0.35, c * 1.3);
    crystal(p, gx, gy, s * 0.075, -t * 0.4, 0.9);
  }
  p.translated(-s * 0.4, -s * 0.4, (q) => snow(q, small ? 3 : 8, 40, t, s * 1.8, s * 1.8, Math.max(s * 0.014, 0.6), 0.2, 0.9));
  twinkles(p, small ? 1 : 3, (i, n) => polar(c, c, -PI * (0.2 + hash(i * 3 + n, 5) * 0.6), c * (1.15 + hash(n + i, 6) * 0.2)), s * (small ? 0.16 : 0.1), 50, t, 0xffffff, 0.6);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('neve-fundo', w, h, (q) => {
    q.add(() => {
      q.blob(w * 0.85, h * 0.3, w * 0.5, h * 0.22, 0x7dd3fc, 0.2);
      q.blob(w * 0.5, h * 1.0, w * 0.9, h * 0.16, 0xbae6fd, 0.3);
      for (let i = 0; i < 12; i++) {
        const size = clamp(w * (0.02 + hash(i, 3) * 0.04), 3, 24);
        q.blob(w * hash(i, 1), h * (0.25 + hash(i, 2) * 0.75), size, size, 0xe0f2fe, 0.06 + hash(i, 4) * 0.08);
      }
    });
    ridge(q, 0, w, (x) => h - clamp(h * 0.035, 6, 18) * (0.6 + 0.4 * Math.sin((x / w) * 7 + 1)), h, linear(180, [[0, 0xffffff, 0.5], [1, 0xbfdbfe, 0.15]]), 4);
  }, 0.75);
  p.stamp(back, 0, 0);
  snow(p, 14, 60, t, w, h, clamp(w * 0.004, 0.8, 1.8), 0.07, 0.6);
  snow(p, 9, 70, t, w, h, clamp(w * 0.007, 1.2, 3), 0.1, 0.85);
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(170, [[0, 0xffffff, 0.95], [0.4, 0xbae6fd, 0.55], [0.75, 0x60a5fa, 0.55], [1, 0xe0f2fe, 0.95]]);
  const u = cardEdge(p, 'neve-moldura', radius, tone, 0x38bdf8, (q, k) => {
    const white = radial(0.5, 0.2, 1.1, [[0, 0xffffff, 1], [0.7, 0xf0f9ff, 1], [1, 0xcfe4f8, 0.9]]);
    for (const [x0, x1, salt] of [[0, w * 0.4, 3], [w * 0.62, w, 7]] as const) {
      const n = Math.max(Math.round((x1 - x0) / (20 * k)), 3);
      for (let i = 0; i < n; i++) {
        const edge = Math.sin(((i + 0.5) / n) * PI) ** 0.6;
        q.fill((s) => s.ellipse(x0 + ((i + 0.5) / n) * (x1 - x0), 1.5 * k, (13 + hash(i, salt) * 8) * k, (4 + hash(i, salt + 1) * 4.5) * k * edge), white);
      }
      icicles(q, x0 + 12 * k, x1 - 12 * k, 4 * k, 15 * k, salt + 2);
    }
    crystal(q, 9 * k, h - 9 * k, 24 * k, 0.3, 0.8);
    crystal(q, w - 9 * k, h - 9 * k, 19 * k, 0.1, 0.7);
  });
  edgeSweep(p, t, 0.05, 0xe0f2fe, u);
  twinkles(p, 3, (i, n) => [(i === 1 ? w * 0.62 : 0) + hash(i * 3 + n, 3) * w * 0.38, (3 + hash(n, 4) * 5) * u], 9 * u, 80, t, 0xffffff, 0.5);
}

export function entrance(p: Pen, r: number, k: number): void {
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  sweep(p, r, k, 0xbae6fd, 0.35);
  burst(k, () => snow(p, 82, 89, 0, w, h, 2.2 * u, 1, 1), 0.35);
  glitter(p, k, 15, 90, 10 * u, [0xffffff, 0xbae6fd]);
  edgeFlash(p, r, k, 0xbae6fd);
}
