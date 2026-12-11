<!-- Round close button with "ESC" under it, like Discord's (`shell::close_button`). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import * as icons from '../icons';
  import { hover, hoverBorder, rgb, rgba, ts } from '../theme';
  import Icon from './Icon.svelte';

  let { onclick }: { onclick: (e: MouseEvent) => void } = $props();
  const p = $derived(app.palette);
</script>

<div
  class="close"
  role="presentation"
  {onclick}
  style="--border:{rgba(p.glass_border)};--muted:{rgb(p.muted)};--hover:{hover(p)};--hover-border:{hoverBorder(p)};--text:{rgb(p.text)}"
>
  <div class="ring"><Icon glyph={icons.CLOSE} size={11} /></div>
  <div class="esc-hint" style="font-size:{ts(10)}px;font-weight:600;color:{rgb(p.muted)}">ESC</div>
</div>

<style>
  .close {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    cursor: pointer;
  }
  .ring {
    width: 34px;
    height: 34px;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    justify-content: center;
    border: 2px solid var(--border);
    color: var(--muted);
  }
  .close:hover .ring {
    background: var(--hover);
    border-color: var(--hover-border);
    color: var(--text);
  }
</style>
