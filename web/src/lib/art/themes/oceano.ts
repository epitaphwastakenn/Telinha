import { Pen, PI, bezier, grad, hash, linear, polar, solid, wave, type Pt, type Shape } from '../pen';
import { bloom, burst, cardEdge, cardUnit, each, edgeFlash, glitter, plate, ridge, ripple, starfield, sweep } from '../kit';

const mint = 0x63ffe6;
const ice = 0xc6ffff;
const violet = 0xba88ff;

function trench(p: Pen, focus: number, light = 1) {
  const { w, h } = p;
  p.rect(0, 0, w, h, 0, linear(180, [[0, 0x008eb6, 1], [0.42, 0x04477c, 1], [1, 0x080d37, 1]]));
  p.add(() => {
    p.blob(focus, 0, h * 1.65, h * 0.95, 0x05ffe4, 0.85 * light);
    p.blob(focus, 0, h * 0.84, h * 0.22, ice, 0.86 * light);
    for (let i = 0; i < 22; i++) {
      const x = focus + (hash(i, 1) - 0.5) * h * 2;
      const bottom = x + (x - focus) * 0.64 - h * 0.28;
      const width = h * (0.014 + hash(i, 2) * 0.14);
      p.poly([[x, 0], [x + width * 0.36, 0], [bottom + width, h], [bottom, h]], grad(180, mint, 0.23, 0x238cff, 0));
    }
    for (let i = 0; i < 130; i++) {
      const x = w * hash(i, 5);
      const y = h * 0.16 * hash(i, 4) ** 2;
      p.taper([[x, y], [x + h * 0.06, y + h * 0.015], [x + h * 0.17, y]], h * 0.016, 0, solid(ice, 0.32));
    }
  });
  for (const [layer, color] of [0x07356a, 0x081949, 0x060d2f].entries()) {
    const floor = (x: number) => {
      const bank = Math.abs(2 * x / w - 1) ** 2;
      return h * (0.86 + layer * 0.11 - bank * (0.49 + 0.09 * Math.sin(x / h * 15 + layer))
        + 0.045 * Math.cos(x / h * 11 + layer) + 0.024 * Math.sin(x / h * 41));
    };
    ridge(p, 0, w, floor, h * 1.2, solid(color, 0.86), 2);
    for (let i = 0; i < 24; i++) {
      const x = w * hash(i, 14 + layer);
      p.kelp(x, floor(x) + h * 0.03, h * (0.05 + hash(i, 8) * 0.16), h * 0.02, i, color, 0.8);
    }
  }
  starfield(p, 74, 0, 0, w, h, 48, 0.68, [mint, ice, violet]);
}

// Viewed from above, with the two cephalic fins pointing to the left.
function manta(p: Pen, t: number) {
  const tail = bezier([12, 0], [54, -5], [63, 32 + 12 * Math.sin(t)], [112, 12 + 18 * Math.sin(t - 1)], 28);
  p.taper(tail, 4, 0.4, grad(90, 0x021033, 1, mint, 0.95));
  for (const side of [-1, 1]) {
    const beat = Math.sin(t * 1.6 + side * 0.25);
    const tip: Pt = [11 + beat * 9, side * (49 + beat * 5)];
    const edge = (s: Shape) => {
      s.moveTo([-27, 0]);
      s.quadTo([-28, side * 12], [-19, side * 14]);
      s.cubicTo([-12, side * 21], [-10, side * 35], tip);
      s.cubicTo([5, side * 28], [11, side * 13], [26, side * 3]);
      s.lineTo([17, -side]);
      s.close();
    };
    p.fill(edge, linear(side > 0 ? 175 : 5, [[0, 0x02072a, 1], [0.45, 0x09235d, 1], [0.8, 0x2246b2, 1], [1, 0x31efec, 1]]));
    const leading = bezier([-20, side * 13], [-12, side * 21], [-10, side * 35], tip, 22);
    p.taper(leading, 3, 0.8, solid(mint, 0.96));
    p.taper(bezier(tip, [5, side * 28], [11, side * 13], [26, side * 3], 20), 2.4, 0.3, solid(violet, 0.96));
    p.taper(bezier([-21, side * 10], [-33, side * 14], [-31, side * 5], [-40, side * 6], 12), 7, 0.9, solid(0x031336, 1));
    p.taper(bezier([-24, side * 7], [-17, side * 14], [-5, side * 8], [0, side * 22], 14), 3.4, 0, solid(0x5cdfff, 0.92));
    for (let i = 0; i < 14; i++) {
      const [x, y] = leading[i + 2];
      p.circle(x + 3 + hash(i, 2) * 5, y - side * 3, 0.45 + hash(i, 8) * 0.82, solid(ice, 0.85));
    }
    p.circle(-24, side * 10, 1.35, solid(ice, 1));
  }
  p.taper(bezier([-22, 0], [-8, 0], [0, 0], [24, 0], 10), 5, 0.4, grad(90, 0x073d7a, 1, 0x088ebb, 0.5));
}

