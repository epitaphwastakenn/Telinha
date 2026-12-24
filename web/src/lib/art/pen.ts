// Port of crates/app/src/ui/art.rs: vector painting for the animated profile art
// (nameplates, avatar borders, profile themes) on a 2D canvas. Same API (camelCase) and
// the same geometry as the GPUI pen: shapes filled with a solid color or a linear
// gradient laid out over the shape's own bounds the way GPUI does, and soft light as a
// gaussian-blurred rounded box (`glow`).

import { SpriteShelf } from './spriteShelf';
import { hueShift } from './variant';

const TAU = Math.PI * 2;
const PI = Math.PI;
const FRAC_PI_2 = Math.PI / 2;

/** Deterministic pseudo-random in 0..1 for particle `i`. */
export function hash(i: number, salt: number): number {
  let x = (Math.imul(i >>> 0, 0x9e3779b9) ^ Math.imul(salt >>> 0, 0x85ebca6b)) >>> 0;
  x = (x ^ (x >>> 15)) >>> 0;
  x = Math.imul(x, 0x2c1b3c6d) >>> 0;
  x = (x ^ (x >>> 12)) >>> 0;
  return (x & 0xffff) / 65535;
}

/** 0..1..0 over a particle's life, quick to appear and slow to fade. */
export function fade(life: number): number {
  return clamp(Math.min(life * 5, 1) * (1 - life) * 1.4, 0, 1);
}

/** `sin` remapped to 0..1. */
export function wave(x: number): number {
  return Math.sin(x) * 0.5 + 0.5;
}

/** Eases 0..1 in and out (clamped outside). */
export function smoothstep(x: number): number {
  const t = clamp(x, 0, 1);
  return t * t * (3 - 2 * t);
}

/** CSS angle (degrees) of the direction (dx, dy): 0 points up, 90 right. */
export function cssAngle(dx: number, dy: number): number {
  return (Math.atan2(dx, -dy) * 180) / PI;
}

export type Pt = [number, number];

/** Point at angle `a` (radians, clockwise from the right) and distance `r` from (cx, cy). */
export function polar(cx: number, cy: number, a: number, r: number): Pt {
  return [cx + Math.cos(a) * r, cy + Math.sin(a) * r];
}

export function circlePoints(cx: number, cy: number, r: number, n: number): Pt[] {
  const out: Pt[] = [];
  for (let i = 0; i <= n; i++) out.push(polar(cx, cy, (i / n) * TAU, r));
  return out;
}

export function arcPoints(cx: number, cy: number, r: number, from: number, to: number): Pt[] {
  const steps = clamp(Math.ceil((Math.abs(to - from) * r) / 2.5), 3, 120);
  const points: Pt[] = [];
  for (let i = 0; i <= steps; i++) {
    const a = from + ((to - from) * i) / steps;
    points.push([cx + r * Math.cos(a), cy + r * Math.sin(a)]);
  }
  return points;
}

/** Whether a color this transparent changes any pixel. */
export function shows(alpha: number): boolean {
  return alpha * 255 >= 0.5;
}

export function clamp(v: number, lo: number, hi: number) {
  return Math.min(hi, Math.max(lo, v));
}

export const remEuclid = (a: number, b: number) => ((a % b) + b) % b;

/** Linear blend between two RGB colors. */
export function mix(a: number, b: number, t: number): number {
  const k = clamp(t, 0, 1);
  const [ar, ag, ab] = [(a >>> 16) & 255, (a >>> 8) & 255, a & 255];
  const [br, bg, bb] = [(b >>> 16) & 255, (b >>> 8) & 255, b & 255];
  return (Math.round(ar + (br - ar) * k) << 16) | (Math.round(ag + (bg - ag) * k) << 8) | Math.round(ab + (bb - ab) * k);
}

/** Color at fraction `u` of a looping list of colors. */
export function cycle(colors: number[], u: number): number {
  const n = colors.length;
  const x = remEuclid(u, 1) * n;
  const i = Math.floor(x) % n;
  return mix(colors[i], colors[(i + 1) % n], x - Math.floor(x));
}

/** `n + 1` points along the cubic Bézier p0 → p3. */
export function bezier(p0: Pt, p1: Pt, p2: Pt, p3: Pt, n: number): Pt[] {
  const out: Pt[] = [];
  for (let i = 0; i <= n; i++) {
    const t = i / n;
    const u = 1 - t;
    const [a, b, c, d] = [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t];
    out.push([a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0], a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1]]);
  }
  return out;
}

const cssColors = new Map<number, string>();
const cssColorLimit = 8000;

/** CSS color of `color` at `alpha`, truncated to a byte like GPUI's `with_alpha`. */
export function rgbaOf(color: number, alpha: number): string {
  const a = Math.trunc(clamp(alpha, 0, 1) * 255) & 0xff;
  const key = (color & 0xffffff) * 256 + a;
  const cached = cssColors.get(key);
  if (cached !== undefined) return cached;
  const made = `rgba(${(color >>> 16) & 255},${(color >>> 8) & 255},${color & 255},${a / 255})`;
  if (cssColors.size >= cssColorLimit) cssColors.clear();
  cssColors.set(key, made);
  return made;
}

/** What a shape is filled with: a solid color, or a linear gradient between two. */
export interface Paint {
  solid: boolean;
  alpha: number;
  color: number;
  colorAlpha: number;
  angle: number;
  to: number;
  toAlpha: number;
  stops?: Stop[];
  radial?: [number, number, number];
}

export type Stop = [number, number, number];

export function linear(angle: number, stops: Stop[]): Paint {
  const [first, last] = [stops[0], stops[stops.length - 1]];
  let alpha = first[2];
  for (let i = 1; i < stops.length; i++) alpha = Math.max(alpha, stops[i][2]);
  return { solid: false, alpha, color: first[1], colorAlpha: first[2], angle, to: last[1], toAlpha: last[2], stops };
}

export function radial(fx: number, fy: number, r: number, stops: Stop[]): Paint {
  const paint = linear(0, stops);
  paint.radial = [fx, fy, r];
  return paint;
}

export interface Sprite {
  canvas: HTMLCanvasElement;
  w: number;
  h: number;
}

const spriteLimit = 600;
const spriteBudget = 9_000_000;
const sheetBudget = 1_200_000;
const idleBudget = 2_000_000;
const idleTime = 30_000;
const trimEvery = 10_000;
const sprites = new SpriteShelf<Sprite>(spriteBudget, spriteLimit, (gone) => {
  gone.canvas.width = 0;
  gone.canvas.height = 0;
});
let moment = 0;
let trimming = false;

function watchIdle() {
  if (trimming || sprites.pixels <= idleBudget) return;
  trimming = true;
  setTimeout(() => {
    trimming = false;
    sprites.trim(idleBudget, performance.now() - idleTime);
    watchIdle();
  }, trimEvery);
}

/** Linear gradient between two translucent colors. `angle` follows CSS. */
export function grad(angle: number, from: number, fromAlpha: number, to: number, toAlpha: number): Paint {
  return { solid: false, alpha: Math.max(fromAlpha, toAlpha), color: from, colorAlpha: fromAlpha, angle, to, toAlpha };
}

export function solid(color: number, alpha: number): Paint {
  return { solid: true, alpha, color, colorAlpha: alpha, angle: 0, to: color, toAlpha: alpha };
}

