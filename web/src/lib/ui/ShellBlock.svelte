<!-- A titled block of a page (`shell::block`); what is inside goes under the title. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../state.svelte';
  import { FONT, FONT_SM, rgb, ts } from '../theme';
  let { title, description = '', children }: { title: string; description?: string; children?: Snippet } = $props();
  const p = $derived(app.palette);
</script>

<div style="flex-shrink:0;display:flex;flex-direction:column;gap:12px">
  <div>
    <div style="font-size:{ts(FONT + 2)}px;font-weight:700">{title}</div>
    {#if description}
      <div style="margin-top:2px;font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">{description}</div>
    {/if}
  </div>
  {@render children?.()}
</div>
