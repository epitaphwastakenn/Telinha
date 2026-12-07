// Ouro: a jeweled crown sending out turning beams of light over gold; a laurel wreath
// and the crown on the avatar; golden sparks rising through the card.

import { Pen, cycle, fade, grad, hash, polar, solid, wave, PI, FRAC_PI_2, type Pt } from '../pen';

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  p.rect(0, 0, w, h, r, grad(90, 0x1c1917, 0.12, 0x451a03, 0.9));
  p.rect(0, 0, w, h, r, grad(90, 0xd97706, 0, 0xf59e0b, 0.35));
  // The crown and the beams that come out of it, turning slowly with a shine running
  // around them.
  const bob = Math.sin(t * 1.2) * h * 0.03;
  const [kx, ky] = [w - r - h * 0.9, h * 0.8 + bob];
  const size = h * 0.62;
  const heart: Pt = [kx, ky - size * 0.42];
  p.glow(heart[0], heart[1], h * 1.2, 0xf59e0b, 0.35);
  p.beams(heart[0], heart[1], h * 1.15, 18, t, 0xfde68a, 0.85);
  p.glow(heart[0], heart[1], h * 0.55, 0xfde68a, 0.55 + wave(t * 1.5) * 0.15);
  // A shine sweeping across.
  const sweep = ((t * 0.3) % 1.7 - 0.35) * w;
  const skew = h * 0.5;
  p.poly([[sweep, 0], [sweep + h * 0.35, 0], [sweep + h * 0.35 - skew, h], [sweep - skew, h]], grad(90, 0xfffbeb, 0, 0xfffbeb, 0.28));
  p.crown(kx, ky, size, -0.08, grad(180, 0xfef3c7, 1, 0xd97706, 1), 0xf43f5e);
  // Glints on the crown's points.
  for (let k = 0; k < 3; k++) {
    const life = (t * 0.7 + k / 3) % 1;
    const tip: Pt = ([[-0.5, -0.7], [0, -0.88], [0.5, -0.7]] as Pt[])[k];
    const [x, y] = [kx + tip[0] * size, ky + tip[1] * size];
    const shine = Math.sin(life * PI) ** 3;
    p.sparkle(x, y, h * 0.12 * shine, life, solid(0xffffff, shine));
  }
  p.sparkles(6, 0.42, Infinity, [0.15, 0.65], 60, t, 0xfffbeb, 0xfbbf24);
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  // Width of the main ring, which hugs the photo from the outside.
  const w = Math.max(s * 0.07, 1.6);
  const ringR = c + w * 0.5;
  if (front) {
    const bob = Math.sin(t * 1.3) * s * 0.015;
    const base = s * 0.08 + bob;
    const size = s * 0.46;
    // Beams fanning out from behind the crown.
    p.beams(c, base - size * 0.42, s * 0.42, 14, t, 0xfde68a, 0.7);
    p.glow(c, base - s * 0.1, s * 0.3, 0xfbbf24, 0.55);
    p.crown(c, base, size, -0.1, grad(180, 0xfef3c7, 1, 0xd97706, 1), 0xf43f5e);
    const life = (t * 0.6) % 1;
    const [x, y] = polar(c, c, -FRAC_PI_2 + 0.9 + life * 2.5, c + w * 0.5);
    const k = Math.sin(life * PI);
    p.glow(x, y, s * 0.09, 0xfffbeb, k * 0.7);
    p.sparkle(x, y, s * 0.07 * k, 0, solid(0xffffff, k));
  } else {
    p.glow(c, c, c * 1.45, 0xfbbf24, 0.4);
    p.conicRing(c, c, ringR, w * 1.05, (u) => [cycle([0xfef3c7, 0xf59e0b, 0xb45309, 0xfde68a], u - t * 0.25), 1]);
    // Laurel wreath climbing both sides from the bottom.
    for (const side of [-1, 1]) {
      const stem: Pt[] = [];
      for (let i = 0; i <= 20; i++) stem.push(polar(c, c, FRAC_PI_2 + side * (0.35 + (i / 20) * 2.2), c + w * 1.7));
      p.line(stem, Math.max(s * 0.018, 0.6), solid(0xb45309, 1));
      for (let k = 0; k < 7; k++) {
        const a = FRAC_PI_2 + side * (0.45 + k * 0.3);
        const along = a + side * FRAC_PI_2;
        const [x, y] = polar(c, c, a, c + w * 1.7);
        for (const out of [-1, 1]) {
          const rot = along + out * 0.55 * side;
          const len = s * (0.15 - k * 0.008);
          p.leaf(x, y, len, len * 0.36, rot, grad(135, 0xfef3c7, 1, 0xd97706, 1));
        }
      }
    }
  }
}

export function ambience(p: Pen, _radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  for (let i = 0; i < 9; i++) {
    const life = (t * (0.07 + hash(i, 23) * 0.06) + hash(i, 24)) % 1;
    const x = w * (0.05 + hash(i, 25) * 0.9) + Math.sin(life * 5 + i) * 8;
    const y = h * (1.05 - life * 1.1);
    const alpha = fade(life);
    p.glow(x, y, 9, 0xfbbf24, alpha * 0.4);
    p.sparkle(x, y, 3 + hash(i, 26) * 3, life * 2, solid(0xfef3c7, alpha * 0.7));
  }
}
