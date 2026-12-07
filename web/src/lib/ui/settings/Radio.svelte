<!-- Round mark of a chosen option; empty while `on` is false (`settings::radio`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { rgb, rgba } from '../../theme';
  let { on }: { on: boolean } = $props();
  const p = $derived(app.palette);
</script>

<div
  style="width:18px;height:18px;flex-shrink:0;border-radius:9999px;border:2px solid {on ? rgb(p.accent) : rgba(p.glass_border)};display:flex;align-items:center;justify-content:center"
>
  {#if on}<div style="width:8px;height:8px;border-radius:9999px;background:{rgb(p.accent)}"></div>{/if}
</div>
