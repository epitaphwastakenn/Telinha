<!-- A category title in the column (`shell::nav_label`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { FONT_SM, rgb, ts } from '../../theme';

  let { label }: { label: string } = $props();
  const p = $derived(app.palette);
</script>

<div style="flex-shrink:0;padding:16px 8px 6px;font-size:{ts(FONT_SM - 1)}px;font-weight:700;color:{rgb(p.muted)}">{label}</div>
