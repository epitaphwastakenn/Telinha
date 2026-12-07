// Pôr do sol: a big sun sinking behind layered hills, soft rays fanning across a dusk
// sky, clouds lit from below, birds flying home and warm motes floating in the air.

import { Pen, bezier, circlePoints, cssAngle, fade, grad, hash, mix, polar, solid, wave, clamp, remEuclid, PI, TAU, FRAC_PI_2, type Paint, type Pt } from '../pen';

/** A bird `s` wide gliding at (x, y), its wings beating with `flap` (-1..1). */
function bird(p: Pen, x: number, y: number, s: number, flap: number, color: number, alpha: number): void {
  if (!(s >= 1 && alpha > 0.01) || !Number.isFinite(x) || !Number.isFinite(y)) return;
  const lift = flap * s * 0.42;
  const tipL: Pt = [x - s, y - s * 0.1 - lift];
  const tipR: Pt = [x + s, y - s * 0.1 - lift];
  const neck: Pt = [x, y - s * 0.04];
  const belly: Pt = [x, y + s * 0.1];
  const outline = bezier(tipL, [x - s * 0.62, y - s * 0.26 - lift * 0.7], [x - s * 0.22, y - s * 0.14], neck, 6);
  outline.push(...bezier(neck, [x + s * 0.22, y - s * 0.14], [x + s * 0.62, y - s * 0.26 - lift * 0.7], tipR, 6).slice(1));
  outline.push(...bezier(tipR, [x + s * 0.58, y - s * 0.12 - lift * 0.6], [x + s * 0.2, y + s * 0.02], belly, 6).slice(1));
  outline.push(...bezier(belly, [x - s * 0.2, y + s * 0.02], [x - s * 0.58, y - s * 0.12 - lift * 0.6], tipL, 6).slice(1));
  p.poly(outline, solid(color, alpha));
}

/** Long lens of cloud from x to x + len around height y, clipped to the rounded area. */
function streak(p: Pen, x: number, y: number, len: number, thick: number, r: number, bg: Paint): void {
  if (!(len > 2 && thick > 0.2)) return;
  const [mid, half] = [x + len * 0.5, len * 0.5];
  const shape = (xx: number) => {
    const u = clamp((xx - mid) / half, -1, 1);
    return Math.sqrt(Math.max(1 - u * u, 0)) * (1 - 0.2 * u);
  };
  p.band(x, x + len, r, (xx) => y - thick * 0.6 * shape(xx), (xx) => y + thick * 0.4 * shape(xx), bg);
}

/**
 * Soft rays fanning out from (cx, cy) between angles `from` and `to`, swinging slowly
 * with a shine running across them; each stops at `limit(angle)`.
 */
function rays(p: Pen, cx: number, cy: number, len: number, count: number, from: number, to: number, t: number, color: number, alpha: number, limit: (a: number) => number): void {
  for (let i = 0; i < count; i++) {
    const f = (i + 0.5) / count;
    const a = from + (to - from) * f + Math.sin(t * 0.12 + i * 1.7) * 0.025;
    const half = 0.035 + hash(i, 70) * 0.045;
    const reach = Math.min(len * (0.6 + 0.4 * hash(i, 71)) * (0.9 + 0.1 * wave(t * 0.5 + i * 2)), limit(a));
    if (!(reach > len * 0.1)) continue;
    const shine = 0.35 + 0.65 * wave(t * 0.55 - f * 6) ** 2;
    const start = len * 0.04;
    p.poly(
      [polar(cx, cy, a - half * 0.3, start), polar(cx, cy, a + half * 0.3, start), polar(cx, cy, a + half, reach), polar(cx, cy, a - half, reach)],
      grad(cssAngle(Math.cos(a), Math.sin(a)), color, alpha * shine, color, 0),
    );
  }
}

