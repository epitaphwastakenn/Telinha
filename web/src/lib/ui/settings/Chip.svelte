<!-- A pill option of the photo's look (`photo_effects`' `chip`): lit while `on`. `group` shows
     what is marked `.reveal` only while the pill is hovered. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../../state.svelte';
  import { tip as tipAction, type TipOptions } from '../../tooltip.svelte';
  import { FONT_SM, rgb, rgba, ts, withAlpha } from '../../theme';

  let {
    on,
    tip = null,
    onclick,
    children,
  }: { on: boolean; tip?: string | TipOptions | null; onclick?: (e: MouseEvent) => void; children: Snippet } = $props();
  const p = $derived(app.palette);
</script>

<div
  class="chip"
  role="presentation"
  use:tipAction={tip}
  {onclick}
  style="font-size:{ts(FONT_SM)}px;background:{on ? withAlpha(p.accent, 0.18) : rgba(p.glass_elevated)};border:1px solid {on ? withAlpha(p.accent, 0.7) : rgba(p.glass_border)};color:{rgb(on ? p.text : p.muted)};--hover-text:{rgb(p.text)};--hover-border:{withAlpha(p.accent, 0.5)}"
>
  {@render children()}
</div>

<style>
  .chip {
    height: 30px;
    padding: 0 12px;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    font-weight: 500;
  }
  .chip:hover {
    color: var(--hover-text) !important;
    border-color: var(--hover-border) !important;
  }
  .chip :global(.reveal) {
    opacity: 0;
  }
  .chip:hover :global(.reveal) {
    opacity: 1;
  }
</style>
