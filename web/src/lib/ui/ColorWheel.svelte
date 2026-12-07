<!-- Round rainbow button that opens the color wheel (`widgets::color_wheel`). When a custom color
     (one not in the swatches) is active it shows in the middle with a selection ring. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { wheelIconUrl } from '../colorWheel';
  import { rgb } from '../theme';
  import { tip as tipAction, type TipOptions } from '../tooltip.svelte';

  let {
    size,
    custom = null,
    tip = null,
    onclick,
  }: { size: number; custom?: number | null; tip?: string | TipOptions | null; onclick?: (e: MouseEvent) => void } = $props();
  const p = $derived(app.palette);
  const url = wheelIconUrl();
</script>

<div
  class="wheel"
  role="presentation"
  use:tipAction={tip}
  {onclick}
  style="width:{size}px;height:{size}px;border:2px solid {custom != null ? rgb(p.text) : 'transparent'}"
>
  <img src={url} alt="" draggable="false" style="position:absolute;inset:0;width:100%;height:100%;border-radius:9999px" />
  {#if custom != null}
    <div
      style="position:absolute;inset:{size * 0.22}px;border-radius:9999px;background:{rgb(custom)};border:2px solid #ffffff"
    ></div>
  {/if}
</div>

<style>
  .wheel {
    position: relative;
    flex-shrink: 0;
    border-radius: 9999px;
    cursor: pointer;
  }
  .wheel:hover {
    opacity: 0.85;
  }
</style>
