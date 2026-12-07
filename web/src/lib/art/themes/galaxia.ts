// Galáxia: a ringed planet and its moon floating in front of a slowly turning spiral
// galaxy, among glowing nebulae, twinkling stars, drifting dust and the odd shooting star.

import { Pen, bezier, circlePoints, cssAngle, grad, hash, mix, polar, solid, wave, clamp, remEuclid, PI, TAU, type Paint, type Pt } from '../pen';

/** How open the planet's rings look (minor / major axis). */
const OPEN = 0.3;

/** Bright star with four thin diffraction spikes. */
function spikeStar(p: Pen, x: number, y: number, len: number, color: number, alpha: number): void {
  if (!(len >= 0.6 && alpha > 0.01)) return;
  const th = Math.max(len * 0.09, 0.35);
  const light = mix(color, 0xffffff, 0.55);
  p.glow(x, y, len * 1.2, color, alpha * 0.45);
  p.poly([[x - len, y], [x, y - th], [x + len, y], [x, y + th]], solid(light, alpha * 0.85));
  p.poly([[x, y - len], [x + th, y], [x, y + len], [x - th, y]], solid(light, alpha * 0.85));
  p.circle(x, y, th * 1.4, solid(0xffffff, alpha));
}

/**
 * A shooting star `k` (0..1) of the way along its streak from (x0, y0), heading along
 * the unit direction (dx, dy).
 */
function meteor(p: Pen, x0: number, y0: number, dx: number, dy: number, dist: number, len: number, width: number, k: number, alpha: number): void {
  const [hx, hy] = [x0 + dx * dist * k, y0 + dy * dist * k];
  const tail = len * Math.min(k * 4, 1);
  const a = alpha * Math.max(1 - k, 0) ** 0.6 * Math.min(k * 10, 1);
  if (!(a > 0.01 && tail > 0.5)) return;
  const [nx, ny] = [-dy * width * 0.5, dx * width * 0.5];
  p.poly(
    [[hx + nx, hy + ny], [hx - dx * tail, hy - dy * tail], [hx - nx, hy - ny]],
    grad(cssAngle(-dx, -dy), 0xffffff, a, 0xc4b5fd, 0),
  );
  p.glow(hx, hy, width * 4.5, 0xe0e7ff, a * 0.7);
  p.circle(hx, hy, width * 0.6, solid(0xffffff, a));
}

/**
 * Spiral galaxy seen at a slant: a glowing core and two arms of stars winding out to
 * `radius`, turning slowly.
 */
function spiralGalaxy(p: Pen, cx: number, cy: number, radius: number, tilt: number, t: number, alpha: number, salt: number): void {
  if (!(radius >= 3 && alpha > 0.01)) return;
  const [sn, cs] = [Math.sin(tilt), Math.cos(tilt)];
  const spin = t * 0.08;
  const place = (a: number, rr: number): Pt => {
    const [x, y] = [rr * Math.cos(a), rr * Math.sin(a) * 0.46];
    return [cx + x * cs - y * sn, cy + x * sn + y * cs];
  };
  p.glowBox(cx, cy, radius * 1.25, radius * 0.6, 0x6d28d9, alpha * 0.4);
  for (let arm = 0; arm < 2; arm++) {
    const a0 = spin + arm * PI;
    const points: Pt[] = [];
    for (let i = 0; i <= 20; i++) {
      const u = i / 20;
      points.push(place(a0 + u * 4, radius * (0.1 + 0.9 * u)));
    }
    const tint = arm === 0 ? 0x93c5fd : 0xd8b4fe;
    // A wide lane of faint light with a brighter one inside, both thinning out.
    p.ribbon(points, (u) => Math.max(radius * (0.34 - 0.32 * u), 0.08), solid(tint, alpha * 0.13));
    p.ribbon(points, (u) => Math.max(radius * (0.12 - 0.11 * u), 0.08), solid(mix(tint, 0xffffff, 0.45), alpha * 0.36));
    // Knots of young stars along the arm.
    for (let k = 0; k < 6; k++) {
      const n = k + arm * 6;
      const [x, y] = points[4 + k * 3];
      const jitter = (hash(n, salt) - 0.5) * radius * 0.14;
      const twinkle = wave(t * (1.2 + hash(n, salt + 1) * 2) + n * 1.9) ** 2;
      const color = k % 3 === 1 ? 0xfbcfe8 : 0xeff6ff;
      p.circle(x + jitter, y - jitter * 0.4, radius * 0.025 + 0.3, solid(color, alpha * (0.35 + twinkle * 0.65)));
    }
  }
  // The core.
  p.glowBox(cx, cy, radius * 0.6, radius * 0.34, 0xfbcfe8, alpha * 0.85);
  p.glow(cx, cy, radius * 0.28, 0xffffff, alpha * 0.95);
  p.circle(cx, cy, radius * 0.05 + 0.35, solid(0xffffff, alpha));
}

