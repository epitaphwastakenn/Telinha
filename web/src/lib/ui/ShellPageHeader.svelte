<!-- Title and description on top of a page, with the close button on the right
     (`shell::page_header`). -->
<script lang="ts">
  import ShellBackButton from './ShellBackButton.svelte';
  import type { Snippet } from 'svelte';
  import { app } from '../state.svelte';
  import { FONT, rgb, ts } from '../theme';
  import ShellClose from './ShellClose.svelte';

  let {
    title,
    description = '',
    leading = undefined,
    onclose,
  }: { title: string; description?: string; leading?: Snippet; onclose: (e: MouseEvent) => void } = $props();
  const p = $derived(app.palette);
</script>

<div class="shell-header" style="flex-shrink:0;padding:28px 36px 16px;display:flex;align-items:flex-start;gap:12px">
  <ShellBackButton />
  {@render leading?.()}
  <div style="flex:1 1 0%;min-width:0">
    <div style="font-size:{ts(22)}px;font-weight:600">{title}</div>
    {#if description}
      <div style="margin-top:2px;font-size:{ts(FONT)}px;color:{rgb(p.muted)}">{description}</div>
    {/if}
  </div>
  <ShellClose onclick={onclose} />
</div>
