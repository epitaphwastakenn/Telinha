<!-- What a settings row is: its title and a line of description (`settings::row_text`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { FONT, FONT_SM, rgb, ts } from '../../theme';
  let { title, description = '' }: { title: string; description?: string } = $props();
  const p = $derived(app.palette);
</script>

<div style="flex:1 1 0%;min-width:0">
  <div style="font-size:{ts(FONT)}px;font-weight:600;color:{rgb(p.text)}">{title}</div>
  {#if description}
    <div style="margin-top:2px;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{description}</div>
  {/if}
</div>
