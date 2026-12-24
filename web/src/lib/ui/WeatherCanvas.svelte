<!-- Ultra-lightweight atmospheric weather & particles behind the app's frosted glass.
     Shares the global 30 FPS ambient clock (`useClockWhen`, only while it shows), renders at 1x CSS scale (capped
     to 1600×900), uses stateless deterministic particle math (`hash`) with pre-baked tiny
     offscreen sprites (zero allocations per frame, 0% CPU when hidden/away/off). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { stage } from '../stage.svelte';
  import { artTime, clock, isWindowPaused, useClockWhen } from '../anim.svelte';
  import { paintWeather } from '../art/weather';

  const s = $derived(app.settings);
  const p = $derived(app.palette);
  const mode = $derived(s.weather_mode ?? 0);
  const amount = $derived(Math.min(Math.max(s.weather_amount ?? 50, 15), 100) / 100);
  const speedMul = $derived(Math.min(Math.max(s.weather_speed ?? 80, 25), 150) / 100);
  const still = $derived(s.still_art || s.motion === 0);

  const seen = $derived(!app.window.fullscreen && !stage.controls.cinemaActive());

  useClockWhen(() => mode > 0 && !still && seen);

  let canvas = $state<HTMLCanvasElement>();

  $effect(() => {
    if (!canvas || !(mode > 0) || !seen || !app.window.active || isWindowPaused()) return;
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
    paintWeather(mode, ctx, { w, h, t, density: Math.min(1.5, Math.max(0.45, (w * h) / (1280 * 720))), px: scale, amount, accent: p.accent });
  });
</script>

{#if mode > 0 && !app.window.fullscreen}
  <div class="inset0" style="pointer-events:none;overflow:hidden">
    <canvas bind:this={canvas} style="width:100%;height:100%;display:block"></canvas>
  </div>
{/if}
