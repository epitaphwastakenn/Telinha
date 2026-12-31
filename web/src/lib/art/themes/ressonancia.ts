import { PI, TAU, hash, linear, polar, solid, wave, type Pen } from '../pen';
import { cardEdge, cardUnit, edgeSweep, glowRing, plate, twinkles } from '../kit';
import { acid, amber, bolt, cornerAt, cornerSize, docking, ember, emblemArt, flick, island, paintSky, pale, toxic } from './ressonancia_entrada';

export function nameplate(p: Pen, r: number, t: number): void {
  const at = plate(p, 'ressonancia-placa', [[0, 0x1a1008, 0.3], [0.5, 0x12241c, 0.9], [1, 0x0f3a34, 1]], (q, { w, h, X }) => {
    const wide = w - X(4.6);
    q.translated(X(4.6), -h * 0.35, () => paintSky(q, wide, h * 1.55));
    island(q, X(3.55), h * 0.46, h * 0.5, h * 0.24, 1120, 0x6fae86, 0x1f4a44, 0.45, 0);
    island(q, X(0.4), h * 0.34, h * 0.6, h * 0.26, 1140, 0x769a50, 0x22352a, 0.26, 3);
    island(q, X(2.5), h * 0.7, h * 1.2, h * 0.6, 1160, 0x7f9a3e, 0x2a2a1a, 0.08, 9);
    island(q, X(0.75), h * 0.86, h * 1.5, h * 0.7, 1180, 0x94803a, 0x2b2317, 0.06, 9);
  });
  const h = p.h;
  const [x, y] = [at.X(1.42), h * 0.4];
  const breath = 1 + 0.05 * Math.sin(t * 2.3);
  p.add((q) => {
    q.glow(x, y, h * 0.34 * breath, toxic, 0.7);
    q.glow(x, y, h * 0.16 * breath, acid, 0.9);
    q.glow(x, y, h * 0.07, 0xffffff, 1);
    for (let i = 0; i < 3; i++) if (hash(i, flick(t, 11) + 61) > 0.4) bolt(q, [x, y], polar(x, y, hash(i, flick(t, 11)) * TAU, h * (0.2 + 0.22 * hash(i, flick(t, 11) + 5))), h * 0.008, acid, 0.85, 3000 + i * 7 + flick(t, 11) * 3, 1);
  });
  twinkles(p, 3, (i, n) => [at.X(0.2 + hash(i * 3 + n, 5) * 3), h * (0.1 + 0.4 * hash(i * 3 + n, 6))], h * 0.07, 8, t, pale);
}

const ringColors = [0xffa62e, 0xff6a12, 0xffc65a, 0xff8a1c, 0xd94a08];

export function decoration(p: Pen, front: boolean, s: number, t: number): void {
  const c = s / 2;
  const wide = Math.max(s * 0.075, 1.8);
  const small = s < 40;
  if (!front) {
    p.add((q) => {
      q.blob(c, c, c * 1.7, c * 1.7, ember, 0.42);
      q.blob(c * 0.6, c * 0.6, c, c, toxic, 0.22);
    });
    glowRing(p, c, c, c + wide * 0.5, wide, ringColors, t * 0.04);
    if (!small) p.add((q) => {
      for (let i = 0; i < 3; i++) q.arc(c, c, c + wide * 1.9, t * 0.4 + (i / 3) * TAU, t * 0.4 + (i / 3) * TAU + 0.9, Math.max(s * 0.012, 0.7), solid(amber, 0.8));
    });
    return;
  }
  p.add((q) => {
    for (let i = 0; i < (small ? 1 : 2); i++) {
      const step = flick(t + i * 0.4, 9);
      if (hash(i, step + 51) < 0.45) continue;
      const a = hash(i, Math.floor(t * 0.8) + i * 9) * TAU;
      bolt(q, polar(c, c, a, c + wide * 0.6), polar(c, c, a + 0.75, c + wide * 0.9), Math.max(s * 0.011, 0.6), acid, 0.95, 3300 + i * 11 + step * 5, small ? 0 : 2);
    }
  });
  const rad = s * 0.15;
  const [x, y] = polar(c, c, 0.78, c + wide * 0.7);
  p.circle(x, y, rad * 1.02, solid(0x160c05, 0.94));
  p.stampAt(emblemArt(p, rad, 'emblema-avatar'), x, y, 1, 0, 1);
  p.add((q) => q.glow(x, y, rad * 1.7, amber, 0.22 + 0.16 * wave(t * 1.8)));
}