/**
 * Half of a flat ring around (x, y) between radii `inner` and `outer`, tilted by `tilt`:
 * the near half (in front of the planet) or the far one.
 */
function ringHalf(p: Pen, x: number, y: number, inner: number, outer: number, tilt: number, near: boolean, bg: Paint): void {
  const [from, to] = near ? [0, PI] : [PI, TAU];
  const points = Pen.ellipsePoints(x, y, outer, outer * OPEN, tilt, from, to, 22);
  points.push(...Pen.ellipsePoints(x, y, inner, inner * OPEN, tilt, to, from, 22));
  p.poly(points, bg);
}

/** The planet's two rings (the far or the near half), lit from the left. */
function rings(p: Pen, x: number, y: number, r: number, tilt: number, near: boolean, alpha: number): void {
  const lit = 90 + (tilt * 180) / PI;
  const k = alpha * (near ? 1 : 0.72);
  ringHalf(p, x, y, r * 1.64, r * 2.2, tilt, near, grad(lit, 0xfff1f2, 0.95 * k, 0xc084fc, 0.75 * k));
  ringHalf(p, x, y, r * 1.24, r * 1.54, tilt, near, grad(lit, 0xa5f3fc, 0.85 * k, 0x6366f1, 0.6 * k));
  if (near && r >= 3) {
    const edge = Pen.ellipsePoints(x, y, r * 2.2, r * 2.2 * OPEN, tilt, 0.2, PI - 0.2, 20);
    p.line(edge, Math.max(r * 0.05, 0.5), solid(0xffffff, k * 0.5));
  }
}

/**
 * The planet's globe at (x, y): banded, lit from the upper left, with a storm drifting
 * across as it turns.
 */
function globe(p: Pen, x: number, y: number, r: number, tilt: number, t: number, alpha: number, detail: boolean): void {
  p.circle(x, y, r, grad(150, 0xfce7f3, alpha, 0x7c3aed, alpha));
  if (detail) {
    const [sn, cs] = [Math.sin(tilt), Math.cos(tilt)];
    const [sb, cb] = [OPEN, Math.sqrt(1 - OPEN * OPEN)];
    const place = (u: number, v: number): Pt => [x + u * cs - v * sn, y + u * sn + v * cs];
    // The near half of the circle of latitude `lat`.
    const latitude = (lat: number, from: number, to: number): Pt[] => {
      const out: Pt[] = [];
      for (let i = 0; i <= 12; i++) {
        const a = from + ((to - from) * i) / 12;
        out.push(place(r * Math.cos(lat) * Math.cos(a), -r * Math.sin(lat) * cb + r * Math.cos(lat) * sb * Math.sin(a)));
      }
      return out;
    };
    for (const [north, south, color, a] of [
      [0.66, 0.48, 0xfdf2f8, 0.32],
      [0.24, 0.07, 0xc026d3, 0.24],
      [-0.18, -0.36, 0x6d28d9, 0.3],
      [-0.58, -0.76, 0x4c1d95, 0.32],
    ]) {
      const band = latitude(north, 0, PI);
      band.push(...latitude(south, PI, 0));
      p.poly(band, solid(color, alpha * a));
    }
    // A storm turning with the planet (longitude 0 faces us).
    const lon = remEuclid(t * 0.32, TAU) - PI;
    const face = Math.cos(lon);
    if (face > 0.12) {
      const lat = -0.27;
      const u = r * Math.cos(lat) * Math.sin(lon);
      const v = -r * Math.sin(lat) * cb + r * Math.cos(lat) * face * sb;
      const [sx, sy] = place(u, v);
      const spot = Pen.ellipsePoints(sx, sy, r * 0.17 * face, r * 0.075, tilt, 0, TAU, 14);
      p.poly(spot, solid(0xf9a8d4, alpha * 0.6 * face));
    }
  }
  // Shade away from the light, light along the lit rim, then the outline.
  p.circle(x, y, r, grad(125, 0x1e1b4b, 0, 0x1e0b3b, alpha * 0.62));
  if (detail) {
    p.arc(x, y, r * 0.86, PI * 1.02, PI * 1.42, r * 0.11, solid(0xfff1f2, alpha * 0.55));
  }
  p.ring(x, y, r, Math.max(r * 0.05, 0.5), 0x2e1065, alpha * 0.6);
  p.glowBox(x - r * 0.36, y - r * 0.4, r * 0.42, r * 0.3, 0xffffff, alpha * 0.42);
  p.circle(x - r * 0.42, y - r * 0.44, Math.max(r * 0.085, 0.3), solid(0xffffff, alpha * 0.8));
}

