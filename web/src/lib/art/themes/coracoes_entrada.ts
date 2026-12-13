import { Pen, PI, TAU, clamp, hash, linear, radial, solid, wave, type Pt, type Shape, type Sprite, type Stop } from '../pen';
import { cardUnit, edgeFlash, span } from '../kit';

export const entranceTime = 3.7;

const rose = 0xfb7185;
const blush = 0xfda4af;
const cherry = 0xf43f5e;
const milk = 0xffe4e6;
const drawFrom = 0.28;
const drawTo = 1.0;
const fillFrom = 0.95;
const fillTo = 1.9;
const landTime = 0.45;
const burstAt = 2.98;
const beats: [number, number][] = [[2.04, 1], [2.22, 0.55], [2.52, 1], [2.7, 0.55]];
const miniBase = 32;
const sparkCount = 18;
const edgeCount = 128;
const pitch = 2.45;
const forms = new Map<string, Form>();
const tones: Stop[][] = [
  [[0, 0xffffff, 1], [0.3, 0xffe4e6, 1], [0.66, 0xfda4af, 1], [1, 0xf43f5e, 1]],
  [[0, 0xffffff, 1], [0.3, 0xffc2d1, 1], [0.66, 0xfb7185, 1], [1, 0xbe123c, 1]],
  [[0, 0xffd9df, 1], [0.3, 0xff8fa3, 1], [0.66, 0xf43f5e, 1], [1, 0x9f1239, 1]],
  [[0, 0xffb3c1, 1], [0.3, 0xf43f5e, 1], [0.66, 0xbe123c, 1], [1, 0x6b0f2a, 1]],
  [[0, 0xff8fa3, 1], [0.3, 0xe11d48, 1], [0.66, 0x9f1239, 1], [1, 0x4c0519, 1]],
];
const tubeBands: [number, number, number][] = [[27, cherry, 0.028], [20, cherry, 0.04], [14, cherry, 0.06], [9.5, rose, 0.1], [6, rose, 0.18], [3, blush, 0.8], [1.2, 0xffffff, 1]];

interface Slot {
  x: number;
  y: number;
  order: number;
  size: number;
  tone: number;
}

interface Form {
  cx: number;
  cy: number;
  scale: number;
  slots: Slot[];
  low: number;
  high: number;
  top: number;
  bottom: number;
}

function smooth(x: number): number {
  return x * x * (3 - 2 * x);
}

function curve(t: number): Pt {
  return [16 * Math.sin(t) ** 3, -(13 * Math.cos(t) - 5 * Math.cos(2 * t) - 2 * Math.cos(3 * t) - Math.cos(4 * t)) - 2.5];
}

function thumpAt(s: number): number {
  let sum = 0;
  for (const [at, amp] of beats) sum += amp * Math.exp(-(((s - at) / 0.065) ** 2));
  return sum;
}

