<!-- Ultra-lightweight atmospheric weather & particles behind the app's frosted glass.
     Shares the global 30 FPS ambient clock (`useClockWhen`, only while it shows), renders at 1x CSS scale (capped
     to 1600×900), uses stateless deterministic particle math (`hash`) with pre-baked tiny
     offscreen sprites (zero allocations per frame, 0% CPU when hidden/away/off). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { artTime, clock, hash, isWindowPaused, useClockWhen } from '../anim.svelte';
  import { mix } from '../theme';

  const s = $derived(app.settings);
  const p = $derived(app.palette);
  const mode = $derived(s.weather_mode ?? 0);
  const amount = $derived(Math.min(Math.max(s.weather_amount ?? 50, 15), 100) / 100);
  const speedMul = $derived(Math.min(Math.max(s.weather_speed ?? 80, 25), 150) / 100);
  const still = $derived(s.still_art || s.motion === 0);

  useClockWhen(() => mode > 0 && !still && !app.window.fullscreen);

  type Paint = OffscreenCanvasRenderingContext2D;
  type Draw = CanvasRenderingContext2D;

  let canvas = $state<HTMLCanvasElement>();
  const sprites = new Map<string, OffscreenCanvas>();
  const tau = Math.PI * 2;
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

  function petal(tip: number, base: number): OffscreenCanvas {
    return sprite(`petal:${tip}:${base}`, 32, 32, (g) => {
      const grad = g.createLinearGradient(0, 30, 0, 2);
      grad.addColorStop(0, ink(base, 1));
      grad.addColorStop(0.55, ink(tip, 1));
      grad.addColorStop(1, ink(mix(tip, 0xffffff, 0.5), 1));
      g.fillStyle = grad;
      g.translate(16, 16);
      g.beginPath();
      g.moveTo(0, 14);
      g.bezierCurveTo(-13, 6, -11, -10, -3.5, -13);
      g.quadraticCurveTo(-1, -12.5, 0, -9.5);
      g.quadraticCurveTo(1, -12.5, 3.5, -13);
      g.bezierCurveTo(11, -10, 13, 6, 0, 14);
      g.fill();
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

  function cycle(t: number, rate: number, i: number, salt: number): [number, number] {
    const at = t * rate + hash(i, salt);
    const turn = Math.floor(at);
    return [at - turn, i + turn * respawn];
  }

  function rain(ctx: Draw, w: number, h: number, t: number, density: number, px: number) {
    const drop = streak(mix(p.accent, 0xdbe4f0, 0.8));
    const slant = 0.2;
    const angle = Math.atan(slant);
    const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
    const count = Math.round((70 + amount * 240) * density);
    for (let i = 0; i < count; i++) {
      const depth = hash(i, 11);
      const [life, seed] = cycle(t, 0.85 + depth * 1.15, i, 12);
      const len = h * (0.045 + depth * 0.11);
      const y = life * (h + len);
      const x = hash(seed, 13) * (w + h * slant) - y * slant;
      const [sx, sy] = [(1 + depth * 1.3) * px * 0.5, len / 96];
      ctx.globalAlpha = 0.22 + depth * 0.5;
      ctx.setTransform(cos * sx, sin * sx, -sin * sy, cos * sy, x, y);
      ctx.drawImage(drop, -2, -96);
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  }

  function snow(ctx: Draw, w: number, h: number, t: number, density: number, px: number) {
    const [sharp, soft] = [disc(0xffffff, 0.5), disc(0xffffff, 0.08)];
    const count = Math.round((50 + amount * 170) * density);
    for (let i = 0; i < count; i++) {
      const depth = hash(i, 21);
      const [life, seed] = cycle(t, 0.04 + depth * 0.075, i, 22);
      const size = (3 + depth * depth * 11) * px;
      const sway = Math.sin(t * (0.45 + hash(i, 23) * 0.6) + i * 1.7) * (8 + depth * 22) * px;
      const x = hash(seed, 24) * (w * 1.16) - w * 0.04 + sway - life * w * 0.08;
      const y = life * (h + size * 2) - size;
      stamp(ctx, depth > 0.82 ? soft : sharp, x, y, depth > 0.82 ? size * 1.8 : size, depth > 0.82 ? 0.45 : 0.55 + depth * 0.45);
    }
  }

  function sakura(ctx: Draw, w: number, h: number, t: number, density: number, px: number) {
    const petals = [petal(0xffd9e8, 0xf78fb3), petal(0xffc8dd, 0xf472a8), petal(0xffe6ef, 0xf9a8c9), petal(0xfbb9d2, 0xec5f95)];
    const count = Math.round((16 + amount * 52) * density);
    for (let i = 0; i < count; i++) {
      const depth = hash(i, 31);
      const [life, seed] = cycle(t, 0.05 + depth * 0.06, i, 32);
      const size = (12 + depth * 17) * px;
      const drift = w * (0.22 + depth * 0.14);
      const sway = Math.sin(life * tau * (1.3 + hash(i, 36)) + i * 1.3) * (14 + depth * 22) * px;
      const x = hash(seed, 33) * (w + drift) - life * drift + sway;
      const y = life * (h + size * 2) - size + Math.sin(life * tau * 2.3 + i) * 6 * px;
      const spin = (hash(i, 34) > 0.5 ? 1 : -1) * t * (0.5 + hash(i, 37) * 0.9) + i;
      const tumble = Math.cos(t * (1 + hash(i, 35) * 1.3) + i * 2);
      const flat = Math.sign(tumble || 1) * Math.max(Math.abs(tumble), 0.16);
      const [cos, sin, k] = [Math.cos(spin), Math.sin(spin), size / 32];
      ctx.globalAlpha = 0.72 + depth * 0.28;
      ctx.setTransform(cos * k * flat, sin * k * flat, -sin * k, cos * k, x, y);
      ctx.drawImage(petals[i % petals.length], -16, -16);
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  }

  function fireflies(ctx: Draw, w: number, h: number, t: number, density: number, px: number) {
    const lights = [glow(0xf7fee7, 0xbef264), glow(0xfefce8, 0xfde047)];
    const count = Math.round((18 + amount * 52) * density);
    ctx.globalCompositeOperation = 'lighter';
    for (let i = 0; i < count; i++) {
      const lit = (t / (3.2 + hash(i, 45) * 4.5) + hash(i, 46)) % 1;
      const shine = lit < 0.07 ? lit / 0.07 : lit < 0.62 ? Math.pow(1 - (lit - 0.07) / 0.55, 1.4) : 0;
      if (shine < 0.02) continue;
      const x = (hash(i, 41) + 0.07 * Math.sin(t * (0.11 + hash(i, 43) * 0.12) + i * 2.1) + 0.025 * Math.sin(t * 0.53 + i * 4.7)) * w;
      const y = (0.22 + hash(i, 42) * 0.72 + 0.05 * Math.cos(t * (0.09 + hash(i, 44) * 0.11) + i * 1.5) + 0.018 * Math.sin(t * 0.61 + i * 3.3)) * h;
      stamp(ctx, lights[i % 2], x, y, (58 + hash(i, 47) * 46) * px * (0.75 + 0.25 * shine), shine);
    }
    ctx.globalCompositeOperation = 'source-over';
  }

  function stardust(ctx: Draw, w: number, h: number, t: number, density: number, px: number) {
    const tint = mix(p.accent, 0xffffff, 0.7);
    const [mote, flare] = [disc(tint, 0.3), sparkle(tint)];
    const count = Math.round((50 + amount * 150) * density);
    ctx.globalCompositeOperation = 'lighter';
    for (let i = 0; i < count; i++) {
      const depth = hash(i, 51);
      const x = ((hash(i, 53) + t * 0.0035 * (0.3 + depth)) % 1) * (w + 40) - 20;
      const y = (1 - ((hash(i, 52) + t * 0.006 * (0.3 + depth)) % 1)) * (h + 40) - 20;
      const twinkle = Math.pow(0.5 + 0.5 * Math.sin(t * (0.7 + hash(i, 54) * 2.3) + i * 2.7), 2);
      if (i % 8 === 0) stamp(ctx, flare, x, y, (22 + depth * 28) * px * (0.4 + 0.6 * twinkle), 0.35 + 0.65 * twinkle);
      else stamp(ctx, mote, x, y, (2.4 + depth * 3.8) * px, (0.45 + depth * 0.5) * (0.3 + 0.7 * twinkle));
    }
    ctx.globalCompositeOperation = 'source-over';
  }

  function embers(ctx: Draw, w: number, h: number, t: number, density: number, px: number) {
    const heat = [glow(0xfee2e2, 0xdc2626), glow(0xffedd5, 0xf97316), glow(0xfffbeb, 0xfbbf24)];
    const count = Math.round((36 + amount * 120) * density);
    ctx.globalCompositeOperation = 'lighter';
    for (let i = 0; i < count; i++) {
      const [life, seed] = cycle(t, 0.07 + hash(i, 61) * 0.15, i, 62);
      const warm = 1 - life;
      const reach = 0.3 + hash(seed, 64) * 0.65;
      const x = hash(seed, 63) * w + (Math.sin(life * 5 + i * 1.9) * 26 * life + Math.sin(life * 13 + i * 3.1) * 7 + life * 30 * (hash(i, 65) - 0.3)) * px;
      const y = h + 8 * px - Math.pow(life, 0.85) * h * reach;
      const flicker = 0.72 + 0.28 * Math.sin(t * 17 + i * 5.3);
      const size = (20 + hash(i, 66) * 30) * px * (0.45 + 0.55 * warm);
      stamp(ctx, heat[Math.min(2, Math.floor(warm * 3))], x, y, size, Math.min(1, life / 0.04) * Math.pow(warm, 0.7) * flicker);
    }
    ctx.globalCompositeOperation = 'source-over';
  }

  const painters = [rain, snow, sakura, fireflies, stardust, embers];

  $effect(() => {
    const paint = painters[mode - 1];
    if (!canvas || !paint || app.window.fullscreen || !app.window.active || isWindowPaused()) return;
    const [vw, vh] = [app.layout.viewportW, app.layout.viewportH];
    const t = (still ? 2.4 : artTime(clock.t)) * speedMul;
    if (vw < 16 || vh < 16) return;

    // Cap internal buffer to 1600×900 (1x DPR): behind glass, soft scaling looks dreamy and costs ~4× less GPU fill.
    const scale = Math.min(1, 1600 / vw, 900 / vh);
    const w = Math.max(1, Math.round(vw * scale));
    const h = Math.max(1, Math.round(vh * scale));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }

    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalAlpha = 1;
    ctx.clearRect(0, 0, w, h);
    paint(ctx, w, h, t, Math.min(1.5, Math.max(0.45, (w * h) / (1280 * 720))), scale);
    ctx.globalAlpha = 1;
  });
</script>

{#if mode > 0 && !app.window.fullscreen}
  <div class="inset0" style="pointer-events:none;overflow:hidden">
    <canvas bind:this={canvas} style="width:100%;height:100%;display:block"></canvas>
  </div>
{/if}