export function ambience(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const u = cardUnit(p);
  const surge = Math.max(0, Math.sin(t * 0.7) - 0.86) * 6 * (0.5 + 0.5 * hash(flick(t, 14), 151));
  p.add((q) => {
    q.blob(w * 0.86, h * 0.36, w * 0.5, h * 0.3, ember, 0.13 + 0.05 * wave(t * 0.5), -0.4);
    q.blob(w * 0.12, h * 0.9, w * 0.5, h * 0.26, toxic, 0.1 + 0.05 * wave(t * 0.4 + 2) + 0.16 * surge, 0.3);
    for (let i = 0; i < 28; i++) {
      const life = (t * (0.05 + 0.05 * hash(i, 31)) + hash(i, 32)) % 1;
      const x = w * hash(i, 33) + Math.sin(t * 0.7 + i * 2) * 8 * u;
      const y = h * (1.04 - 1.1 * life);
      const a = Math.sin(life * PI) * (0.4 + 0.6 * wave(t * (1.4 + hash(i, 34)) + i * 2));
      q.glow(x, y, 4 * u, i % 4 ? ember : acid, a * 0.55);
      q.glow(x, y, 1.2 * u, i % 4 ? 0xffe2b0 : pale, a * 0.9);
    }
  });
  const rad = Math.min(w, h) * 0.36;
  p.stampAt(emblemArt(p, rad, 'emblema-fundo'), w * 0.84, h * 0.6, 1, -0.12, 0.075 + 0.02 * wave(t * 0.6));
}

export function frame(p: Pen, radius: number, t: number): void {
  const [w, h] = [p.w, p.h];
  const tone = linear(140, [[0, 0x8dff4a, 0.9], [0.28, 0x3f8a2a, 0.5], [0.6, 0xff8a1f, 0.65], [1, 0xffc46a, 1]]);
  const u = cardEdge(p, 'ressonancia-moldura', radius, tone, ember, (q, k) => {
    for (const [x, y, sx, sy] of [[10, 10, 1, 1], [w - 10 * k, 10, -1, 1], [10, h - 10 * k, 1, -1]]) q.line([[x, y + 10 * k * sy], [x, y], [x + 10 * k * sx, y]], 1.2, solid(amber, 0.6));
  });
  edgeSweep(p, t, 0.07, 0xffc070, u);
  if (docking(p)) return;
  const [x, y] = cornerAt(w, h, u);
  const rad = cornerSize * u;
  const cyc = t * 0.31;
  const zap = cyc - Math.floor(cyc);
  p.stampAt(emblemArt(p, rad, 'emblema-canto'), x, y, 1, 0, 1);
  p.add((q) => {
    q.glow(x, y, rad * 1.8, amber, 0.16 + 0.16 * wave(t * 1.8));
    if (zap < 0.14 && hash(flick(t, 16), 161) > 0.25) for (let i = 0; i < 2; i++) bolt(q, i ? [x + rad, y] : [x, y + rad], i ? [w - 1, y - (50 + 40 * hash(1, Math.floor(cyc))) * u] : [x - (60 + 60 * hash(2, Math.floor(cyc))) * u, h - 1], 0.8 * u, acid, 0.85, 3600 + i * 5 + flick(t, 16) * 3, 2);
  });
}

export { entrance, entranceTime } from './ressonancia_entrada';
