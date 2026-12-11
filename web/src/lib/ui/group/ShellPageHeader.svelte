<!-- Title and description on top of a page, with the close button on the right
     (`shell::page_header`). -->
<script lang="ts">
  import ShellBackButton from '../ShellBackButton.svelte';
  import { app } from '../../state.svelte';
  import { FONT, rgb, ts } from '../../theme';
  import ShellCloseButton from './ShellCloseButton.svelte';

  let { title, description, onclose }: { title: string; description: string; onclose: () => void } = $props();
  const p = $derived(app.palette);
</script>

<div class="shell-header" style="flex-shrink:0;padding:28px 36px 16px;display:flex;align-items:flex-start;gap:12px">
  <ShellBackButton />
  <div class="grow" style="min-width:0">
    <div style="font-size:{ts(22)}px;font-weight:600">{title}</div>
    {#if description}
      <div style="margin-top:2px;font-size:{ts(FONT)}px;color:{rgb(p.muted)}">{description}</div>
    {/if}
  </div>
  <ShellCloseButton onclick={onclose} />
</div>
