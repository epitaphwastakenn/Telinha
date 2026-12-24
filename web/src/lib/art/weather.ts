import { hash, mix, TAU } from './pen';

export interface Weather {
  w: number;
  h: number;
  t: number;
  density: number;
  px: number;
  amount: number;
  accent: number;
}

type Paint = OffscreenCanvasRenderingContext2D;
type Draw = CanvasRenderingContext2D;

const sprites = new Map<string, OffscreenCanvas>();
const respawn = 7919;

const ink = (color: number, alpha: number) => `rgba(${(color >> 16) & 255}, ${(color >> 8) & 255}, ${color & 255}, ${alpha})`;

function sprite(key: string, w: number, h: number, paint: (g: Paint) => void): OffscreenCanvas {
  let made = sprites.get(key);
  if (made) return made;
  if (sprites.size > 48) sprites.clear();
  made = new OffscreenCanvas(w, h);
  paint(made.getContext('2d')!);
  sprites.set(key, made);
  return made;
}

function disc(color: number, core: number): OffscreenCanvas {
  return sprite(`disc:${color}:${core}`, 48, 48, (g) => {
    const grad = g.createRadialGradient(24, 24, 0, 24, 24, 24);
    grad.addColorStop(0, ink(color, 1));
    grad.addColorStop(core, ink(color, 1));
    grad.addColorStop(1, ink(color, 0));
    g.fillStyle = grad;
    g.fillRect(0, 0, 48, 48);
  });
}

function glow(hot: number, color: number): OffscreenCanvas {
  return sprite(`glow:${hot}:${color}`, 64, 64, (g) => {
    const grad = g.createRadialGradient(32, 32, 0, 32, 32, 32);
    grad.addColorStop(0, ink(hot, 1));
    grad.addColorStop(0.1, ink(hot, 0.95));
    grad.addColorStop(0.2, ink(color, 0.7));
    grad.addColorStop(0.5, ink(color, 0.2));
    grad.addColorStop(1, ink(color, 0));
    g.fillStyle = grad;
    g.fillRect(0, 0, 64, 64);
  });
}

function streak(color: number): OffscreenCanvas {
  return sprite(`streak:${color}`, 4, 96, (g) => {
    const grad = g.createLinearGradient(0, 0, 0, 96);
    grad.addColorStop(0, ink(color, 0));
    grad.addColorStop(0.75, ink(color, 0.6));
    grad.addColorStop(1, ink(color, 1));
    g.fillStyle = grad;
    g.fillRect(1, 0, 2, 96);
  });
}

function petal(g: Paint, tip: number, base: number) {
  const grad = g.createLinearGradient(0, 30, 0, 2);
  grad.addColorStop(0, ink(base, 1));
  grad.addColorStop(0.55, ink(tip, 1));
  grad.addColorStop(1, ink(mix(tip, 0xffffff, 0.5), 1));
  g.fillStyle = grad;
  g.beginPath();
  g.moveTo(0, 14);
  g.bezierCurveTo(-13, 6, -11, -10, -3.5, -13);
  g.quadraticCurveTo(-1, -12.5, 0, -9.5);
  g.quadraticCurveTo(1, -12.5, 3.5, -13);
  g.bezierCurveTo(11, -10, 13, 6, 0, 14);
  g.fill();
}

const petalTones = [[0xffd9e8, 0xf78fb3], [0xffc8dd, 0xf472a8], [0xffe6ef, 0xf9a8c9], [0xfbb9d2, 0xec5f95]];

function petals(): OffscreenCanvas {
  return sprite('petals', petalTones.length * 32, 32, (g) => {
    g.translate(16, 16);
    for (const [tip, base] of petalTones) {
      petal(g, tip, base);
      g.translate(32, 0);
    }
  });
}

function sparkle(color: number): OffscreenCanvas {
  return sprite(`sparkle:${color}`, 64, 64, (g) => {
    g.translate(32, 32);
    for (const turn of [0, Math.PI / 2]) {
      g.save();
      g.rotate(turn);
      g.scale(1, 0.07);
      const ray = g.createRadialGradient(0, 0, 0, 0, 0, 32);
      ray.addColorStop(0, ink(0xffffff, 1));
      ray.addColorStop(0.3, ink(color, 0.7));
      ray.addColorStop(1, ink(color, 0));
      g.fillStyle = ray;
      g.fillRect(-32, -32, 64, 64);
      g.restore();
    }
    const core = g.createRadialGradient(0, 0, 0, 0, 0, 9);
    core.addColorStop(0, ink(0xffffff, 1));
    core.addColorStop(0.35, ink(color, 0.55));
    core.addColorStop(1, ink(color, 0));
    g.fillStyle = core;
    g.fillRect(-9, -9, 18, 18);
  });
}

