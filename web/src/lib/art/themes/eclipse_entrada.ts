import { Pen, PI, TAU, clamp, cssAngle, hash, linear, mix, polar, radial, solid, wave, type Pt, type Sprite } from '../pen';
import { cardUnit, edgeFlash, ridge, span, starfield } from '../kit';

export const entranceTime = 3.7;

const [second, third] = [1.75, 2.85];
const tilt = -0.75;
const axes = [[-0.42, 1, 0.36], [2.84, 0.92, 0.32], [0.9, 0.5, 0.22], [3.9, 0.58, 0.26], [-1.75, 0.34, 0.3], [1.9, 0.3, 0.26]];

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function covered(d: number, sun: number, moon: number): number {
  if (d >= sun + moon) return 0;
  if (d <= moon - sun) return 1;
  const a = sun * sun * Math.acos(clamp((d * d + sun * sun - moon * moon) / (2 * d * sun), -1, 1));
  const b = moon * moon * Math.acos(clamp((d * d + moon * moon - sun * sun) / (2 * d * moon), -1, 1));
  const c = 0.5 * Math.sqrt(Math.max((-d + sun + moon) * (d + sun - moon) * (d - sun + moon) * (d + sun + moon), 0));
  return clamp((a + b - c) / (PI * sun * sun), 0, 1);
}

function reach(a: number): [number, number] {
  let [best, pull] = [0, 0];
  for (const [axis, lift, wide] of axes) {
    const off = Math.atan2(Math.sin(a - axis), Math.cos(a - axis));
    const gain = lift * Math.exp(-((off / wide) ** 2));
    if (gain > best) [best, pull] = [gain, -off * lift];
  }
  return [1.7 + 3 * best, pull];
}

function coronaArt(p: Pen, sun: number, fine: boolean): Sprite | undefined {
  const size = sun * 10;
  const salt = fine ? 300 : 100;
  return p.sheet(`eclipse-abre-coroa-${salt}`, size, size, (q) => {
    const m = size / 2;
    q.add(() => {
      if (!fine) {
        q.glow(m, m, sun * 4.8, 0xf59e0b, 0.2);
        q.glow(m, m, sun * 3, 0xfde68a, 0.34);
        q.glow(m, m, sun * 1.9, 0xfff7e6, 0.8);
      }
      for (let i = 0; i < (fine ? 90 : 126); i++) {
        const axis = axes[i % axes.length];
        const a = i % 3 === 0 ? hash(i, salt) * TAU : axis[0] + (hash(i, salt) + hash(i, salt + 1) - 1) * axis[2] * 1.5;
        const [far, pull] = reach(a);
        const long = sun * (1.15 + (far - 1.15) * (0.35 + 0.65 * hash(i, salt + 2)));
        const bend = pull * 0.5 * hash(i, salt + 3);
        const points: Pt[] = [];
        for (let j = 0; j <= 6; j++) points.push(polar(m, m, a + bend * (j / 6) ** 2, sun * 0.96 + (long - sun * 0.96) * (j / 6)));
        const wide = sun * (fine ? 0.012 + 0.03 * hash(i, salt + 4) : 0.05 + 0.16 * hash(i, salt + 4));
        const lit = fine ? 0.4 : 0.26 + 0.24 * hash(i, salt + 5);
        q.taper(points, wide, wide * 0.15, linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, 0xfffaf0, lit], [0.55, 0xffe9bd, lit * 0.5], [1, 0xfbbf24, 0]]));
      }
    });
  }, 0.6);
}

function raysArt(p: Pen, size: number): Sprite | undefined {
  return p.sheet('eclipse-abre-raios', size * 2, size * 2, (q) => {
    q.add(() => {
      for (let i = 0; i < 22; i++) {
        const a = (i / 22) * TAU + hash(i, 81) * 0.22;
        q.taper([polar(size, size, a, size * 0.05), polar(size, size, a, size * (0.45 + 0.55 * hash(i, 82)))], size * (0.012 + 0.05 * hash(i, 83)), 0, linear(cssAngle(Math.cos(a), Math.sin(a)), [[0, 0xfff7e6, 0], [0.24, 0xfff7e6, 0.5], [0.58, 0xfde68a, 0.2], [1, 0xfbbf24, 0]]));
      }
    });
  }, 0.6);
}