/** A shape laid out in local coordinates, with its bounds (curves flattened for them). */
export class Shape {
  broken = false;
  x0 = Infinity;
  y0 = Infinity;
  x1 = -Infinity;
  y1 = -Infinity;
  private lastX = 0;
  private lastY = 0;
  constructor(private path: CanvasPath, private ox: number, private oy: number, private measured: boolean) {}
  private at(px: number, py: number) {
    const [x, y] = [px + this.ox, py + this.oy];
    if (!Number.isFinite(x + y)) this.broken = true;
    if (!this.measured) return;
    if (x < this.x0) this.x0 = x;
    if (y < this.y0) this.y0 = y;
    if (x > this.x1) this.x1 = x;
    if (y > this.y1) this.y1 = y;
  }
  moveTo(p: Pt) {
    this.at(p[0], p[1]);
    this.path.moveTo(p[0] + this.ox, p[1] + this.oy);
    this.lastX = p[0];
    this.lastY = p[1];
  }
  lineTo(p: Pt) {
    this.at(p[0], p[1]);
    this.path.lineTo(p[0] + this.ox, p[1] + this.oy);
    this.lastX = p[0];
    this.lastY = p[1];
  }
  quadTo(c: Pt, p: Pt) {
    const [cx, cy, x, y] = [c[0], c[1], p[0], p[1]];
    if (this.measured) {
      for (let i = 1; i < 8; i++) {
        const t = i / 8, u = 1 - t;
        this.at(u * u * this.lastX + 2 * u * t * cx + t * t * x, u * u * this.lastY + 2 * u * t * cy + t * t * y);
      }
    } else this.at(cx, cy);
    this.at(x, y);
    this.path.quadraticCurveTo(cx + this.ox, cy + this.oy, x + this.ox, y + this.oy);
    this.lastX = x;
    this.lastY = y;
  }
  cubicTo(c1: Pt, c2: Pt, p: Pt) {
    const [ax, ay, bx, by, x, y] = [c1[0], c1[1], c2[0], c2[1], p[0], p[1]];
    if (this.measured) {
      for (let i = 1; i < 10; i++) {
        const t = i / 10, u = 1 - t;
        const [k0, k1, k2, k3] = [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t];
        this.at(k0 * this.lastX + k1 * ax + k2 * bx + k3 * x, k0 * this.lastY + k1 * ay + k2 * by + k3 * y);
      }
    } else this.at(ax + bx, ay + by);
    this.at(x, y);
    this.path.bezierCurveTo(ax + this.ox, ay + this.oy, bx + this.ox, by + this.oy, x + this.ox, y + this.oy);
    this.lastX = x;
    this.lastY = y;
  }
  close() {
    this.path.closePath();
  }
  ellipse(cx: number, cy: number, rx: number, ry: number, rot = 0, from = 0, to = TAU) {
    const [sn, cs] = [Math.sin(rot), Math.cos(rot)];
    if (this.measured) {
      for (let i = 0; i <= 16; i++) {
        const a = from + ((to - from) * i) / 16;
        const [x, y] = [rx * Math.cos(a), ry * Math.sin(a)];
        this.at(cx + x * cs - y * sn, cy + x * sn + y * cs);
      }
    } else this.at(cx + rx + rot + from, cy + ry + to);
    this.path.ellipse(cx + this.ox, cy + this.oy, Math.abs(rx), Math.abs(ry), rot, from, to, to < from);
    this.lastX = cx + rx * Math.cos(to) * cs - ry * Math.sin(to) * sn;
    this.lastY = cy + rx * Math.cos(to) * sn + ry * Math.sin(to) * cs;
  }
  circle(cx: number, cy: number, r: number) {
    this.path.moveTo(cx + r + this.ox, cy + this.oy);
    this.ellipse(cx, cy, r, r);
    this.path.closePath();
  }
  rect(x: number, y: number, w: number, h: number, r = 0) {
    this.at(x, y);
    this.at(x + w, y + h);
    this.path.roundRect(x + this.ox, y + this.oy, w, h, Math.max(Math.min(r, w / 2, h / 2), 0));
  }
  points(points: Pt[], closed = true) {
    if (points.length === 0) return;
    this.moveTo(points[0]);
    for (let i = 1; i < points.length; i++) this.lineTo(points[i]);
    if (closed) this.close();
  }
  smooth(points: Pt[], closed = true) {
    const n = points.length;
    if (n < 3) return this.points(points, closed);
    const at = (i: number) => points[closed ? ((i % n) + n) % n : clamp(i, 0, n - 1)];
    this.moveTo(points[0]);
    const count = closed ? n : n - 1;
    for (let i = 0; i < count; i++) {
      const [p0, p1, p2, p3] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
      this.cubicTo([p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6], [p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6], p2);
    }
    if (closed) this.close();
  }
}

/** A gaussian-blurred disk, the core of every glow, as a white sprite (see `glowSprite`). */
const GLOW_CORE = 0.45;
const GLOW_SIGMA = 0.38;
/** How far the sprite reaches, in radii: the core and three sigmas. */
const GLOW_REACH = GLOW_CORE + 3 * GLOW_SIGMA;
const glowSize = 64;
const glowProfile = [0.504, 0.4923, 0.4585, 0.4071, 0.3442, 0.2768, 0.2115, 0.1533, 0.1053, 0.0684, 0.042, 0.0243, 0.0133, 0.0068, 0.0033, 0.0015, 0];
const blobSize = 129;
const blobLimit = 96;
const blobReach = blobSize / (blobSize - 1);
const blobProfile = [[0, 1], [0.45, 0.5], [1, 0]];
const lightLimit = 320;

interface Light {
  canvas: HTMLCanvasElement;
  used: number;
}

const glowSprites = new Map<number, Light>();
const blobSprites = new Map<number, Light>();

function lightSprite(lights: Map<number, Light>, key: number, size: number, paint: (ctx: CanvasRenderingContext2D) => void): HTMLCanvasElement {
  const cached = lights.get(key);
  if (cached) {
    cached.used = moment;
    return cached.canvas;
  }
  if (lights.size >= lightLimit) {
    let oldest = key;
    let used = Infinity;
    for (const [k, light] of lights) if (light.used < used) [oldest, used] = [k, light.used];
    lights.delete(oldest);
  }
  const [canvas, ctx] = blank(size, size);
  paint(ctx);
  lights.set(key, { canvas, used: moment });
  return canvas;
}

/** The glow of `color` at full alpha, as an image to draw scaled with `globalAlpha`. */
function glowSprite(color: number): HTMLCanvasElement {
  const key = color & 0xf8f8f8;
  return lightSprite(glowSprites, key, glowSize, (ctx) => {
    const tint = key | 0x040404;
    const [r, g, b] = [(tint >>> 16) & 255, (tint >>> 8) & 255, tint & 255];
    const half = glowSize / 2;
    const gradient = ctx.createRadialGradient(half, half, 0, half, half, half);
    const last = glowProfile.length - 1;
    for (let i = 0; i <= last; i++) gradient.addColorStop(i / last, `rgba(${r},${g},${b},${glowProfile[i]})`);
    ctx.fillStyle = gradient;
    ctx.fillRect(0, 0, glowSize, glowSize);
  });
}

function blobSprite(color: number): HTMLCanvasElement {
  return lightSprite(blobSprites, color & 0xffffff, blobSize, (ctx) => {
    const half = blobSize / 2;
    const gradient = ctx.createRadialGradient(half, half, 0, half, half, half - 0.5);
    for (const [at, alpha] of blobProfile) gradient.addColorStop(at, rgbaOf(color, alpha));
    ctx.fillStyle = gradient;
    ctx.fillRect(0, 0, blobSize, blobSize);
  });
}

function blank(w: number, h: number): [HTMLCanvasElement, CanvasRenderingContext2D] {
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  return [canvas, canvas.getContext('2d')!];
}

let edge = new Float64Array(1024);

function edgeRoom(size: number): Float64Array {
  if (edge.length < size) edge = new Float64Array(size * 2);
  return edge;
}

export class Pen {
  /** Rounded shapes keep square lower corners (the area continues below). */
  flat = false;
  hue = 0;
  private ox = 0;
  private oy = 0;
  private a = 1;
  private b = 0;
  private c = 0;
  private d = 1;
  private e = 0;
  private f = 0;
  private x0 = 0;
  private y0 = 0;
  private x1 = 0;
  private y1 = 0;
  private moved = false;
  private blend: GlobalCompositeOperation = 'source-over';
  private level = 1;
  private setBlend: GlobalCompositeOperation = 'source-over';
  private setLevel = 1;
  private exact = false;
  private cap: CanvasLineCap;
  private join: CanvasLineJoin;

  constructor(private ctx: CanvasRenderingContext2D, public w: number, public h: number, scaleX = 0, scaleY = scaleX) {
    moment = performance.now();
    if (scaleX > 0) [this.a, this.d] = [scaleX, scaleY];
    else {
      const m = ctx.getTransform();
      [this.a, this.b, this.c, this.d, this.e, this.f] = [m.a, m.b, m.c, m.d, m.e, m.f];
    }
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = 'source-over';
    this.cap = ctx.lineCap;
    this.join = ctx.lineJoin;
  }

  private css(color: number, alpha: number): string {
    return rgbaOf(this.hue ? hueShift(color, this.hue) : color, alpha);
  }

  private ready(level = this.level): CanvasRenderingContext2D {
    const ctx = this.ctx;
    if (this.moved) {
      this.moved = false;
      ctx.setTransform(this.a, this.b, this.c, this.d, this.e, this.f);
    }
    if (this.setBlend !== this.blend) ctx.globalCompositeOperation = this.setBlend = this.blend;
    if (this.setLevel !== level) ctx.globalAlpha = this.setLevel = level;
    return ctx;
  }