function stamp(ctx: Draw, image: OffscreenCanvas, x: number, y: number, size: number, alpha: number) {
  ctx.globalAlpha = alpha;
  ctx.drawImage(image, x - size / 2, y - size / 2, size, size);
}

function rain(ctx: Draw, { w, h, t, density, px, amount, accent }: Weather) {
  const drop = streak(mix(accent, 0xdbe4f0, 0.8));
  const slant = 0.2;
  const angle = Math.atan(slant);
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
  const count = Math.round((70 + amount * 240) * density);
  ctx.setTransform(cos, sin, -sin, cos, 0, 0);
  for (let i = 0; i < count; i++) {
    const depth = hash(i, 11);
    const at = t * (0.85 + depth * 1.15) + hash(i, 12);
    const turn = Math.floor(at);
    const len = h * (0.045 + depth * 0.11);
    const y = (at - turn) * (h + len);
    const x = hash(i + turn * respawn, 13) * (w + h * slant) - y * slant;
    const half = (1 + depth * 1.3) * px;
    ctx.globalAlpha = 0.22 + depth * 0.5;
    ctx.drawImage(drop, cos * x + sin * y - half, cos * y - sin * x - len, half * 2, len);
  }
  ctx.setTransform(1, 0, 0, 1, 0, 0);
}

function snow(ctx: Draw, { w, h, t, density, px, amount }: Weather) {
  const count = Math.round((50 + amount * 170) * density);
  for (const near of [false, true]) {
    const flake = disc(0xffffff, near ? 0.08 : 0.5);
    for (let i = 0; i < count; i++) {
      const depth = hash(i, 21);
      if (depth > 0.82 !== near) continue;
      const at = t * (0.04 + depth * 0.075) + hash(i, 22);
      const turn = Math.floor(at);
      const life = at - turn;
      const size = (3 + depth * depth * 11) * px;
      const sway = Math.sin(t * (0.45 + hash(i, 23) * 0.6) + i * 1.7) * (8 + depth * 22) * px;
      const x = hash(i + turn * respawn, 24) * (w * 1.16) - w * 0.04 + sway - life * w * 0.08;
      const y = life * (h + size * 2) - size;
      stamp(ctx, flake, x, y, near ? size * 1.8 : size, near ? 0.45 : 0.55 + depth * 0.45);
    }
  }
}

function sakura(ctx: Draw, { w, h, t, density, px, amount }: Weather) {
  const sheet = petals();
  const count = Math.round((16 + amount * 52) * density);
  for (let i = 0; i < count; i++) {
    const depth = hash(i, 31);
    const at = t * (0.05 + depth * 0.06) + hash(i, 32);
    const turn = Math.floor(at);
    const life = at - turn;
    const size = (12 + depth * 17) * px;
    const drift = w * (0.22 + depth * 0.14);
    const sway = Math.sin(life * TAU * (1.3 + hash(i, 36)) + i * 1.3) * (14 + depth * 22) * px;
    const x = hash(i + turn * respawn, 33) * (w + drift) - life * drift + sway;
    const y = life * (h + size * 2) - size + Math.sin(life * TAU * 2.3 + i) * 6 * px;
    const spin = (hash(i, 34) > 0.5 ? 1 : -1) * t * (0.5 + hash(i, 37) * 0.9) + i;
    const tumble = Math.cos(t * (1 + hash(i, 35) * 1.3) + i * 2);
    const flat = Math.sign(tumble || 1) * Math.max(Math.abs(tumble), 0.16);
    const [cos, sin, k] = [Math.cos(spin), Math.sin(spin), size / 32];
    ctx.globalAlpha = 0.72 + depth * 0.28;
    ctx.setTransform(cos * k * flat, sin * k * flat, -sin * k, cos * k, x, y);
    ctx.drawImage(sheet, (i % petalTones.length) * 32, 0, 32, 32, -16, -16, 32, 32);
  }
  ctx.setTransform(1, 0, 0, 1, 0, 0);
}