/** A cypress swaying a little, its foot at (x, base). */
function cypress(p: Pen, x: number, base: number, tall: number, sway: number, color: number): void {
  p.leaf(x, base, tall, tall * 0.24, -FRAC_PI_2 + sway, solid(color, 1));
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const sr = h * 0.4;
  const [sx, sy] = [w - r * 0.4 - h * 1.45, h * 0.68];
  // Dusk sky: violet fading in behind the name, rose and molten orange low by the sun.
  p.plate(r, grad(90, 0x2e1065, 0.22, 0x4c1d95, 0.9));
  p.plate(r, grad(180, 0x1e0b3b, 0.3, 0x1e0b3b, 0));
  p.glowBox(sx, h * 0.75, w * 0.42, h * 0.5, 0xea580c, 0.5);
  p.glowBox(sx, h * 0.55, h * 2.6, h * 0.55, 0xfb7185, 0.45);
  p.glowBox(sx, sy, sr * 3.6, sr * 2.6, 0xfdba74, 0.6 + 0.08 * wave(t * 0.7));
  // Rays fanning up from the sun, stopping at the plate's edges.
  const [left, right] = [w * 0.3, w - r];
  rays(p, sx, sy, h * 2.4, 13, PI + 0.1, TAU - 0.1, t, 0xffe4b5, 0.4, (a) => {
    const [dx, dy] = [Math.cos(a), Math.sin(a)];
    let reach = sy / Math.max(-dy, 0.05);
    if (dx > 0.01) reach = Math.min(reach, (right - sx) / dx);
    else if (dx < -0.01) reach = Math.min(reach, (sx - left) / -dx);
    return Math.max(reach, 0);
  });
  // Clouds drifting across, lit gold from below, brightest near the sun.
  for (let i = 0; i < 4; i++) {
    const lane = [0.15, 0.29, 0.43, 0.53][i];
    const u = remEuclid(hash(i, 10) + t * (0.006 + hash(i, 11) * 0.005), 1);
    const len = h * (1.3 + hash(i, 12) * 1.1);
    const x = w * 0.44 + u * (w * 0.56 + len) - len;
    const y = h * lane;
    const thick = h * (0.075 + hash(i, 13) * 0.05);
    const warm = clamp(1 - Math.abs(x + len * 0.5 - sx) / (h * 2.4), 0, 1);
    const reveal = clamp(((x + len * 0.5) / w - 0.42) / 0.15, 0, 1);
    const edge = clamp(Math.min(u / 0.15, (1 - u) / 0.15), 0, 1) * reveal;
    const [top, under] = [mix(0x6b2a7a, 0xc2577f, warm), mix(0xfdba74, 0xfef3c7, warm)];
    streak(p, x, y, len, thick, r, grad(180, top, 0.5 * edge, under, 0.85 * edge));
    streak(p, x + len * 0.2, y - thick * 0.45, len * 0.45, thick * 0.8, r, grad(180, top, 0.35 * edge, under, 0.6 * edge));
  }
  // The sun: hot and pale at the top, reddening towards the hills.
  p.glow(sx, sy, sr * 2.2, 0xfde68a, 0.62);
  p.glow(sx, sy - sr * 0.2, sr * 1.45, 0xfff7d6, 0.55 + 0.1 * wave(t * 1.1));
  p.circle(sx, sy, sr, grad(180, 0xfff7d6, 1, 0xfb923c, 1));
  p.circle(sx, sy, sr, grad(180, 0xf472b6, 0, 0xe11d48, 0.4));
  p.glowBox(sx - sr * 0.1, sy - sr * 0.25, sr * 0.7, sr * 0.55, 0xffffff, 0.55);
  p.ring(sx, sy, sr, Math.max(sr * 0.07, 0.6), 0xfffbeb, 0.45);
  // A thin cloud passing in front of it.
  const veil = remEuclid(t * 0.02 + 0.3, 1);
  const vx = sx - sr * 2.5 + veil * sr * 5;
  streak(p, vx - sr * 0.9, sy - sr * 0.15, sr * 1.8, sr * 0.16, r, grad(180, 0xc2577f, 0.45, 0xfdba74, 0.7));
  // Layered hills, hazier and pinker into the distance.
  const hx0 = w * 0.3;
  const taper = (x: number) => clamp((x - hx0) / (h * 1.3), 0, 1);
  const rise = (x: number, y: number) => h + 1 + (y - h - 1) * taper(x);
  const far = (x: number) => {
    const u = x / h;
    return rise(x, h * (0.7 - 0.06 * Math.sin(u * 1.3 + 0.8) - 0.035 * Math.sin(u * 3.1 + 2)));
  };
  const mid = (x: number) => {
    const u = x / h;
    return rise(x, h * (0.8 - 0.06 * Math.sin(u * 1.7 + 2.4) - 0.03 * Math.sin(u * 4.3)));
  };
  const near = (x: number) => {
    const u = x / h;
    return rise(x, h * (0.91 - 0.07 * Math.sin(u * 1.1 + 4) - 0.025 * Math.sin(u * 3.7 + 1)));
  };
  p.band(hx0, w, r, far, () => h, grad(180, 0xc0607e, 0.92, 0x7a2e5e, 0.95));
  // The sun catches the far ridge.
  const rim: Pt[] = [];
  for (let i = 0; i <= 30; i++) {
    const x = sx - h * 1.3 + (h * 2.6 * i) / 30;
    rim.push([x, far(x)]);
  }
  const edge = Math.max(h * 0.025, 0.8);
  p.line(rim.slice(0, 16), edge, grad(90, 0xffedd5, 0, 0xffedd5, 0.85));
  p.line(rim.slice(15), edge, grad(90, 0xffedd5, 0.85, 0xffedd5, 0));
  p.glowBox(sx, far(sx), h * 1.6, h * 0.16, 0xffedd5, 0.5);
  p.glowBox(sx, h * 0.8, h * 2.6, h * 0.14, 0xfda4af, 0.32);
  p.band(hx0, w, r, mid, () => h, grad(180, 0x7b2560, 0.96, 0x4a1942, 0.97));
  [0.9, 1.05, 1.18].forEach((dx, k) => {
    const x = sx + h * dx;
    if (x > w - r - h * 0.1) return;
    cypress(p, x, mid(x) + h * 0.03, h * (0.3 - k * 0.05), Math.sin(t * 0.8 + k) * 0.03, 0x4a1942);
  });
  p.band(hx0, w, r, near, () => h, grad(180, 0x3b0f3a, 0.98, 0x22071f, 0.98));
  // Birds flying home: a little flock and a straggler.
  for (let i = 0; i < 4; i++) {
    const lap = remEuclid(t * 0.028 + (i === 3 ? 0.55 : 0), 1);
    const [ox, oy] = ([[0, 0], [0.32, -0.14], [0.3, 0.13], [0, 0]] as Pt[])[i];
    const x = w - r - lap * (w * 0.6) + ox * h;
    const y = h * ((i === 3 ? 0.38 : 0.24) + oy) + Math.sin(t * 0.7 + i * 2) * h * 0.03;
    const fadeEdge = clamp(Math.min(lap / 0.1, (1 - lap) / 0.12), 0, 1);
    const flap = Math.sin(t * 5.5 + i * 1.9);
    bird(p, x, y, h * (0.1 - (i === 0 ? 0 : 0.015)), flap, 0x2e1036, 0.85 * fadeEdge);
  }
  // Warm motes rising in the evening air, and a glint on the sun's rim.
  for (let i = 0; i < 10; i++) {
    const life = remEuclid(t * (0.05 + hash(i, 30) * 0.05) + hash(i, 31), 1);
    const x = w * (0.38 + hash(i, 32) * 0.58) + Math.sin(life * 5 + i) * h * 0.08;
    const y = h * (0.95 - life * 0.9);
    const a = fade(life) * (0.5 + 0.5 * wave(t * 2 + i));
    p.glow(x, y, h * 0.08, 0xfdba74, a * 0.45);
    p.circle(x, y, Math.max(h * 0.013, 0.5), solid(0xffedd5, a * 0.9));
  }
  const life = remEuclid(t * 0.3, 1);
  const shine = Math.sin(life * PI) ** 3;
  const [gx, gy] = polar(sx, sy, PI * 1.22, sr * 0.96);
  p.glow(gx, gy, h * 0.16, 0xfffbeb, shine * 0.5);
  p.sparkle(gx, gy, h * 0.13 * shine, life, solid(0xffffff, shine));
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const ringR = c + w * 0.5;
  if (!front) {
    p.glow(c, c, c * 1.85, 0xf97316, 0.5 + 0.08 * wave(t * 0.8));
    p.glow(c, c, c * 1.35, 0xfde68a, 0.5);
    // Rays all round, long and short, warm gold above and rose below, turning slowly
    // with a shine running round them.
    const spin = t * 0.07;
    for (let i = 0; i < 24; i++) {
      const a = spin + (i / 24) * TAU;
      const long = i % 2 === 0;
      const reach = c + w * (long ? 3.7 : 2.5) * (0.92 + 0.08 * wave(t * 1.1 + i * 1.7));
      const half = long ? 0.09 : 0.06;
      const shine = wave(t * 0.9 - (i / 24) * TAU * 2) ** 3;
      const color = mix(0xfde68a, 0xfb7185, (Math.sin(a) + 1) / 2);
      const start = c + w * 0.7;
      p.poly(
        [polar(c, c, a - half, start), polar(c, c, a + half, start), polar(c, c, a, reach)],
        grad(cssAngle(Math.cos(a), Math.sin(a)), mix(color, 0xffffff, 0.25), 0.6 + 0.4 * shine, color, 0),
      );
    }
    p.ring(c, c, c + w * 1.75, Math.max(w * 0.14, 0.45), 0xfde68a, 0.4);
    // The ring: gold on top melting into rose below, a sheen gliding round.
    const loopPoints = circlePoints(c, c, ringR, 60);
    p.line(loopPoints, w * 1.05, grad(180, 0xfef3c7, 1, 0xec4899, 1));
    p.line(loopPoints, w * 1.05, grad(remEuclid(t * 40, 360), 0xffffff, 0.4, 0xffffff, 0));
    p.ring(c, c, c + w * 0.3, Math.max(w * 0.22, 0.5), 0xfffbeb, 0.55);
  } else {
    // Two birds gliding by at the upper right.
    for (let i = 0; i < 2; i++) {
      const a = -0.62 + i * 0.32 + Math.sin(t * 0.3 + i) * 0.06;
      const [x, y] = polar(c, c, a, c + w * (2.9 + i * 0.8));
      const flap = Math.sin(t * 5 + i * 2.1);
      p.glow(x, y, s * 0.09, 0xfdba74, 0.35);
      bird(p, x, y, s * (0.1 - i * 0.02), flap, 0xfff1e6, 0.95);
    }
    // A little cloud lit gold from below, drifting over the lower left of the rim.
    const drift = Math.sin(t * 0.25) * s * 0.025;
    const [x, y] = [c - c * 0.72 + drift, c + c * 0.9];
    for (const [dx, dy, pr] of [[-0.08, -0.035, 0.065], [0.03, -0.06, 0.085], [0.12, -0.025, 0.055]]) {
      p.circle(x + dx * s, y + dy * s, s * pr, grad(180, 0xfff7ed, 1, 0xfbcfe8, 1));
    }
    const base = Pen.ellipsePoints(x + s * 0.02, y, s * 0.2, s * 0.045, 0, 0, TAU, 24);
    p.poly(base, grad(180, 0xfbcfe8, 1, 0xfdba74, 1));
    p.line(Pen.ellipsePoints(x + s * 0.02, y, s * 0.2, s * 0.045, 0, 0.3, PI - 0.3, 12), Math.max(s * 0.014, 0.5), solid(0xfff7ed, 0.85));
    p.glow(x + s * 0.01, y - s * 0.09, s * 0.07, 0xffffff, 0.45);
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // The sun just below the bottom edge: a warm glow rising from the horizon.
  p.glowBox(w * 0.7, h * 0.97, w * 0.5, h * 0.16, 0xf97316, 0.17 + 0.04 * wave(t * 0.4));
  p.glowBox(w * 0.88, h * 0.42, w * 0.22, h * 0.2, 0xdb2777, 0.09);
  // Faint rays reaching up from it.
  const [sx, sy] = [w * 0.7, h * 1.05];
  rays(p, sx, sy, h * 0.75, 9, PI + 0.6, TAU - 0.6, t, 0xfdba74, 0.07, () => 3.4028234663852886e38);
  // Hills along the bottom edge, one behind the other.
  const back = (x: number) => h * (0.9 - 0.035 * Math.sin((x / w) * 5 + 1) - 0.02 * Math.sin((x / w) * 11));
  const front = (x: number) => h * (0.95 - 0.03 * Math.sin((x / w) * 4 + 3) - 0.015 * Math.sin((x / w) * 13 + 1));
  p.band(0, w, radius, back, () => h, grad(180, 0x7b2560, 0.35, 0x4a1942, 0.45));
  p.band(0, w, radius, front, () => h, grad(180, 0x3b0f3a, 0.6, 0x22071f, 0.7));
  // Long clouds drifting along the right side.
  for (let i = 0; i < 3; i++) {
    const u = remEuclid(hash(i, 40) + t * (0.004 + hash(i, 41) * 0.004), 1);
    const len = w * (0.3 + hash(i, 42) * 0.2);
    const x = u * (w + len) - len;
    const y = h * (0.3 + i * 0.17);
    const edge = clamp(Math.min(u / 0.15, (1 - u) / 0.15), 0, 1) * clamp((x + len * 0.5) / w, 0.2, 1);
    streak(p, x, y, len, 7 + hash(i, 43) * 5, radius, grad(180, 0xc2577f, 0.1 * edge, 0xfdba74, 0.16 * edge));
  }
  // Birds crossing high up now and then.
  for (let i = 0; i < 3; i++) {
    const lap = remEuclid(t * 0.022 + i * 0.07, 1);
    const x = w * 1.05 - lap * w * 1.1 + i * 12;
    const y = h * 0.34 + (i % 2) * 8 + Math.sin(t * 0.6 + i) * 4;
    const edge = clamp(Math.min((x - radius) / 30, (w - radius - x) / 30), 0, 1);
    bird(p, x, y, 6 - i * 0.8, Math.sin(t * 5 + i * 1.7), 0x2e1036, 0.35 * edge);
  }
  // Warm motes rising.
  for (let i = 0; i < 12; i++) {
    const life = remEuclid(t * (0.04 + hash(i, 44) * 0.04) + hash(i, 45), 1);
    const x = radius + (w - radius * 2) * hash(i, 46) + Math.sin(life * 6 + i) * 10;
    const y = h * (1 - life * 1.0);
    const a = fade(life) * 0.4;
    p.glow(x, y, 7, 0xfb923c, a * 0.7);
    p.circle(x, y, 1, solid(0xffedd5, a));
  }
}