  private apart(draw: (ctx: CanvasRenderingContext2D) => void) {
    const ctx = this.ready();
    const { setBlend, setLevel, cap, join } = this;
    ctx.save();
    draw(ctx);
    ctx.restore();
    this.setBlend = setBlend;
    this.setLevel = setLevel;
    this.cap = cap;
    this.join = join;
    this.moved = false;
  }

  /** Only the top corners are rounded: `band` stops clipping the lower ones. */
  flatBottom(): this {
    this.flat = true;
    return this;
  }

  /** How far a corner of `radius` pushes the edge in at `x`. */
  inset(x: number, radius: number): number {
    let d: number;
    if (x < radius) d = radius - x;
    else if (x > this.w - radius) d = x - (this.w - radius);
    else return 0;
    return radius - Math.sqrt(Math.max(radius * radius - Math.min(d, radius) ** 2, 0));
  }

  /** Moves the local origin by (dx, dy). */
  shift(dx: number, dy: number) {
    this.ox += dx;
    this.oy += dy;
  }

  /** Draws with the local origin moved to (x, y). */
  translated(x: number, y: number, draw: (p: Pen) => void) {
    if (!(Number.isFinite(x) && Number.isFinite(y))) return;
    const [ox, oy] = [this.ox, this.oy];
    this.shift(x, y);
    draw(this);
    this.ox = ox;
    this.oy = oy;
  }

  // ---------------------------------------------------------------- painting

  /** The fill style for `bg` over its box (GPUI maps a gradient onto the shape's bounds). */
  private style(bg: Paint, x0: number, y0: number, x1: number, y1: number): string | CanvasGradient {
    if (bg.solid) return this.css(bg.color, bg.colorAlpha);
    const w = x1 - x0, h = y1 - y0;
    if (bg.radial) {
      const [fx, fy, fr] = bg.radial;
      const [gx, gy] = [x0 + w * fx, y0 + h * fy];
      const round = this.ctx.createRadialGradient(gx, gy, 0, gx, gy, Math.max((Math.max(w, h) / 2) * fr, 0.01));
      for (const [at, color, alpha] of bg.stops ?? []) round.addColorStop(clamp(at, 0, 1), this.css(color, alpha));
      return round;
    }
    const [cx, cy] = [x0 + w / 2, y0 + h / 2];
    const rad = ((remEuclid(bg.angle, 360) - 90) * PI) / 180;
    let dx = Math.cos(rad), dy = Math.sin(rad);
    if (w > h) dy *= h / w;
    else dx *= w / h;
    const len = Math.hypot(dx, dy) || 1;
    const [ux, uy] = [dx / len, dy / len];
    const span = Math.abs(dx) > Math.abs(dy) ? w : h;
    const g = this.ctx.createLinearGradient(cx - (ux * span) / 2, cy - (uy * span) / 2, cx + (ux * span) / 2, cy + (uy * span) / 2);
    if (bg.stops) {
      for (const [at, color, alpha] of bg.stops) g.addColorStop(clamp(at, 0, 1), this.css(color, alpha));
      return g;
    }
    g.addColorStop(0, this.css(bg.color, bg.colorAlpha));
    g.addColorStop(1, this.css(bg.to, bg.toAlpha));
    return g;
  }

  private get scale(): number {
    return Math.sqrt(this.a * this.a + this.b * this.b) || 1;
  }

  layer(opts: { blend?: GlobalCompositeOperation; alpha?: number; shadow?: [number, number, number] }, draw: (p: Pen) => void) {
    if (opts.alpha != null && !shows(opts.alpha)) return;
    const { blend, level } = this;
    if (opts.blend) this.blend = opts.blend;
    if (opts.alpha != null) this.level = level * clamp(opts.alpha, 0, 1);
    const shadow = opts.shadow;
    if (!shadow) draw(this);
    else {
      this.apart((ctx) => {
        ctx.shadowColor = this.css(shadow[0], shadow[1]);
        ctx.shadowBlur = shadow[2] * this.scale;
        draw(this);
      });
    }
    this.blend = blend;
    this.level = level;
  }

  add(draw: (p: Pen) => void, alpha = 1) {
    if (!shows(alpha)) return;
    const { blend, level } = this;
    this.blend = 'lighter';
    this.level = level * clamp(alpha, 0, 1);
    draw(this);
    this.blend = blend;
    this.level = level;
  }

  private turn(x: number, y: number, scaleX: number, scaleY: number, rot: number) {
    const { a, b, c, d } = this;
    const [sn, cs] = rot === 0 ? [0, 1] : [Math.sin(rot), Math.cos(rot)];
    this.e += a * x + c * y;
    this.f += b * x + d * y;
    this.a = (a * cs + c * sn) * scaleX;
    this.b = (b * cs + d * sn) * scaleX;
    this.c = (c * cs - a * sn) * scaleY;
    this.d = (d * cs - b * sn) * scaleY;
    this.moved = true;
  }

  placed(x: number, y: number, scale: number, rot: number, draw: (p: Pen) => void, scaleY = scale) {
    if (!Number.isFinite(x + y + scale + rot + scaleY) || scale === 0 || scaleY === 0) return;
    const { ox, oy, a, b, c, d, e, f } = this;
    this.turn(x + ox, y + oy, scale, scaleY, rot);
    this.ox = 0;
    this.oy = 0;
    draw(this);
    this.ox = ox;
    this.oy = oy;
    this.a = a;
    this.b = b;
    this.c = c;
    this.d = d;
    this.e = e;
    this.f = f;
    this.moved = true;
  }

  fill(build: (s: Shape) => void, bg: Paint) {
    if (!shows(bg.alpha)) return;
    const s = this.shape(!bg.solid);
    build(s);
    this.fillShape(s, bg);
  }

  outline(build: (s: Shape) => void, width: number, bg: Paint) {
    if (!(width > 0) || !shows(bg.alpha)) return;
    const s = this.shape(!bg.solid);
    build(s);
    if (!s.broken) this.strokePath(s.x0, s.y0, s.x1, s.y1, width, 'round', bg);
  }

  clip(build: (s: Shape) => void, draw: (p: Pen) => void) {
    this.apart((ctx) => {
      const s = this.shape(false);
      build(s);
      if (s.broken) return;
      ctx.clip('evenodd');
      draw(this);
    });
  }

  sprite(key: string, w: number, h: number, draw: (p: Pen) => void, quality = 1): Sprite | undefined {
    if (!Number.isFinite(w + h) || !(w > 0 && h > 0)) return undefined;
    const k = this.scale * quality;
    const [pw, ph] = [Math.ceil(w * k), Math.ceil(h * k)];
    if (pw * ph > 3_000_000) return undefined;
    const [wide, tall] = [Math.round(w * 4), Math.round(h * 4)];
    const cached = sprites.find(key, wide, tall, pw, ph, this.hue, moment);
    if (cached) return cached;
    const [canvas, ctx] = blank(pw, ph);
    ctx.setTransform(pw / w, 0, 0, ph / h, 0, 0);
    const pen = new Pen(ctx, w, h, pw / w, ph / h);
    this.lend(pen);
    draw(pen);
    const made = { canvas, w, h };
    sprites.keep(key, wide, tall, pw, ph, this.hue, moment, made);
    watchIdle();
    return made;
  }

  sheet(key: string, w: number, h: number, draw: (p: Pen) => void, quality = 1): Sprite | undefined {
    const k = this.scale;
    return this.sprite(key, w, h, draw, Math.min(quality, Math.sqrt(sheetBudget / Math.max(w * h * k * k, 1))));
  }

  stamp(sprite: Sprite | undefined, x: number, y: number, alpha = 1) {
    if (!sprite || !shows(alpha) || !Number.isFinite(x + y)) return;
    this.ready(this.level * clamp(alpha, 0, 1)).drawImage(sprite.canvas, x + this.ox, y + this.oy, sprite.w, sprite.h);
  }

  stampAt(sprite: Sprite | undefined, cx: number, cy: number, scale = 1, rot = 0, alpha = 1) {
    if (!sprite || !shows(alpha) || !Number.isFinite(cx + cy + scale + rot) || scale === 0) return;
    const [w, h] = [sprite.w, sprite.h];
    if (rot === 0 && scale > 0) {
      this.ready(this.level * clamp(alpha, 0, 1)).drawImage(sprite.canvas, cx + this.ox - (w * scale) / 2, cy + this.oy - (h * scale) / 2, w * scale, h * scale);
      return;
    }
    const { a, b, c, d, e, f } = this;
    this.turn(cx + this.ox, cy + this.oy, scale, scale, rot);
    this.ready(this.level * clamp(alpha, 0, 1)).drawImage(sprite.canvas, -w / 2, -h / 2, w, h);
    this.a = a;
    this.b = b;
    this.c = c;
    this.d = d;
    this.e = e;
    this.f = f;
    this.moved = true;
  }

