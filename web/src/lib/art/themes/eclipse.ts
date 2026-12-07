// Eclipse: the moon's black disk over the sun, its pearly corona streaming out, pink
// prominences at the rim and the diamond ring flaring now and then.

import { Pen, PI, TAU, bezier, cssAngle, grad, hash, polar, remEuclid, solid, wave } from '../pen';
import type { Pt } from '../pen';

const F32_MAX = 3.4028234663852886e38;

/** The diamond ring flaring every few seconds: about 0.3 at rest, up to 1.3 at the peak. */
function flare(t: number): number {
  const cyc = remEuclid(t * 0.14 + 0.35, 1);
  return 0.3 + Math.exp(-(((cyc - 0.08) / 0.045) ** 2)) * 0.7 + Math.exp(-(((cyc - 0.1) / 0.16) ** 2)) * 0.3;
}

/**
 * A streamer of the corona leaving the limb (radius `rr`) at angle `a`: a wide helmet at
 * the base narrowing to a point `len` out, bent a little sideways.
 */
function streamer(p: Pen, cx: number, cy: number, rr: number, a: number, len: number, half: number, bend: number, color: number, alpha: number) {
  if (!(len > 0.5 && alpha > 0.01)) {
    return;
  }
  const tip = polar(cx, cy, a + bend, rr + len);
  const outline = bezier(
    polar(cx, cy, a - half, rr),
    polar(cx, cy, a - half * 1.05, rr + len * 0.3),
    polar(cx, cy, a - half * 0.2 + bend * 0.6, rr + len * 0.62),
    tip,
    9,
  );
  outline.push(
    ...bezier(tip, polar(cx, cy, a + half * 0.2 + bend * 0.6, rr + len * 0.62), polar(cx, cy, a + half * 1.05, rr + len * 0.3), polar(cx, cy, a + half, rr), 9).slice(1),
  );
  p.poly(outline, grad(cssAngle(Math.cos(a), Math.sin(a)), color, alpha, color, 0));
}

/**
 * The corona around a disk of radius `rr`: long streamers along the tilted equator,
 * short plumes at the poles, breathing slowly.
 */
function corona(p: Pen, cx: number, cy: number, rr: number, scale: number, axis: number, t: number, alpha: number, count: number) {
  for (let i = 0; i < count; i++) {
    const a = axis + (i / count) * TAU + (hash(i, 5) - 0.5) * 0.3;
    const equator = Math.abs(Math.cos(a - axis));
    const len = scale * (0.35 + 1.8 * equator ** 3 + hash(i, 6) * 0.5) * (0.9 + 0.1 * wave(t * 0.6 + i * 1.3));
    const half = 0.1 + 0.13 * equator;
    const bend = (hash(i, 7) - 0.5) * 0.3 + Math.sin(t * 0.2 + i) * 0.03;
    streamer(p, cx, cy, rr, a, len * 1.15, half * 1.35, bend, 0xfde68a, alpha * (0.16 + 0.12 * equator));
    streamer(p, cx, cy, rr, a, len, half * 0.8, bend, 0xfffbeb, alpha * (0.3 + 0.2 * equator));
  }
}

/** An arch of glowing gas standing on the limb (radius `rr`) at angle `a`. */
function prominence(p: Pen, cx: number, cy: number, rr: number, a: number, size: number, width: number, flicker: number, alpha: number) {
  const spread = Math.min(size / Math.max(rr, 1), 0.5);
  const rise = size * (1.1 + 0.35 * flicker);
  const arch = bezier(
    polar(cx, cy, a - spread * 0.5, rr),
    polar(cx, cy, a - spread * 0.85, rr + rise),
    polar(cx, cy, a + spread * 0.75, rr + rise * 1.1),
    polar(cx, cy, a + spread * 0.5, rr),
    12,
  );
  const [x, y] = polar(cx, cy, a, rr + rise * 0.5);
  p.glow(x, y, size * 1.6, 0xf43f5e, alpha * 0.45);
  p.line(arch, width, solid(0xfb7185, alpha * 0.9));
  p.line(arch, Math.max(width * 0.4, 0.4), solid(0xffe4e6, alpha * 0.85));
}

/**
 * The diamond ring: one blinding bead of sunlight on the rim, with Baily's beads trailing
 * along it and a long flare streak.
 */