function fireflies(ctx: Draw, { w, h, t, density, px, amount }: Weather) {
  const lights = [glow(0xf7fee7, 0xbef264), glow(0xfefce8, 0xfde047)];
  const count = Math.round((18 + amount * 52) * density);
  ctx.globalCompositeOperation = 'lighter';
  for (let tone = 0; tone < 2; tone++) {
    for (let i = tone; i < count; i += 2) {
      const lit = (t / (3.2 + hash(i, 45) * 4.5) + hash(i, 46)) % 1;
      const shine = lit < 0.07 ? lit / 0.07 : lit < 0.62 ? Math.pow(1 - (lit - 0.07) / 0.55, 1.4) : 0;
      if (shine < 0.02) continue;
      const x = (hash(i, 41) + 0.07 * Math.sin(t * (0.11 + hash(i, 43) * 0.12) + i * 2.1) + 0.025 * Math.sin(t * 0.53 + i * 4.7)) * w;
      const y = (0.22 + hash(i, 42) * 0.72 + 0.05 * Math.cos(t * (0.09 + hash(i, 44) * 0.11) + i * 1.5) + 0.018 * Math.sin(t * 0.61 + i * 3.3)) * h;
      stamp(ctx, lights[tone], x, y, (58 + hash(i, 47) * 46) * px * (0.75 + 0.25 * shine), shine);
    }
  }
  ctx.globalCompositeOperation = 'source-over';
}

function stardust(ctx: Draw, { w, h, t, density, px, amount, accent }: Weather) {
  const tint = mix(accent, 0xffffff, 0.7);
  const [mote, flare] = [disc(tint, 0.3), sparkle(tint)];
  const count = Math.round((50 + amount * 150) * density);
  ctx.globalCompositeOperation = 'lighter';
  for (const big of [false, true]) {
    for (let i = 0; i < count; i++) {
      if ((i % 8 === 0) !== big) continue;
      const depth = hash(i, 51);
      const x = ((hash(i, 53) + t * 0.0035 * (0.3 + depth)) % 1) * (w + 40) - 20;
      const y = (1 - ((hash(i, 52) + t * 0.006 * (0.3 + depth)) % 1)) * (h + 40) - 20;
      const twinkle = Math.pow(0.5 + 0.5 * Math.sin(t * (0.7 + hash(i, 54) * 2.3) + i * 2.7), 2);
      if (big) stamp(ctx, flare, x, y, (22 + depth * 28) * px * (0.4 + 0.6 * twinkle), 0.35 + 0.65 * twinkle);
      else stamp(ctx, mote, x, y, (2.4 + depth * 3.8) * px, (0.45 + depth * 0.5) * (0.3 + 0.7 * twinkle));
    }
  }
  ctx.globalCompositeOperation = 'source-over';
}

const sparkRoom = 240;
const sparks = [0, 1, 2].map(() => ({ count: 0, at: new Float64Array(sparkRoom * 4) }));

function embers(ctx: Draw, { w, h, t, density, px, amount }: Weather) {
  const heat = [glow(0xfee2e2, 0xdc2626), glow(0xffedd5, 0xf97316), glow(0xfffbeb, 0xfbbf24)];
  const count = Math.min(Math.round((36 + amount * 120) * density), sparkRoom);
  for (const tone of sparks) tone.count = 0;
  for (let i = 0; i < count; i++) {
    const at = t * (0.07 + hash(i, 61) * 0.15) + hash(i, 62);
    const turn = Math.floor(at);
    const life = at - turn;
    const seed = i + turn * respawn;
    const warm = 1 - life;
    const reach = 0.3 + hash(seed, 64) * 0.65;
    const tone = sparks[Math.min(2, Math.floor(warm * 3))];
    const slot = tone.count++ * 4;
    tone.at[slot] = hash(seed, 63) * w + (Math.sin(life * 5 + i * 1.9) * 26 * life + Math.sin(life * 13 + i * 3.1) * 7 + life * 30 * (hash(i, 65) - 0.3)) * px;
    tone.at[slot + 1] = h + 8 * px - Math.pow(life, 0.85) * h * reach;
    tone.at[slot + 2] = (20 + hash(i, 66) * 30) * px * (0.45 + 0.55 * warm);
    tone.at[slot + 3] = Math.min(1, life / 0.04) * Math.pow(warm, 0.7) * (0.72 + 0.28 * Math.sin(t * 17 + i * 5.3));
  }
  ctx.globalCompositeOperation = 'lighter';
  sparks.forEach(({ count, at }, tone) => {
    for (let i = 0; i < count * 4; i += 4) stamp(ctx, heat[tone], at[i], at[i + 1], at[i + 2], at[i + 3]);
  });
  ctx.globalCompositeOperation = 'source-over';
}

const painters = [rain, snow, sakura, fireflies, stardust, embers];

export function paintWeather(mode: number, ctx: Draw, weather: Weather) {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.clearRect(0, 0, weather.w, weather.h);
  painters[mode - 1]?.(ctx, weather);
  ctx.globalAlpha = 1;
}
