// Hacker: a green terminal. The nameplate is code rain behind an emerald padlock inside a
// targeting HUD that fills up as the "hack" runs until the lock pops open, with CRT
// scanlines and a glitch now and then; the avatar border is a radar ring with rotating
// HUD segments, a tick scale and binary digits around it, locked on by corner brackets;
// the card rains code softly along its sides.

import { FRAC_PI_2, PI, Pen, TAU, clamp, grad, hash, mix, polar, remEuclid, smoothstep, solid, wave } from '../pen';
import type { Pt } from '../pen';

/** `x as usize`: truncates toward zero, negatives saturate to 0. */
const usize = (x: number) => Math.max(0, Math.trunc(x));

/**
 * One code glyph (a few katakana and digit shapes made of one or two strokes) in a
 * cell `gw` x `gh` with its top-left at (x, y).
 */
function glyph(p: Pen, x: number, y: number, gw: number, gh: number, id: number, color: number, alpha: number) {
  if (!(alpha > 0.01)) {
    return;
  }
  const k = Math.max(gw * 0.28, 0.7);
  const bg = solid(color, alpha);
  switch (id % 7) {
    // 0
    case 0:
      p.frame(x, y, gw, gh, gw * 0.4, k, color, alpha);
      break;
    // 1
    case 1:
      p.rect(x + (gw - k) * 0.6, y, k, gh, 0, bg);
      p.rect(x + gw * 0.1, y, (gw - k) * 0.6, k, 0, bg);
      break;
    // ア
    case 2:
      p.rect(x, y, gw, k, 0, bg);
      p.rect(x + gw * 0.4, y + gh * 0.35, k, gh * 0.65, 0, bg);
      break;
    // ニ
    case 3:
      p.rect(x + gw * 0.1, y + gh * 0.12, gw * 0.8, k, 0, bg);
      p.rect(x, y + gh - k, gw, k, 0, bg);
      break;
    // ト
    case 4:
      p.rect(x + gw * 0.2, y, k, gh, 0, bg);
      p.rect(x + gw * 0.2, y + gh * 0.4, gw * 0.8, k, 0, bg);
      break;
    // コ
    case 5:
      p.rect(x, y, gw, k, 0, bg);
      p.rect(x + gw - k, y, k, gh, 0, bg);
      break;
    // 十
    default:
      p.rect(x, y + gh * 0.38, gw, k, 0, bg);
      p.rect(x + (gw - k) * 0.5, y, k, gh, 0, bg);
      break;
  }
}

/**
 * Columns of code falling between x0 and x1, glyphs `cell` tall; `alphaAt` scales
 * each column by its position.
 */
function rain(
  p: Pen,
  x0: number,
  x1: number,
  h: number,
  cell: number,
  columns: number,
  trail: number,
  t: number,
  salt: number,
  headAlpha: number,
  alphaAt: (x: number) => number,
) {
  if (columns === 0 || !(x1 > x0)) {
    return;
  }
  const gap = (x1 - x0) / columns;
  const [gw, gh] = [cell * 0.62, cell * 0.8];
  for (let c = 0; c < columns; c++) {
    const x = x0 + (c + 0.2 + hash(c, salt) * 0.4) * gap;
    const fadeIn = alphaAt(x);
    if (!(fadeIn > 0.01)) {
      continue;
    }
    const speed = 0.35 + hash(c, salt + 1) * 0.5;
    // The head enters at the top as the end of the last trail leaves at the bottom.
    const span = h + cell * (trail + 1);
    const head = ((t * speed * 0.7 + hash(c, salt + 2) * 3) % 1) * span - cell;
    for (let k = 0; k < trail; k++) {
      const y = head - k * cell;
      if (y < -cell || y > h) {
        continue;
      }
      const row = remEuclid(Math.trunc(Math.floor(y / cell)), 97);
      const flick = k === 0 ? usize(t * 7) : usize(t * 0.8 + hash(c, salt + 3) * 5);
      const id = usize(hash(c * 131 + row * 7 + flick * 3, salt + 4) * 7);
      let color: number;
      let alpha: number;
      if (k === 0) {
        color = 0xecfccb;
        alpha = headAlpha;
      } else {
        color = k === 1 ? 0x86efac : 0x22c55e;
        alpha = headAlpha * 0.75 * (1 - k / trail);
      }
      if (k === 0) {
        p.glow(x + gw / 2, y + gh / 2, cell * 1.3, 0x4ade80, 0.45 * headAlpha * fadeIn);
      }
      if (k <= 1) {
        glyph(p, x, y, gw, gh, id, color, alpha * fadeIn);
      } else {
        fadedGlyph(p, x, y, gw, gh, id, color, alpha * fadeIn);
      }
    }
  }
}

