<script lang="ts">
  import { ambilight, type AmbilightZones, type LightBox } from '../ambilight.svelte';
  import { app } from '../state.svelte';
  import { stage } from '../stage.svelte';
  import { clamp, withAlpha } from '../theme';

  let { behind = false, main = false }: { behind?: boolean; main?: boolean } = $props();

  const s = $derived(app.settings);
  const source = $derived(ambilight.source);
  const wanted = $derived((s.ambilight || stage.controls.cinemaMode) && !!source && (main || !app.layout.mobile));
  const lit = $derived(wanted && ambilight.zones.active);
  const gain = $derived((clamp(s.ambilight_intensity ?? 105, 20, 200) / 100) * (stage.controls.cinemaMode ? 1.38 : 1));
  let own = $state.raw<LightBox | null>(null);

  function place(box: LightBox) {
    if (!own || own.x !== box.x || own.y !== box.y || own.w !== box.w || own.h !== box.h) own = box;
  }

  const canvasSide = 256;
  let canvases = $state<HTMLCanvasElement[]>([]);

  function halosOf(z: AmbilightZones, at: LightBox, box: LightBox): [number, number, number, number, number, number][] {
    const a = Math.min(0.92, 0.42 * gain * (0.35 + 0.65 * z.energy));
    const [x, y] = [at.x - box.x, at.y - box.y];
    const [midX, midY] = [x + at.w / 2, y + at.h / 2];
    const reach = clamp(at.w * 0.34, 240, 440);
    const rise = clamp(at.h * 0.34, 150, 260);
    return [
      [z.right, a * 0.9, x + at.w, midY, reach, at.h * 0.62],
      [z.left, a * 0.9, x, midY, reach, at.h * 0.62],
      [z.bottom, a * 0.95, midX, y + at.h, at.w * 0.6, rise],
      [z.top, a, midX, y, at.w * 0.6, rise],
    ];
  }

  function paint(canvas: HTMLCanvasElement | undefined, z: AmbilightZones) {
    if (!canvas || !source || !own || !z.active || !(own.w > 0 && own.h > 0)) return;
    const scale = Math.min(1, canvasSide / Math.max(own.w, own.h));
    const size = (side: number) => Math.max(Math.min(16, Math.ceil(side)), Math.round(side * scale));
    const [w, h] = [size(own.w), size(own.h)];
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    if (!ctx) return;
    const [sx, sy] = [w / own.w, h / own.h];
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, w, h);
    for (const [color, alpha, cx, cy, rx, ry] of halosOf(z, source, own)) {
      if (!(cx + rx > 0 && cx - rx < own.w && cy + ry > 0 && cy - ry < own.h)) continue;
      ctx.setTransform(rx * sx, 0, 0, ry * sy, cx * sx, cy * sy);
      const halo = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
      for (const [at, share] of [[0, 1], [0.3, 0.6], [0.6, 0.22], [1, 0]]) halo.addColorStop(at, withAlpha(color, alpha * share));
      ctx.fillStyle = halo;
      ctx.fillRect(-1, -1, 2, 2);
    }
  }

  $effect(() => paint(canvases[0], ambilight.layers[0]));
  $effect(() => paint(canvases[1], ambilight.layers[1]));
</script>

{#if wanted}
  <div class="light" class:behind use:ambilight.sheet={place} style="opacity:{lit ? 1 : 0}" aria-hidden="true">
    {#each [0, 1] as i (i)}
      <canvas class="sheet" bind:this={canvases[i]} style="opacity:{ambilight.front === i ? 1 : 0}"></canvas>
    {/each}
  </div>
{/if}

<style>
  .light {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
    transition: opacity 0.45s ease;
  }
  .light.behind {
    z-index: -1;
  }
  .sheet {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    transition: opacity 0.3s steps(10);
    will-change: opacity;
  }
</style>
