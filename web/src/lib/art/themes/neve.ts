import { Pen, clamp, cycle, grad, hash, linear, mix, polar, radial, solid, wave, PI } from '../pen';
import { cardEdge, each, edgeSweep, glowRing, plate, ridge, shade, starfield, twinkles } from '../kit';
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

const dusk = 0x11264c;
const windowLight = 0xffbc54;

function chalet(p: Pen) {
  // Chimney at (-13, -39), relative to the base of the front door.
  p.rect(-16, -39, 6, 21, 0, solid(0x743945, 1));
  p.rect(-17, -41, 8, 3, 1.5, solid(0xf7ffff, 1));
  p.rect(-19, -20, 47, 21, 0, grad(90, 0x733329, 1, 0x341e37, 1));
  p.poly([[-19, -18], [0, -36], [19, -18]], solid(0x773528, 1));
  for (let j = 0; j < 5; j++) p.rect(-19, -18 + 4 * j, 47, 1, 0, solid(0xffb258, 0.26));
  p.poly([[0, -36], [10, -36], [33, -16], [22, -16]], solid(0x84b2e9, 1));
  p.line([[-22, -15], [0, -34], [22, -15]], 5, solid(dusk, 1));
  p.line([[-22, -18], [0, -37], [22, -18], [32, -18]], 5, solid(0xf5ffff, 1));
  p.rect(-3.5, -13, 7, 13, 1, solid(0x391c2e, 1));
  p.rect(-2, -11, 4, 5, 0, solid(windowLight, 1));
  for (const [x, y] of [[-11, -9], [11, -9], [0, -23], [23, -9]]) {
    p.glow(x, y, 10, 0xff680e, 0.8);
    p.rect(x - 3, y - 3.5, 6, 7, 0.5, grad(180, 0xfff8ad, 1, 0xff9021, 1));
    p.rect(x - 0.5, y - 4, 1, 8, 0, solid(0x713122, 1));
    p.rect(x - 3, y - 0.5, 6, 1, 0, solid(0x713122, 1));
  }
}

function village(p: Pen, x: number, size: number) {
  const { w, h } = p;
  p.rect(0, 0, w, h, 0, linear(180, [[0, 0x080e39, 1], [0.38, 0x214886, 1], [0.68, 0x85ceec, 1], [1, 0x3261ac, 1]]));
  starfield(p, 78, 0, 0, w, h * 0.54, 44, 0.86);
  p.add(() => {
    for (let i = 0; i < 105; i++) {
      const v = i / 104;
      const y = 0.27 + 0.08 * Math.sin(v * 9) - 0.07 * Math.cos(v * 5);
      const length = 0.12 + 0.12 * hash(i, 5);
      const cx = v * w;
      p.poly([[cx, y * h], [cx + w / 60, (y + 0.01) * h], [cx + w / 25, (y - length) * h], [cx + w / 48, (y - length) * h]],
        grad(180, 0x70caff, 0, 0x19efac, 0.27));
    }
    p.blob(x - size * 0.4, h * 0.27, size * 1.2, h * 0.26, 0x01c4ac, 0.37);
  });
  const moon = x - size * 0.75;
  p.glow(moon, h * 0.24, size * 0.32, 0xb2eeff, 0.74);
  p.circle(moon, h * 0.24, size * 0.093, solid(0xfffbea, 1));
  for (let i = -4; i <= 2; i++) {
    const cx = x + size * (i * 0.75 + 0.38);
    const y = h * (0.31 + hash(i, 6) * 0.18);
    const base = h * 0.8;
    p.poly([[cx - size * 0.76, base], [cx, y], [cx + size * 0.72, base]], grad(180, 0xc3e6ff, 1, 0x4878bd, 1));
    p.poly([[cx, y], [cx + size * 0.72, base], [cx + size * 0.08, base],
      [cx + size * 0.18, y + size * 0.21], [cx + size * 0.05, y + size * 0.14]], solid(0x345394, 0.92));
  }
  forest(p, 0, w, h * 0.76, size * 0.26, 11, 0x163869);
  ridge(p, 0, w, (v) => h * 0.7 + size * 0.05 * Math.sin(v / size * 5), h, grad(180, 0xd7f6ff, 1, 0x7197dc, 1));
  for (const [dx, dy, scale] of [[-0.88, 0.76, 0.48], [-0.56, 0.8, 0.59], [0.53, 0.77, 0.46], [0, 0.87, 1]]) {
    p.placed(x + size * dx, h * dy, size * scale / 100, 0, chalet);
  }
  ridge(p, 0, w, (v) => h * 0.87 + size * 0.023 * Math.sin((v - x) / size * 8), h, grad(180, 0xf5ffff, 1, 0x99bdf5, 1));
  p.blob(x, h * 0.88, size * 0.23, size * 0.08, windowLight, 0.64);
  for (const [dx, height] of [[-1.3, 0.68], [-0.33, 0.43], [0.41, 0.57], [0.74, 0.8], [0.92, 0.56]]) {
    pine(p, x + dx * size, h * 0.94, size * height, 0x09294b);
  }
}

