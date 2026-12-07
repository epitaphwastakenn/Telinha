<!-- Segmented control (`widgets::segmented`) with smooth GPU sliding indicator; `onpick` receives the chosen index. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { elevationCss } from '../../style';
  import { FONT_SM, hover, rad, rgb, rgba, ts, withAlpha } from '../../theme';

  let { items, selected, onpick }: { items: string[]; selected: number; onpick: (index: number) => void } = $props();
  const p = $derived(app.palette);
  const count = $derived(Math.max(items.length, 1));
  const clamped = $derived(Math.min(Math.max(selected, 0), count - 1));
</script>

<div
  class="seg"
  style="border-radius:{rad(11)}px;background:{withAlpha(p.base, 0.45)};border:1px solid {rgba(p.glass_border)}"
>
  {#if items.length > 0 && selected >= 0 && selected < items.length}
    <div
      class="pill"
      style="width:calc((100% - 6px - {(count - 1) * 3}px) / {count});transform:translate3d(calc({clamped * 100}% + {clamped * 3}px), 0, 0);border-radius:{rad(8)}px;background:{rgb(p.elevated)};border:1px solid {withAlpha(p.accent, 0.5)};box-shadow:{elevationCss(0.35)}"
    ></div>
  {/if}
  {#each items as label, i (label)}
    {@const on = i === selected}
    <div
      class="item"
      class:on
      role="presentation"
      onclick={() => onpick(i)}
      style="border-radius:{rad(8)}px;font-size:{ts(FONT_SM)}px;font-weight:{on ? 600 : 500};color:{rgb(on ? p.text : p.muted)};--hover:{hover(p)};--text:{rgb(p.text)}"
    >
      {label}
    </div>
  {/each}
</div>

<style>
  .seg {
    position: relative;
    padding: 3px;
    display: flex;
    gap: 3px;
  }
  .pill {
    position: absolute;
    left: 3px;
    top: 3px;
    bottom: 3px;
    pointer-events: none;
    will-change: transform;
    transition: transform 0.24s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .item {
    position: relative;
    z-index: 1;
    flex: 1 1 0%;
    height: 30px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition:
      color var(--hover-time) var(--ease),
      background-color var(--hover-time) var(--ease);
  }
  .item:not(.on):hover {
    background: var(--hover);
    color: var(--text) !important;
  }
</style>