function plankton(p: Pen, t: number, count: number, size: number) {
  each(count, 83, t, 0.095, (life, i, seed) => {
    const x = p.w * hash(seed, 2) + size * 4 * Math.sin(i + life * 5);
    const y = p.h * (1 - life);
    const a = Math.sin(life * PI);
    const r = size * (0.3 + hash(i, 4) * 0.7);
    p.glow(x, y, r * 4, mint, a * 0.54);
    p.circle(x, y, r, solid(ice, a * 0.9));
  });
}

export function nameplate(p: Pen, r: number, t: number) {
  const { w, h } = p;
  const size = Math.min(h, w * 0.34);
  const x = p.flat ? w * 0.59 : w - size * 1.36;
  if (p.flat) {
    p.stamp(p.sprite('oceano-fossa', w, h, (q) => trench(q, x)), 0, 0);
    for (let i = 0; i < 9; i++) {
      const dx = (0.52 + i * 0.09 + 0.06 * Math.sin(t * 0.6)) * size;
      const y = h * (0.35 + 0.13 * Math.sin(i * 1.8 + t * 0.6));
      p.fish(x - dx, y, size * (0.07 + hash(i, 4) * 0.05), -1, t * 0.6 + i, 0x06305c, 0x031b45, 0.86);
    }
    p.jelly(w - size * 0.28, h * (0.5 + 0.06 * Math.sin(t)), size * 0.24, t, violet, 0.96);
  } else {
    const roomy = w / h >= 6.4;
    plate(p, 'oceano-abismo', [[0, 0x070e30, 0.45], [1, 0x071855, 1]], (q) => trench(q, x, roomy ? 1 : 0.72), roomy ? [4, 2] : [3.3, 1.5]);
  }
  const cx = x + size * 0.075 * Math.sin(t * 0.46);
  const cy = h * 0.5 + size * 0.035 * Math.sin(t * 0.92);
  p.add(() => p.glow(cx, cy, size * 0.75, 0x00e4ff, 0.46));
  p.placed(cx, cy, size * 0.0088, -0.49 + Math.sin(t * 0.52) * 0.08, (q) => manta(q, t));
  plankton(p, t, 12, size * 0.016);
}

function bubble(p: Pen, x: number, y: number, r: number, a: number) {
  p.glow(x, y, r * 2, 0x16ddff, a * 0.45);
  p.circle(x, y, r, grad(155, ice, a * 0.55, 0x046be2, a * 0.25));
  p.arc(x, y, r, 0, PI * 1.62, Math.max(0.55, r * 0.16), grad(180, ice, a, mint, a * 0.8));
  p.circle(x - r * 0.34, y - r * 0.4, r * 0.28, solid(0xffffff, a));
}

export function decoration(p: Pen, front: boolean, s: number, t: number) {
  const c = s / 2;
  const small = s < 40;
  if (!front) {
    p.glow(c, c, s * 0.91, 0x049fff, 0.96);
    p.ring(c, c, s * 0.6, s * 0.1, 0x0743a2, 1);
    const tide = Array.from({ length: 85 }, (_, j) => {
      const a = j * PI / 42;
      const ripple = 0.032 * Math.sin(8 * a - t * 1.5) + 0.015 * Math.cos(13 * a + t);
      return polar(c, c, a, s * (0.636 + ripple - 0.043 * Math.max(0, Math.sin(a)) ** 8));
    });
    p.add(() => {
      p.line(tide, s * 0.17, solid(0x0584fc, 0.31));
      p.line(tide, s * 0.09, solid(0x21ddff, 0.35));
      p.line(tide, s * 0.013, solid(ice, 0.76));
    });
    return;
  }
  p.ring(c, c, s * 0.536, s * 0.036, mint, 1);
  for (let i = 0; i < 3; i++) {
    const angle = i * PI * 2 / 3 + 0.22 * Math.sin(t * 0.85) - 0.25;
    const stream = (offset: number) => Array.from({ length: 33 }, (_, j) => {
      const v = j / 32;
      const crest = v ** 4 * (0.068 + 0.017 * Math.sin(t * 1.8 + i));
      return polar(c, c, angle + v * 2.42, s * (0.56 + crest + offset * v + 0.014 * Math.sin(v * 13 + t * 2 + i)));
    });
    const body = stream(0.016);
    p.ribbon(body, (v) => s * (0.052 + 0.11 * Math.sin(v * 2.55)), linear(145, [[0, mint, 1], [0.45, 0x048bf3, 1], [0.74, 0x0344bd, 1], [1, 0x29dfff, 1]]));
    p.taper(stream(-0.018), s * 0.026, 0.4, solid(ice, 0.84));
    if (!small) {
      p.taper(stream(0.072), 0.3, s * 0.062, solid(mint, 0.92));
      p.taper(stream(0.084), 0.4, s * 0.023, solid(ice, 1));
    }
    for (let j = 0; j < (small ? 2 : 12); j++) {
      const a = angle + 2.43 - hash(j, 8) * 0.46;
      const r = s * (0.69 + hash(j, 2) * 0.068 - (angle + 2.43 - a) * 0.24);
      p.circle(...polar(c, c, a, r), s * (0.009 + hash(j, 4) * 0.022), solid(ice, 0.93));
    }
    const pos = polar(c, c, angle + 2.6, s * (0.66 + 0.045 * wave(t * 2 + i)));
    bubble(p, ...pos, s * 0.056, 0.96);
    if (!small) {
      bubble(p, ...polar(c, c, angle + 1.35, s * 0.706), s * 0.033, 0.89);
      p.add(() => p.glow(...body[25], s * 0.23, mint, 0.75));
    }
    p.glint(...body[25], s * (0.09 + 0.09 * wave(t * 2 + i * 2)), ice, 0.98);
  }
}