  part(sprite: Sprite | undefined, [x, y, w, h]: [number, number, number, number], [ax, ay]: Pt, cx: number, cy: number, scaleX = 1, scaleY = scaleX, rot = 0, alpha = 1) {
    if (!sprite || !shows(alpha) || !Number.isFinite(cx + cy + scaleX + scaleY + rot) || scaleX === 0 || scaleY === 0) return;
    const { canvas } = sprite;
    const [kx, ky] = [canvas.width / sprite.w, canvas.height / sprite.h];
    const { a, b, c, d, e, f } = this;
    this.turn(cx + this.ox, cy + this.oy, scaleX, scaleY, rot);
    this.ready(this.level * clamp(alpha, 0, 1)).drawImage(canvas, x * kx, y * ky, w * kx, h * ky, x - ax, y - ay, w, h);
    this.a = a;
    this.b = b;
    this.c = c;
    this.d = d;
    this.e = e;
    this.f = f;
    this.moved = true;
  }

  still(key: string, x: number, y: number, w: number, h: number, draw: (p: Pen) => void, alpha = 1) {
    if (!shows(alpha) || !(w > 0 && h > 0) || !Number.isFinite(x + y)) return;
    const { a, b, c, d, e, f, ox, oy } = this;
    const [left, top] = [e + a * (x + ox), f + a * (y + oy)];
    const [px, py] = [Math.floor(left + 0.01), Math.floor(top + 0.01)];
    const [pw, ph] = [Math.ceil(left + w * a - 0.01) - px, Math.ceil(top + h * a - 0.01) - py];
    if (this.exact || b !== 0 || c !== 0 || a !== d || !(a > 0) || pw * ph > 3_000_000) {
      this.layer({ alpha }, draw);
      return;
    }
    const [wide, tall] = [Math.round(w * 4) * 64 + Math.round((left - px) * 32), Math.round(h * 4) * 64 + Math.round((top - py) * 32)];
    let made = sprites.find(key, wide, tall, pw, ph, this.hue, moment);
    if (!made) {
      const [canvas, ctx] = blank(pw, ph);
      const pen = new Pen(ctx, this.w, this.h, a);
      pen.e = e - px;
      pen.f = f - py;
      pen.ox = ox;
      pen.oy = oy;
      pen.moved = true;
      this.lend(pen);
      draw(pen);
      made = { canvas, w: pw / a, h: ph / a };
      sprites.keep(key, wide, tall, pw, ph, this.hue, moment, made);
      watchIdle();
    }
    this.ready(this.level * clamp(alpha, 0, 1)).drawImage(made.canvas, (px - e) / a, (py - f) / a, pw / a, ph / a);
  }

  private lend(pen: Pen) {
    pen.exact = true;
    pen.flat = this.flat;
    pen.hue = this.hue;
  }

  punch(size: number, shape: OffscreenCanvas | null) {
    const edge = shape ? 0.35 : 0.75;
    const reach = size - edge * 2;
    if (!(reach > 0)) return;
    this.layer({ blend: 'destination-out' }, (p) => {
      if (shape) p.ready().drawImage(shape, p.ox + edge, p.oy + edge, reach, reach);
      else p.circle(size / 2, size / 2, reach / 2, solid(0, 1));
    });
  }

  mask(bg: Paint) {
    this.layer({ blend: 'destination-in' }, (p) => {
      const ctx = p.ready();
      ctx.fillStyle = p.style(bg, p.ox, p.oy, p.ox + p.w, p.oy + p.h);
      ctx.fillRect(p.ox, p.oy, p.w, p.h);
    });
  }

  ball(cx: number, cy: number, r: number, stops: Stop[], lx = 0.34, ly = 0.3) {
    if (!(r > 0)) return;
    this.fill((s) => s.circle(cx, cy, r), radial(lx, ly, 1.25, stops));
  }

  blob(cx: number, cy: number, rx: number, ry: number, color: number, alpha: number, rot = 0) {
    if (!shows(alpha) || !(rx > 0 && ry > 0) || !Number.isFinite(cx + cy + rx + ry + rot)) return;
    if (this.exact || Math.max(rx, ry) * this.scale > blobLimit) {
      this.placed(cx, cy, rx, rot, (p) => p.fill((s) => s.circle(0, 0, 1), radial(0.5, 0.5, 1, [[0, color, alpha], [0.45, color, alpha * 0.5], [1, color, 0]])), ry);
      return;
    }
    const sprite = blobSprite(this.hue ? hueShift(color, this.hue) : color);
    const strength = clamp(alpha, 0, 1);
    const level = this.level * ((Math.trunc(strength * 255) + Math.trunc(strength * 127.5) * 2) / 510);
    const [X, Y] = [cx + this.ox, cy + this.oy];
    const [reachX, reachY] = [rx * blobReach, ry * blobReach];
    if (rot === 0) {
      this.ready(level).drawImage(sprite, X - reachX, Y - reachY, reachX * 2, reachY * 2);
      return;
    }
    const { a, b, c, d, e, f } = this;
    this.turn(X, Y, 1, 1, rot);
    this.ready(level).drawImage(sprite, -reachX, -reachY, reachX * 2, reachY * 2);
    this.a = a;
    this.b = b;
    this.c = c;
    this.d = d;
    this.e = e;
    this.f = f;
    this.moved = true;
  }

  glint(cx: number, cy: number, r: number, color: number, alpha: number, rot = 0) {
    if (!(r >= 0.25) || !shows(alpha)) return;
    this.add((p) => {
      p.glow(cx, cy, r * 1.5, color, alpha * 0.55);
      p.glow(cx, cy, r * 0.5, 0xffffff, alpha * 0.8);
    });
    const tip = (a: number, d: number): Pt => [cx + Math.cos(a + rot) * d, cy + Math.sin(a + rot) * d];
    const waist = r * 0.09;
    for (const [a, len] of [[0, r], [FRAC_PI_2, r * 0.82]]) {
      this.poly([tip(a, len), tip(a + FRAC_PI_2, waist), tip(a + PI, len), tip(a - FRAC_PI_2, waist)], solid(mix(color, 0xffffff, 0.8), alpha));
    }
    this.circle(cx, cy, Math.max(r * 0.13, 0.3), solid(0xffffff, alpha));
  }

  private shape(measured: boolean): Shape {
    const ctx = this.ready();
    ctx.beginPath();
    return new Shape(ctx, this.ox, this.oy, measured);
  }

  private fillShape(s: Shape, bg: Paint) {
    if (s.broken || !(bg.solid || s.x1 > s.x0 || s.y1 > s.y0)) return;
    this.ctx.fillStyle = this.style(bg, s.x0, s.y0, s.x1, s.y1);
    this.ctx.fill('evenodd');
  }

  private strokePath(x0: number, y0: number, x1: number, y1: number, width: number, cap: CanvasLineCap, bg: Paint) {
    const ctx = this.ctx;
    const half = width / 2;
    ctx.strokeStyle = this.style(bg, x0 - half, y0 - half, x1 + half, y1 + half);
    ctx.lineWidth = width;
    if (this.cap !== cap) ctx.lineCap = this.cap = cap;
    if (this.join !== 'round') ctx.lineJoin = this.join = 'round';
    ctx.stroke();
  }

  rect(x: number, y: number, w: number, h: number, radius: number, bg: Paint) {
    if (!(w > 0 && h > 0 && Number.isFinite(radius + x + y)) || !shows(bg.alpha)) return;
    const [X, Y] = [x + this.ox, y + this.oy];
    const r = Math.max(Math.min(radius, w / 2, h / 2), 0);
    const ctx = this.ready();
    ctx.fillStyle = this.style(bg, X, Y, X + w, Y + h);
    if (r === 0) {
      ctx.fillRect(X, Y, w, h);
      return;
    }
    ctx.beginPath();
    ctx.roundRect(X, Y, w, h, r);
    ctx.fill();
  }

