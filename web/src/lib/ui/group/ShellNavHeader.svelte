<!-- Who or what is being configured, on top of the column (`shell::nav_header`). -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../../state.svelte';
  import { FONT, FONT_SM, rad, rgb, ts } from '../../theme';

  let { title, subtitle, picture }: { title: string; subtitle: string; picture: Snippet } = $props();
  const p = $derived(app.palette);
</script>

<div style="flex-shrink:0;margin-bottom:8px;padding:8px;display:flex;align-items:center;gap:10px;border-radius:{rad(10)}px">
  {@render picture()}
  <div class="grow" style="min-width:0">
    <div class="truncate" style="font-size:{ts(FONT + 1)}px;font-weight:700">{title}</div>
    <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{subtitle}</div>
  </div>
</div>