/** An older glyph further up a column, reduced to a single stroke. */
function fadedGlyph(p: Pen, x: number, y: number, gw: number, gh: number, id: number, color: number, alpha: number) {
  if (!(alpha > 0.01)) {
    return;
  }
  const k = Math.max(gw * 0.28, 0.7);
  const bg = solid(color, alpha);
  switch (id % 7) {
    case 0:
      p.frame(x, y, gw, gh, gw * 0.4, k, color, alpha);
      break;
    case 1:
      p.rect(x + (gw - k) * 0.5, y, k, gh, 0, bg);
      break;
    case 2:
      p.rect(x, y + gh * 0.45, gw, k, 0, bg);
      break;
    case 3:
      p.rect(x + gw * 0.15, y, k, gh, 0, bg);
      break;
    case 4:
      p.rect(x + gw * 0.3, y + gh * 0.35, gw * 0.4, gh * 0.3, 0, bg);
      break;
    case 5:
      p.rect(x + gw - k, y + gh * 0.4, k, gh * 0.6, 0, bg);
      break;
    default:
      p.rect(x, y + gh - k, gw, k, 0, bg);
      break;
  }
}

/** Emerald padlock centered on (x, y), its body `l` wide; `open` lifts the shackle. */
function padlock(p: Pen, x: number, y: number, l: number, open: number, glow: number, glitch: number) {
  const e = Math.max(l * 0.045, 0.6);
  const [bw, bh] = [l, l * 0.8];
  const top = y - l * 0.1;
  const lift = open * l * 0.24;
  const rs = l * 0.27;
  const ts = l * 0.15;
  const ys = top - l * 0.22 - lift;
  // The shackle: a U from the left leg (long, it stays in the body) to the right one.
  const shackle: Pt[] = [];
  shackle.push([x - rs, top + l * 0.3 - lift]);
  for (let i = 0; i <= 14; i++) {
    const a = PI + (i / 14) * PI;
    shackle.push([x + rs * Math.cos(a), ys + rs * Math.sin(a)]);
  }
  shackle.push([x + rs, top + l * 0.08 - lift]);
  p.line(shackle, ts + e * 2, solid(0x052e16, 1));
  p.line(shackle, ts, grad(90, 0xecfdf5, 1, 0x16a34a, 1));
  const lit: Pt[] = shackle.slice(0, 7).map(([sx, sy]): Pt => [sx - ts * 0.18, sy]);
  p.line(lit, ts * 0.28, solid(0xffffff, 0.6));
  // Colour fringes when the screen glitches.
  if (glitch > 0) {
    const g = l * 0.12 * glitch;
    p.rect(x - bw / 2 - g, top, bw, bh, l * 0.16, solid(0xf0abfc, 0.55));
    p.rect(x - bw / 2 + g, top, bw, bh, l * 0.16, solid(0x22d3ee, 0.55));
  }
  // The body: outline, emerald fill, shade on the right, a glassy top and a lit edge.
  p.rect(x - bw / 2 - e, top - e, bw + e * 2, bh + e * 2, l * 0.16 + e, solid(0x052e16, 1));
  p.rect(x - bw / 2, top, bw, bh, l * 0.16, grad(180, 0x86efac, 1, 0x15803d, 1));
  p.rect(x - bw / 2, top, bw, bh, l * 0.16, grad(90, 0x052e16, 0, 0x052e16, 0.4));
  p.rect(x - bw / 2 + e, top + e, bw - e * 2, bh * 0.2, l * 0.12, grad(180, 0xffffff, 0.5, 0xffffff, 0));
  p.line([[x - bw * 0.4, top + bh * 0.24], [x - bw * 0.4, top + bh * 0.8]], l * 0.05, solid(0xf0fdf4, 0.55));
  p.line([[x - bw * 0.3, top + bh * 0.2], [x + bw * 0.38, top + bh * 0.2]], Math.max(l * 0.03, 0.5), solid(0x14532d, 0.55));
  // Keyhole, glowing from inside as the hack runs.
  const ky = top + bh * 0.48;
  p.circle(x, ky, l * 0.1, solid(0x022c22, 1));
  p.poly([[x - l * 0.045, ky], [x + l * 0.045, ky], [x + l * 0.075, ky + l * 0.22], [x - l * 0.075, ky + l * 0.22]], solid(0x022c22, 1));
  p.glow(x, ky + l * 0.06, l * 0.2, 0x4ade80, 0.35 + glow * 0.55);
  p.circle(x, ky, l * 0.04, solid(0xbbf7d0, 0.4 + glow * 0.6));
  // Rivets.
  for (const side of [-1, 1]) {
    const [rx, ry] = [x + side * bw * 0.34, top + bh * 0.8];
    p.circle(rx, ry, l * 0.045, solid(0x14532d, 0.9));
    p.circle(rx - l * 0.012, ry - l * 0.012, l * 0.02, solid(0xf0fdf4, 0.85));
  }
}