  dots(list: [number, number, number][], color: number, alpha: number) {
    if (!shows(alpha)) return;
    const ctx = this.ready();
    ctx.beginPath();
    for (const [x, y, r] of list) if (r > 0 && Number.isFinite(x + y)) ctx.roundRect(x - r + this.ox, y - r + this.oy, r * 2, r * 2, r);
    ctx.fillStyle = this.css(color, alpha);
    ctx.fill();
  }

  glares(rows: [number, number, number, number, number][], bg: Paint) {
    const paint = this.style(bg, -1, 0, 1, 0);
    const { a, b, c, d, e, f } = this;
    for (const [x, y, half, h, alpha] of rows) {
      if (!(half > 0 && h > 0 && Number.isFinite(x + y)) || !shows(alpha)) continue;
      this.turn(x + this.ox, y + this.oy, half, 1, 0);
      const ctx = this.ready(this.level * clamp(alpha, 0, 1));
      ctx.fillStyle = paint;
      ctx.fillRect(-1, 0, 2, h);
      this.a = a;
      this.b = b;
      this.c = c;
      this.d = d;
      this.e = e;
      this.f = f;
      this.moved = true;
    }
  }

  bars(x: number, w: number, rows: [number, number, number][], bg: Paint) {
    if (!(w > 0) || !Number.isFinite(x)) return;
    const X = x + this.ox;
    const paint = this.style(bg, X, 0, X + w, 0);
    for (const [y, h, alpha] of rows) {
      if (!(h > 0 && Number.isFinite(y)) || !shows(alpha)) continue;
      const ctx = this.ready(this.level * clamp(alpha, 0, 1));
      ctx.fillStyle = paint;
      ctx.fillRect(X, y + this.oy, w, h);
    }
  }

  /** The whole area, rounded by `radius` like `band` clips. */
  plate(radius: number, bg: Paint) {
    const [w, h] = [this.w, this.h];
    if (!(w > 0 && h > 0 && Number.isFinite(radius)) || !shows(bg.alpha)) return;
    const r = Math.max(Math.min(radius, h / 2, w / 2), 0);
    const lower = this.flat ? 0 : r;
    const [X, Y] = [this.ox, this.oy];
    const ctx = this.ready();
    ctx.beginPath();
    ctx.roundRect(X, Y, w, h, [r, r, lower, lower]);
    ctx.fillStyle = this.style(bg, X, Y, X + w, Y + h);
    ctx.fill();
  }

  circle(cx: number, cy: number, r: number, bg: Paint) {
    this.rect(cx - r, cy - r, r * 2, r * 2, r, bg);
  }

  /** Circle outline `width` thick, drawn inside radius `r`. */
  ring(cx: number, cy: number, r: number, width: number, color: number, alpha: number) {
    if (!(r > 0 && width > 0 && shows(alpha)) || !Number.isFinite(cx + cy)) return;
    const w = Math.min(width, r);
    const ctx = this.ready();
    ctx.beginPath();
    ctx.arc(cx + this.ox, cy + this.oy, r - w / 2, 0, TAU);
    ctx.strokeStyle = this.css(color, alpha);
    ctx.lineWidth = w;
    ctx.stroke();
  }

  /** Soft round light that fades out about `r` away from (cx, cy). */
  glow(cx: number, cy: number, r: number, color: number, alpha: number) {
    this.glowBox(cx, cy, r, r, color, alpha);
  }

  /** Soft elliptical light with radii (rx, ry). */
  glowBox(cx: number, cy: number, rx: number, ry: number, color: number, alpha: number) {
    if (!(shows(alpha) && rx > 0 && ry > 0) || !Number.isFinite(cx + cy)) return;
    const sprite = glowSprite(this.hue ? hueShift(color, this.hue) : color);
    const [X, Y] = [cx + this.ox, cy + this.oy];
    this.ready(this.level * (Math.trunc(clamp(alpha, 0, 1) * 255) / 255)).drawImage(sprite, X - rx * GLOW_REACH, Y - ry * GLOW_REACH, rx * GLOW_REACH * 2, ry * GLOW_REACH * 2);
  }

  poly(points: Pt[], bg: Paint) {
    const n = points.length;
    if (n < 3 || !shows(bg.alpha)) return;
    const room = edgeRoom(n * 2);
    for (let i = 0; i < n; i++) {
      const p = points[i];
      room[i * 2] = p[0];
      room[i * 2 + 1] = p[1];
    }
    this.fillEdge(room, n, bg);
  }

  private fillEdge(room: Float64Array, n: number, bg: Paint) {
    const ctx = this.ready();
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    ctx.beginPath();
    for (let i = 0; i < n; i++) {
      const x = room[i * 2] + this.ox;
      const y = room[i * 2 + 1] + this.oy;
      if (!Number.isFinite(x + y)) return;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
      if (x < x0) x0 = x;
      if (y < y0) y0 = y;
      if (x > x1) x1 = x;
      if (y > y1) y1 = y;
    }
    ctx.closePath();
    if (!(x1 > x0 || y1 > y0)) return;
    ctx.fillStyle = this.style(bg, x0, y0, x1, y1);
    ctx.fill('evenodd');
  }

  /** Open polyline with round caps and joins. */
  line(points: Pt[], width: number, bg: Paint) {
    this.stroke(points, width, 'round', bg);
  }

  private stroke(points: Pt[], width: number, cap: CanvasLineCap, bg: Paint) {
    if (!(width > 0) || !shows(bg.alpha) || !this.trace(points)) return;
    this.strokePath(this.x0, this.y0, this.x1, this.y1, width, cap, bg);
  }

  strokes(points: Pt[], layers: [number, Paint, GlobalCompositeOperation?][]) {
    if (!this.trace(points)) return;
    const blend = this.blend;
    for (const [width, bg, own] of layers) {
      if (!(width > 0) || !shows(bg.alpha)) continue;
      this.blend = own ?? blend;
      this.ready();
      this.strokePath(this.x0, this.y0, this.x1, this.y1, width, 'round', bg);
    }
    this.blend = blend;
  }

