<!-- A square icon button (`widgets::icon_btn`). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { active, hover, rad, rgb } from '../theme';
  import { tip as tipAction, type TipOptions } from '../tooltip.svelte';
  import Icon from './Icon.svelte';

  let {
    glyph,
    on = false,
    tip = null,
    onclick,
  }: { glyph: string; on?: boolean; tip?: string | TipOptions | null; onclick?: (e: MouseEvent) => void } = $props();
  const p = $derived(app.palette);
</script>

<div
  class="btn"
  role="presentation"
  use:tipAction={tip}
  {onclick}
  style="width:32px;height:32px;border-radius:{rad(9)}px;color:{rgb(on ? p.accent : p.muted)};{on ? `background:${active(p)};` : ''}--hover:{hover(p)};--text:{rgb(p.text)}"
>
  <Icon {glyph} size={14} />
</div>

<style>
  .btn {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    cursor: pointer;
  }
  .btn:hover {
    background: var(--hover) !important;
    color: var(--text) !important;
  }
  .btn:active {
    opacity: 0.72;
  }
</style>
