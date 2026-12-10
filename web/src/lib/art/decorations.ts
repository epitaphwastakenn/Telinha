// Animated avatar decorations (crates/app/src/ui/decorations.rs): vector art painted
// behind and in front of the avatar, scaled with it and driven by the time `t`.

import { byDecoration, decorationPending } from './registry';
import { cycle, fade, grad, hash, Pen, PI, polar, solid, TAU, wave, type Pt } from './pen';

/** (id stored on the profile, name shown in the editor) */
export const DECORATIONS: [string, string][] = [
  ['galaxia', 'Galáxia'], ['aurora', 'Aurora'], ['por-do-sol', 'Pôr do sol'], ['fogo', 'Fogo'], ['oceano', 'Oceano'],
  ['sakura', 'Sakura'], ['neon', 'Neon'], ['vagalumes', 'Vagalumes'], ['ouro', 'Ouro'], ['coracoes', 'Corações'],
  ['neve', 'Neve'], ['tempestade', 'Tempestade'], ['arcade', 'Arcade'], ['arco-iris', 'Arco-íris'], ['eclipse', 'Eclipse'],
  ['gatinho', 'Gatinho'], ['hacker', 'Hacker'], ['astrolabio', 'Astrolábio'], ['orbita', 'Órbita'], ['estrelas', 'Estrelas'], ['cristal', 'Cristal'],
  ['bolhas', 'Bolhas'],
];

/** How far the art may reach past the avatar, as a fraction of its size. */
export const MARGIN = 0.45;

export { decorationPending };

export function knownDecoration(id: string | null | undefined): string | null {
  if (!id) return null;
  return DECORATIONS.some(([key]) => key === id) ? id : null;
}

/** Paints decoration `id` for an avatar `s` wide whose top-left is the pen's origin. */
export function paintDecoration(id: string, p: Pen, front: boolean, s: number, t: number) {
  if (!(s >= 4)) return;
  const art = byDecoration(id);
  if (art) art.decoration(p, front, s, t);
  else others(id, p, front, s, t);
}