  tubes(paths: Pt[][], layers: [number, Paint][]) {
    const ctx = this.ready();
    ctx.beginPath();
    let room: [number, number, number, number] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const path of paths) {
      if (!this.trace(path, false)) continue;
      room = [Math.min(room[0], this.x0), Math.min(room[1], this.y0), Math.max(room[2], this.x1), Math.max(room[3], this.y1)];
    }
    for (const [width, bg] of layers) if (width > 0 && shows(bg.alpha)) this.strokePath(room[0], room[1], room[2], room[3], width, 'round', bg);
  }

  private trace(points: Pt[], alone = true): boolean {
    const n = points.length;
    if (n < 2) return false;
    const ctx = this.ready();
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    if (alone) ctx.beginPath();
    for (let i = 0; i < n; i++) {
      const p = points[i];
      const x = p[0] + this.ox;
      const y = p[1] + this.oy;
      if (!Number.isFinite(x + y)) return false;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
      if (x < x0) x0 = x;
      if (y < y0) y0 = y;
      if (x > x1) x1 = x;
      if (y > y1) y1 = y;
    }
    this.x0 = x0;
    this.y0 = y0;
    this.x1 = x1;
    this.y1 = y1;
    return true;
  }

  /** Fading tail behind a point moving along a circle. */
  trail(cx: number, cy: number, r: number, head: number, len: number, width: number, color: number, alpha: number) {
    const pieces = 8;
    for (let k = 0; k < pieces; k++) {
      const [f0, f1] = [k / pieces, (k + 1) / pieces];
      const [a0, a1] = [head - len * f0, head - len * f1];
      const steps = clamp(Math.ceil(((len / pieces) * r) / 2.5), 2, 12);
      const points: Pt[] = [];
      for (let i = 0; i <= steps; i++) {
        const a = a0 + ((a1 - a0) * i) / steps;
        points.push([cx + r * Math.cos(a), cy + r * Math.sin(a)]);
      }
      const fall = 1 - f0;
      this.stroke(points, width * (0.35 + 0.65 * fall), 'butt', solid(color, alpha * fall * fall));
    }
  }

  /** Ring whose color changes around it (a conic gradient). */
  conicRing(cx: number, cy: number, r: number, width: number, colorAt: (u: number) => [number, number]) {
    if (!(r > 0 && width > 0) || !Number.isFinite(cx + cy)) return;
    const ctx = this.ready();
    if (typeof ctx.createConicGradient !== 'function') {
      this.conicRingSegments(cx, cy, r, width, colorAt);
      return;
    }
    const [X, Y] = [cx + this.ox, cy + this.oy];
    const stops = 48;
    const gradient = ctx.createConicGradient(-FRAC_PI_2, X, Y);
    for (let i = 0; i <= stops; i++) {
      const [color, alpha] = colorAt(i / stops);
      gradient.addColorStop(i / stops, this.css(color, alpha));
    }
    ctx.beginPath();
    ctx.arc(X, Y, r, 0, TAU);
    ctx.strokeStyle = gradient;
    ctx.lineWidth = width;
    ctx.stroke();
  }

  private conicRingSegments(cx: number, cy: number, r: number, width: number, colorAt: (u: number) => [number, number]) {
    const segments = clamp(Math.ceil((r * TAU) / 4), 24, 72);
    const [inner, outer] = [r - width / 2, r + width / 2];
    const step = TAU / segments;
    const overlap = 0.4 / Math.max(r, 1);
    for (let i = 0; i < segments; i++) {
      const a0 = -FRAC_PI_2 + i * step - overlap;
      const a1 = a0 + step + overlap * 2;
      const mid = (a0 + a1) / 2;
      const [color, alpha] = colorAt((i + 0.5) / segments);
      if (!shows(alpha)) continue;
      const at = (a: number, rr: number): Pt => [cx + rr * Math.cos(a), cy + rr * Math.sin(a)];
      this.poly([at(a0, outer), at(mid, outer), at(a1, outer), at(a1, inner), at(mid, inner), at(a0, inner)], solid(color, alpha));
    }
  }

  /** Flame tongue from its base at (x, y) towards the unit direction (dx, dy). */
  flame(x: number, y: number, dx: number, dy: number, len: number, width: number, bg: Paint) {
    if (!Number.isFinite(x + y + dx + dy + width) || !(len >= 1) || !shows(bg.alpha)) return;
    const [nx, ny] = [-dy, dx];
    const b = width / 2;
    const p = (u: number, v: number): Pt => [x + dx * u + nx * v, y + dy * u + ny * v];
    const s = this.shape(!bg.solid);
    s.moveTo(p(0, b));
    s.cubicTo(p(len * 0.45, b * 1.05), p(len * 0.7, b * 0.25), p(len, 0));
    s.cubicTo(p(len * 0.7, -b * 0.25), p(len * 0.45, -b * 1.05), p(0, -b));
    s.cubicTo(p(-b * 0.8, -b), p(-b * 0.8, b), p(0, b));
    s.close();
    this.fillShape(s, bg);
  }

  /** Arc of radius `r` from angle `from` to `to`. */
  arc(cx: number, cy: number, r: number, from: number, to: number, width: number, bg: Paint) {
    this.line(arcPoints(cx, cy, r, from, to), width, bg);
  }

  /** Point at angle `a` on an ellipse rotated by `tilt`. */
  static ellipsePoint(cx: number, cy: number, rx: number, ry: number, tilt: number, a: number): Pt {
    const [s, c] = [Math.sin(tilt), Math.cos(tilt)];
    const [x, y] = [rx * Math.cos(a), ry * Math.sin(a)];
    return [cx + x * c - y * s, cy + x * s + y * c];
  }

  /** Ellipse outline points, rotated by `tilt`, from angle `from` to `to`. */
  static ellipsePoints(cx: number, cy: number, rx: number, ry: number, tilt: number, from: number, to: number, steps: number): Pt[] {
    const out: Pt[] = [];
    for (let i = 0; i <= steps; i++) out.push(Pen.ellipsePoint(cx, cy, rx, ry, tilt, from + ((to - from) * i) / steps));
    return out;
  }

  /** Region between `top(x)` and `bottom(x)` for x in x0..x1, clipped to the rounded area. */
  band(x0: number, x1: number, radius: number, top: (x: number) => number, bottom: (x: number) => number, bg: Paint) {
    const [a, b] = [Math.max(x0, 0), Math.min(x1, this.w)];
    if (b - a < 1 || !shows(bg.alpha)) return;
    const steps = clamp(Math.ceil((b - a) / 3), 4, 160);
    const h = this.h;
    const r = Math.max(Math.min(radius, h / 2, this.w / 2), 0);
    const room = edgeRoom((steps + 1) * 4);
    const end = (steps + 1) * 4 - 2;
    for (let i = 0; i <= steps; i++) {
      const x = a + ((b - a) * i) / steps;
      const lo = this.inset(x, r);
      const hi = this.flat ? h : h - lo;
      const y0 = Math.min(Math.max(top(x), lo), hi);
      const y1 = Math.max(Math.min(Math.max(bottom(x), lo), hi), y0);
      room[i * 2] = room[end - i * 2] = x;
      room[i * 2 + 1] = y0;
      room[end - i * 2 + 1] = y1;
    }
    this.fillEdge(room, (steps + 1) * 2, bg);
  }

  /** `band` between the heights y0 and y1. */
  strip(x0: number, x1: number, y0: number, y1: number, radius: number, bg: Paint) {
    const [a, b] = [Math.max(x0, 0), Math.min(x1, this.w)];
    const r = Math.max(Math.min(radius, this.h / 2, this.w / 2), 0);
    const lo = Math.max(this.inset(a, r), this.inset(b, r));
    const hi = this.flat ? this.h : this.h - lo;
    if (b - a >= 1 && lo <= y0 && y0 <= y1 && y1 <= hi) {
      this.poly([[a, y0], [b, y0], [b, y1], [a, y1]], bg);
    } else this.band(x0, x1, radius, () => y0, () => y1, bg);
  }

  /** Star with `n` points; `inner` is the inner radius as a fraction of `r`. */
  star(cx: number, cy: number, r: number, inner: number, n: number, rot: number, bg: Paint) {
    const points: Pt[] = [];
    for (let i = 0; i < n * 2; i++) {
      const rr = i % 2 === 0 ? r : r * inner;
      const a = rot - FRAC_PI_2 + (i * PI) / n;
      points.push([cx + rr * Math.cos(a), cy + rr * Math.sin(a)]);
    }
    this.poly(points, bg);
  }

  /** Four-point twinkle with curved sides. */
  sparkle(cx: number, cy: number, r: number, rot: number, bg: Paint) {
    if (!Number.isFinite(cx + cy + rot) || !(r >= 0.3) || !shows(bg.alpha)) return;
    const [s, c] = [Math.sin(rot), Math.cos(rot)];
    const at = (x: number, y: number): Pt => [cx + x * c - y * s, cy + x * s + y * c];
    const tips: Pt[] = [[0, -r], [r, 0], [0, r], [-r, 0]];
    const shape = this.shape(!bg.solid);
    shape.moveTo(at(tips[0][0], tips[0][1]));
    for (let i = 0; i < 4; i++) {
      const [a, b] = [tips[i], tips[(i + 1) % 4]];
      const k = 0.13;
      shape.quadTo(at((a[0] + b[0]) * k, (a[1] + b[1]) * k), at(b[0], b[1]));
    }
    shape.close();
    this.fillShape(shape, bg);
  }

  /** Heart about `s` wide, rotated by `rot`. */
  heart(cx: number, cy: number, s: number, rot: number, bg: Paint) {
    if (!Number.isFinite(cx + cy + rot) || !(s >= 1) || !shows(bg.alpha)) return;
    const k = s / 20;
    const [sn, cs] = [Math.sin(rot), Math.cos(rot)];
    const at = (x: number, y: number): Pt => {
      const [u, v] = [(x - 12) * k, (y - 12.2) * k];
      return [cx + u * cs - v * sn, cy + u * sn + v * cs];
    };
    const shape = this.shape(!bg.solid);
    shape.moveTo(at(12, 21.35));
    shape.lineTo(at(10.55, 20.03));
    shape.cubicTo(at(5.4, 15.36), at(2, 12.28), at(2, 8.5));
    shape.cubicTo(at(2, 5.42), at(4.42, 3), at(7.5, 3));
    shape.cubicTo(at(9.24, 3), at(10.91, 3.81), at(12, 5.09));
    shape.cubicTo(at(13.09, 3.81), at(14.76, 3), at(16.5, 3));
    shape.cubicTo(at(19.58, 3), at(22, 5.42), at(22, 8.5));
    shape.cubicTo(at(22, 12.28), at(18.6, 15.36), at(13.45, 20.04));
    shape.close();
    this.fillShape(shape, bg);
  }

  /** Cherry-blossom petal `len` long, pointing along `rot` from its base at (x, y). */
  petal(x: number, y: number, len: number, rot: number, bg: Paint) {
    if (!Number.isFinite(x + y + rot) || !(len >= 0.8) || !shows(bg.alpha)) return;
    const [s, c] = [Math.sin(rot + FRAC_PI_2), Math.cos(rot + FRAC_PI_2)];
    const at = (u0: number, v0: number): Pt => {
      const [u, v] = [u0 * len, v0 * len];
      return [x + u * c - v * s, y + u * s + v * c];
    };
    const shape = this.shape(!bg.solid);
    shape.moveTo(at(0, 0));
    shape.cubicTo(at(-0.55, -0.25), at(-0.5, -0.85), at(-0.14, -1));
    shape.lineTo(at(0, -0.86));
    shape.lineTo(at(0.14, -1));
    shape.cubicTo(at(0.5, -0.85), at(0.55, -0.25), at(0, 0));
    shape.close();
    this.fillShape(shape, bg);
  }

  /** Leaf `len` long pointing along `rot` from its stem at (x, y). */
  leaf(x: number, y: number, len: number, width: number, rot: number, bg: Paint) {
    if (!Number.isFinite(x + y + width + rot) || !(len >= 0.8) || !shows(bg.alpha)) return;
    const [s, c] = [Math.sin(rot), Math.cos(rot)];
    const at = (u: number, v: number): Pt => [x + u * c - v * s, y + u * s + v * c];
    const shape = this.shape(!bg.solid);
    shape.moveTo(at(0, 0));
    shape.cubicTo(at(len * 0.3, -width), at(len * 0.75, -width * 0.8), at(len, 0));
    shape.cubicTo(at(len * 0.75, width * 0.8), at(len * 0.3, width), at(0, 0));
    shape.close();
    this.fillShape(shape, bg);
  }

  /** Filled strip along `points`, `width(u)` wide at fraction `u` of the way. */
  ribbon(points: Pt[], width: (u: number) => number, bg: Paint) {
    const n = points.length;
    if (n < 2 || !shows(bg.alpha)) return;
    const room = edgeRoom(n * 4);
    const end = n * 4 - 2;
    for (let i = 0; i < n; i++) {
      const a = points[Math.max(i - 1, 0)];
      const b = points[Math.min(i + 1, n - 1)];
      const [x, y] = points[i];
      const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
      const len = Math.max(Math.sqrt(dx * dx + dy * dy), 1e-3);
      const half = width(i / (n - 1)) * 0.5;
      const [nx, ny] = [(-dy / len) * half, (dx / len) * half];
      room[i * 2] = x + nx;
      room[i * 2 + 1] = y + ny;
      room[end - i * 2] = x - nx;
      room[end - i * 2 + 1] = y - ny;
    }
    this.fillEdge(room, n * 2, bg);
  }

  /** A stroke along `points` that tapers from `w0` wide to `w1`. */
  taper(points: Pt[], w0: number, w1: number, bg: Paint) {
    this.ribbon(points, (u) => w0 + (w1 - w0) * u, bg);
  }

  /** Six-armed snowflake. */
  snowflake(cx: number, cy: number, r: number, rot: number, width: number, color: number, alpha: number) {
    for (let i = 0; i < 6; i++) {
      const a = rot + (i * TAU) / 6;
      const [s, c] = [Math.sin(a), Math.cos(a)];
      const at = (d: number): Pt => [cx + c * d, cy + s * d];
      this.line([at(0), at(r)], width, solid(color, alpha));
      const [bx, by] = at(r * 0.55);
      for (const side of [-1, 1]) {
        const b = a + side * 0.75;
        this.line([[bx, by], [bx + Math.cos(b) * r * 0.32, by + Math.sin(b) * r * 0.32]], width * 0.85, solid(color, alpha));
      }
    }
  }

  /** Crown `s` wide with its base centered at (cx, base_y). */
  crown(cx: number, baseY: number, s: number, rot: number, body: Paint, jewel: number) {
    if (!Number.isFinite(cx + baseY + s + rot) || !(s >= 2)) return;
    this.translated(cx, baseY, (p) => p.crownAtOrigin(s, rot, body, jewel));
  }

  private crownAtOrigin(s: number, rot: number, body: Paint, jewel: number) {
    const [sn, cs] = [Math.sin(rot), Math.cos(rot)];
    const at = (u0: number, v0: number): Pt => {
      const [u, v] = [u0 * s, v0 * s];
      return [u * cs - v * sn, u * sn + v * cs];
    };
    const tips: Pt[] = [[-0.5, -0.8], [-0.25, -0.64], [0, -0.98], [0.25, -0.64], [0.5, -0.8]];
    const outline: Pt[] = [at(-0.46, -0.15)];
    tips.forEach(([u, v], k) => {
      outline.push(at(u, v));
      const next = tips[k + 1];
      if (next) {
        const dip = bezier(at(u, v), at(u + 0.02, -0.36), at(next[0] - 0.02, -0.36), at(next[0], next[1]), 6);
        outline.push(...dip.slice(1, 6));
      }
    });
    outline.push(at(0.46, -0.15));
    const edge = Math.max(s * 0.022, 0.5);
    this.poly(outline, body);
    const right = ([[0.03, -0.15], [0.01, -0.92], [0.25, -0.64], [0.5, -0.8], [0.46, -0.15]] as Pt[]).map(([u, v]) => at(u, v));
    this.poly(right, solid(0x92400e, 0.14));
    this.line([at(-0.45, -0.2), at(-0.48, -0.72)], edge * 1.4, solid(0xfffbeb, 0.8));
    this.line([at(-0.05, -0.2), at(-0.03, -0.86)], edge * 1.2, solid(0xfffbeb, 0.55));
    this.line([...outline, outline[0]], edge, solid(0xb45309, 0.9));
    const top = bezier(at(-0.52, -0.22), at(-0.2, -0.17), at(0.2, -0.17), at(0.52, -0.22), 10);
    const bottom = bezier(at(0.52, 0), at(0.2, 0.05), at(-0.2, 0.05), at(-0.52, 0), 10);
    const band = [...top, ...bottom];
    this.poly(band, grad(180, 0xfef3c7, 1, 0xd97706, 1));
    this.line([...band, band[0]], edge, solid(0xb45309, 0.95));
    if (s >= 24) {
      for (let k = 1; k < 10; k++) {
        const [x, y] = top[k];
        this.circle(x, y + s * 0.012, s * 0.016, solid(0xfffbeb, 0.9));
      }
    }
    const [gx, gy] = at(0, -0.08);
    const g = s * 0.085;
    this.poly([[gx, gy - g], [gx + g * 0.75, gy], [gx, gy + g], [gx - g * 0.75, gy]], solid(jewel, 1));
    this.poly([[gx, gy - g], [gx + g * 0.75, gy], [gx, gy]], solid(0xffffff, 0.3));
    for (const u of [-0.3, 0.3]) {
      const [x, y] = at(u, -0.08);
      this.circle(x, y, s * 0.05, solid(0x38bdf8, 1));
      this.circle(x - s * 0.015, y - s * 0.017, s * 0.017, solid(0xffffff, 0.85));
    }
    tips.forEach(([u, v], k) => {
      const [x, y] = at(u, v - 0.04);
      const r = s * (k === 2 ? 0.085 : 0.06);
      const color = k === 2 ? jewel : 0xfffbeb;
      this.circle(x, y, r, solid(color, 1));
      this.ring(x, y, r, edge * 0.8, 0xb45309, 0.6);
      this.circle(x - r * 0.3, y - r * 0.3, r * 0.32, solid(0xffffff, 0.9));
    });
  }

  /** Sunburst of `rays` tapered beams around (cx, cy). */
  beams(cx: number, cy: number, len: number, rays: number, t: number, color: number, alpha: number) {
    if (!Number.isFinite(cx + cy + len + t) || !(len >= 2) || rays === 0) return;
    for (let i = 0; i < rays; i++) {
      const long = i % 2 === 0;
      const a = -FRAC_PI_2 + (i / rays) * TAU + t * 0.1;
      const reach = len * (long ? 1 : 0.62) * (0.92 + 0.08 * wave(t * 1.3 + i * 2.1));
      const half = long ? 0.075 : 0.05;
      const shine = wave(t * 1.4 - ((i * TAU) / rays) * 2) ** 4;
      const aAlpha = alpha * ((long ? 0.42 : 0.26) + shine * 0.5);
      const start = len * 0.06;
      const sc = (x: number): Pt => [Math.sin(x), Math.cos(x)];
      const [s0, c0] = sc(a - half * 0.35);
      const [s1, c1] = sc(a + half * 0.35);
      const [s2, c2] = sc(a + half);
      const [s3, c3] = sc(a - half);
      this.poly(
        [[cx + c0 * start, cy + s0 * start], [cx + c1 * start, cy + s1 * start], [cx + c2 * reach, cy + s2 * reach], [cx + c3 * reach, cy + s3 * reach]],
        grad(cssAngle(Math.cos(a), Math.sin(a)), color, aAlpha, color, 0),
      );
    }
  }

  /** Neon tubes: a wide soft halo, the colored glass and a hot core. */
  neon(tubes: Pt[][], width: number, color: number, alpha: number) {
    if (!shows(alpha)) return;
    const hot = mix(color, 0xffffff, 0.75);
    const layers: [number, number, number][] = [[5, color, alpha * 0.08], [2.6, color, alpha * 0.2], [1, color, alpha], [0.4, hot, alpha]];
    if (tubes.length === 1) this.strokes(tubes[0], layers.map(([scale, c, a]) => [width * scale, solid(c, a)]));
    else for (const [scale, c, a] of layers) for (const tube of tubes) this.line(tube, width * scale, solid(c, a));
  }

  /** Rounded rectangle outline `width` thick, drawn inside (x, y, w, h). */
  frame(x: number, y: number, w: number, h: number, radius: number, width: number, color: number, alpha: number) {
    if (!(w > 0 && h > 0 && width > 0 && shows(alpha)) || !Number.isFinite(x + y)) return;
    const bw = Math.min(width, w / 2, h / 2);
    const r = Math.max(Math.min(radius, w / 2, h / 2), 0);
    const ctx = this.ready();
    if (this.join !== 'miter') ctx.lineJoin = this.join = 'miter';
    ctx.beginPath();
    ctx.roundRect(x + this.ox + bw / 2, y + this.oy + bw / 2, w - bw, h - bw, Math.max(r - bw / 2, 0));
    ctx.strokeStyle = this.css(color, alpha);
    ctx.lineWidth = bw;
    ctx.stroke();
  }

  /** Little fish `len` long at (x, y), facing right when `dir` > 0. */
  fish(x: number, y: number, len: number, dir: number, t: number, body: number, fin: number, alpha: number) {
    if (!Number.isFinite(x + y + dir + t) || !(len >= 1.5) || !shows(alpha)) return;
    this.translated(x, y, (p) => {
      const d = dir < 0 ? -1 : 1;
      const beat = Math.sin(t * 9) * 0.12;
      const at = (u: number, v: number): Pt => [d * u * len, v * len];
      p.poly([at(-0.32, 0), at(-0.62, -0.2 + beat), at(-0.56, beat * 0.5), at(-0.62, 0.2 + beat)], solid(fin, alpha));
      p.poly(Pen.ellipsePoints(0, 0, len * 0.42, len * 0.2, 0, 0, TAU, 18), grad(180, mix(body, 0xffffff, 0.25), alpha, body, alpha));
      p.poly([at(-0.05, -0.17), at(0.12, -0.3), at(0.18, -0.15)], solid(fin, alpha));
      if (len >= 6) p.line([at(0.04, -0.18), at(0, 0.18)], Math.max(len * 0.06, 0.5), solid(0xffffff, alpha * 0.55));
      const [ex, ey] = at(0.24, -0.04);
      p.circle(ex, ey, Math.max(len * 0.05, 0.45), solid(0x0b1020, alpha));
    });
  }

  /** Jellyfish with its bell (`s` wide) centered at (x, y). */
  jelly(x: number, y: number, s: number, t: number, color: number, alpha: number) {
    if (!Number.isFinite(x + y + t) || !(s >= 2) || !shows(alpha)) return;
    const pulse = Math.sin(t * 2.2);
    const [rx, ry] = [s * (0.5 + pulse * 0.05), s * (0.42 - pulse * 0.05)];
    this.glow(x, y, s * 1.1, color, alpha * 0.45);
    for (let k = 0; k < 4; k++) {
      const base = x + (k - 1.5) * s * 0.2;
      const tentacle: Pt[] = [];
      for (let i = 0; i <= 10; i++) {
        const f = i / 10;
        tentacle.push([base + Math.sin(f * 5 - t * 3 + k) * s * 0.1 * f, y + s * 0.05 + f * s * (1.1 + (k % 2) * 0.25)]);
      }
      this.line(tentacle, Math.max(s * 0.045, 0.5), grad(180, color, alpha * 0.8, color, 0));
    }
    const bell = Pen.ellipsePoints(x, y + s * 0.05, rx, ry, 0, PI, TAU, 20);
    bell.push([x + rx * 0.7, y + s * 0.12], [x, y + s * 0.06], [x - rx * 0.7, y + s * 0.12]);
    this.poly(bell, grad(180, mix(color, 0xffffff, 0.55), alpha * 0.95, color, alpha * 0.55));
    this.circle(x - rx * 0.35, y - ry * 0.35, s * 0.08, solid(0xffffff, alpha * 0.6));
  }

  /** A strand of kelp `height` tall rising from (x, base_y), swaying with `t`. */
  kelp(x: number, baseY: number, height: number, width: number, t: number, color: number, alpha: number) {
    if (!Number.isFinite(x + baseY + width + t) || !(height >= 2) || !shows(alpha)) return;
    const stem: Pt[] = [];
    for (let i = 0; i <= 14; i++) {
      const f = i / 14;
      stem.push([x + Math.sin(t * 1.1 + f * 2.6 + x * 0.05) * height * 0.12 * f, baseY - f * height]);
    }
    this.line(stem, width, solid(color, alpha));
    for (let k = 3; k < stem.length; k += 3) {
      const [lx, ly] = stem[k];
      const side = k % 2 === 0 ? 1 : -1;
      const rot = -FRAC_PI_2 + side * (0.9 + Math.sin(t * 1.4 + k) * 0.15);
      this.leaf(lx, ly, height * 0.22, width * 1.4, rot, solid(color, alpha));
    }
  }

  /** Cat paw print about `s` wide. */
  paw(cx: number, cy: number, s: number, rot: number, color: number, alpha: number) {
    if (!shows(alpha)) return;
    const [sn, cs] = [Math.sin(rot), Math.cos(rot)];
    const at = (u: number, v: number): Pt => [cx + (u * cs - v * sn) * s, cy + (u * sn + v * cs) * s];
    const [x, y] = at(0, 0.12);
    this.rect(x - 0.24 * s, y - 0.2 * s, 0.48 * s, 0.4 * s, 0.2 * s, solid(color, alpha));
    for (const [u, v] of [[-0.36, -0.12], [-0.13, -0.34], [0.13, -0.34], [0.36, -0.12]]) {
      const [px, py] = at(u, v);
      this.circle(px, py, 0.11 * s, solid(color, alpha));
    }
  }

  /** Dark CRT scanlines from `from` to the right edge, kept inside the rounded corners. */
  scanlines(from: number, r0: number, alpha: number) {
    const [w, h] = [this.w, this.h];
    const r = Math.max(Math.min(r0, h / 2, w / 2), 0);
    const thick = Math.max(h * 0.012, 0.8);
    const gap = Math.max(h * 0.045, 2.5);
    const cut = (y: number) => {
      const d = y < r ? r - y : y > h - r ? y - (h - r) : 0;
      return r - Math.sqrt(Math.max(r * r - d * d, 0));
    };
    let y = gap * 0.4;
    while (y + thick < h) {
      const right = w - Math.max(cut(y), cut(y + thick));
      if (right > from + 1) this.rect(from, y, right - from, thick, 0, grad(90, 0x000000, 0, 0x000000, alpha));
      y += gap;
    }
  }

  /** `count` four-point twinkles coming and going, each with a halo. */
  sparkles(count: number, from: number, right: number, [top, span]: [number, number], salt: number, t: number, color: number, halo: number) {
    const [w, h] = [this.w, this.h];
    for (let i = 0; i < count; i++) {
      const phase = (t * (0.5 + hash(i, salt) * 0.4) + hash(i, salt + 1) * 3) % 2;
      if (!(phase < 1)) continue;
      const life = Math.sin(phase * PI);
      const x = Math.min(w * (from + hash(i + Math.trunc(t * 0.25 + hash(i, salt + 2) * 7) * 7, salt + 3) * (0.97 - from)), right);
      const y = h * (top + hash(i, salt + 4) * span);
      const s = h * (0.08 + hash(i, salt + 5) * 0.06) * life;
      this.glow(x, y, s * 2.4, halo, life * 0.45);
      this.sparkle(x, y, s, phase * 0.6, solid(color, life));
    }
  }
}

export { TAU, PI, FRAC_PI_2 };
