// Astrolábio: an arcane celestial astrolabe of counter-rotating golden degree rings,
// glowing astral-cyan octagram chords, tilted 3D armillary orbits and living star-chart
// constellations over midnight sapphire.

import {
  FRAC_PI_2,
  PI,
  Pen,
  TAU,
  clamp,
  cycle,
  fade,
  grad,
  hash,
  mix,
  polar,
  remEuclid,
  solid,
  wave,
  type Pt,
} from '../pen';

const GOLD = 0xfde68a;
const AMBER = 0xf59e0b;
const CYAN = 0x67e8f9;
const SKY = 0x38bdf8;
const VIOLET = 0xc084fc;
const IVORY = 0xfffbeb;

/** Engraved degree ticks around radius `r`, every third tick longer and tipped with a golden bead. */
function degreeTicks(p: Pen, cx: number, cy: number, r: number, count: number, rot: number, stroke: number, alpha: number) {
  if (!(r >= 3 && stroke > 0 && alpha > 0.01)) return;
  for (let i = 0; i < count; i++) {
    const major = i % 3 === 0;
    const a = rot + (i / count) * TAU;
    const len = r * (major ? 0.13 : 0.065);
    if (len < 0.4) continue;
    const p0 = polar(cx, cy, a, r);
    const p1 = polar(cx, cy, a, r + len);
    const col = major ? GOLD : mix(GOLD, CYAN, 0.35);
    p.line([p0, p1], stroke * (major ? 1.15 : 0.75), solid(col, alpha * (major ? 0.9 : 0.5)));
    if (major && r >= 12) {
      const tip = polar(cx, cy, a, r + len + stroke * 1.4);
      p.circle(tip[0], tip[1], Math.max(stroke * 1.15, 0.55), solid(IVORY, alpha * 0.85));
    }
  }
}

/** Two interlocked squares forming an 8-point arcane octagram inside radius `r`. */
function octagram(p: Pen, cx: number, cy: number, r: number, rot: number, stroke: number, alpha: number) {
  if (!(r >= 2.5 && stroke > 0 && alpha > 0.01)) return;
  for (let sq = 0; sq < 2; sq++) {
    const base = rot + sq * (PI / 4);
    const pts: Pt[] = [];
    for (let k = 0; k <= 4; k++) pts.push(polar(cx, cy, base + k * FRAC_PI_2, r));
    p.neon([pts], stroke, sq === 0 ? SKY : CYAN, alpha * 0.78);
  }
  if (r >= 6) {
    for (let k = 0; k < 8; k++) {
      const [vx, vy] = polar(cx, cy, rot + k * (PI / 4), r);
      p.circle(vx, vy, Math.max(stroke * 1.35, 0.6), solid(GOLD, alpha * 0.95));
    }
  }
}