function formFor(w: number, h: number): Form {
  const key = `${Math.round(w)}|${Math.round(h)}`;
  const known = forms.get(key);
  if (known) return known;
  const edge: Pt[] = [];
  for (let i = 0; i < edgeCount; i++) edge.push(curve((i / edgeCount) * TAU));
  const room = (x: number, y: number) => {
    let odd = false;
    let near = Infinity;
    for (let i = 0, j = edgeCount - 1; i < edgeCount; j = i++) {
      const [a, b] = [edge[i], edge[j]];
      if (a[1] > y !== b[1] > y && x < ((b[0] - a[0]) * (y - a[1])) / (b[1] - a[1]) + a[0]) odd = !odd;
      const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
      const along = clamp(((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy || 1), 0, 1);
      near = Math.min(near, Math.hypot(x - a[0] - dx * along, y - a[1] - dy * along));
    }
    return odd ? near : -near;
  };
  const slots: Slot[] = [];
  let n = 0;
  const put = (x: number, y: number, size: number) => {
    const lit = 1 - Math.hypot(x + 6.5, y + 6.5) / 25 + (hash(n, 3) - 0.5) * 0.34;
    slots.push({ x, y, order: (15.5 - y) / 31 + (hash(n, 4) - 0.5) * 0.12, size, tone: clamp(Math.floor((1 - lit) * 5), 0, 4) });
  };
  let row = 0;
  for (let gy = -16; gy <= 16; gy += pitch * 0.866, row++) {
    for (let gx = -18 + (row % 2) * pitch * 0.5; gx <= 18; gx += pitch, n++) {
      const [x, y] = [gx + (hash(n, 1) - 0.5) * pitch * 0.4, gy + (hash(n, 2) - 0.5) * pitch * 0.4];
      const free = room(x, y);
      if (free >= 0.62) put(x, y, Math.min(pitch * (1.02 + 0.5 * hash(n, 5)), free * 2.15));
    }
  }
  for (let gy = -16; gy <= 16; gy += pitch * 0.5) {
    for (let gx = -18; gx <= 18; gx += pitch * 0.5, n++) {
      const free = room(gx, gy);
      const size = free * 2.1;
      if (free < 0.5 || free > 1.2 || slots.some((slot) => Math.hypot(slot.x - gx, slot.y - gy) < (slot.size + size) * 0.4)) continue;
      put(gx, gy, size);
    }
  }
  const [low, high] = [Math.min(...slots.map((slot) => slot.order)), Math.max(...slots.map((slot) => slot.order))];
  slots.sort((a, b) => a.size - b.size);
  const made = { cx: w / 2, cy: h / 2, scale: Math.min((0.8 * w) / 32, (0.64 * h) / 29), slots, low, high, top: Math.min(...edge.map((pt) => pt[1])), bottom: Math.max(...edge.map((pt) => pt[1])) };
  if (forms.size > 5) forms.clear();
  forms.set(key, made);
  return made;
}

function miniArt(p: Pen, n: number): Sprite | undefined {
  const box = miniBase * 1.5;
  return p.sheet(`coracoes-abre-mini-${n}`, box, box, (q) => {
    const m = box / 2;
    q.add(() => q.glow(m, m, miniBase * 0.62, rose, 0.4));
    q.heart(m, m, miniBase, 0, radial(0.34, 0.26, 1.25, tones[n]));
    q.add(() => {
      q.blob(m - miniBase * 0.21, m - miniBase * 0.2, miniBase * 0.2, miniBase * 0.115, 0xffffff, 0.8, -0.7);
      q.blob(m + miniBase * 0.2, m - miniBase * 0.24, miniBase * 0.1, miniBase * 0.06, 0xffffff, 0.35, 0.6);
    });
  }, 1.25);
}

function bokehArt(p: Pen): Sprite | undefined {
  return p.sheet('coracoes-abre-bokeh', 64, 64, (q) => {
    q.add(() => {
      for (let i = 0; i < 7; i++) q.heart(32, 32, 30 + i * 4.5, 0, solid(blush, 0.05));
    });
  });
}

function veilArt(p: Pen, u: number): Sprite | undefined {
  const [w, h] = [p.w, p.h];
  return p.sheet('coracoes-abre-veu', w, h, (q) => {
    q.rect(0, 0, w, h, 0, linear(180, [[0, 0x1f0510, 0.97], [0.5, 0x450a20, 0.97], [1, 0x6e1030, 0.97]]));
    q.add(() => {
      q.blob(w / 2, h / 2, w * 0.8, h * 0.6, 0xbe123c, 0.3);
      for (let i = 0; i < 22; i++) {
        const size = (8 + 24 * hash(i, 3)) * u;
        q.blob(w * hash(i, 1), h * hash(i, 2), size, size, i % 3 ? 0xfecdd3 : 0xf472b6, 0.05 + 0.09 * hash(i, 4));
      }
    });
  });
}

function trace(form: Form, from: number, to: number, grow: number): Pt[] {
  const points: Pt[] = [];
  const steps = Math.max(Math.ceil(64 * Math.abs(to - from)), 2);
  for (let i = 0; i <= steps; i++) {
    const [x, y] = curve((from + ((to - from) * i) / steps) * PI);
    points.push([form.cx + x * form.scale * grow, form.cy + y * form.scale * grow]);
  }
  return points;
}

function loop(form: Form, grow: number): Pt[] {
  return trace(form, -1, 1, grow).slice(0, -1);
}

function tube(q: Pen, points: Pt[], closed: boolean, u: number, alpha: number, heat: number) {
  for (const [width, color, strength] of tubeBands) {
    const size = width * (width > 4 ? 1 + 0.45 * heat : 1) * u;
    if (closed) q.outline((shape) => shape.points(points, true), size, solid(color, strength * alpha));
    else q.line(points, size, solid(color, strength * alpha));
  }
}

function halo(q: Pen, points: Pt[], width: number, alpha: number) {
  const build = (shape: Shape) => shape.points(points, true);
  q.outline(build, width * 3.2, solid(cherry, 0.1 * alpha));
  q.outline(build, width * 1.9, solid(rose, 0.2 * alpha));
  q.outline(build, width, solid(blush, 0.5 * alpha));
  q.outline(build, width * 0.3, solid(0xffffff, 0.9 * alpha));
}

export function entrance(p: Pen, r: number, k: number) {
  const s = k * entranceTime;
  const [w, h, u] = [p.w, p.h, cardUnit(p)];
  const form = formFor(w, h);
  const arts = tones.map((_, n) => miniArt(p, n));
  const bokeh = bokehArt(p);
  const cover = smooth(span(s, 0, 0.3)) * (1 - smooth(span(s, burstAt, burstAt + 0.3)));
  const thump = thumpAt(s);
  const blast = s - burstAt;
  const done = (s - fillFrom - landTime) / (fillTo - fillFrom - landTime);
  const at = (t: number): Pt => {
    const [x, y] = curve(t);
    return [form.cx + x * form.scale, form.cy + y * form.scale];
  };
  p.stamp(veilArt(p, u), 0, 0, cover);
  p.add((q) => {
    for (let i = 0; i < 9; i++) {
      const rise = (s * (0.035 + 0.05 * hash(i, 31)) + hash(i, 32)) % 1;
      q.stampAt(bokeh, w * hash(i, 34) + Math.sin(s * 0.9 + i) * 8 * u, h * (1.12 - 1.24 * rise), (0.6 + 1.1 * hash(i, 33)) * u, (hash(i, 35) - 0.5) * 0.7, cover * (0.25 + 0.3 * hash(i, 36)) * Math.sin(rise * PI));
    }
    const size = Math.min(w, h) * 0.62 * (1 + 0.22 * thump);
    q.blob(form.cx, form.cy, size, size, cherry, cover * (0.16 * span(s, drawFrom, fillTo) + 0.3 * thump));
  });
  const body = 1 - span(blast, 0, 0.08);
  if (done > 0 && body > 0) {
    const level = (15.5 - 31 * (form.low + done * (form.high - form.low) - 0.06) - form.top) / (form.bottom - form.top);
    const [from, to] = [clamp(level - 0.05, 0, 1), clamp(level + 0.03, 0, 1)];
    p.fill((shape) => shape.points(loop(form, 1 + 0.07 * thump), true), linear(180, [[0, 0x6b0f2a, 0], [from, 0x6b0f2a, 0], [to, 0x6b0f2a, 0.92 * body], [1, 0x3b0716, 0.92 * body]]));
  }
  const drawn = span(s, drawFrom, drawTo);
  const rim = 1 - smooth(span(s, burstAt - 0.02, burstAt + 0.12));
  if (drawn > 0 && rim > 0) {
    p.add((q) => {
      if (drawn < 1) tube(q, trace(form, -drawn, drawn, 1), false, u, rim, thump);
      else tube(q, loop(form, 1 + 0.07 * thump), true, u, rim, thump);
      if (drawn < 1) {
        for (const side of [1, -1]) {
          const [hx, hy] = at(side * drawn * PI);
          q.glow(hx, hy, 16 * u, rose, 0.9);
          q.glow(hx, hy, 6 * u, 0xffffff, 1);
          q.glint(hx, hy, 15 * u, milk, 1, s * 3);
        }
      }
      for (let i = 0; i < sparkCount * 2; i++) {
        const along = (Math.floor(i / 2) + hash(i, 11)) / sparkCount;
        const age = (s - drawFrom - along * (drawTo - drawFrom)) / (0.45 + 0.4 * hash(i, 12));
        if (age <= 0 || age >= 1) continue;
        const [x, y] = at((i % 2 ? 1 : -1) * along * PI);
        q.glow(x + (hash(i, 13) - 0.5) * 30 * u * age, y + (10 + 50 * hash(i, 14)) * u * age * age - 8 * u * age, 3 * u, i % 3 ? rose : milk, (1 - age) ** 1.4);
      }
      const split = span(s, drawFrom - 0.14, drawFrom + 0.1);
      if (split > 0 && split < 1) {
        const [x, y] = at(0);
        q.glint(x, y, 26 * u * Math.sin(split * PI), 0xffffff, 1);
        q.glow(x, y, 22 * u * Math.sin(split * PI), rose, 0.9);
      }
      const meet = span(s, drawTo - 0.03, drawTo + 0.32);
      if (meet > 0 && meet < 1) {
        const [x, y] = at(PI);
        q.glint(x, y, 34 * u * (1 - meet) ** 0.6, 0xffffff, 1 - meet);
        q.blob(x, y, 60 * u * meet ** 0.5, 60 * u * meet ** 0.5, milk, 0.8 * (1 - meet) ** 1.5);
      }
      for (const [beat, amp] of beats) {
        const e = (s - beat) / 0.6;
        if (amp < 1 || e <= 0 || e >= 1) continue;
        halo(q, loop(form, 1.08 + 0.8 * e), (1.2 + 3 * (1 - e)) * u, span(e, 0, 0.12) * (1 - e) ** 2);
      }
    });
  }
  const lights: [number, number, number, number][] = [];
  form.slots.forEach((slot, j) => {
    const land = fillFrom + (fillTo - fillFrom - landTime) * ((slot.order - form.low) / (form.high - form.low || 1));
    const fly = span(s, land, land + landTime);
    if (fly <= 0) return;
    const [lx, ly] = [slot.x * form.scale, slot.y * form.scale];
    const away = (1 - fly) ** 3;
    const turn = hash(j, 1) * TAU + away * 3.2;
    const far = Math.max(w, h) * 0.75 * away ** 1.4;
    const pulse = thumpAt(s - (0.09 * Math.hypot(slot.x, slot.y)) / 16);
    let x = form.cx + lx * (1 + 0.07 * pulse) + Math.cos(turn) * far;
    let y = form.cy + ly * (1 + 0.07 * pulse) + Math.sin(turn) * far;
    let big = ((slot.size * form.scale) / miniBase) * (fly < 1 ? 0.45 + 0.55 * (1 - away) + 0.3 * Math.sin(fly * PI) : 1) * (1 + 0.2 * pulse);
    let spin = (hash(j, 2) - 0.5) * 0.5 + away * 4;
    let alpha = Math.min(fly * 4, 1);
    if (blast > 0) {
      const len = Math.hypot(lx, ly) || 1;
      const aim = Math.atan2(ly / len - 0.25, lx / len) + (hash(j, 4) - 0.5) * 0.9;
      const near = hash(j, 9) < 0.16;
      const reach = ((240 + 560 * hash(j, 3)) * u * (1 - Math.exp(-blast * 3.2))) / 3.2;
      x += Math.cos(aim) * reach * (near ? 0.9 : 1.7);
      y += Math.sin(aim) * reach * (near ? 0.9 : 1.7) + 190 * u * blast * blast;
      spin += blast * (hash(j, 5) - 0.5) * 16;
      big *= near ? 1 + 7 * blast ** 1.3 : 1 + 0.9 * hash(j, 6) * Math.min(blast * 2, 1);
      alpha = near ? 0.85 * (1 - smooth(span(blast, 0.12, 0.5))) : 1 - smooth(span(blast, 0.2, 0.3 + 0.42 * hash(j, 7)));
    }
    if (alpha <= 0.01) return;
    p.stampAt(arts[slot.tone], x, y, big, spin, alpha);
    const pop = clamp(1 - Math.abs(s - land - landTime) / 0.2, 0, 1);
    const light = blast > 0 ? 0 : 0.55 * pulse + 0.5 * pop * pop;
    if (light > 0.02) lights.push([x, y, slot.size * form.scale * 0.8, light]);
  });
  if (lights.length) p.add((q) => {
    for (const [x, y, size, light] of lights) q.glow(x, y, size, blush, light);
  });
  const sheen = span(s, 1.78, 2.14);
  if (sheen > 0 && sheen < 1) {
    p.clip((shape) => shape.points(loop(form, 1 + 0.07 * thump), true), (q) => q.add((z) => {
      z.placed(form.cx + (sheen * 2 - 1) * 22 * form.scale, form.cy, form.scale, 0.42, (v) => v.rect(-5, -24, 10, 48, 0, linear(90, [[0, 0xffffff, 0], [0.5, 0xffffff, 0.34], [1, 0xffffff, 0]])));
    }));
  }
  if (blast > 0 && blast < 0.75) {
    const e = Math.min(blast / 0.6, 1);
    p.add((q) => {
      q.blob(form.cx, form.cy, Math.max(w, h) * (0.25 + 1.1 * e), Math.max(w, h) * (0.25 + 1.1 * e), milk, (1 - e) ** 2.2);
      q.blob(form.cx, form.cy, Math.max(w, h) * (0.2 + 0.7 * e), Math.max(w, h) * (0.2 + 0.7 * e), 0xffffff, (1 - e) ** 3);
      halo(q, loop(form, 1 + 2.4 * e ** 0.7), (2 + 6 * (1 - e)) * u, (1 - e) ** 1.4);
      for (let i = 0; i < 70; i++) {
        const aim = hash(i, 41) * TAU;
        const reach = (60 + 300 * hash(i, 42)) * u * (1 - Math.exp(-blast * 4));
        q.glow(form.cx + Math.cos(aim) * reach, form.cy + Math.sin(aim) * reach * 0.9 + 80 * u * blast * blast, (1.2 + 2.2 * hash(i, 44)) * u, i % 3 ? blush : 0xffffff, 1 - span(blast, 0.1, 0.35 + 0.4 * hash(i, 43)));
      }
    });
  }
  if (cover > 0.01 && s > fillTo) p.add((q) => {
    for (let i = 0; i < 10; i++) q.glint(form.cx + (hash(i, 21) - 0.5) * form.scale * 26, form.cy + (hash(i, 22) - 0.5) * form.scale * 22, 9 * u * wave(s * 7 + i * 2.3) ** 4, 0xffffff, cover);
  });
  edgeFlash(p, r, span(s, burstAt, entranceTime), blush, 1);
  edgeFlash(p, r, span(s, burstAt + 0.12, entranceTime), milk, 0.5);
}