/** Screen glitch strength at `t`: a short burst every few seconds. */
function glitching(t: number, salt: number): number {
  const x = t * 0.23 + salt;
  const k = x - Math.trunc(x);
  return k < 0.03 ? 1 - Math.abs(k / 0.03 - 0.5) : 0;
}

export function nameplate(p: Pen, r: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Black glass with a green phosphor glow rising from the bottom.
  p.rect(0, 0, w, h, r, grad(90, 0x022c22, 0.12, 0x010b06, 0.96));
  p.rect(0, 0, w, h, r, grad(180, 0x000000, 0, 0x14532d, 0.42));
  const [lx, ly] = [w - r * 0.4 - h * 0.95, h * 0.5];
  p.glowBox(lx, ly, h * 1.7, h * 0.85, 0x16a34a, 0.32);

  // Code rain, fading in from the left.
  const cell = Math.max(h * 0.13, 3.5);
  const x1 = w - r * 0.5 - cell * 0.6;
  const gap = cell * 1.35;
  const x0 = Math.max(w * 0.33, x1 - gap * 16);
  const columns = usize(clamp(Math.floor((x1 - x0) / gap), 0, 16));
  const fadeTo = w * 0.12;
  // Columns behind the HUD's dark lens are skipped.
  const lens = h * 0.36 * 0.75;
  rain(p, x0, x1, h, cell, columns, 6, t, 1, 1, (x) => {
    return Math.abs(x - lx) < lens ? 0 : clamp((x - w * 0.31) / Math.max(fadeTo, 1), 0, 1);
  });

  // The hack: the HUD ring fills, the lock pops open, then it all starts over.
  const period = 4.6;
  const pq = t / period;
  const phase = pq - Math.trunc(pq);
  const progress = smoothstep(phase / 0.62);
  const open = smoothstep((phase - 0.62) / 0.06) * (1 - smoothstep((phase - 0.9) / 0.06));
  const burst = phase >= 0.62 ? Math.exp(-(phase - 0.62) / 0.06) : 0;
  const glitch = glitching(t, 0.5);
  const gx = lx + glitch * h * 0.05;

  const hr = h * 0.36;
  p.circle(gx, ly, hr, solid(0x010b06, 0.72));
  p.glow(gx, ly, hr * 1.2, 0x4ade80, 0.12 + burst * 0.5 + open * 0.15);
  const thin = Math.max(h * 0.014, 0.6);
  p.ring(gx, ly, hr, thin, 0x22c55e, 0.45);
  // Rotating HUD segments.
  const segments: [number, number][] = [[0, 1.2], [2.2, 0.55], [3.3, 1.5], [5.2, 0.4]];
  segments.forEach(([start, len], k) => {
    const a = start + t * (k % 2 === 0 ? 0.7 : -0.45);
    const rr = hr + h * (k % 2 === 0 ? 0.035 : 0.06);
    p.arc(gx, ly, rr, a, a + len, Math.max(h * 0.022, 0.8), solid(mix(0x4ade80, 0xecfccb, burst), 0.8));
  });
  // Ticks turning slowly the other way, every fourth longer (the short ones first, so
  // each kind shares a path).
  for (const long of [false, true]) {
    for (let i = 0; i < 16; i++) {
      if ((i % 4 === 0) !== long) continue;
      const a = (i / 16) * TAU - t * 0.15;
      const [a0, a1] = [hr + h * 0.085, hr + h * (long ? 0.12 : 0.1)];
      p.line([polar(gx, ly, a, a0), polar(gx, ly, a, a1)], thin, solid(0x86efac, long ? 0.8 : 0.45));
    }
  }
  // Progress around the inside, bright at its head.
  const pr = hr - h * 0.035;
  const done = Math.max(progress, open);
  if (done > 0.01) {
    const end = -FRAC_PI_2 + done * TAU;
    p.arc(gx, ly, pr, -FRAC_PI_2, end, Math.max(h * 0.03, 1), solid(mix(0x22c55e, 0xecfccb, burst), 0.85));
    const [hx, hy] = polar(gx, ly, end, pr);
    p.glow(hx, hy, h * 0.1, 0xbbf7d0, 0.7 * (1 - open));
  }
  padlock(p, gx, ly + h * 0.05, h * 0.34, open, progress, glitch);
  // A glint on the shackle when it opens.
  if (burst > 0.02) {
    const [sx, sy] = [gx - h * 0.09, ly - h * 0.2 - open * h * 0.08];
    p.glow(sx, sy, h * 0.25, 0xecfccb, burst * 0.7);
    p.sparkle(sx, sy, h * 0.16 * burst, 0.4, solid(0xffffff, burst));
  }

  // CRT scanlines and a sweep line rolling down.
  p.scanlines(w * 0.3, r, 0.3);
  const sw = t * 0.4;
  const sy = (sw - Math.trunc(sw)) * h * 1.2 - h * 0.1;
  for (let k = 1; k < 4; k++) {
    const tail = h * 0.04 * k;
    p.strip(w * 0.32, w, sy - tail, sy, r, grad(90, 0x4ade80, 0, 0x4ade80, 0.035));
  }
  p.strip(w * 0.32, w, sy - 0.5, sy + 0.5, r, grad(90, 0x4ade80, 0, 0xbbf7d0, 0.5));
  // Glitch: torn slices in magenta and cyan.
  if (glitch > 0) {
    const seed = usize(Math.floor(t * 0.23 + 0.5));
    for (let i = 0; i < 3; i++) {
      const y = h * hash(seed * 3 + i, 40);
      const bh = h * (0.04 + hash(seed * 3 + i, 41) * 0.08);
      const shift = (hash(seed * 3 + i, 42) - 0.5) * h * 0.4;
      const color = i % 2 === 0 ? 0xf0abfc : 0x22d3ee;
      p.strip(w * 0.38 + shift, w, y, y + bh, r, grad(90, color, 0, color, 0.35 * glitch));
    }
  }
}

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const w = Math.max(s * 0.07, 1.6);
  const thin = Math.max(s * 0.012, 0.6);
  if (!front) {
    p.glow(c, c, c * 1.5, 0x22c55e, 0.34);
    // A dark lens under the HUD.
    p.ring(c, c, c + w * 2.9, w * 2.9, 0x010b06, 0.6);
    // Radar ring hugging the photo, its sweep leaving a fading trail.
    const rr = c + w * 0.5;
    p.ring(c, c, c + w, w, 0x0f3d24, 1);
    const sweep = t * 2.1;
    p.trail(c, c, rr, sweep, 2.4, w, 0x86efac, 0.95);
    const [hx, hy] = polar(c, c, sweep, rr);
    p.glow(hx, hy, w * 1.8, 0xbbf7d0, 0.7);
    p.circle(hx, hy, w * 0.45, solid(0xf0fdf4, 1));
    // HUD segments turning both ways.
    const r2 = c + w * 1.75;
    const segments: [number, number][] = [[0, 1.1], [1.6, 0.45], [2.4, 1.5], [4.3, 0.3], [4.9, 0.9]];
    segments.forEach(([start, len], k) => {
      const a = start + t * 0.55;
      p.arc(c, c, r2, a, a + len, w * (k % 2 === 0 ? 0.5 : 0.32), solid(0x4ade80, 0.88));
    });
    for (let i = 0; i < 10; i++) {
      const a = (i / 10) * TAU - t * 0.35;
      p.arc(c, c, c + w * 2.35, a, a + 0.22, thin, solid(0x22c55e, 0.7));
    }
    // A tick scale.
    const r3 = c + w * 2.85;
    p.ring(c, c, r3 + thin * 0.5, thin, 0x22c55e, 0.35);
    for (const long of [false, true]) {
      for (let i = 0; i < 24; i++) {
        if ((i % 6 === 0) !== long) continue;
        const a = (i / 24) * TAU - FRAC_PI_2;
        const len = w * (long ? 0.7 : 0.35);
        p.line([polar(c, c, a, r3), polar(c, c, a, r3 + len)], thin, solid(0x86efac, long ? 0.85 : 0.45));
      }
    }
    // Binary digits flickering in two columns of text around the scale.
    const [gw, gh] = [Math.max(s * 0.032, 0.8), Math.max(s * 0.055, 1.2)];
    for (let i = 0; i < 12; i++) {
      const side = i < 6 ? PI : 0;
      const a = side + (i % 6) * 0.17 - 0.42;
      const [x, y] = polar(c, c, a, r3 + w * 1.25 + gw);
      const bit = hash(i + usize(t * 3 + hash(i, 50) * 4) * 12, 51) > 0.5;
      const alpha = 0.45 + 0.45 * wave(t * 3 + i);
      if (bit) {
        p.rect(x - thin / 2, y - gh / 2, thin, gh, 0, solid(0xbbf7d0, alpha));
      } else {
        p.frame(x - gw / 2, y - gh / 2, gw, gh, gw * 0.45, thin, 0xbbf7d0, alpha);
      }
    }
  } else {
    // Corner brackets locking on: they close in, hold, blink, and start over.
    const cq = t / 3.4;
    const cyc = cq - Math.trunc(cq);
    const close = smoothstep(cyc / 0.22);
    const blink = (cyc >= 0.24 && cyc < 0.28) || (cyc >= 0.31 && cyc < 0.35) ? 0.3 : 1;
    const half = c * (1.14 + (1 - close) * 0.28);
    const arm = c * 0.34;
    const width = Math.max(s * 0.028, 1);
    const alpha = (0.35 + close * 0.6) * blink;
    const corners: [number, number][] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
    for (const [sx, sy] of corners) {
      const [x, y] = [c + sx * half, c + sy * half];
      p.line([[x - sx * arm, y], [x, y], [x, y - sy * arm]], width, solid(0x4ade80, alpha));
    }
    // A blinking dot and a readout flickering next to the top right bracket.
    const [x, y] = [c + half + width * 2, c - half];
    const on = wave(t * 5) > 0.3;
    if (on) {
      p.glow(c - half, c - half - width * 2.5, width * 3, 0x4ade80, 0.6);
    }
    p.rect(c - half - width * 0.6, c - half - width * 3.1, width * 1.2, width * 1.2, width * 0.3, solid(0xbbf7d0, on ? 1 : 0.3));
    for (let k = 0; k < 3; k++) {
      const len = s * (0.06 + hash(k + usize(t * 4) * 3, 52) * 0.1) * close;
      p.rect(x, y + k * width * 1.8, len, width * 0.8, 0, solid(0x86efac, 0.75 * blink));
    }
  }
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  // Code rain, strongest along the sides so the middle stays calm.
  const columns = clamp(usize(Math.floor(w / 22)), 1, 14);
  rain(p, 2, w - 2, h, 7, columns, 6, t * 0.5, 60, 0.5, (x) => {
    const off = clamp(Math.abs(x - w / 2) / (w / 2), 0, 1);
    return 0.25 + 0.75 * off * off;
  });
  // HUD corners.
  const [inset, arm] = [radius * 0.35 + 3, radius + 6];
  const corners: [number, number][] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
  for (const [sx, sy] of corners) {
    const x = sx < 0 ? inset : w - inset;
    const y = sy < 0 ? inset : h - inset;
    p.line([[x, y - sy * arm], [x, y], [x - sx * arm, y]], 1.3, solid(0x4ade80, 0.38));
  }
  // A slow scan band and its bright edge.
  const sw = t * 0.07;
  const sy = (sw - Math.trunc(sw)) * h * 1.3 - h * 0.15;
  p.strip(0, w, sy - h * 0.12, sy, radius, grad(180, 0x22c55e, 0, 0x22c55e, 0.05));
  p.strip(0, w, sy - 0.5, sy + 0.5, radius, grad(90, 0x4ade80, 0, 0x86efac, 0.14));
  // A glitch line now and then.
  const glitch = glitching(t, 0.1);
  if (glitch > 0) {
    const seed = usize(Math.floor(t * 0.23 + 0.1));
    for (let i = 0; i < 2; i++) {
      const y = h * (0.1 + hash(seed * 2 + i, 61) * 0.8);
      const color = i === 0 ? 0xf0abfc : 0x22d3ee;
      p.strip(0, w, y, y + 2, radius, grad(90, color, 0, color, 0.22 * glitch));
    }
  }
}
