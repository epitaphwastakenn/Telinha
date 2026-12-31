// Animated avatar decorations (crates/app/src/ui/decorations.rs): vector art painted
// behind and in front of the avatar, scaled with it and driven by the time `t`.

import { byDecoration, decorationPending } from './registry';
import { bucket, each, glowRing } from './kit';
import { splitHue } from './variant';
import { fade, grad, hash, linear, mix, Pen, PI, polar, radial, solid, TAU, wave, type Pt } from './pen';

/** (id stored on the profile, name shown in the editor) */
export const DECORATIONS: [string, string][] = [
  ['galaxia', 'Galáxia'], ['aurora', 'Aurora'], ['por-do-sol', 'Pôr do sol'], ['fogo', 'Fogo'], ['oceano', 'Oceano'],
  ['sakura', 'Sakura'], ['neon', 'Neon'], ['vagalumes', 'Vagalumes'], ['ouro', 'Ouro'], ['coracoes', 'Corações'],
  ['neve', 'Neve'], ['tempestade', 'Tempestade'], ['arcade', 'Arcade'], ['arco-iris', 'Arco-íris'], ['eclipse', 'Eclipse'],
  ['gatinho', 'Gatinho'], ['hacker', 'Hacker'], ['astrolabio', 'Astrolábio'], ['prisma', 'Prisma'], ['outono', 'Outono'], ['rosas', 'Rosas'],
  ['ressonancia', 'Ressonância'],
  ['orbita', 'Órbita'], ['estrelas', 'Estrelas'], ['cristal', 'Cristal'],
  ['bolhas', 'Bolhas'],
];

/** How far the art may reach past the avatar, as a fraction of its size. */
export const MARGIN = 0.45;

export { decorationPending };

export function knownDecoration(id: string | null | undefined): string | null {
  if (!id) return null;
  const [base] = splitHue(id);
  return DECORATIONS.some(([key]) => key === base) ? id : null;
}

/** Paints decoration `id` for an avatar `s` wide whose top-left is the pen's origin. */
export function paintDecoration(id: string, p: Pen, front: boolean, s: number, t: number) {
  if (!(s >= 4)) return;
  const [base, turn] = splitHue(id);
  const art = byDecoration(base);
  const hue = p.hue;
  p.hue = turn;
  if (art) art.decoration(p, front, s, t);
  else others(base, p, front, s, t);
  p.hue = hue;
}

const bubbleRing = [0xcffafe, 0x67e8f9, 0x0891b2, 0xa5f3fc, 0x22d3ee, 0x0e7490];
const orbitRing = [0xdbeafe, 0x60a5fa, 0x6366f1, 0xc084fc, 0x93c5fd, 0x818cf8];
const starRing = [0xfffbeb, 0xfde68a, 0xf59e0b, 0xfef3c7, 0xfbbf24, 0xd97706];
const crystalRing = [0xffffff, 0xbae6fd, 0x7dd3fc, 0xc4b5fd, 0xe0f2fe, 0x38bdf8];

const shardStep = 0.04;
const shimmerFade: [number, number][] = [[0, 1], [0.25, 0.9036], [0.5, 0.7576], [0.75, 0.5102], [0.9, 0.2577], [1, 0]];

function shard(c: number, s: number, w: number, i: number, turn: number): { a: number; len: number; tip: Pt; left: Pt; right: Pt; root: number } {
  const a = (i / 10) * TAU + hash(i, 34) * 0.3 + turn;
  const len = s * (0.14 + hash(i, 35) * 0.16);
  const root = c * 0.9;
  return { a, len, root, tip: polar(c, c, a, root + len + w), left: polar(c, c, a - 0.072, root + len * 0.55), right: polar(c, c, a + 0.072, root + len * 0.55) };
}