export function nameplate(p: Pen, r: number, t: number) {
  const { w, h } = p;
  const size = Math.min(h, w * 0.36);
  const x = p.flat ? w * 0.63 : w - 1.07 * size;
  const scene = (q: Pen) => village(q, x, size);
  let fade: (x: number) => number = () => 1;
  if (p.flat) p.stamp(p.sprite('neve-vila', w, h, scene), 0, 0);
  else fade = shade(plate(p, 'neve-alpes', [[0, 0x08142e, 0.42], [1, dusk, 1]], scene, [4, 1.95]));
  p.add(() => {
    p.blob(x + Math.sin(t * 0.46) * size * 0.46, h * 0.23, size * 0.8, size * 0.19, 0x45ffd5, 0.23 + 0.18 * wave(t));
    p.blob(x, h * 0.77, size * 0.27, size * 0.13, windowLight, 0.24 + wave(t * 2) * 0.15);
  });
  for (let i = 0; i < 8; i++) {
    const v = (t * 0.42 + i / 8) % 1;
    const dx = v * (0.21 + 0.06 * Math.sin(t * 2 - v * 7));
    p.blob(x - size * (0.13 + dx), h * 0.87 - size * (0.41 + v * 0.33),
      size * (0.035 + v * 0.095), size * (0.055 + v * 0.062), 0xeaf6ff, 0.58 * (1 - v));
  }
  snow(p, 23, 20, t, w, h, Math.max(size * 0.011, 0.55), 0.17, 0.82, fade);
  snow(p, 9, 30, t, w, h, Math.max(size * 0.021, 0.75), 0.25, 0.96, fade);
}

function snowman(p: Pen) {
  p.circle(0, 6, 10, grad(150, 0xffffff, 1, 0x9ac9fb, 1));
  p.rect(3, 1, 4, 11, 1, solid(0xe43639, 1));
  p.rect(-9, 0, 18, 4, 2, solid(0xff5344, 1));
  p.circle(0, -6, 8, solid(0xfcffff, 1));
  for (const x of [-4, 3]) p.circle(x, -6, 1.2, solid(dusk, 1));
  p.poly([[0, -5], [-7, -3], [0, -2]], solid(0xff8325, 1));
  p.circle(0, 8, 1.3, solid(dusk, 1));
  p.placed(0, -12, 1, 0.18, (q) => {
    q.rect(-7, -8, 14, 10, 5, solid(0xd62242, 1));
    q.rect(-9, -2, 18, 4, 2, solid(0xff6155, 1));
    q.circle(1, -9, 3, solid(0xffffff, 1));
  });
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
    glowRing(p, c, c, c + w * 0.5, w, (u) => cycle([0xffffff, 0x59ffdf, 0x437cc1, 0xe0f2fe, 0x38bdf8, 0xdbeafe], u + t * 0.03));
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
  p.placed(s * 0.96, s * 0.8, s * (small ? 0.012 : 0.0097), 0.14 + 0.06 * Math.sin(t * 1.7), snowman);
  if (!small) crystal(p, s * 0.02, s * 0.81, s * 0.12, t * 0.3, 0.95);
  p.translated(-s * 0.4, -s * 0.4, (q) => snow(q, small ? 3 : 8, 40, t, s * 1.8, s * 1.8, Math.max(s * 0.014, 0.6), 0.2, 0.9));
  twinkles(p, small ? 1 : 3, (i, n) => polar(c, c, -PI * (0.2 + hash(i * 3 + n, 5) * 0.6), c * (1.15 + hash(n + i, 6) * 0.2)), s * (small ? 0.16 : 0.1), 50, t, 0xffffff, 0.6);
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const back = p.sprite('neve-fundo', w, h, (q) => {
    q.rect(0, 0, w, h, 0, grad(155, 0x184574, 1, 0x08162e, 1));
    q.add(() => {
      q.blob(w * 0.85, h * 0.3, w * 0.5, h * 0.22, 0x7dd3fc, 0.2);
      q.blob(w * 0.5, h * 1.0, w * 0.9, h * 0.16, 0xbae6fd, 0.3);
      for (let i = 0; i < 12; i++) {
        const size = clamp(w * (0.02 + hash(i, 3) * 0.04), 3, 24);
        q.blob(w * hash(i, 1), h * (0.25 + hash(i, 2) * 0.75), size, size, 0xe0f2fe, 0.06 + hash(i, 4) * 0.08);
      }
    });
    const u = cardUnit(q);
    for (const [dx, height] of [[9, 70], [34, 37], [56, 23]]) {
      pine(q, w - dx * u, h - 6 * u, height * u, dusk);
    }
    ridge(q, 0, w, (x) => h - clamp(h * 0.035, 6, 18) * (0.6 + 0.4 * Math.sin((x / w) * 7 + 1)), h, linear(180, [[0, 0xffffff, 0.98], [1, 0xbfdbfe, 0.8]]), 4);
  }, 0.75);
  p.stamp(back, 0, 0);
  p.add(() => p.blob(w * 0.91, h * 0.32, w * 0.42, h * 0.22, 0x1fecc4, 0.15 + 0.09 * wave(t)));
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
