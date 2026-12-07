<!-- A key cap (`widgets::kbd`). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { rad, rgb, rgba, ts } from '../theme';
  let { text }: { text: string } = $props();
  const p = $derived(app.palette);
</script>

<div
  style="padding:0 6px;height:20px;display:flex;align-items:center;border-radius:{rad(5)}px;background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)};border-bottom-width:2px;font-size:{ts(10.5)}px;font-weight:600;color:{rgb(p.muted)}"
>
  {text}
</div>