/** Complete astrolabe mechanism centered at `(cx, cy)` with outer radius `r`. */
function astrolabeSeal(p: Pen, cx: number, cy: number, r: number, t: number, alpha: number) {
  if (!(r >= 3 && alpha > 0.01)) return;
  const pulse = wave(t * 1.2);
  const thin = Math.max(r * 0.038, 0.55);

  // Ambient celestial aura
  p.glow(cx, cy, r * 2.1, SKY, alpha * (0.28 + pulse * 0.08));
  p.glow(cx, cy, r * 1.35, AMBER, alpha * (0.24 + pulse * 0.08));

  // Outer segmented arcs turning clockwise
  for (let k = 0; k < 4; k++) {
    const a0 = t * 0.16 + k * FRAC_PI_2 + 0.16;
    p.arc(cx, cy, r * 1.18, a0, a0 + 1.05, thin * 0.95, solid(GOLD, alpha * 0.68));
  }

  // Main brass rim + counter-rotating degree ticks
  p.ring(cx, cy, r, thin * 1.35, GOLD, alpha * 0.92);
  p.ring(cx, cy, r * 0.84, thin * 0.75, CYAN, alpha * 0.48);
  degreeTicks(p, cx, cy, r, 24, -t * 0.11, thin * 0.85, alpha * 0.85);

  // Glowing inscribed octagram
  octagram(p, cx, cy, r * 0.78, t * 0.14, thin * 0.85, alpha);

  // Inner eccentric ecliptic circle
  const eclA = -t * 0.24;
  const [ex, ey] = polar(cx, cy, eclA, r * 0.16);
  p.ring(ex, ey, r * 0.46, thin * 0.9, GOLD, alpha * 0.75);

  // Sweeping golden alidade pointer rule across the center
  const ruleA = t * 0.29 + 0.6;
  const [dx, dy] = [Math.cos(ruleA), Math.sin(ruleA)];
  const [nx, ny] = [-dy, dx];
  const rw = Math.max(thin * 1.45, 0.7);
  const reach = r * 0.94;
  p.poly(
    [
      [cx - dx * reach, cy - dy * reach],
      [cx + nx * rw, cy + ny * rw],
      [cx + dx * reach, cy + dy * reach],
      [cx - nx * rw, cy - ny * rw],
    ],
    grad(90, IVORY, alpha * 0.95, AMBER, alpha * 0.85),
  );

  // Radiant astral core
  p.glow(cx, cy, r * 0.42, IVORY, alpha * 0.75);
  p.sparkle(cx, cy, Math.max(r * 0.28 * (0.85 + 0.2 * pulse), 0.5), t * 0.2, solid(IVORY, alpha));
  p.circle(cx, cy, Math.max(r * 0.08, 0.45), solid(0xffffff, alpha));
}

/** Faceted diamond rune gem at `(x, y)` aligned along angle `a`. */
function cardinalGem(p: Pen, x: number, y: number, r: number, a: number, color: number, alpha: number) {
  if (!(r >= 0.6 && alpha > 0.01)) return;
  const [s, c] = [Math.sin(a), Math.cos(a)];
  const at = (u: number, v: number): Pt => [x + u * c - v * s, y + u * s + v * c];
  p.glow(x, y, r * 2.2, color, alpha * 0.55);
  p.poly([at(r * 1.25, 0), at(0, r * 0.72), at(-r * 0.95, 0), at(0, -r * 0.72)], grad(135, IVORY, alpha, color, alpha * 0.95));
  p.poly([at(r * 1.25, 0), at(0, r * 0.72), at(0, 0)], solid(0xffffff, alpha * 0.35));
}