function moonArt(p: Pen, moon: number): Sprite | undefined {
  const size = moon * 2 + 4;
  return p.sheet('eclipse-abre-lua', size, size, (q) => {
    const m = size / 2;
    q.circle(m, m, moon, radial(0.36, 0.34, 1.25, [[0, 0x1c1620, 1], [1, 0x050308, 1]]));
    q.clip((shape) => shape.circle(m, m, moon), () => {
      for (let i = 0; i < 9; i++) q.blob(m + (hash(i, 61) - 0.5) * moon * 1.5, m + (hash(i, 62) - 0.5) * moon * 1.5, moon * (0.16 + 0.3 * hash(i, 63)), moon * (0.12 + 0.22 * hash(i, 64)), 0x3a2f3f, 0.2);
    });
  });
}

function haloArt(p: Pen, sun: number): Sprite | undefined {
  return p.sheet('eclipse-abre-aro', sun * 3, sun * 3, (q) => q.circle(sun * 1.5, sun * 1.5, sun * 1.5, radial(0.5, 0.5, 1, [[0, 0xfff7e6, 0], [0.62, 0xfff7e6, 0], [0.71, 0xfffaf0, 0.95], [0.8, 0xffe8c2, 0.4], [1, 0xfde68a, 0]])));
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const base = clamp(Math.min(w, h) * 0.13, 10, 64);
  const zoom = 1 + 0.18 * smooth(span(s, 0.2, third + 0.2));
  const sun = base * zoom;
  const moon = sun * 1.04;
  const [sx, sy] = [w * 0.5, h * 0.37];
  const [ex, ey] = [Math.cos(tilt), Math.sin(tilt)];
  const d = s < second ? sun * (0.04 + 1.86 * ((second - s) / second) ** 2) : s < third ? sun * (0.04 - 0.08 * ((s - second) / (third - second))) : -sun * (0.04 + 0.46 * ((s - third) / (entranceTime - third)) ** 1.6);
  const [mx, my] = [sx + ex * d, sy + ey * d];
  const side = d >= 0 ? -1 : 1;
  const cover = covered(Math.abs(d), sun, moon);
  const dark = 1 - (1 - cover) ** 0.45;
  const glare = (1 - cover) ** 0.3;
  const thin = (sun + Math.abs(d) - moon) / sun;
  const veil = smooth(span(s, 0, 0.3)) * (1 - smooth(span(s, 3.08, 3.62)));
  const total = smooth(span(s, second - 0.3, second + 0.35)) * (1 - smooth(span(s, third + 0.02, third + 0.42)));
  const gem = thin > 0 && thin < 0.12 ? (1 - smooth(thin / 0.12)) * smooth(clamp(thin / 0.0015, 0, 1)) : 0;
  const flare = smooth(span(s, third, third + 0.3)) * (1 - smooth(span(s, third + 0.3, third + 0.8)));
  const rise = smooth(span(s, third, third + 0.5));
  const [dx, dy] = [sx + side * ex * sun, sy + side * ey * sun];
  const [gx, gy] = thin < 0.12 ? [dx, dy] : [sx + side * ex * sun * 0.85 * cover ** 0.8, sy + side * ey * sun * 0.85 * cover ** 0.8];
  const tone = (day: number, night: number) => mix(day, night, dark);
  const night = dark ** 3 * veil;
  const warm = s < 0.2 ? 0.012 : 0;
  const rays = raysArt(p, base * 6);
  p.rect(0, 0, w, h, 0, linear(180, [[0, tone(0x9a5c1c, 0x050308), 0.96 * veil], [0.55, tone(0xdc9a3c, 0x0d0911), 0.95 * veil], [1, tone(0xf8d590, 0x1b1009), 0.95 * veil]]));
  p.stamp(p.sheet('eclipse-abre-estrelas', w, h, (q) => starfield(q, 90, 0, 0, w, h * 0.84, 7, 1, [0xffffff, 0xfef3c7, 0xfed7aa]), 0.8), 0, 0, Math.max(night, warm));
  p.add((q) => {
    for (let i = 0; i < 7; i++) q.glint(w * (0.06 + 0.88 * hash(i, 31)), h * (0.05 + 0.6 * hash(i, 32)), (4 + 5 * hash(i, 33)) * u * wave(s * 2.2 + i * 1.7) ** 3, 0xfef3c7, night);
    q.glint(sx - sun * 3.1, sy + sun * 1.5, 7 * u, 0xffffff, night * (0.7 + 0.3 * wave(s * 5)));
    q.glowBox(w * 0.5, h * 0.9, w * 0.9, h * 0.2, 0xf97316, 0.55 * dark ** 2 * veil);
    q.glowBox(w * 0.5, h * 0.95, w * 0.7, h * 0.09, 0xfde68a, 0.4 * dark ** 2 * veil);
    q.glowBox(w * 0.5, h * 0.96, w, h * 0.24, 0xfff1d0, 0.4 * (1 - dark) * veil);
    q.stampAt(rays, gx, gy, zoom, s * 0.07, 0.4 * glare ** 1.5 * veil);
    const open = 1 - (1 - span(s, second - 0.3, second + 0.5)) ** 3;
    q.stampAt(coronaArt(p, base, false), sx, sy, zoom * (0.55 + 0.45 * open) * (1 + 0.03 * wave(s * 2.4)), 0.02 * (s - second), Math.max(total * veil, warm));
    q.stampAt(coronaArt(p, base, true), sx, sy, zoom * (0.66 + 0.38 * open), 0.05 * Math.sin(s * 1.3), Math.max(total * veil * (0.6 + 0.3 * wave(s * 3.1)), warm));
    q.glow(gx, gy, sun * 7, 0xffc76b, 0.32 * glare * veil);
    q.glow(gx, gy, sun * 3.2, 0xffe7b0, 0.42 * glare * veil);
    q.glow(gx, gy, sun * 1.5, 0xffffff, 0.4 * glare * veil);
    const rim = Math.max(total, gem * 0.8) * veil;
    q.glow(sx, sy, sun * 1.7, 0xffe8c2, 0.5 * rim);
    q.stampAt(haloArt(p, base), sx, sy, zoom, 0, Math.max(rim, warm));
    q.glow(dx, dy, sun * (2 + 9 * rise), 0xffc76b, 0.55 * flare);
    q.glow(dx, dy, sun * (1 + 5 * rise), 0xfff1d0, 0.8 * flare);
    q.glow(dx, dy, sun * 1.7, 0xffe8c2, 0.7 * gem * veil);
    q.stampAt(rays, dx, dy, 0.42 * zoom, s * 0.4, 0.7 * gem * veil);
    q.stampAt(rays, dx, dy, zoom * (0.5 + 1.4 * rise), s * 0.3, 0.85 * flare);
  });
  for (const [a, size] of [[2.5, 0.2], [1.1, 0.13], [3.6, 0.1], [-1.3, 0.08]]) {
    const [bx, by] = polar(sx, sy, a, sun * 1.05);
    p.blob(bx, by, sun * size * 0.45 * (1 + 0.2 * wave(s * 6 + a)), sun * size, 0xff3d6e, 0.95 * total * veil, a);
    p.add((q) => q.glow(bx, by, sun * size * 0.4, 0xffb3c4, 0.5 * total * veil));
  }
  p.stampAt(moonArt(p, base * 1.04), mx, my, zoom, 0, (s > second ? 1 : 0.05 + 0.95 * smooth(span(dark, 0.5, 0.97))) * veil * (1 - 0.9 * smooth(span(s, third + 0.14, third + 0.42))));
  p.clip((shape) => {
    shape.rect(-8, -8, w + 16, h + 16, 0);
    shape.circle(mx, my, moon);
  }, (q) => {
    q.circle(sx, sy, sun * 1.035, solid(0xff8fa3, smooth(span(dark, 0.85, 1)) * veil));
    q.circle(sx, sy, sun, radial(0.5, 0.5, 1, [[0, 0xffffff, veil], [0.72, 0xfffbea, veil], [1, 0xffdf9c, veil]]));
  });
  p.add((q) => {
    const base = Math.atan2(side * ey, side * ex);
    for (let i = 0; i < 13; i++) {
      const turn = (i - 6) * 0.09 + (hash(i, 71) - 0.5) * 0.06;
      const gap = Math.sqrt(sun * sun + d * d + 2 * sun * Math.abs(d) * Math.cos(turn)) - moon;
      const on = clamp((gap - hash(i, 72) * 0.012 * sun) / (0.006 * sun), 0, 1) * (1 - smooth(span(gap, 0.02 * sun, 0.05 * sun))) * veil;
      const [bx, by] = polar(sx, sy, base + turn, sun);
      q.glow(bx, by, sun * (0.08 + 0.09 * hash(i, 73)), 0xffffff, on);
      q.glow(bx, by, sun * 0.3, 0xffe8c2, on * 0.35);
    }
    q.glow(dx, dy, sun * 0.6, 0xffffff, 0.9 * gem * veil);
  });
  p.glint(dx, dy, sun * (0.5 + 0.16 * wave(s * 9)) * gem, 0xffffff, gem * veil, 0.2);
  ridge(p, -2, w + 2, (x) => h * (0.885 - 0.03 * Math.sin((x / w) * 5 + 1) - 0.022 * Math.sin((x / w) * 13 + 2) - 0.01 * Math.sin((x / w) * 31)), h + 2, linear(180, [[0, tone(0xb07a38, 0x1a100b), 0.97 * veil], [1, tone(0x8a5a26, 0x0a0605), 0.97 * veil]]), 4);
  p.add((q) => {
    q.glowBox(w * 0.5, h * 0.935, w, h * 0.04, 0xffe2a8, 0.3 * (1 - dark) * veil);
    q.glowBox(w * 0.5, h * 0.935, w, h * 0.04, 0x9a4a14, 0.3 * dark * veil);
  });
  ridge(p, -2, w + 2, (x) => h * (0.945 - 0.022 * Math.sin((x / w) * 4 + 4) - 0.014 * Math.sin((x / w) * 11 + 1)), h + 2, linear(180, [[0, tone(0x6b4217, 0x0b0705), 0.98 * veil], [1, tone(0x4a2c0e, 0x040302), 0.98 * veil]]), 4);
  p.stamp(p.sheet('eclipse-abre-vinheta', w, h, (q) => q.rect(0, 0, w, h, 0, radial(0.5, 0.37, 1.2, [[0, 0x000000, 0], [0.5, 0x000000, 0], [1, 0x000000, 0.5]])), 0.25), 0, 0, Math.max(total * veil, warm));
  p.add((q) => {
    const ghost = Math.max(0.5 * glare, gem, flare) * veil;
    for (const [at, size, color, a] of [[0.55, 0.3, 0xffd58a, 0.22], [1.25, 0.6, 0xff9d6b, 0.12], [1.7, 0.2, 0xfff1d0, 0.25], [2.3, 0.9, 0xfb7185, 0.07]]) q.glow(gx + (w / 2 - gx) * at, gy + (h / 2 - gy) * at, sun * size, color, a * ghost);
    q.glow(dx, dy, sun * (1.5 + 7 * rise), 0xffc76b, 0.4 * flare * smooth(span(s, third + 0.14, third + 0.42)));
    q.glowBox(dx, dy, sun * (4 + 14 * rise), sun * 0.16, 0xffffff, 0.7 * flare);
    const motes = smooth(span(s, third, third + 0.3)) * (1 - smooth(span(s, 3.3, entranceTime)));
    for (let i = 0; i < 40; i++) {
      const life = ((s - third) * (0.5 + 0.5 * hash(i, 91))) / 0.9;
      q.glow(w * hash(i, 92) + Math.sin(s * 3 + i) * 5 * u, h * (0.25 + 0.75 * hash(i, 93)) - life * h * 0.22, (1.2 + 2.2 * hash(i, 94)) * u, 0xfbbf24, motes * wave(s * (4 + 5 * hash(i, 95)) + i) * 0.9);
    }
  });
  const fly = smooth(span(s, third + 0.34, entranceTime));
  const grow = smooth(span(s, third, third + 0.3));
  p.glint(dx + (w - 9 * u - dx) * fly, dy + (9 * u - dy) * fly, sun * 1.1 * grow * (1 - fly) + 14 * u * fly, 0xffffff, grow, 0.2 + (1 - fly) * (s - third) * 0.6);
  edgeFlash(p, r, span(s, third + 0.18, entranceTime), 0xfbbf24, 1);
}
