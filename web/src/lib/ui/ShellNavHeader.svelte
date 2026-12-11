<!-- Who or what is being configured, on top of the column (`shell::nav_header`). With
     `onclick` it is a button that lights up under the mouse. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../state.svelte';
  import { FONT, FONT_SM, hover, rad, rgb, ts } from '../theme';

  let {
    picture,
    title,
    subtitle,
    onclick = undefined,
  }: { picture: Snippet; title: string; subtitle: string; onclick?: (e: MouseEvent) => void } = $props();
  const p = $derived(app.palette);
</script>

<div
  class="header"
  class:button={!!onclick}
  role="presentation"
  {onclick}
  style="border-radius:{rad(10)}px;--hover:{hover(p)}"
>
  {@render picture()}
  <div class="text">
    <div class="truncate" style="font-size:{ts(FONT + 1)}px;font-weight:600">{title}</div>
    <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{subtitle}</div>
  </div>
</div>

<style>
  .header {
    flex-shrink: 0;
    margin-bottom: 8px;
    padding: 8px;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .header.button {
    cursor: pointer;
  }
  .header.button:hover {
    background: var(--hover);
  }
  .text {
    flex: 1 1 0%;
    min-width: 0;
  }
</style>