export function nameplate(p: Pen, r: number, t: number) {
  const [w, h] = [p.w, p.h];
  if (!(w >= 4 && h >= 4)) return;

  // Deep sapphire-indigo velvet backdrop warming toward the astrolabe on the right.
  p.plate(r, grad(90, 0x151d42, 0.22, 0x1b143a, 0.96));
  const cx = w - r * 0.35 - h * 1.18;
  const cy = h * 0.5;
  const sr = h * 0.31;

  const auraX = Math.max(cx - h * 2.2, 0);
  if (w > auraX + 1) {
    p.rect(auraX, 0, w - auraX, h, r, grad(90, 0x1e3a8a, 0, 0x311042, 0.42));
  }

  // Living star-chart constellation lines across the middle-right
  const nodes: Pt[] = [
    [0.36, 0.28],
    [0.45, 0.68],
    [0.54, 0.34],
    [0.63, 0.74],
    [0.69, 0.24],
    [0.76, 0.58],
  ];
  const screenNodes: Pt[] = nodes.map(([fx, fy]) => {
    const drift = Math.sin(t * 0.45 + fx * 9) * h * 0.025;
    return [w * fx, clamp(h * fy + drift, 2, Math.max(h - 2, 2))];
  });
  const edges: [number, number][] = [
    [0, 1],
    [1, 2],
    [2, 3],
    [2, 4],
    [4, 5],
    [3, 5],
  ];
  edges.forEach(([i0, i1], i) => {
    const shimmer = 0.14 + 0.22 * wave(t * 1.1 - i * 0.8) ** 2;
    p.line([screenNodes[i0], screenNodes[i1]], Math.max(h * 0.014, 0.55), solid(CYAN, shimmer));
  });
  screenNodes.forEach(([nx, ny], i) => {
    const inset = p.inset(nx, r);
    if (ny <= inset + 1 || ny >= h - inset - 1) return;
    const tw = wave(t * (1.3 + i * 0.25) + i * 1.7) ** 2;
    const col = i % 2 === 0 ? GOLD : CYAN;
    p.glow(nx, ny, h * 0.09, col, 0.22 + tw * 0.3);
    p.circle(nx, ny, Math.max(h * 0.022, 0.7) * (0.8 + tw * 0.4), solid(IVORY, 0.55 + tw * 0.45));
  });

  // Far halves of two tilted 3D armillary orbits behind the astrolabe
  const orbits: [number, number, number][] = [
    [0.42, 0.85, CYAN],
    [-0.38, -0.65, GOLD],
  ];
  if (sr >= 4) {
    for (const [tilt, , col] of orbits) {
      const path = Pen.ellipsePoints(cx, cy, sr * 1.75, sr * 0.52, tilt, PI, TAU, 24);
      p.line(path, Math.max(h * 0.016, 0.6), solid(col, 0.28));
    }
  }

  // Main rotating astrolabe seal
  astrolabeSeal(p, cx, cy, sr, t, 0.95);

  // Near halves of the 3D armillary orbits + orbiting celestial pearls
  if (sr >= 4) {
    for (const [tilt, speed, col] of orbits) {
      const [rx, ry] = [sr * 1.75, sr * 0.52];
      const path = Pen.ellipsePoints(cx, cy, rx, ry, tilt, 0, PI, 24);
      p.line(path, Math.max(h * 0.018, 0.65), solid(col, 0.55));
      const a = remEuclid(t * speed, TAU);
      const [pxO, pyO] = Pen.ellipsePoint(cx, cy, rx, ry, tilt, a);
      const inset = p.inset(pxO, r);
      if (pyO > inset + 1 && pyO < h - inset - 1) {
        const pr = Math.max(h * 0.036, 0.9);
        p.glow(pxO, pyO, pr * 2.8, col, 0.75);
        p.circle(pxO, pyO, pr, solid(IVORY, 0.95));
      }
    }
  }

  // Subtle drifting astral sparks
  for (let i = 0; i < 9; i++) {
    const life = (t * (0.18 + hash(i, 41) * 0.12) + hash(i, 42)) % 1;
    const x = w * (0.32 + hash(i, 43) * 0.64);
    const y = h * (0.88 - life * 0.76);
    const inset = p.inset(x, r);
    if (y <= inset + 1 || y >= h - inset - 1) continue;
    const a = fade(life) * 0.75;
    const col = i % 3 === 0 ? VIOLET : i % 2 === 0 ? GOLD : CYAN;
    p.glow(x, y, h * 0.07, col, a * 0.5);
    p.circle(x, y, Math.max(h * 0.013, 0.5), solid(IVORY, a));
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number) {
  if (!(s >= 4)) return;
  const c = s / 2;
  const w = Math.max(s * 0.068, 1.5);
  const ringR = c + w * 0.55;
  const orbits: [number, number, number][] = [
    [0.48, 0.95, CYAN],
    [-0.48, -0.75, GOLD],
  ];

  if (!front) {
    const pulse = wave(t * 1.15);
    p.glow(c, c, c * 1.55, SKY, 0.3 + pulse * 0.08);
    p.glow(c, c, c * 1.32, AMBER, 0.25 + pulse * 0.07);

    // Counter-rotating outer degree ticks & arcane broken arcs
    const outer = ringR + w * 1.25;
    degreeTicks(p, c, c, outer, 18, -t * 0.14, Math.max(s * 0.014, 0.55), 0.85);
    for (let k = 0; k < 4; k++) {
      const a0 = t * 0.22 + k * FRAC_PI_2 + 0.22;
      p.arc(c, c, outer + w * 0.95, a0, a0 + 0.95, Math.max(s * 0.015, 0.6), solid(CYAN, 0.65));
    }

    // Main celestial brass-and-cyan conic bezel
    p.conicRing(c, c, ringR, w * 0.95, (u) => [cycle([GOLD, SKY, IVORY, VIOLET, GOLD, CYAN], u + t * 0.12), 0.96]);
    p.ring(c, c, c + Math.max(w * 0.18, 0.5), Math.max(w * 0.24, 0.55), IVORY, 0.75);

    // Far half of the 3D armillary rings + back-half orbiting comets
    for (const [tilt, speed, col] of orbits) {
      const [rx, ry] = [c * 1.4, c * 0.44];
      const backArc = Pen.ellipsePoints(c, c, rx, ry, tilt, PI, TAU, 26);
      p.line(backArc, Math.max(s * 0.015, 0.6), solid(col, 0.36));
      const a = remEuclid(t * speed, TAU);
      if (a >= PI) {
        const sign = speed >= 0 ? 1 : -1;
        const tail = Pen.ellipsePoints(c, c, rx, ry, tilt, a - 0.75 * sign, a, 10);
        p.line(tail, Math.max(s * 0.026, 0.75), grad(90, col, 0, col, 0.55));
        const [ox, oy] = Pen.ellipsePoint(c, c, rx, ry, tilt, a);
        const pr = Math.max(s * 0.048, 0.8);
        p.glow(ox, oy, pr * 2.2, col, 0.7);
        p.circle(ox, oy, pr, solid(IVORY, 0.95));
      }
    }
  } else {
    // Near half of the 3D armillary rings sweeping over the avatar + front comets
    for (const [tilt, speed, col] of orbits) {
      const [rx, ry] = [c * 1.4, c * 0.44];
      const frontArc = Pen.ellipsePoints(c, c, rx, ry, tilt, 0, PI, 26);
      p.line(frontArc, Math.max(s * 0.017, 0.65), solid(col, 0.62));
      const a = remEuclid(t * speed, TAU);
      if (a < PI) {
        const sign = speed >= 0 ? 1 : -1;
        const tail = Pen.ellipsePoints(c, c, rx, ry, tilt, a - 0.85 * sign, a, 12);
        p.line(tail, Math.max(s * 0.03, 0.8), grad(90, col, 0, col, 0.72));
        const [ox, oy] = Pen.ellipsePoint(c, c, rx, ry, tilt, a);
        const pr = Math.max(s * 0.056, 0.9);
        p.glow(ox, oy, pr * 2.5, col, 0.85);
        p.circle(ox, oy, pr, grad(145, 0xffffff, 1, col, 1));
      }
    }

    // Four diagonal compass gems framing the avatar with alternating glints
    for (let k = 0; k < 4; k++) {
      const a = PI / 4 + k * FRAC_PI_2 + Math.sin(t * 0.35) * 0.04;
      const [gx, gy] = polar(c, c, a, ringR + w * 0.35);
      const col = k % 2 === 0 ? GOLD : CYAN;
      cardinalGem(p, gx, gy, Math.max(s * 0.055, 0.75), a, col, 0.95);
      const glint = wave(t * 1.8 + k * 1.6) ** 4;
      if (glint > 0.15) {
        p.sparkle(gx, gy, Math.max(s * 0.075 * glint, 0.4), t * 0.4, solid(0xffffff, glint));
      }
    }
  }
}

export function ambience(p: Pen, radius: number, t: number) {
  const [w, h] = [p.w, p.h];
  if (!(w >= 8 && h >= 8)) return;

  // Subtle upper constellation web
  const chart: Pt[] = [
    [0.16, 0.18],
    [0.34, 0.12],
    [0.52, 0.24],
    [0.74, 0.15],
    [0.64, 0.34],
  ];
  const pts: Pt[] = chart.map(([u, v]) => [w * u, h * v]);
  const links: [number, number][] = [
    [0, 1],
    [1, 2],
    [2, 3],
    [2, 4],
    [3, 4],
  ];
  links.forEach(([aI, bI], i) => {
    const pulse = 0.06 + 0.1 * wave(t * 0.8 + i * 1.1) ** 2;
    p.line([pts[aI], pts[bI]], 0.8, solid(CYAN, pulse));
  });
  pts.forEach(([x, y], i) => {
    const inset = p.inset(x, radius);
    if (y <= inset + 1 || y >= h - inset - 1) return;
    const tw = wave(t * (1.0 + i * 0.3) + i * 2.1) ** 2;
    p.glow(x, y, 6, i % 2 === 0 ? GOLD : SKY, 0.12 + tw * 0.18);
    p.circle(x, y, 0.9 + tw * 0.5, solid(IVORY, 0.25 + tw * 0.45));
  });

  // Giant delicate partial astrolabe dial anchored past the lower-right corner
  const dialR = Math.max(Math.min(w, h) * 0.44, 6);
  const [cx, cy] = [w * 0.92, h * 0.88];
  p.glowBox(cx - dialR * 0.35, cy - dialR * 0.35, dialR * 0.9, dialR * 0.7, SKY, 0.12);
  p.glowBox(cx - dialR * 0.2, cy - dialR * 0.2, dialR * 0.6, dialR * 0.5, AMBER, 0.1);

  p.arc(cx, cy, dialR, PI * 0.96, PI * 1.54, 1.1, solid(GOLD, 0.22));
  p.arc(cx, cy, dialR * 0.82, PI * 0.98, PI * 1.52, 0.8, solid(CYAN, 0.18));
  p.arc(cx, cy, dialR * 0.58, PI * 0.98, PI * 1.52, 0.9, solid(VIOLET, 0.16));

  for (let i = 0; i < 16; i++) {
    const a = PI * 0.95 + remEuclid((i / 16) * PI * 0.62 + t * 0.03, PI * 0.62);
    const major = i % 3 === 0;
    const len = dialR * (major ? 0.09 : 0.045);
    const p0 = polar(cx, cy, a, dialR);
    const p1 = polar(cx, cy, a, dialR + len);
    const inset0 = p.inset(p0[0], radius);
    const inset1 = p.inset(p1[0], radius);
    if (
      p0[0] > radius &&
      p0[0] < w - radius &&
      p1[0] > radius &&
      p1[0] < w - radius &&
      p0[1] > inset0 + 1 &&
      p0[1] < h - inset0 - 1 &&
      p1[1] > inset1 + 1 &&
      p1[1] < h - inset1 - 1
    ) {
      p.line([p0, p1], major ? 1.1 : 0.75, solid(GOLD, major ? 0.28 : 0.15));
    }
  }

  // Drifting golden and cyan arcane dust motes
  for (let i = 0; i < 14; i++) {
    const u = remEuclid(hash(i, 61) + t * (0.005 + hash(i, 62) * 0.005), 1);
    const x = radius + Math.max(w - radius * 2, 0) * hash(i, 63);
    const y = h * (0.92 - u * 0.82);
    const inset = p.inset(x, radius);
    if (x <= inset + 1 || x >= w - inset - 1 || y <= inset + 1 || y >= h - inset - 1) continue;
    const edge = clamp(Math.min(u / 0.14, (1 - u) / 0.14), 0, 1);
    const a = (0.12 + 0.22 * wave(t * 1.2 + i * 1.9)) * edge;
    const col = i % 2 === 0 ? GOLD : CYAN;
    p.glow(x, y, 5.5, col, a * 0.45);
    p.circle(x, y, 0.8, solid(IVORY, a * 1.3));
  }
}