function shards(p: Pen, c: number, s: number, w: number, t: number) {
  const step = Math.round((t * 0.05) / shardStep);
  const turn = step * shardStep;
  const rest = t * 0.05 - turn;
  const m = s * 0.86;
  const sheet = (key: string, draw: (q: Pen, i: number) => void) => p.sprite(`${key}|${step}`, m * 2, m * 2, (q) => q.translated(m - c, m - c, () => {
    for (let i = 0; i < 10; i++) draw(q, i);
  }), 2);
  const face = (i: number): Pt[] => {
    const { a, root, left, tip } = shard(c, s, w, i, turn);
    return [polar(c, c, a - 0.16, root), left, tip, polar(c, c, a, root)];
  };
  const body = sheet('cristal-corpo', (q, i) => {
    const { a, root, tip, right } = shard(c, s, w, i, turn);
    q.poly(face(i), grad(135, 0xffffff, 0.75, 0x7dd3fc, 0.92));
    q.poly([polar(c, c, a, root), tip, right, polar(c, c, a + 0.16, root)], grad(135, 0xbae6fd, 0.95, 0x4f6fe0, 0.9));
  });
  const shine = sheet('cristal-brilho', (q, i) => q.poly(face(i), linear(135, shimmerFade.map(([at, alpha]) => [at, mix(0xffffff, 0x7dd3fc, at), alpha]))));
  const edges: Pt[][] = [];
  p.add((q) => {
    for (let i = 0; i < 10; i++) {
      const { a, root, tip, len } = shard(c, s, w, i, t * 0.05);
      edges.push([polar(c, c, a, root + w), tip]);
      q.glow(tip[0], tip[1], len * 0.7, 0x7dd3fc, 0.3 * (0.75 + 0.25 * wave(t * 2 + i)));
    }
  });
  p.stampAt(body, c, c, 1, rest);
  for (let i = 0; i < 10; i++) {
    const points = face(i);
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const [x, y] of points) [x0, y0, x1, y1] = [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y)];
    p.part(shine, [x0 - 1 + m - c, y0 - 1 + m - c, x1 - x0 + 2, y1 - y0 + 2], [m, m], c, c, 1, 1, rest, wave(t * 2 + i));
  }
  p.add((q) => edges.forEach((edge) => q.line(edge, Math.max(s * 0.012, 0.5), solid(0xffffff, 0.7))));
}