function diamond(p: Pen, cx: number, cy: number, rr: number, a: number, size: number, streak: number, t: number, bright: number) {
  const [x, y] = polar(cx, cy, a, rr);
  for (let b = 0; b < 4; b++) {
    const twinkle = wave(t * 3 + b * 1.7);
    const [bx, by] = polar(cx, cy, a + 0.16 + b * 0.13, rr);
    p.circle(bx, by, size * 0.07 * (0.6 + twinkle * 0.5), solid(0xfffbeb, (0.45 + 0.5 * twinkle) * (1 - b * 0.2)));
  }
  p.glow(x, y, size * 2.6 * Math.max(bright, 0.4), 0xfde68a, 0.45 * Math.min(bright, 1));
  p.glow(x, y, size * 1.2, 0xffffff, 0.8);
  if (streak > 1) {
    const thick = Math.max(size * 0.06, 0.6);
    p.line([[x - streak, y], [x, y]], thick, grad(90, 0xfde68a, 0, 0xfffbeb, 0.7 * Math.min(bright, 1)));
    p.line([[x, y], [x + streak * 0.6, y]], thick, grad(90, 0xfffbeb, 0.7 * Math.min(bright, 1), 0xfde68a, 0));
  }
  const spike = size * (0.55 + 0.4 * bright);
  const th = Math.max(spike * 0.08, 0.35);
  for (const rot of [PI / 4, -PI / 4]) {
    const [s, c] = [Math.sin(rot), Math.cos(rot)];
    const pt = (u: number, v: number): Pt => [x + u * c - v * s, y + u * s + v * c];
    p.poly([pt(-spike, 0), pt(0, -th), pt(spike, 0), pt(0, th)], solid(0xfffbeb, 0.7));
  }
  p.sparkle(x, y, size * (0.75 + 0.3 * bright), 0, solid(0xffffff, 1));
  p.circle(x, y, size * 0.16, solid(0xffffff, 1));
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const er = h * 0.26;
  const [ex, ey] = [w - r * 0.4 - h * 1.25, h * 0.5];
  const pulse = wave(t * 0.9);
  const bright = flare(t);
  // The darkened sky, warm close to the sun.
  // (Gradients between near-black colors punch see-through seams into the window on
  // the GPU once other layers stack over them, so the darkest stops stay above ~0x12.)
  p.plate(r, grad(90, 0x1c1712, 0.22, 0x120e0a, 0.96));
  const x0 = ex - h * 2.4;
  p.rect(x0, 0, w - x0, h, r, grad(90, 0x78350f, 0, 0x78350f, 0.3));
  for (let i = 0; i < 22; i++) {
    const x = w * (0.26 + hash(i, 1) * 0.72);
    const y = h * (0.06 + hash(i, 2) * 0.88);
    const inset = p.inset(x, r);
    const close = Math.sqrt((x - ex) ** 2 + (y - ey) ** 2) < er * 2.2;
    if (y < inset + 1 || y > h - inset - 1 || close) {
      continue;
    }
    const twinkle = wave(t * (0.8 + hash(i, 3) * 2) + i * 1.7) ** 3;
    const reveal = Math.min(Math.max((x / w - 0.24) / 0.2, 0), 1);
    p.circle(x, y, 0.4 + hash(i, 4) * 0.55 + twinkle * 0.3, solid(0xfef3c7, (0.2 + twinkle * 0.7) * reveal));
  }
  // Faint beams reaching far out, turning very slowly.
  const reachLimit = (a: number): number => {
    const [dx, dy] = [Math.cos(a), Math.sin(a)];
    let reach = F32_MAX;
    if (dy < -0.01) {
      reach = Math.min(reach, ey / -dy);
    } else if (dy > 0.01) {
      reach = Math.min(reach, (h - ey) / dy);
    }
    if (dx > 0.01) {
      reach = Math.min(reach, (w - r - ex) / dx);
    } else if (dx < -0.01) {
      reach = Math.min(reach, (ex - w * 0.3) / -dx);
    }
    return reach;
  };
  for (let i = 0; i < 12; i++) {
    const a = (i / 12) * TAU + t * 0.015 + hash(i, 8) * 0.25;
    const reach = Math.min(h * (1.3 + hash(i, 9) * 1.2), reachLimit(a));
    if (reach < er * 1.5) {
      continue;
    }
    const half = 0.012 + hash(i, 10) * 0.012;
    const shine = 0.4 + 0.6 * wave(t * 0.5 + i * 1.9);
    p.poly(
      [polar(ex, ey, a - half * 3, er), polar(ex, ey, a + half * 3, er), polar(ex, ey, a + half, reach), polar(ex, ey, a - half, reach)],
      grad(cssAngle(Math.cos(a), Math.sin(a)), 0xfde68a, 0.32 * shine, 0xfde68a, 0),
    );
  }
  // The corona: outer glow, streamers, then the pearly inner light.
  p.glow(ex, ey, er * 4, 0xd97706, 0.35 + pulse * 0.08);
  p.glow(ex, ey, er * 2.5, 0xfef3c7, 0.42 + pulse * 0.1);
  const axis = -0.35 + Math.sin(t * 0.03) * 0.05;
  corona(p, ex, ey, er * 0.96, er, axis, t, 0.75, 14);
  p.glow(ex, ey, er * 1.6, 0xffffff, 0.65 + bright * 0.1);
  // The moon, faintly lit by earthshine, and the thin bright chromosphere around it.
  p.circle(ex, ey, er, grad(135, 0x221e1b, 1, 0x0e0d0c, 1));
  p.arc(ex, ey, er * 0.88, PI * 0.55, PI * 1.05, er * 0.07, solid(0x78716c, 0.16));
  const rim = Math.max(er * 0.06, 0.9);
  p.ring(ex, ey, er + rim, rim, 0xfffbeb, 0.95);
  // Prominences: two arches and a little flame.
  [2.25, 3.75].forEach((da, k) => {
    const flicker = wave(t * (1.2 + k * 0.5) + k * 2);
    prominence(p, ex, ey, er + rim * 0.5, axis + da, er * 0.2, Math.max(er * 0.07, 0.8), flicker, 0.9);
  });
  const fa = axis + 5.2;
  const lick = wave(t * 2.3);
  const [fx, fy] = polar(ex, ey, fa, er + rim * 0.3);
  p.flame(fx, fy, Math.cos(fa), Math.sin(fa), er * (0.24 + 0.08 * lick), er * 0.12, grad(cssAngle(Math.cos(fa), Math.sin(fa)), 0xfb7185, 0.95, 0xfda4af, 0.2));
  // The diamond ring, with its flare streak.
  const da = -0.95 + Math.sin(t * 0.08) * 0.08;
  diamond(p, ex, ey, er + rim * 0.5, da, h * 0.22, h * (0.8 + 1.4 * bright), t, bright);
  // Golden dust drifting in the dark.
  for (let i = 0; i < 8; i++) {
    const u = remEuclid(hash(i, 20) + t * (0.004 + hash(i, 21) * 0.005), 1);
    const x = w * (0.34 + u * 0.62);
    const y = h * (0.12 + hash(i, 22) * 0.76) + Math.sin(t * 0.5 + i) * h * 0.03;
    const edge = Math.min(Math.max(Math.min(u / 0.12, (1 - u) / 0.12), 0), 1);
    const a = (0.25 + 0.35 * wave(t * 1.3 + i * 2)) * edge;
    p.glow(x, y, h * 0.07, 0xf59e0b, a * 0.5);
    p.circle(x, y, Math.max(h * 0.011, 0.5), solid(0xfef3c7, a));
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  // The moon's edge: a dark ring hugging the photo, then the bright chromosphere.
  const limb = c + w * 0.5;
  const rim = Math.max(w * 0.3, 0.6);
  const bright = flare(t);
  if (!front) {
    const pulse = wave(t * 1.1);
    p.glow(c, c, c * 2.05, 0xb45309, 0.32 + pulse * 0.08);
    p.glow(c, c, c * 1.5, 0xfde68a, 0.4 + pulse * 0.1 + bright * 0.06);
    // Faint long beams.
    for (let i = 0; i < 10; i++) {
      const a = (i / 10) * TAU + t * 0.02 + hash(i, 8) * 0.3;
      const reach = limb + w * (3.2 + hash(i, 9) * 1.4);
      const half = 0.02 + hash(i, 10) * 0.015;
      const shine = 0.4 + 0.6 * wave(t * 0.5 + i * 1.9);
      p.poly(
        [polar(c, c, a - half * 2.5, limb), polar(c, c, a + half * 2.5, limb), polar(c, c, a + half, reach), polar(c, c, a - half, reach)],
        grad(cssAngle(Math.cos(a), Math.sin(a)), 0xfde68a, 0.4 * shine, 0xfde68a, 0),
      );
    }
    const axis = -0.4 + Math.sin(t * 0.04) * 0.06;
    corona(p, c, c, limb * 0.97, w * 1.9, axis, t, 0.8, 14);
    p.glow(c, c, limb * 1.25, 0xffffff, 0.5);
    p.ring(c, c, limb, limb - c + 0.6, 0x14100c, 1);
    p.ring(c, c, limb + rim + w * 0.7, w * 0.7, 0xfffbeb, 0.18);
    p.ring(c, c, limb + rim, rim, 0xfffbeb, 0.95);
    [2.3, 3.9].forEach((da, k) => {
      const flicker = wave(t * (1.2 + k * 0.5) + k * 2);
      prominence(p, c, c, limb + rim * 0.5, axis + da, w * 0.75, Math.max(w * 0.28, 0.6), flicker, 0.9);
    });
    const fa = axis + 5.3;
    const [fx, fy] = polar(c, c, fa, limb + rim * 0.3);
    p.flame(fx, fy, Math.cos(fa), Math.sin(fa), w * (0.9 + 0.3 * wave(t * 2.3)), w * 0.45, grad(cssAngle(Math.cos(fa), Math.sin(fa)), 0xfb7185, 0.95, 0xfda4af, 0.2));
  } else {
    // The diamond ring on the upper right of the rim.
    const da = -0.8 + Math.sin(t * 0.1) * 0.08;
    diamond(p, c, c, limb + rim * 0.5, da, s * 0.12, s * 0.3 * bright, t, bright);
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Warm stars.
  for (let i = 0; i < 34; i++) {
    const [x, y] = [w * hash(i, 1), h * hash(i, 2)];
    const inset = p.inset(x, radius);
    if (y < inset + 1 || y > h - inset - 1) {
      continue;
    }
    const twinkle = wave(t * (0.8 + hash(i, 3) * 2) + i * 1.7) ** 3;
    p.circle(x, y, 0.45 + hash(i, 4) * 0.7, solid(0xfef3c7, 0.1 + twinkle * 0.42));
  }
  // A second eclipse rising past the lower right corner: a ring of light, a hint of
  // corona and the diamond flashing on it.
  const size = Math.max(Math.min(w, h) * 0.3, 4);
  const [cx, cy] = [w + size * 0.25, h + size * 0.3];
  const axis = -2.4;
  const [gx, gy] = polar(cx, cy, axis, size);
  p.glowBox(gx, gy, size * 0.9, size * 0.6, 0xb45309, 0.13);
  corona(p, cx, cy, size, size * 0.35, axis, t, 0.18, 10);
  // The disk, cut by the card's rounded corner.
  const disk = (x: number) => cy - Math.sqrt(Math.max(size * size - (x - cx) ** 2, 0));
  p.band(cx - size, w, radius, disk, () => h, solid(0x14100c, 0.55));
  p.arc(cx, cy, size + 0.8, PI * 1.02, PI * 1.48, 1.4, solid(0xfffbeb, 0.35));
  const da = PI * 1.25 + Math.sin(t * 0.05) * 0.1;
  const bright = flare(t);
  const [dx, dy] = polar(cx, cy, da, size + 0.8);
  const inset = p.inset(dx, radius);
  if (dx > radius && dx < w - radius && dy > inset && dy < h - inset) {
    p.glow(dx, dy, 18 * bright, 0xfde68a, 0.3);
    p.sparkle(dx, dy, 5 + 4 * bright, 0, solid(0xffffff, 0.75));
  }
  // Long beams of light raking across from the upper right, very faint.
  const [ox, oy] = [w - radius * 2, radius * 2];
  for (let i = 0; i < 6; i++) {
    const a = 1.9 + i * 0.17 + Math.sin(t * 0.04 + i) * 0.03;
    const len = h * (0.75 + hash(i, 11) * 0.4);
    const half = 0.025 + hash(i, 12) * 0.02;
    const shine = 0.4 + 0.6 * wave(t * 0.35 + i * 1.4);
    p.poly(
      [polar(ox, oy, a - half * 0.3, 0), polar(ox, oy, a + half * 0.3, 0), polar(ox, oy, a + half, len), polar(ox, oy, a - half, len)],
      grad(cssAngle(Math.cos(a), Math.sin(a)), 0xfde68a, 0.07 * shine, 0xfde68a, 0),
    );
  }
  // Golden dust drifting.
  for (let i = 0; i < 12; i++) {
    const u = remEuclid(hash(i, 20) + t * (0.004 + hash(i, 21) * 0.004), 1);
    const x = radius + (w - radius * 2) * u;
    const y = h * (0.12 + hash(i, 22) * 0.78) + Math.sin(t * 0.4 + i) * 6;
    const edge = Math.min(Math.max(Math.min(u / 0.1, (1 - u) / 0.1), 0), 1);
    const a = (0.14 + 0.2 * wave(t * 1.1 + i * 2)) * edge;
    p.glow(x, y, 6, 0xf59e0b, a * 0.6);
    p.circle(x, y, 0.75, solid(0xfef3c7, a * 1.4));
  }
}
