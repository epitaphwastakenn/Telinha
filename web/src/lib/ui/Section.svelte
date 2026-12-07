<!-- A small bold caption over a group (`widgets::section`). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { FONT_SM, rgb, ts } from '../theme';
  let { label, style = '' }: { label: string; style?: string } = $props();
  const p = $derived(app.palette);
</script>

<div style="font-size:{ts(FONT_SM - 1)}px;font-weight:700;color:{rgb(p.muted)};{style}">{label}</div>
