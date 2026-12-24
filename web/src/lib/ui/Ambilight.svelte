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

  const px = (v: number) => `${Math.round(v * 10) / 10}px`;

  function paint(z: AmbilightZones) {
    if (!source || !own || !z.active) return 'none';
    const a = Math.min(0.92, 0.42 * gain * (0.35 + 0.65 * z.energy));
    const [x, y] = [source.x - own.x, source.y - own.y];
    const [midX, midY] = [x + source.w / 2, y + source.h / 2];
    const reach = clamp(source.w * 0.34, 240, 440);
    const rise = clamp(source.h * 0.34, 150, 260);
    const halos: [number, number, number, number, number, number][] = [
      [z.top, a, midX, y, source.w * 0.6, rise],
      [z.bottom, a * 0.95, midX, y + source.h, source.w * 0.6, rise],
      [z.left, a * 0.9, x, midY, reach, source.h * 0.62],
      [z.right, a * 0.9, x + source.w, midY, reach, source.h * 0.62],
    ];
    const { w, h } = own;
    const seen = halos.filter(([, , cx, cy, rx, ry]) => cx + rx > 0 && cx - rx < w && cy + ry > 0 && cy - ry < h);
    if (!seen.length) return 'none';
    return seen
      .map(([color, alpha, cx, cy, rx, ry]) => `radial-gradient(${px(rx)} ${px(ry)} at ${px(cx)} ${px(cy)}, ${withAlpha(color, alpha)} 0%, ${withAlpha(color, alpha * 0.6)} 30%, ${withAlpha(color, alpha * 0.22)} 60%, transparent 100%)`)
      .join(',');
  }

  const sheets = $derived([paint(ambilight.layers[0]), paint(ambilight.layers[1])]);
</script>

{#if wanted}
  <div class="light" class:behind use:ambilight.sheet={place} style="opacity:{lit ? 1 : 0}" aria-hidden="true">
    {#each sheets as sheet, i (i)}
      <div class="sheet" style="background:{sheet};opacity:{ambilight.front === i ? 1 : 0}"></div>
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
    transition: opacity 0.3s steps(10);
    will-change: opacity;
  }
</style>