/** The borders that belong to no theme. */
function others(id: string, p: Pen, front: boolean, s: number, t: number) {
  const c = s / 2;
  const w = Math.max(s * 0.075, 1.8);
  const ringR = c + w * 0.5;
  const small = s < 40;
  if (id === 'bolhas' && front) {
    each(small ? 4 : 8, 12, t, 0.16, (life, i, seed) => {
      const x = s * (hash(seed, 14) * 1.3 - 0.15) + Math.sin(life * 8 + i) * w;
      const y = s * (1.25 - life * 1.55);
      const r = s * (0.045 + hash(seed, 15) * 0.07) * (0.6 + life * 0.5);
      const alpha = fade(life);
      p.add((q) => q.glow(x, y, r * 2, 0x22d3ee, alpha * 0.35));
      const film = (q: Pen, cx: number, cy: number, size: number, k: number) => q.circle(cx, cy, size, radial(0.5, 0.5, 1, [[0, 0x67e8f9, k * 0.06], [0.7, 0x67e8f9, k * 0.2], [0.93, 0xcffafe, k * 0.95], [1, 0xffffff, k * 0.3]]));
      const base = bucket(r);
      if (s < 80) p.stampAt(p.sprite('bolhas-bolha', base * 2 + 2, base * 2 + 2, (q) => film(q, base + 1, base + 1, base, 1), 2), x, y, r / base, 0, alpha);
      else film(p, x, y, r, alpha);
      p.add((q) => q.blob(x - r * 0.36, y - r * 0.38, r * 0.3, r * 0.2, 0xffffff, alpha * 0.9, -0.7));
    });
  } else if (id === 'bolhas') {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x0e7490, 0.5);
      q.blob(c, c, c * 1.4, c * 1.4, 0x67e8f9, 0.1 + 0.06 * wave(t));
    });
    glowRing(p, c, c, ringR, w, bubbleRing, t * 0.06);
  } else if (id === 'orbita') {
    const orbits: [number, number, number][] = [[0.45, 1.1, 0x60a5fa], [-0.45, -0.8, 0xc084fc]];
    const width = Math.max(s * 0.014, 0.7);
    if (!front) {
      p.add((q) => {
        q.blob(c, c, c * 1.8, c * 1.8, 0x1d4ed8, 0.45);
        q.blob(c, c, c * 1.4, c * 1.4, 0xc084fc, 0.08 + 0.05 * wave(t));
      });
    }
    for (const [tilt, speed, color] of orbits) {
      const [rx, ry] = [c * 1.42, c * 0.44];
      const [from, to] = front ? [0, PI] : [PI, TAU];
      const path = (q: Pen, wide: number, tone: number, alpha: number) => q.line(Pen.ellipsePoints(c, c, rx, ry, tilt, from, to, 32), wide, solid(tone, alpha));
      const name = `orbita|${front}|${tilt}`;
      p.add((q) => q.still(`${name}|luz`, -s * 0.3, -s * 0.3, s * 1.6, s * 1.6, (z) => path(z, width * 3.2, color, front ? 0.22 : 0.12)));
      p.still(name, -s * 0.3, -s * 0.3, s * 1.6, s * 1.6, (q) => path(q, width, mix(color, 0xffffff, 0.55), front ? 0.9 : 0.5));
      const a = (((t * speed) % TAU) + TAU) % TAU;
      if (a < PI === front) {
        const sign = speed >= 0 ? 1 : -1;
        const tail = Pen.ellipsePoints(c, c, rx, ry, tilt, a - 0.9 * sign, a, 12);
        p.add((q) => q.line(tail, Math.max(s * 0.034, 0.9), grad(90, color, 0, color, 0.7)));
        const [x, y] = Pen.ellipsePoint(c, c, rx, ry, tilt, a);
        const r = s * (small ? 0.07 : 0.055);
        p.add((q) => q.glow(x, y, r * 3, color, 0.85));
        p.ball(x, y, r, [[0, 0xffffff, 1], [0.5, color, 1], [1, color, 1]]);
      }
    }
    if (!front) glowRing(p, c, c, ringR, w, orbitRing, t * 0.05);
  } else if (id === 'estrelas' && !front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0xb45309, 0.45);
      q.blob(c, c, c * 1.4, c * 1.4, 0xfbbf24, 0.1 + 0.06 * wave(t));
    });
    glowRing(p, c, c, ringR, w, starRing, t * 0.05);
  } else if (id === 'estrelas') {
    const n = small ? 4 : 7;
    for (let i = 0; i < n; i++) {
      const a = (i / n) * TAU + t * 0.25;
      const [x, y] = polar(c, c, a, c + w * (1.9 + hash(i, 31) * 1.2));
      const twinkle = wave(t * (1.5 + hash(i, 32) * 2) + i) ** 2;
      const r = s * (0.07 + hash(i, 33) * 0.05) * (0.7 + twinkle * 0.4);
      p.add((q) => q.glow(x, y, r * 2.6, 0xfbbf24, 0.3 + twinkle * 0.5));
      p.star(x, y, r, 0.46, 5, t * 0.3 + i, radial(0.4, 0.35, 1.2, [[0, 0xffffff, 1], [0.5, 0xfde68a, 1], [1, 0xf59e0b, 1]]));
      p.glint(x, y, r * 1.5 * twinkle, 0xfffbeb, twinkle * 0.9, 0.3);
    }
  } else if (id === 'cristal' && !front) {
    p.add((q) => {
      q.blob(c, c, c * 1.8, c * 1.8, 0x0369a1, 0.45);
      q.blob(c, c, c * 1.4, c * 1.4, 0xbae6fd, 0.1 + 0.06 * wave(t));
    });
    if (s < 80) shards(p, c, s, w, t);
    else for (let i = 0; i < 10; i++) {
      const a = (i / 10) * TAU + hash(i, 34) * 0.3 + t * 0.05;
      const len = s * (0.14 + hash(i, 35) * 0.16);
      const root = c * 0.9;
      const spread = 0.16;
      const shimmer = 0.75 + 0.25 * wave(t * 2 + i);
      const tip = polar(c, c, a, root + len + w);
      const [left, right] = [polar(c, c, a - spread * 0.45, root + len * 0.55), polar(c, c, a + spread * 0.45, root + len * 0.55)];
      p.add((q) => q.glow(tip[0], tip[1], len * 0.7, 0x7dd3fc, 0.3 * shimmer));
      p.poly([polar(c, c, a - spread, root), left, tip, polar(c, c, a, root)], grad(135, 0xffffff, shimmer, 0x7dd3fc, 0.92));
      p.poly([polar(c, c, a, root), tip, right, polar(c, c, a + spread, root)], grad(135, 0xbae6fd, 0.95, 0x4f6fe0, 0.9));
      p.add((q) => q.line([polar(c, c, a, root + w), tip], Math.max(s * 0.012, 0.5), solid(0xffffff, 0.7)));
    }
    glowRing(p, c, c, ringR, w, crystalRing, -t * 0.05);
  } else if (id === 'cristal') {
    for (let i = 0; i < 3; i++) {
      const life = (t * 0.9 + i / 3) % 1;
      const n = Math.max(0, Math.trunc(t * 0.9 + i / 3)) * 3 + i;
      const k = Math.max(0, Math.trunc(Math.floor(hash(n, 36) * 10)));
      const a = (k / 10) * TAU + hash(k, 34) * 0.3 + t * 0.05;
      const [x, y] = polar(c, c, a, c * 0.9 + s * (0.14 + hash(k, 35) * 0.16) + w);
      const glint = Math.sin(life * PI);
      p.glint(x, y, s * 0.13 * glint, 0xe0f2fe, glint, 0.3);
    }
  }
}