export function ambience(p: Pen, radius: number, t: number) {
  const { w, h } = p;
  const u = cardUnit(p);
  const sea = p.sprite('oceano-profundo', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(155, [[0, 0x045574, 1], [0.46, 0x051534, 1], [0.84, 0x090e30, 1], [1, 0x311369, 1]]));
    q.add(() => {
      q.blob(w, h * 0.36, w * 0.54, h * 0.44, 0x004d99, 0.66);
      q.blob(0, h, w * 0.48, h * 0.33, 0x008692, 0.47);
    });
    starfield(q, 52, 0, 0, w, h, 56, 0.52, [mint, ice, violet]);
    for (let i = 0; i < 32; i++) {
      const x = w * hash(i, 4);
      const tall = u * (8 + 62 * Math.abs(2 * x / w - 1) ** 5) * (0.5 + hash(i, 2));
      q.kelp(x, h, tall, u * 4, i, i % 2 ? 0x08bfbc : 0x5277fd, 0.46);
    }
  });
  p.stamp(sea, 0, 0);
  for (const [dx, dy, size, color] of [[92, 0.44, 24, mint], [19, 0.63, 19, mint], [48, 0.49, 53, violet]]) {
    const phase = t * 0.65 + dx;
    const x = w - u * (dx + Math.sin(phase * 0.64) * 7);
    const y = h * dy + u * 10 * Math.sin(phase);
    p.add(() => p.glow(x, y, size * u * 1.3, color, 0.44));
    const span = size * u;
    if (size > 30) {
      for (const side of [-1, 1]) {
        const strand: Pt[] = [];
        for (let j = 0; j <= 26; j++) {
          const v = j / 26;
          const curl = Math.sin(phase * 2 - 10 * v) * v;
          strand.push([x + span * (side * (0.38 - v * 0.18) + curl * 0.18), y + span * v * 1.62]);
        }
        p.taper(strand, span * 0.027, 0.2, grad(180, ice, 0.85, violet, 0));
      }
    }
    p.jelly(x, y, span, phase, color, 0.88);
    if (size > 30) {
      const pulse = Math.sin(phase * 2.2);
      const top = y - span * (0.37 - pulse * 0.05);
      for (const d of [-0.65, -0.3, 0.3, 0.65]) {
        const dx = d * span * (0.5 + pulse * 0.05);
        p.outline((s) => {
          s.moveTo([x, top]);
          s.quadTo([x + dx, top + span * 0.04], [x + dx, y + span * 0.08]);
        }, span * 0.017, solid(ice, 0.57));
      }
      for (let i = -4; i <= 4; i++) {
        const dx = span * (0.5 + pulse * 0.05) * i / 5;
        p.circle(x + dx, y - span * 0.025, span * 0.018, solid(ice, 0.9));
      }
    }
  }
  plankton(p, t * 0.6, 20, 1.55 * u);
}

export function frame(p: Pen, radius: number, t: number) {
  const { w, h } = p;
  const tone = linear(160, [[0, ice, 1], [0.3, mint, 0.85], [0.75, 0x5f7cff, 0.65], [1, violet, 1]]);
  const u = cardEdge(p, 'oceano-borda', radius, tone, 0x28dfff);
  each(12, 41, t, 0.19, (life, i, seed) => {
    const dx = u * (5 + hash(seed, 1) * 7 + Math.sin(life * 6 + i) * 3);
    const y = h - u * (5 + life * (52 + hash(i, 2) * 45));
    bubble(p, i % 2 ? dx : w - dx, y, u * (1.3 + hash(i, 4) * 3.2), Math.sin(life * PI));
  });
}

export function entrance(p: Pen, r: number, k: number) {
  const { w, h } = p;
  const u = cardUnit(p);
  const reach = Math.max(w, h);
  sweep(p, r, k, mint, 0.4);
  bloom(p, w * 0.59, 0, reach * 0.8, k, 0x05ffe4, 0.4);
  ripple(p, w * 0.59, h * 0.14, reach * 0.9, k, [ice, mint, violet]);
  burst(k, () => each(36, 97, 0, 1, (life, i, seed) => {
    const x = w * hash(seed, 2) + u * 9 * Math.sin(life * 7 + i);
    const y = h * (1.06 - life * (0.5 + hash(seed, 3) * 0.65));
    bubble(p, x, y, u * (1.6 + hash(seed, 5) * 4.6), Math.sin(life * PI));
  }));
  glitter(p, k, 12, 53, 11 * u, [ice, mint, violet]);
  edgeFlash(p, r, k, mint);
}
