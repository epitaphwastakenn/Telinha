import { Pen, PI, TAU, clamp, hash, mix, radial, solid, type Pt, type Sprite } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.5;

const abyss = 0x05020f;
const lilac = 0xc4b5fd;
const violet = 0x8b5cf6;
const orchid = 0xf0abfc;
const ice = 0xdbeafe;
const cyan = 0x67e8f9;
const crushFrom = 1.06;
const bang = 1.3;
const lean = -0.2;
const flat = 0.23;
const discReach = 3.7;
const starCount = 150;
const dockFrom = 2.3;
const dockTo = 3.1;
const gasTones = [0x7c3aed, 0x1d4ed8, 0xbe185d, 0x22d3ee, 0xc026d3, 0x6d28d9];
const starTones = [0xffffff, ice, 0xfbcfe8, lilac];
const marks: [number, number, number][] = [[-24, -24, 10], [-54, -13, 5.5], [-14, -56, 4.5], [-86, -20, 3], [-22, -84, 3], [20, -20, 7], [44, -12, 3], [12, -44, 3]];
const links: [number, number][] = [[0, 1], [1, 3], [0, 2], [2, 4], [5, 6], [5, 7]];

interface Scene {
  p: Pen;
  s: number;
  w: number;
  h: number;
  cx: number;
  cy: number;
  u: number;
  m: number;
  reach: number;
  full: number;
  hole: number;
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function streak(q: Pen, c: number, rad: number, at: number, long: number, thick: number, tone: number, alpha: number) {
  const n = clamp(Math.ceil((long * rad) / (thick * 5)), 3, 14);
  for (let j = 0; j < n; j++) {
    const a = at + (long * (j + 0.5)) / n;
    q.blob(c + Math.cos(a) * rad, c + Math.sin(a) * rad, ((long * rad) / n) * 1.15, thick, tone, alpha * Math.sin((PI * (j + 0.5)) / n), a + PI / 2);
  }
}

function discArt(p: Pen, far: number, tier: number): Sprite | undefined {
  const size = far * 2.08;
  const [from, to] = tier ? [0.5, 1] : [0.335, 0.64];
  const tone = (v: number) => (v < 0.48 ? mix(0xffffff, 0xffc7f5, (v - 0.33) / 0.15) : v < 0.68 ? mix(0xffc7f5, 0xb794f6, (v - 0.48) / 0.2) : mix(0xb794f6, 0x60a5fa, (v - 0.68) / 0.32));
  return p.sheet(`galaxia-disco-${tier}`, size, size, (q) => {
    const c = size / 2;
    q.fill((sh) => sh.circle(c, c, far), radial(0.5, 0.5, 1, tier ? [[0, 0xa78bfa, 0], [0.44, 0xd8a4ff, 0], [0.56, 0xc9a2ff, 0.42], [0.72, 0x8b7cf8, 0.28], [0.88, 0x5b8df8, 0.12], [1, 0x38bdf8, 0]] : [[0, 0xffffff, 0], [0.322, 0xffffff, 0], [0.345, 0xffffff, 0.85], [0.4, 0xfff0fb, 0.6], [0.5, 0xffc7f5, 0.42], [0.62, 0xd8a4ff, 0.24], [0.72, 0xa78bfa, 0]]));
    q.add(() => {
      for (let i = 0; i < 74; i++) {
        const v = from + (to - from) * hash(i, 11 + tier) ** 0.8;
        streak(q, c, far * v, hash(i, 12 + tier) * TAU, (0.5 + hash(i, 13 + tier) * 1.5) * (0.7 + v), far * (0.008 + hash(i, 14 + tier) * 0.022), mix(tone(v), 0xffffff, 0.3), 0.07 + hash(i, 15 + tier) * 0.15);
      }
      for (let i = 0; i < 22; i++) {
        const v = from + (to - from) * hash(i, 16 + tier) ** 0.7;
        const at = hash(i, 17 + tier) * TAU;
        q.ribbon(Pen.ellipsePoints(c, c, far * v, far * v, 0, at, at + 0.5 + hash(i, 18 + tier) * 1.1, 24), (x) => far * 0.004 * Math.sin(x * PI), solid(0xffffff, 0.2 + hash(i, 19 + tier) * 0.3));
      }
    });
    q.layer({ blend: 'destination-out' }, () => {
      for (let i = 0; i < 30; i++) {
        const v = from + 0.04 + (to - from - 0.04) * hash(i, 21 + tier);
        streak(q, c, far * v, hash(i, 22 + tier) * TAU, (0.6 + hash(i, 23 + tier) * 1.6) * (0.7 + v), far * (0.007 + hash(i, 24 + tier) * 0.016), 0x000000, 0.3 + hash(i, 25 + tier) * 0.4);
      }
    });
  });
}

function haloArt(p: Pen, hole: number): Sprite | undefined {
  const far = hole * 1.9;
  return p.sheet('galaxia-halo-lente', far * 2, far * 2, (q) => {
    const c = far;
    q.add(() => {
      q.fill((sh) => sh.circle(c, c, far), radial(0.5, 0.5, 1, [[0, 0xffffff, 0], [0.5, 0xffffff, 0], [0.535, 0xffffff, 0.5], [0.6, 0xfbe7ff, 0.34], [0.72, orchid, 0.2], [0.86, violet, 0.1], [1, 0x4f6df5, 0]]));
      for (const [mid, wing, gain, lift] of [[-PI / 2, 1.9, 1, 1], [PI / 2, 1.35, 0.4, 0.45]]) {
        for (let j = 0; j <= 34; j++) {
          const a = mid - wing + (2 * wing * j) / 34;
          const weight = Math.cos(((a - mid) / wing) * (PI / 2)) ** 1.1;
          const [x, y] = [Math.cos(a), Math.sin(a)];
          q.blob(c + x * hole * (1.16 + 0.12 * weight * lift), c + y * hole * (1.16 + 0.12 * weight * lift), hole * 0.3, hole * (0.05 + 0.2 * weight * lift), mix(orchid, 0xffffff, 0.3), 0.34 * weight * gain, a + PI / 2);
          q.blob(c + x * hole * 1.07, c + y * hole * 1.07, hole * 0.26, hole * (0.03 + 0.07 * weight * lift), 0xffffff, 0.5 * weight * gain, a + PI / 2);
        }
      }
      q.ring(c, c, hole * 1.035, hole * 0.02, 0xffffff, 0.8);
    });
  });
}

function galaxyArt(p: Pen, size: number): Sprite | undefined {
  return p.sheet('galaxia-nascente', size * 2, size * 2, (q) => {
    const c = size;
    const armAt = (arm: number, v: number, wind: number, drift: number): [number, number, number] => {
      const a = arm * PI + v * wind + drift;
      const far = size * (0.09 + 0.84 * v ** 0.9);
      return [c + Math.cos(a) * far, c + Math.sin(a) * far, a];
    };
    q.add(() => {
      q.blob(c, c, size * 0.98, size * 0.98, 0x5b21b6, 0.26);
      for (let arm = 0; arm < 4; arm++) {
        const spur = arm >= 2;
        const count = spur ? 34 : 72;
        for (let i = 0; i < count; i++) {
          const v = (i / (count - 1)) * (spur ? 0.62 : 1);
          const [x, y, a] = armAt(spur ? arm - 2 + 0.5 : arm, v, 5.3, (hash(i, 31 + arm) - 0.5) * 0.12);
          const blot = size * (0.11 - 0.05 * v) * (0.7 + hash(i, 32 + arm) * 0.6) * (spur ? 0.7 : 1);
          const tint = v < 0.3 ? mix(0xfbcfe8, 0xc4a5ff, v / 0.3) : mix(0xc4a5ff, 0x60a5fa, (v - 0.3) / 0.7);
          q.blob(x, y, blot * 1.9, blot * 0.8, tint, (spur ? 0.11 : 0.2) * (1 - v * 0.5), a + PI / 2 + 0.3);
        }
      }
    });
    q.add(() => {
      for (let arm = 0; arm < 2; arm++) {
        for (let i = 0; i < 130; i++) {
          const v = 0.05 + (i / 129) * 0.9;
          const [x, y, a] = armAt(arm, v, 5.3, 0.04 + (hash(i, 35 + arm) - 0.5) * 0.07);
          const blot = size * (0.03 - 0.012 * v) * (0.6 + hash(i, 36 + arm) * 0.8);
          q.blob(x, y, blot * 2.2, blot * 0.75, mix(0xffffff, 0xbfdbfe, v), 0.3 * (1 - v * 0.55) * (0.5 + hash(i, 37 + arm) * 0.5), a + PI / 2 + 0.3);
        }
      }
    });
    q.layer({ blend: 'destination-out' }, () => {
      for (let arm = 0; arm < 2; arm++) {
        for (let i = 0; i < 50; i++) {
          const v = 0.08 + (i / 49) * 0.86;
          const [x, y, a] = armAt(arm, v, 5.3, -0.3 + (hash(i, 41 + arm) - 0.5) * 0.08);
          const blot = size * (0.06 - 0.025 * v) * (0.7 + hash(i, 42 + arm) * 0.7);
          q.blob(x, y, blot * 2.2, blot * 0.7, 0x000000, 0.6 * (1 - v * 0.5), a + PI / 2 + 0.3);
        }
      }
    });
    q.add(() => {
      for (let i = 0; i < 40; i++) {
        const v = 0.16 + hash(i, 51) * 0.76;
        const [x, y] = armAt(i % 2, v, 5.3, (hash(i, 52) - 0.5) * 0.2);
        q.glow(x, y, size * (0.02 + hash(i, 53) * 0.03), i % 3 ? 0xf472b6 : cyan, 0.5 + hash(i, 54) * 0.4);
      }
    });
    for (let i = 0; i < 440; i++) {
      const onArm = i % 4 !== 0;
      const v = hash(i, 61) ** (onArm ? 0.8 : 0.6);
      const [ax, ay] = armAt(i % 2, v, 5.3, (hash(i, 62) - 0.5) * (onArm ? 0.34 : TAU));
      const [x, y] = [ax + (hash(i, 63) - 0.5) * size * 0.07, ay + (hash(i, 64) - 0.5) * size * 0.07];
      const big = hash(i, 65) ** 5;
      const dot = size * (0.0034 + big * 0.008);
      if (big > 0.4) q.add(() => q.glow(x, y, dot * 4, starTones[i % 4], 0.6));
      q.circle(x, y, Math.max(dot, 0.3), solid(starTones[i % 4], 0.5 + hash(i, 66) * 0.5));
    }
    q.add(() => {
      q.blob(c, c, size * 0.26, size * 0.1, 0xfbcfe8, 0.3, 0.5);
      q.blob(c, c, size * 0.15, size * 0.15, 0xfbcfe8, 0.6);
      q.blob(c, c, size * 0.06, size * 0.06, 0xffffff, 0.9);
    });
  });
}

function backdrop(scene: Scene) {
  const { p, s, w, h, cx, cy, reach } = scene;
  const dim = 0.92 * span(s, 0.02, 0.32) ** 0.8 * (1 - span(s, bang - 0.02, bang + 0.25));
  if (!(dim > 0.004)) return;
  p.rect(0, 0, w, h, 0, solid(abyss, dim));
  p.add((q) => {
    q.blob(cx - w * 0.3, cy - h * 0.3, reach * 0.8, reach * 0.5, 0x4c1d95, 0.22 * dim, 0.5);
    q.blob(cx + w * 0.34, cy + h * 0.36, reach * 0.8, reach * 0.5, 0x1e3a8a, 0.24 * dim, -0.4);
    q.blob(cx + w * 0.2, cy - h * 0.42, reach * 0.5, reach * 0.3, 0x9d174d, 0.14 * dim, -0.2);
  });
}

function starAt(scene: Scene, i: number, time: number): [number, number, number, number] {
  const { w, h, cx, cy, u, full } = scene;
  const drift = Math.min(time, bang) * 26 * u;
  const x = ((hash(i, 301) * 1.6 * w + drift * (0.5 + hash(i, 305))) % (1.6 * w)) - 0.3 * w - cx;
  const y = ((hash(i, 302) * 1.6 * h + drift * 0.3) % (1.6 * h)) - 0.3 * h - cy;
  const far = Math.hypot(x, y);
  const pull = span(time, crushFrom, bang) ** 2.2;
  const out = 1 - (1 - span(time - bang, 0, 0.5 + 0.45 * hash(i, 306))) ** 3;
  const part = time < bang ? (1 - pull) ** (1 + 2 * hash(i, 307)) : out;
  const drag = 0.55 * span(time, 0.1, 0.9) * ((full * 2.2) / (far + full * 1.2));
  const at = Math.atan2(y, x) + (time < bang ? drag + pull * 2.8 : 1.9 * (1 - out));
  return [far * part, at, hash(i, 303) ** 3, 0.35 + 0.65 * hash(i, 304)];
}

function stars(scene: Scene) {
  const { p, s, cx, cy, u, hole } = scene;
  const show = span(s, 0.04, 0.3) * (1 - span(s - bang, 0.8, 1.7));
  if (!(show > 0.01)) return;
  const bent = hole * 1.9;
  const still = s < crushFrom;
  p.add((q) => {
    for (let i = 0; i < starCount; i++) {
      const [beta, at, big, shine] = starAt(scene, i, s);
      const size = u * (0.5 + big * 1.4);
      const tone = starTones[i % 4];
      const a = show * shine * (0.7 + 0.3 * Math.sin(s * (5 + hash(i, 308) * 9) + i));
      if (!still) {
        const [x, y] = [cx + Math.cos(at) * beta, cy + Math.sin(at) * beta];
        if (i % 2 === 0) {
          const trail: Pt[] = [];
          for (let j = 3; j >= 1; j--) {
            const [before, turn] = starAt(scene, i, s - j * 0.014);
            trail.push([cx + Math.cos(turn) * before, cy + Math.sin(turn) * before]);
          }
          trail.push([x, y]);
          if (Math.hypot(x - trail[0][0], y - trail[0][1]) > 2 * u) q.taper(trail, 0.1 * u, size * 1.3, solid(tone, a * 0.55));
        }
        q.glow(x, y, size * 2.8, tone, a * 0.6);
        q.circle(x, y, size * 0.8, solid(0xffffff, a));
        continue;
      }
      const root = Math.sqrt(beta * beta + 4 * bent * bent);
      const far = (beta + root) / 2;
      const stretch = far / Math.max(beta, 0.01);
      const squeeze = 0.5 * (1 + beta / root);
      const [x, y] = [cx + Math.cos(at) * far, cy + Math.sin(at) * far];
      if (stretch < 1.7) {
        q.glow(x, y, size * 2.8, tone, a * 0.6);
        q.circle(x, y, size * 0.8, solid(0xffffff, a));
      } else {
        const half = Math.min(((size * stretch) / far) * 2.2, 1.5);
        q.ribbon(Pen.ellipsePoints(cx, cy, far, far, 0, at - half, at + half, 14), (v) => Math.max(size * 1.4 * squeeze, 0.7 * u) * Math.sin(v * PI) ** 1.4, solid(mix(tone, 0xffffff, 0.5), a));
        q.glow(x, y, size * 2.2, tone, a * 0.35);
      }
      const near = (root - beta) / 2;
      if (near > hole * 1.06 && beta < bent * 2.4) {
        const half = Math.min((size / Math.max(beta, 0.01)) * 2.2, 1.3);
        q.ribbon(Pen.ellipsePoints(cx, cy, near, near, 0, at + PI - half, at + PI + half, 12), (v) => Math.max(size * (1 - squeeze) * 3, 0.7 * u) * Math.sin(v * PI) ** 0.8, solid(tone, a * 0.5));
      }
    }
  });
}

function singularity(scene: Scene, discs: (Sprite | undefined)[], halo: Sprite | undefined) {
  const { p, s, cx, cy, u, hole, full } = scene;
  if (!(hole > 0.4)) return;
  const k = hole / full;
  const far = full * discReach;
  const gas = span(s, 0.24, 0.64);
  const crush = span(s, crushFrom, bang);
  const hot = Math.min(1 + crush * 0.6, 1.5);
  const [cl, sl] = [Math.cos(lean), Math.sin(lean)];
  const plane = (x: number, y: number): Pt => [cx + (x * cl - y * flat * sl) * k, cy + (x * sl + y * flat * cl) * k];
  const half = (near: boolean) => p.add((q) => q.placed(cx, cy, k, lean, (z) => z.clip((sh) => sh.rect(-far * 1.1, near ? 0 : -far * 1.1, far * 2.2, far * 1.1), (y) => {
    y.stampAt(discs[1], 0, 0, 1, s * 1.7 + crush * 5, gas * 0.85);
    y.stampAt(discs[0], 0, 0, 1, s * 4.4 + crush * 9, gas * 0.85);
  }), k * flat));
  p.add((q) => {
    q.blob(cx, cy, hole * 6, hole * 3.6, 0x4c1d95, 0.5 * gas, lean);
    q.blob(cx, cy, hole * 3.4, hole * 1.9, violet, 0.26 * gas, lean);
  });
  half(false);
  const up = lean - PI / 2;
  p.add((q) => {
    q.stampAt(halo, cx, cy, k, lean, Math.min(gas * hot, 1));
    for (let i = 0; i < 14; i++) {
      const lap = (hash(i, 201) + s * (0.4 + hash(i, 202) * 0.45)) % 1;
      const at = up - 1.75 + lap * 3.5;
      const rad = hole * (1.08 + hash(i, 203) * 0.3);
      q.blob(cx + Math.cos(at) * rad, cy + Math.sin(at) * rad, hole * 0.3, hole * 0.045, 0xffffff, 0.42 * gas * Math.sin(lap * PI) ** 1.5, at + PI / 2);
    }
  });
  p.blob(cx - cl * hole * 2.5, cy - sl * hole * 2.5, hole * 1.7, hole * 0.5, abyss, 0.3 * gas, lean);
  p.add((q) => q.blob(cx + cl * hole * 2.2, cy + sl * hole * 2.2, hole * 2, hole * 0.5, ice, 0.4 * gas, lean));
  p.circle(cx, cy, hole, solid(0x000000, 1));
  half(true);
  p.add((q) => {
    for (let i = 0; i < 26; i++) {
      const life = (s * (0.8 + hash(i, 211) * 0.6) + hash(i, 212)) % 1;
      const trail: Pt[] = [];
      let hidden = false;
      for (let j = 5; j >= 0; j--) {
        const v = Math.max(life - j * 0.008, 0);
        const rad = far * (0.36 + 1.25 * (1 - v) ** 1.7);
        const a = hash(i, 213) * TAU + 2.6 / (1.12 - v);
        const at = plane(Math.cos(a) * rad, Math.sin(a) * rad);
        if (j === 0 && Math.sin(a) < 0 && Math.hypot(at[0] - cx, at[1] - cy) < hole) hidden = true;
        trail.push(at);
      }
      if (hidden) continue;
      const a = Math.sin(life * PI) ** 0.6 * gas;
      q.taper(trail, 0.1 * u, 1.2 * u, solid(lilac, a * 0.4));
      q.glow(trail[5][0], trail[5][1], 3 * u, ice, a * 0.6);
      q.glow(trail[5][0], trail[5][1], 1.1 * u, 0xffffff, a);
    }
  });
  if (crush > 0.55) p.glint(cx, cy, u * 44 * span(crush, 0.55, 1) ** 2, 0xffffff, span(crush, 0.55, 1));
}

function birth(scene: Scene) {
  const { p, s, w, h, cx, cy, u, reach } = scene;
  const b = s - bang;
  if (b > 2.4) return;
  p.rect(0, 0, w, h, 0, solid(0xf3ecff, (1 - span(b, 0, 0.16)) ** 1.5 * 0.92));
  p.add((q) => {
    const light = (1 - span(b, 0, 0.75)) ** 2;
    q.blob(cx, cy, reach * 1.3, reach * 1.3, violet, light * 0.8);
    q.blob(cx, cy, reach * 0.7, reach * 0.7, orchid, light * 0.8);
    q.blob(cx, cy, reach * 0.3, reach * 0.3, 0xffffff, light);
    for (let i = 0; i < 36; i++) {
      const out = 1 - Math.exp(-2.4 * b * (0.6 + hash(i, 401)));
      const at = hash(i, 402) * TAU + 0.7 * out;
      const far = reach * (0.12 + hash(i, 403) * 0.95) * out;
      const size = reach * (0.14 + hash(i, 404) * 0.26) * (0.45 + 0.75 * out);
      const a = Math.min(b * 9, 1) * (1 - span(b, 0.45, 1.5 + hash(i, 405) * 0.7)) ** 1.4 * (0.16 + hash(i, 406) * 0.2);
      q.blob(cx + Math.cos(at) * far, cy + Math.sin(at) * far * 0.85, size * (1 + hash(i, 407) * 0.8), size, gasTones[i % gasTones.length], a, at + 1.2);
    }
  });
  for (const [delay, tiltY, turn, gain] of [[0, 1, 0, 1], [0.05, 0.34, lean, 0.8], [0.2, 0.6, lean + 1.1, 0.4]]) {
    const life = span(b - delay, 0, 0.8);
    if (!(life > 0 && life < 1)) continue;
    const rad = reach * 1.5 * (1 - (1 - life) ** 3);
    const a = (1 - life) ** 1.5 * gain;
    const wide = u * (1.1 + 2.2 * (1 - life));
    const flicker = (v: number) => 0.45 + 0.55 * Math.sin(v * TAU * 3 + delay * 40 + b * 5) ** 2 * (0.6 + 0.4 * Math.sin(v * TAU * 7 + 1.3));
    p.add((q) => q.placed(cx, cy, 1, turn, (z) => {
      for (const [soft, strength] of [[30, 0.035], [18, 0.06], [9, 0.1]]) z.ring(0, 0, rad + (soft * u) / 2, soft * u, violet, a * strength);
      z.conicRing(0, 0, rad + wide * 1.6, wide * 1.2, (v) => [cyan, a * 0.5 * flicker(v)]);
      z.conicRing(0, 0, rad - wide * 1.6, wide * 1.2, (v) => [orchid, a * 0.5 * flicker(v + 0.2)]);
      z.conicRing(0, 0, rad, wide, (v) => [0xffffff, a * 0.95 * flicker(v + 0.1)]);
    }, tiltY));
  }
}

function galaxyAt(scene: Scene, time: number): Pt {
  const dock = smooth(span(time, dockFrom, dockTo));
  return [scene.cx + (scene.w * 0.8 - scene.cx) * dock, scene.cy + (scene.h * 0.5 - scene.cy) * dock];
}

function galaxy(scene: Scene, art: Sprite | undefined, size: number) {
  const { p, s, m } = scene;
  const b = s - bang;
  if (b < 0.03 || s > dockTo + 0.3) return;
  const born = span(b, 0.03, 0.9) - 1;
  const grow = 1 + born * born * (2.4 * born + 1.4);
  const dock = smooth(span(s, dockFrom, dockTo));
  const scale = (0.1 + 0.9 * grow) * (1 + (clamp(m * 0.15, 8, 64) / size - 1) * dock);
  const [x, y] = galaxyAt(scene, s);
  const turn = -4.6 * (1 - Math.exp(-2.2 * b));
  const tiltY = 0.86 + (0.48 - 0.86) * dock;
  const alpha = Math.min(b * 6, 1) * (1 - 0.45 * dock) * (1 - span(s, dockTo - 0.2, dockTo + 0.3));
  p.add((q) => q.placed(x, y, scale, lean + (-0.5 - lean) * dock, (z) => z.stampAt(art, 0, 0, 1, turn), scale * tiltY), alpha);
}

function constellation(scene: Scene) {
  const { p, s, w, h, u } = scene;
  const spot = (i: number): Pt => [(marks[i][0] < 0 ? w : 0) + marks[i][0] * u, h + marks[i][1] * u];
  const leave = (i: number) => 1.95 + i * 0.05;
  const flight = 0.6;
  for (const [i, [, , size]] of marks.entries()) {
    const from = galaxyAt(scene, leave(i));
    const to = spot(i);
    const life = span(s, leave(i), leave(i) + flight);
    if (life <= 0) continue;
    const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
    const bow = (i % 2 ? 1 : -1) * 0.34;
    const mid: Pt = [(from[0] + to[0]) / 2 - dy * bow, (from[1] + to[1]) / 2 + dx * bow - 30 * u];
    const at = (v: number): Pt => [(1 - v) ** 2 * from[0] + 2 * (1 - v) * v * mid[0] + v * v * to[0], (1 - v) ** 2 * from[1] + 2 * (1 - v) * v * mid[1] + v * v * to[1]];
    if (life < 1) {
      const head = smooth(life);
      const trail: Pt[] = [];
      for (let j = 0; j <= 12; j++) trail.push(at(Math.max(head - 0.26 * (1 - j / 12), 0)));
      p.add((q) => {
        q.taper(trail, 0.2 * u, 5 * u, solid(violet, 0.3));
        q.taper(trail, 0.2 * u, 2.2 * u, solid(lilac, 0.8));
        q.glow(trail[12][0], trail[12][1], 13 * u, orchid, 0.7);
        q.glow(trail[12][0], trail[12][1], 5 * u, 0xffffff, 1);
      });
      continue;
    }
    const landed = s - leave(i) - flight;
    const flare = (1 - span(landed, 0, 0.7)) ** 2;
    if (flare > 0.01) {
      p.add((q) => {
        q.glow(to[0], to[1], size * u * 4.2, orchid, flare * 0.8);
        q.glow(to[0], to[1], size * u * (2 + 7 * span(landed, 0, 0.5)), violet, (1 - span(landed, 0, 0.5)) ** 1.4 * 0.45);
      });
      p.glint(to[0], to[1], size * u * (1.1 + 2.3 * flare), 0xffffff, flare, landed * 1.6);
    }
  }
  p.add((q) => {
    for (const [a, b] of links) {
      const from = Math.max(leave(a), leave(b)) + flight;
      const life = span(s, from, from + 0.34);
      const glow = (1 - span(s, from + 0.34, from + 0.9)) ** 1.5;
      if (life <= 0 || glow <= 0.01) continue;
      const [pa, pb] = [spot(a), spot(b)];
      const tip: Pt = [pa[0] + (pb[0] - pa[0]) * life, pa[1] + (pb[1] - pa[1]) * life];
      q.line([pa, tip], 3.4 * u, solid(violet, 0.35 * glow));
      q.line([pa, tip], 1.3 * u, solid(0xffffff, 0.9 * glow));
      if (life < 1) q.glow(tip[0], tip[1], 6 * u, 0xffffff, 0.9);
    }
  });
}

function stardust(scene: Scene) {
  const { p, s, w, h, cx, cy, u, reach } = scene;
  if (s < bang) return;
  const rest = 1 - span(s, entranceTime - 0.4, entranceTime);
  p.add((q) => {
    for (let i = 0; i < 70; i++) {
      const age = s - bang - 0.08 - hash(i, 501) * 0.7;
      const life = 1 + hash(i, 502);
      if (!(age > 0 && age < life)) continue;
      const at = hash(i, 503) * TAU + 0.5 * (1 - Math.exp(-1.4 * age));
      const far = reach * (0.2 + hash(i, 504) * 0.85) * (1 - Math.exp(-3 * age));
      const x = cx + Math.cos(at) * far + Math.sin(age * 2.6 + i) * 5 * u;
      const y = cy + Math.sin(at) * far + 16 * u * age * age;
      const a = rest * Math.sin((age / life) * PI) ** 0.8 * (0.4 + 0.6 * Math.sin(age * (8 + hash(i, 505) * 9) + i) ** 2);
      q.glow(x, y, u * 3.6, i % 2 ? lilac : cyan, a * 0.5);
      q.glow(x, y, u * 1.2, 0xffffff, a);
    }
  });
  for (let i = 0; i < 10; i++) {
    const age = (s - bang - 0.25 - hash(i, 511) * 1.3) / 0.6;
    if (!(age > 0 && age < 1)) continue;
    const a = Math.sin(age * PI) ** 1.3;
    p.glint(w * (0.07 + hash(i, 512) * 0.86), h * (0.07 + hash(i, 513) * 0.86), u * (8 + hash(i, 514) * 9) * a, i % 2 ? ice : orchid, a, (age - 0.4) * 0.8);
  }
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h] = [p.w, p.h];
  const m = Math.min(w, h);
  const full = m * 0.15;
  const swell = 1 - (1 - span(s, 0.18, 0.78)) ** 3;
  const crush = span(s, crushFrom, bang) ** 2;
  const scene: Scene = { p, s, w, h, cx: w / 2, cy: h * 0.46, u: cardUnit(p), m, reach: Math.hypot(w, h) / 2, full, hole: s < bang ? full * swell * (1 - crush) * (1 + 0.015 * Math.sin(s * 11)) : 0 };
  const discs = [discArt(p, full * discReach, 0), discArt(p, full * discReach, 1)];
  const halo = haloArt(p, full);
  const size = m * 0.46;
  const spiral = galaxyArt(p, size);
  backdrop(scene);
  stars(scene);
  if (s < 0.34) p.glint(scene.cx, scene.cy, scene.u * 40 * Math.sin(span(s, 0, 0.34) * PI) ** 0.8, 0xffffff, Math.sin(span(s, 0, 0.34) * PI) ** 0.5, s * 2);
  if (s < bang) singularity(scene, discs, halo);
  else {
    birth(scene);
    galaxy(scene, spiral, size);
    constellation(scene);
  }
  stardust(scene);
  edgeFlash(p, r, span(s, bang + 0.08, bang + 1.3), lilac, 0.9);
}