/** The borders that belong to no theme. */
function others(id: string, p: Pen, front: boolean, s: number, t: number) {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const ringR = c + w * 0.5;
  if (id === 'bolhas' && front) {
    for (let i = 0; i < 8; i++) {
      const life = (t * (0.4 + hash(i, 12) * 0.25) + hash(i, 13)) % 1;
      const side = hash(i, 14) * 1.1 - 0.05;
      const x = s * side + Math.sin(life * 8 + i) * w;
      const y = s * (1.05 - life * 1.35);
      const r = s * (0.05 + hash(i, 15) * 0.06) * (0.6 + life * 0.5);
      const alpha = fade(life);
      p.circle(x, y, r, solid(0x67e8f9, alpha * 0.18));
      p.ring(x, y, r, Math.max(s * 0.014, 0.7), 0xcffafe, alpha * 0.9);
      p.circle(x - r * 0.35, y - r * 0.35, r * 0.28, solid(0xffffff, alpha * 0.85));
    }
  } else if (id === 'bolhas') {
    p.glow(c, c, c * 1.35, 0x22d3ee, 0.3);
    p.conicRing(c, c, ringR, w * 0.8, (u) => [cycle([0x67e8f9, 0x0891b2, 0xa5f3fc, 0x0e7490], u + t * 0.15), 0.9]);
    for (let i = 0; i < 6; i++) {
      const [x, y] = polar(c, c, (i / 6) * TAU + t * 0.4, c + w * 1.9);
      const r = s * (0.035 + hash(i, 16) * 0.02);
      p.ring(x, y, r, Math.max(s * 0.012, 0.6), 0xa5f3fc, 0.7);
    }
  } else if (id === 'orbita') {
    // Two tilted orbits: the far half goes behind the photo, the near half in front.
    const orbits: [number, number, number][] = [[0.45, 1.1, 0x60a5fa], [-0.45, -0.8, 0xc084fc]];
    if (!front) {
      p.glow(c, c, c * 1.35, 0x3b82f6, 0.3);
      p.ring(c, c, c + w * 0.6, w * 0.6, 0x1e3a8a, 0.9);
    }
    for (const [tilt, speed, color] of orbits) {
      const [rx, ry] = [c * 1.38, c * 0.42];
      const [from, to] = front ? [0, PI] : [PI, TAU];
      const path = Pen.ellipsePoints(c, c, rx, ry, tilt, from, to, 32);
      p.line(path, Math.max(s * 0.014, 0.6), solid(0x93c5fd, front ? 0.55 : 0.35));
      const a = (((t * speed) % TAU) + TAU) % TAU;
      if (a < PI === front) {
        const sign = speed >= 0 ? 1 : -1;
        const tail = Pen.ellipsePoints(c, c, rx, ry, tilt, a - 0.9 * sign, a, 12);
        p.line(tail, Math.max(s * 0.03, 0.8), grad(90, color, 0, color, 0.6));
        const [x, y] = Pen.ellipsePoint(c, c, rx, ry, tilt, a);
        const r = s * 0.06;
        p.glow(x, y, r * 2.5, color, 0.8);
        p.circle(x, y, r, grad(150, 0xffffff, 1, color, 1));
      }
    }
  } else if (id === 'estrelas' && !front) {
    p.glow(c, c, c * 1.4, 0xfbbf24, 0.35);
    p.conicRing(c, c, ringR, w * 0.95, (u) => [cycle([0xfde68a, 0xf59e0b, 0xfbbf24, 0xfef3c7], u + t * 0.1), 1]);
  } else if (id === 'estrelas') {
    for (let i = 0; i < 7; i++) {
      const a = (i / 7) * TAU + t * 0.25;
      const [x, y] = polar(c, c, a, c + w * (1.9 + hash(i, 31) * 0.8));
      const twinkle = wave(t * (1.5 + hash(i, 32) * 2) + i) ** 2;
      const r = s * (0.07 + hash(i, 33) * 0.05) * (0.7 + twinkle * 0.4);
      p.glow(x, y, r * 2.2, 0xfbbf24, 0.3 + twinkle * 0.5);
      p.star(x, y, r, 0.45, 5, t * 0.3 + i, grad(180, 0xfffbeb, 1, 0xfbbf24, 1));
    }
  } else if (id === 'cristal' && !front) {
    p.glow(c, c, c * 1.45, 0x7dd3fc, 0.4);
    for (let i = 0; i < 10; i++) {
      const a = (i / 10) * TAU + hash(i, 34) * 0.3 + t * 0.05;
      const len = s * (0.14 + hash(i, 35) * 0.16);
      const root = c * 0.9;
      const spread = 0.16;
      const shimmer = 0.75 + 0.25 * wave(t * 2 + i);
      const shard: Pt[] = [
        polar(c, c, a - spread, root),
        polar(c, c, a - spread * 0.45, root + len * 0.55),
        polar(c, c, a, root + len + w),
        polar(c, c, a + spread * 0.45, root + len * 0.55),
        polar(c, c, a + spread, root),
      ];
      p.poly(shard, grad(135, 0xf0f9ff, shimmer, 0x38bdf8, 0.9));
      p.line([polar(c, c, a, root + w), polar(c, c, a, root + len + w * 0.6)], Math.max(s * 0.012, 0.5), solid(0xffffff, 0.6));
    }
    p.conicRing(c, c, ringR, w * 0.85, (u) => [cycle([0xe0f2fe, 0x7dd3fc, 0xc4b5fd, 0xbae6fd], u - t * 0.08), 1]);
  } else if (id === 'cristal') {
    for (let i = 0; i < 3; i++) {
      const life = (t * 0.9 + i / 3) % 1;
      const n = Math.max(0, Math.trunc(t * 0.9 + i / 3)) * 3 + i;
      const k = Math.max(0, Math.trunc(Math.floor(hash(n, 36) * 10)));
      const a = (k / 10) * TAU + hash(k, 34) * 0.3 + t * 0.05;
      const [x, y] = polar(c, c, a, c * 0.9 + s * (0.14 + hash(k, 35) * 0.16) + w);
      const glint = Math.sin(life * PI);
      p.glow(x, y, s * 0.1, 0xe0f2fe, glint * 0.8);
      p.sparkle(x, y, s * 0.075 * glint, 0.3, solid(0xffffff, glint));
    }
  }
}
