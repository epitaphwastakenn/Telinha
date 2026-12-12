<!-- Round translucent control shown over a video (`stage::overlay_btn` / `overlay_line_btn`). -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../../state.svelte';
  import { rad, rgb, withAlpha } from '../../theme';
  import { tip as tipAction, type TipOptions } from '../../tooltip.svelte';
  import Icon from '../Icon.svelte';
  import LineIcon from '../LineIcon.svelte';

  let {
    glyph = null,
    path = null,
    on = false,
    tip = null,
    onclick,
    onmousedown,
    children,
  }: {
    glyph?: string | null;
    path?: string | null;
    on?: boolean;
    tip?: string | TipOptions | null;
    onclick?: (e: MouseEvent) => void;
    onmousedown?: (e: MouseEvent) => void;
    children?: Snippet;
  } = $props();

  const p = $derived(app.palette);
</script>

<div
  class="ob"
  class:touch={app.layout.mobile}
  role="button"
  tabindex="-1"
  use:tipAction={tip}
  {onclick}
  {onmousedown}
  onkeydown={() => {}}
  style="border-radius:{rad(9)}px;background:{on ? withAlpha(p.accent, 0.85) : withAlpha(0, 0.45)};--hover:{withAlpha(on ? p.accent : 0, 0.75)};color:#ffffff"
>
  {#if glyph}<Icon {glyph} size={13} />{/if}
  {#if path}<LineIcon name={path} size={15} color={rgb(0xffffff)} />{/if}
  {@render children?.()}
</div>

<style>
  .ob.touch {
    width: 36px;
    height: 36px;
  }
  .ob {
    position: relative;
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    border: 1px solid rgb(255 255 255 / 0.14);
    transition:
      background-color 0.16s var(--ease),
      transform 0.14s var(--ease),
      opacity 0.12s var(--ease);
  }
  .ob:hover {
    background: var(--hover) !important;
    transform: translate3d(0, -1px, 0);
  }
  .ob:active {
    transform: scale(0.92);
    opacity: 0.85;
  }
</style>