/** A small cratered moon, lit from the upper left. */
function moon(p: Pen, x: number, y: number, r: number, alpha: number): void {
  p.glow(x, y, r * 2.6, 0xc4b5fd, alpha * 0.3);
  p.circle(x, y, r, grad(135, 0xf5f3ff, alpha, 0x9488c4, alpha));
  if (r >= 2) {
    p.circle(x + r * 0.22, y + r * 0.12, r * 0.26, solid(0x6d5fa0, alpha * 0.45));
    p.circle(x - r * 0.32, y + r * 0.38, r * 0.15, solid(0x6d5fa0, alpha * 0.4));
    p.circle(x - r * 0.1, y - r * 0.42, r * 0.11, solid(0x6d5fa0, alpha * 0.35));
  }
  p.circle(x, y, r, grad(120, 0x000000, 0, 0x1e1b4b, alpha * 0.55));
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Deep space, fading in behind the name.
  p.plate(r, grad(90, 0x0b0820, 0.22, 0x1b0b3f, 0.95));
  p.plate(r, grad(180, 0x312e81, 0.14, 0x020617, 0.32));
  const drift = Math.sin(t * 0.11);
  const [gx, gy] = [Math.max(w - h * 2.55, w * 0.52), h * 0.54];
  // Nebula: clouds of glowing gas and a couple of wisps.
  p.glowBox(gx + drift * h * 0.15, gy, h * 1.9, h * 0.75, 0x6d28d9, 0.44);
  p.glowBox(w - h * 0.5, h * 0.15, h * 1.3, h * 0.6, 0x0e7490, 0.38);
  p.glowBox(gx + h * 1.2 - drift * h * 0.2, h * 0.98, h * 1.5, h * 0.55, 0xbe185d, 0.36);
  [[0xe879f9, 0.075], [0x67e8f9, 0.06]].forEach(([color, alpha], k) => {
    const lift = k * 0.32 + drift * 0.05;
    const wisp = bezier(
      [gx - h * 1.1, h * (0.92 - lift)],
      [gx - h * 0.1, h * (0.12 - lift * 0.5)],
      [w - h * 1.7, h * (1.05 - lift)],
      [w - r - h * 0.2, h * (0.3 + lift * 0.4)],
      24,
    );
    // Layered so the wisp is soft at its edges.
    for (const f of [1, 0.62, 0.3]) {
      p.ribbon(wisp, (u) => Math.max(h * 0.42 * f * Math.sin(u * PI), 0.08), solid(color, alpha * 0.5));
    }
  });
  // Stars, brighter towards the art.
  for (let i = 0; i < 30; i++) {
    const x = w * (0.24 + hash(i, 1) * 0.74);
    const y = h * (0.06 + hash(i, 2) * 0.88);
    const inset = p.inset(x, r);
    if (y < inset + 1 || y > h - inset - 1) continue;
    const twinkle = wave(t * (0.8 + hash(i, 3) * 2.2) + i * 1.7) ** 3;
    const reveal = clamp((x / w - 0.22) / 0.2, 0, 1);
    const color = [0xffffff, 0xdbeafe, 0xfbcfe8][i % 3];
    p.circle(x, y, 0.4 + hash(i, 4) * 0.6 + twinkle * 0.3, solid(color, (0.22 + twinkle * 0.72) * reveal));
  }
  // Cosmic dust drifting by.
  for (let i = 0; i < 9; i++) {
    const u = remEuclid(hash(i, 5) - t * (0.004 + hash(i, 6) * 0.006), 1);
    const x = w * (0.32 + u * 0.64);
    const y = h * (0.12 + hash(i, 7) * 0.76) + Math.sin(t * 0.4 + i) * h * 0.03;
    const edge = clamp(Math.min(u / 0.12, (1 - u) / 0.12), 0, 1);
    const a = (0.25 + 0.4 * wave(t * 1.1 + i * 2.3)) * edge;
    p.glow(x, y, h * 0.07, 0xc4b5fd, a * 0.45);
    p.circle(x, y, Math.max(h * 0.01, 0.5), solid(0xede9fe, a));
  }
  spiralGalaxy(p, gx, gy, h * 0.6, -0.28, t, 0.95, 20);
  // Bright stars with spikes, twinkling slowly.
  ([[gx + h * 0.78, h * 0.2], [w - h * 1.75, h * 0.85], [gx - h * 0.9, h * 0.66]] as Pt[]).forEach(([x, y], i) => {
    const k = wave(t * (0.9 + i * 0.35) + i * 2.1);
    spikeStar(p, x, y, h * (0.07 + 0.07 * k), [0xe0e7ff, 0xfbcfe8, 0xa5f3fc][i], 0.45 + 0.55 * k);
  });
  // A shooting star now and then, far behind the planet.
  const shot = t * 0.16 + 0.3;
  const k = (shot - Math.trunc(shot)) / 0.2;
  if (k < 1) {
    const n = Math.max(0, Math.trunc(Math.floor(shot)));
    const [x0, y0] = [w * (0.66 + hash(n, 9) * 0.26), h * (0.04 + hash(n, 10) * 0.2)];
    meteor(p, x0, y0, -0.92, 0.39, h * 1.7, h * 1.15, Math.max(h * 0.045, 1), k, 0.95);
  }
  // The ringed planet, bobbing gently, its moon going round it.
  const pr = h * 0.26;
  const [px, py] = [w - r * 0.45 - h * 0.9, h * 0.5 + Math.sin(t * 0.7) * h * 0.035];
  const tilt = -0.3 + Math.sin(t * 0.25) * 0.025;
  p.glow(px, py, pr * 3.4, 0x7c3aed, 0.45);
  p.glow(px, py, pr * 1.9, 0xf0abfc, 0.3 + 0.08 * wave(t * 0.8));
  const m = t * 0.42;
  const [mx, my] = Pen.ellipsePoint(px, py, pr * 2.8, pr * 2.8 * 0.4, tilt, m);
  const moonNear = Math.sin(m) > 0;
  const mr = pr * 0.2 * (0.9 + 0.12 * Math.sin(m));
  if (!moonNear) moon(p, mx, my, mr, 0.85);
  rings(p, px, py, pr, tilt, false, 1);
  globe(p, px, py, pr, tilt, t, 1, true);
  rings(p, px, py, pr, tilt, true, 1);
  if (moonNear) moon(p, mx, my, mr, 1);
  // Glints on the ring's tip and the planet's lit rim.
  for (let k = 0; k < 2; k++) {
    const life = remEuclid(t * 0.37 + k * 0.5, 1);
    const shine = Math.sin(life * PI) ** 3;
    const [x, y] = k === 0
      ? Pen.ellipsePoint(px, py, pr * 2.2, pr * 2.2 * OPEN, tilt, PI * 0.96)
      : polar(px, py, PI * 1.27, pr * 0.93);
    p.glow(x, y, h * 0.16, 0xf5d0fe, shine * 0.5);
    p.sparkle(x, y, h * 0.12 * shine, life * 0.8, solid(0xffffff, shine));
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const ringR = c + w * 0.5;
  // The little ringed planet: farther (smaller, behind) on the upper half of its orbit,
  // nearer (bigger, in front) on the lower half.
  const a = t * 0.3 + 2.4;
  const orbit = c + w * 2.5;
  const [ox, oy] = polar(c, c, a, orbit);
  const depth = Math.sin(a);
  const pr = s * 0.085 * (0.85 + 0.2 * depth);
  const planet = (p: Pen) => {
    const tilt = -0.38;
    p.glow(ox, oy, pr * 2.6, 0xa78bfa, 0.45);
    rings(p, ox, oy, pr, tilt, false, 1);
    globe(p, ox, oy, pr, tilt, t, 1, pr >= 4.5);
    rings(p, ox, oy, pr, tilt, true, 1);
  };
  if (!front) {
    p.glow(c, c, c * 1.55, 0x3b0764, 0.6);
    [0x9333ea, 0xdb2777, 0x0891b2].forEach((color, i) => {
      const [x, y] = polar(c, c, t * 0.3 + (i * TAU) / 3, c * 0.85);
      p.glow(x, y, c * 1.05, color, 0.45);
    });
    // Spiral arms swirling out of the ring, as if the avatar were the galaxy's core.
    const spin = t * 0.2;
    for (let arm = 0; arm < 3; arm++) {
      const a0 = spin + (arm * TAU) / 3;
      const points: Pt[] = [];
      for (let i = 0; i <= 16; i++) {
        const u = i / 16;
        points.push(polar(c, c, a0 + u * 2.4, c + w * (0.4 + 3.6 * u)));
      }
      const [root, tip] = [points[0], points[16]];
      const dir = cssAngle(tip[0] - root[0], tip[1] - root[1]);
      const tint = [0xc084fc, 0x67e8f9, 0xf0abfc][arm];
      p.ribbon(points, (u) => Math.max(w * (3.4 - 3.3 * u), 0.08), grad(dir, tint, 0.36, 0x4c1d95, 0.04));
      p.ribbon(points, (u) => Math.max(w * (1.3 - 1.25 * u), 0.08), grad(dir, 0xfaf5ff, 0.9, tint, 0.15));
      for (let k = 0; k < 5; k++) {
        const n = k + arm * 5;
        const [x, y] = points[2 + k * 3];
        const twinkle = wave(t * (1.5 + hash(n, 11) * 2) + n * 1.3) ** 2;
        p.circle(x, y, Math.max(s * 0.011, 0.45) * (0.8 + twinkle * 0.6), solid(0xffffff, 0.35 + twinkle * 0.6));
      }
    }
    // Distant stars.
    for (let i = 0; i < 10; i++) {
      const [x, y] = polar(c, c, hash(i, 14) * TAU + t * 0.03, c + w * (1.4 + hash(i, 15) * 2.8));
      const twinkle = wave(t * (1.2 + hash(i, 16) * 2) + i * 1.9) ** 2;
      p.circle(x, y, Math.max(s * 0.01, 0.45) * (0.7 + hash(i, 17) * 0.6), solid(0xffffff, 0.25 + twinkle * 0.65));
    }
    // Now and then a shooting star crosses above the avatar.
    const shot = t * 0.13 + 0.45;
    const k = (shot - Math.trunc(shot)) / 0.16;
    if (k < 1) {
      const n = Math.max(0, Math.trunc(Math.floor(shot)));
      const x0 = c + s * (0.15 + hash(n, 18) * 0.25);
      meteor(p, x0, -s * 0.36, -0.85, 0.53, s * 0.6, s * 0.35, Math.max(s * 0.022, 0.8), k, 0.9);
    }
    // The planet's orbit, and the planet itself when it is on the far side.
    p.ring(c, c, orbit + 0.3, Math.max(s * 0.006, 0.45), 0xc4b5fd, 0.2);
    if (depth <= 0) planet(p);
    // The ring hugging the photo: cyan and violet turning, a pink sheen over them.
    const loopPoints = circlePoints(c, c, ringR, 60);
    const turn = remEuclid(t * 24, 360);
    p.line(loopPoints, w, grad(turn, 0x22d3ee, 1, 0x6d28d9, 1));
    p.line(loopPoints, w, grad(turn + 150, 0xf0abfc, 0.9, 0x312e81, 0));
    p.ring(c, c, c + w * 0.32, Math.max(w * 0.22, 0.5), 0xffffff, 0.32);
    p.ring(c, c, c + w * 1.08, Math.max(w * 0.12, 0.4), 0xe9d5ff, 0.45);
  } else {
    if (depth > 0) planet(p);
    // Stars flaring up here and there around the rim.
    for (let i = 0; i < 2; i++) {
      const cyc = t * 0.42 + i * 0.5;
      const n = Math.max(0, Math.trunc(Math.floor(cyc))) * 2 + i;
      const [x, y] = polar(c, c, hash(n, 12) * TAU, c + w * (1.7 + hash(n, 13) * 1.5));
      const k = Math.sin((cyc - Math.trunc(cyc)) * PI) ** 2;
      spikeStar(p, x, y, s * 0.08 * k, 0xe9d5ff, k);
    }
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const drift = Math.sin(t * 0.07);
  // Nebulae glowing faintly away from the text.
  p.glowBox(w * (0.86 + drift * 0.03), h * 0.46, w * 0.26, h * 0.2, 0x7c3aed, 0.15);
  p.glowBox(w * (0.22 - drift * 0.03), h * 0.82, w * 0.28, h * 0.13, 0xbe185d, 0.1);
  p.glowBox(w * 0.68, h * 0.92, w * 0.24, h * 0.07, 0x0e7490, 0.11);
  const wisp = bezier([w * 0.55, h * 1.02], [w * 0.95, h * 0.8], [w * 0.7, h * 0.45], [w * 1.02, h * 0.2], 20);
  p.ribbon(wisp, (u) => Math.max(w * 0.16 * Math.sin(u * PI), 0.08), solid(0xc084fc, 0.035));
  // A field of stars.
  for (let i = 0; i < 44; i++) {
    const [x, y] = [w * hash(i, 1), h * hash(i, 2)];
    const inset = p.inset(x, radius);
    if (y < inset + 1 || y > h - inset - 1) continue;
    const twinkle = wave(t * (0.7 + hash(i, 3) * 2) + i * 1.7) ** 3;
    const color = [0xffffff, 0xdbeafe, 0xfbcfe8][i % 3];
    p.circle(x, y, 0.45 + hash(i, 4) * 0.7, solid(color, 0.1 + twinkle * 0.42));
  }
  // A distant galaxy turning on the empty right side.
  const size = clamp(Math.min(w, h) * 0.13, 6, 56);
  spiralGalaxy(p, w * 0.8, h * 0.47, size, -0.45, t, 0.38, 30);
  ([[w * 0.93, h * 0.3], [w * 0.08, h * 0.6], [w * 0.62, h * 0.97]] as Pt[]).forEach(([x, y], i) => {
    const k = wave(t * (0.6 + i * 0.25) + i * 2);
    if (y > h - p.inset(x, radius) - 4) return;
    spikeStar(p, x, y, 3 + 4 * k, [0xe0e7ff, 0xfbcfe8, 0xa5f3fc][i], 0.18 + 0.3 * k);
  });
  // A shooting star across the upper right now and then.
  const shot = t * 0.11 + 0.6;
  const k = (shot - Math.trunc(shot)) / 0.14;
  if (k < 1) {
    const n = Math.max(0, Math.trunc(Math.floor(shot)));
    const [x0, y0] = [w * (0.7 + hash(n, 31) * 0.2), h * (0.28 + hash(n, 32) * 0.15)];
    meteor(p, x0, y0, -0.9, 0.44, w * 0.4, w * 0.22, 1.6, k, 0.45);
  }
  // Dust drifting through.
  for (let i = 0; i < 10; i++) {
    const u = remEuclid(hash(i, 33) + t * (0.004 + hash(i, 34) * 0.005), 1);
    const x = radius + (w - radius * 2) * u;
    const y = h * (0.15 + hash(i, 35) * 0.75) + Math.sin(t * 0.3 + i) * 6;
    const edge = clamp(Math.min(u / 0.1, (1 - u) / 0.1), 0, 1);
    const a = (0.12 + 0.2 * wave(t * 0.9 + i * 2.3)) * edge;
    p.glow(x, y, 5, 0xc4b5fd, a * 0.6);
    p.circle(x, y, 0.7, solid(0xede9fe, a * 1.4));
  }
}
