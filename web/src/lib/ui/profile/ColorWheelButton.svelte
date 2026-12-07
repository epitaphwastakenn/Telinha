<!-- Round rainbow button that opens the color wheel (`widgets::color_wheel`). When a custom color (one
     not in the swatches) is active it shows in the middle with a selection ring. -->
<script lang="ts">
  import { rgb, type Palette } from '../../theme';
  import { hsvToRgb } from '../../theme';
  import { tip } from '../../tooltip.svelte';

  let {
    size,
    custom,
    p,
    tip: tipText,
    onclick,
  }: { size: number; custom: number | null; p: Palette; tip: string; onclick: () => void } = $props();

  // `wheel_icon`: hue around, saturation (d / r)^0.8 outward, at full value. GPUI's angle runs
  // counter-clockwise from the right, CSS's clockwise from the top.
  const wheel = (() => {
    const hues = Array.from({ length: 13 }, (_, i) => {
      const css = i * 30;
      return `${rgb(hsvToRgb(90 - css, 1, 1))} ${css}deg`;
    });
    const whites = Array.from({ length: 11 }, (_, i) => {
      const r = i / 10;
      return `rgba(255,255,255,${(1 - Math.pow(r, 0.8)).toFixed(3)}) ${r * 100}%`;
    });
    return `radial-gradient(circle closest-side, ${whites.join(', ')}), conic-gradient(${hues.join(', ')})`;
  })();
</script>

<div
  class="wheel rel noshrink"
  role="presentation"
  use:tip={tipText}
  {onclick}
  style="width:{size}px;height:{size}px;border-radius:9999px;cursor:pointer;border:2px solid {custom != null ? rgb(p.text) : 'transparent'}"
>
  <div class="abs" style="inset:0;border-radius:9999px;background:{wheel}"></div>
  {#if custom != null}
    <div class="abs" style="inset:{size * 0.22}px;border-radius:9999px;background:{rgb(custom)};border:2px solid #ffffff"></div>
  {/if}
</div>

<style>
  .wheel:hover {
    opacity: 0.85;
  }
</style>
