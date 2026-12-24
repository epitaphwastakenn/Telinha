<!-- The app's ambient light (`room::app_light`): soft glows in the accent and two
     neighbouring hues drifting slowly behind the glass, brighter while a stream shows. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { ambilight } from '../ambilight.svelte';
  import { calm, clock, useClockWhen } from '../anim.svelte';
  import { stage } from '../stage.svelte';
  import { hsvToRgb, rgbToHsv, withAlpha } from '../theme';

  const lightFps = 15;
  const canvasSide = 320;
  const spriteSide = 128;
  const sprites = new Map<number, OffscreenCanvas>();
  let canvas = $state<HTMLCanvasElement>();
  const p = $derived(app.palette);
  const s = $derived(app.settings);
  const wave = (x: number) => Math.sin(x) * 0.5 + 0.5;
  const still = $derived(s.still_art || s.motion === 0);

  const seen = $derived(!app.window.fullscreen && !stage.controls.cinemaActive());
  useClockWhen(() => s.ambient && !still && !app.layout.mobile && seen);

  const beat = $derived(still || app.layout.mobile ? 0 : Math.floor(clock.t * lightFps) / lightFps);

  const lights = $derived.by(() => {
    if (!seen) return [];
    const strength = [0.5, 0.5, 0.8, 1.15][Math.min(s.ambient_level, 3)];
    const live = app.rooms.framesLive || app.rooms.sharing;
    const t = calm() ? beat * 0.5 : beat;
    const [w, h] = [app.layout.viewportW, app.layout.viewportH];
    if (!(w > 8 && h > 8)) return [];
    const z = ambilight.zones;
    const useVideo = s.ambilight && s.ambilight_bleed && z.active;
    const [hue, sat, val] = rgbToHsv(p.accent);
    const colors = useVideo
      ? [z.primary, z.secondary, z.bottom]
      : [p.accent, hsvToRgb((hue + 38) % 360, sat, val), hsvToRgb((hue + 322) % 360, sat * 0.85, val)];
    const ambiScale = useVideo ? ((s.ambilight_intensity ?? 105) / 100) * (0.45 + 0.65 * z.energy) : 1;
    const cinemaBoost = stage.controls.cinemaMode ? 1.28 : 1;
    const boost = (live ? 1.35 : 1) * ambiScale * cinemaBoost;
    return colors.map((color, i) => {
      const x = w * (0.12 + 0.76 * wave(t * 0.045 + i * 2.1));
      const y = i === 2 ? h * (0.86 + 0.08 * wave(t * 0.05)) : h * (0.04 + 0.1 * wave(t * 0.06 + i * 1.3));
      const alpha = Math.min(0.85, strength * boost * (0.22 + 0.07 * wave(t * 0.25 + i * 1.7)) * (i === 2 ? 0.7 : 1));
      const [rx, ry] = [w * 0.34, h * 0.3];
      const [ow, oh] = [rx * 3.1, ry * 3.1];
      return { x: x - ow / 2, y: y - oh / 2, w: ow, h: oh, color, alpha };
    });
  });

  function sprite(exact: number): OffscreenCanvas {
    const color = exact & 0xfcfcfc;
    const cached = sprites.get(color);
    if (cached) return cached;
    if (sprites.size >= 24) sprites.clear();
    const made = new OffscreenCanvas(spriteSide, spriteSide);
    const ctx = made.getContext('2d', { willReadFrequently: true })!;
    const half = spriteSide / 2;
    const glow = ctx.createRadialGradient(half, half, 0, half, half, half);
    for (const [at, alpha] of [[0, 1], [0.35, 0.55], [0.65, 0.18], [1, 0]]) glow.addColorStop(at, withAlpha(color, alpha));
    ctx.fillStyle = glow;
    ctx.fillRect(0, 0, spriteSide, spriteSide);
    sprites.set(color, made);
    return made;
  }

  $effect(() => {
    if (!canvas || !lights.length) return;
    const [vw, vh] = [app.layout.viewportW, app.layout.viewportH];
    const scale = Math.min(1, canvasSide / Math.max(vw, vh));
    const [w, h] = [Math.max(1, Math.round(vw * scale)), Math.max(1, Math.round(vh * scale))];
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, w, h);
    ctx.setTransform(w / vw, 0, 0, h / vh, 0, 0);
    for (const light of lights) {
      ctx.globalAlpha = light.alpha;
      ctx.drawImage(sprite(light.color), light.x, light.y, light.w, light.h);
    }
    ctx.globalAlpha = 1;
  });
</script>

{#if s.ambient || (s.ambilight && s.ambilight_bleed && ambilight.zones.active)}
  <div class="inset0" style="pointer-events:none;overflow:hidden">
    <canvas bind:this={canvas} style="width:100%;height:100%;display:block"></canvas>
  </div>
{/if}
