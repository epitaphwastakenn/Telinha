<!-- Ultra-lightweight atmospheric weather & particles behind the app's frosted glass.
     Shares the global 30 FPS ambient clock (`useClockWhen`, only while it shows), renders at 1x CSS scale (capped
     to 1600×900), uses stateless deterministic particle math (`hash`) with pre-baked tiny
     offscreen glow sprites (zero allocations per frame, 0% CPU when hidden/away/off). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { artTime, clock, hash, isWindowPaused, useClockWhen } from '../anim.svelte';
  import { mix, rgb } from '../theme';

  const s = $derived(app.settings);
  const p = $derived(app.palette);
  const mode = $derived(s.weather_mode ?? 0);
  const amount = $derived(Math.min(Math.max(s.weather_amount ?? 50, 15), 100) / 100);
  const speedMul = $derived(Math.min(Math.max(s.weather_speed ?? 80, 25), 150) / 100);
  const still = $derived(s.still_art || s.motion === 0);

  useClockWhen(() => mode > 0 && !still && !app.fullscreen);

  let canvas = $state<HTMLCanvasElement>();
  const spriteCache = new Map<string, OffscreenCanvas>();

  function glowSprite(colorHex: number, size = 28): OffscreenCanvas {
    const key = `${colorHex}:${size}`;
    let sp = spriteCache.get(key);
    if (sp) return sp;
    if (spriteCache.size > 24) spriteCache.clear();
    sp = new OffscreenCanvas(size, size);
    const gctx = sp.getContext('2d')!;
    const c = size / 2;
    const col = rgb(colorHex);
    const r = (colorHex >> 16) & 255;
    const g = (colorHex >> 8) & 255;
    const b = colorHex & 255;
    const grad = gctx.createRadialGradient(c, c, 0, c, c, c);
    grad.addColorStop(0, '#ffffff');
    grad.addColorStop(0.26, col);
    grad.addColorStop(0.62, `rgba(${r}, ${g}, ${b}, 0.28)`);
    grad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0)`);
    gctx.fillStyle = grad;
    gctx.fillRect(0, 0, size, size);
    spriteCache.set(key, sp);
    return sp;
  }

  $effect(() => {
    const m = mode;
    if (!canvas || m <= 0 || app.fullscreen || !app.window_active || isWindowPaused()) return;
    const [vw, vh] = [app.viewport_w, app.viewport_h];
    const tRaw = still ? 2.4 : artTime(clock.t);
    const amt = amount;
    const spd = speedMul;
    const accent = p.accent;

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
    ctx.clearRect(0, 0, w, h);

    const t = tRaw * spd;

    if (m === 1) {
      // 1. Chuva na janela: diagonal translucent rain streaks
      const count = Math.round(22 + amt * 58);
      const rainCol = mix(accent, 0xcbd5e1, 0.68);
      const r = (rainCol >> 16) & 255;
      const g = (rainCol >> 8) & 255;
      const b = rainCol & 255;
      ctx.lineCap = 'round';
      for (let i = 0; i < count; i++) {
        const depth = 0.45 + hash(i, 11) * 0.55;
        const life = (t * (0.55 + depth * 0.65) + hash(i, 12)) % 1;
        const x0 = (hash(i, 13) * 1.18 - 0.09) * w - life * w * 0.12;
        const y0 = -40 + life * (h + 80);
        const len = (18 + depth * 28) * scale;
        const dx = -len * 0.22;
        const alpha = (0.14 + depth * 0.24) * Math.sin(life * Math.PI);
        ctx.strokeStyle = `rgba(${r}, ${g}, ${b}, ${alpha.toFixed(3)})`;
        ctx.lineWidth = Math.max(1, depth * 1.45 * scale);
        ctx.beginPath();
        ctx.moveTo(x0, y0);
        ctx.lineTo(x0 + dx, y0 + len);
        ctx.stroke();
      }
    } else if (m === 2) {
      // 2. Neve suave: soft drifting snowflakes with gentle sinusoidal sway
      const count = Math.round(18 + amt * 46);
      const spWhite = glowSprite(0xf8fafc, 24);
      const spTint = glowSprite(mix(accent, 0xffffff, 0.72), 24);
      for (let i = 0; i < count; i++) {
        const depth = 0.35 + hash(i, 21) * 0.65;
        const life = (t * (0.055 + depth * 0.075) + hash(i, 22)) % 1;
        const sway = Math.sin(t * (0.7 + hash(i, 23) * 0.8) + i * 1.7) * (16 + depth * 22) * scale;
        const x = hash(i, 24) * w + sway;
        const y = -20 + life * (h + 40);
        const size = (6 + depth * 12) * scale;
        ctx.globalAlpha = (0.28 + depth * 0.48) * Math.min(1, Math.sin(life * Math.PI) * 2.2);
        ctx.drawImage(i % 3 === 0 ? spTint : spWhite, x - size / 2, y - size / 2, size, size);
      }
      ctx.globalAlpha = 1;
    } else if (m === 3) {
      // 3. Pétalas de Sakura: tumbling pink blossoms riding a gentle breeze
      const count = Math.round(14 + amt * 34);
      const colors = ['#ffd6e7', '#fbcfe8', '#f9a8d4', '#f472b6'];
      for (let i = 0; i < count; i++) {
        const depth = 0.45 + hash(i, 31) * 0.55;
        const life = (t * (0.05 + depth * 0.06) + hash(i, 32)) % 1;
        const sway = Math.sin(life * 6 + i * 1.3) * 24 * scale;
        const x = ((hash(i, 33) * 1.2 - life * 0.28 + 1) % 1.2) * w - w * 0.08 + sway;
        const y = -18 + life * (h + 36);
        const rot = t * (0.9 + hash(i, 34)) + i;
        const flip = 0.28 + 0.72 * Math.abs(Math.sin(t * (1.4 + hash(i, 35)) + i * 2));
        const rx = (4.5 + depth * 5.2) * scale;
        const ry = rx * 0.56 * flip;
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(rot);
        ctx.globalAlpha = (0.32 + depth * 0.42) * Math.min(1, Math.sin(life * Math.PI) * 2.4);
        ctx.fillStyle = colors[i % colors.length];
        ctx.beginPath();
        ctx.ellipse(0, 0, rx, ry, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      }
      ctx.globalAlpha = 1;
    } else if (m === 4) {
      // 4. Vagalumes: warm golden-lime fireflies breathing slowly
      const count = Math.round(12 + amt * 28);
      const spGold = glowSprite(0xfde047, 32);
      const spWarm = glowSprite(0xa3e635, 32);
      for (let i = 0; i < count; i++) {
        const xBase = hash(i, 41) * w;
        const yBase = (0.18 + hash(i, 42) * 0.78) * h;
        const x = xBase + Math.sin(t * (0.28 + hash(i, 43) * 0.3) + i * 2.1) * 34 * scale;
        const y = yBase + Math.cos(t * (0.22 + hash(i, 44) * 0.28) + i * 1.5) * 24 * scale;
        const pulse = Math.pow(0.5 + 0.5 * Math.sin(t * (1.1 + hash(i, 45) * 1.2) + i * 3.1), 2.2);
        if (pulse < 0.04) continue;
        const size = (12 + hash(i, 46) * 18) * scale * (0.75 + 0.35 * pulse);
        ctx.globalAlpha = 0.15 + 0.68 * pulse;
        ctx.drawImage(i % 3 === 0 ? spWarm : spGold, x - size / 2, y - size / 2, size, size);
      }
      ctx.globalAlpha = 1;
    } else if (m === 5) {
      // 5. Poeira Estelar: cosmic sparkles drifting upward in theme hues
      const count = Math.round(18 + amt * 42);
      const spAccent = glowSprite(accent, 28);
      const spStar = glowSprite(mix(accent, 0xffffff, 0.65), 24);
      for (let i = 0; i < count; i++) {
        const depth = 0.35 + hash(i, 51) * 0.65;
        const life = (t * (0.032 + depth * 0.045) + hash(i, 52)) % 1;
        const x = hash(i, 53) * w + Math.sin(t * 0.4 + i) * 14 * scale;
        const y = h + 16 - life * (h + 32);
        const twinkle = 0.45 + 0.55 * Math.sin(t * (1.8 + hash(i, 54) * 2) + i * 2.7);
        const size = (6 + depth * 13) * scale;
        ctx.globalAlpha = (0.22 + depth * 0.5) * twinkle * Math.min(1, Math.sin(life * Math.PI) * 2.2);
        ctx.drawImage(i % 2 === 0 ? spAccent : spStar, x - size / 2, y - size / 2, size, size);
      }
      ctx.globalAlpha = 1;
    } else if (m === 6) {
      // 6. Brasas: warm embers rising and fading from the bottom
      const count = Math.round(14 + amt * 36);
      const spHot = glowSprite(0xfb923c, 28);
      const spDeep = glowSprite(0xef4444, 28);
      for (let i = 0; i < count; i++) {
        const depth = 0.4 + hash(i, 61) * 0.6;
        const life = (t * (0.075 + depth * 0.09) + hash(i, 62)) % 1;
        const sway = Math.sin(life * 7 + i * 1.9) * (18 + life * 22) * scale;
        const x = hash(i, 63) * w + sway;
        const y = h + 14 - life * (h * 0.92);
        const fade = Math.sin(life * Math.PI) * (1 - life * 0.35);
        const size = (7 + depth * 13 * (1 - life * 0.4)) * scale;
        ctx.globalAlpha = Math.max(0, (0.26 + depth * 0.52) * fade);
        ctx.drawImage(life < 0.45 ? spHot : spDeep, x - size / 2, y - size / 2, size, size);
      }
      ctx.globalAlpha = 1;
    }
  });
</script>

{#if mode > 0 && !app.fullscreen}
  <div class="inset0" style="pointer-events:none;overflow:hidden">
    <canvas bind:this={canvas} style="width:100%;height:100%;display:block"></canvas>
  </div>
{/if}
