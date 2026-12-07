<!-- An entry of the nav column (`shell::nav_item`); the selected one reports its box, which the
     nav's highlight springs to. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { profile } from '../../profile.svelte';
  import { FONT, rad, rgb, ts, withAlpha } from '../../theme';
  import Icon from '../Icon.svelte';

  let {
    glyph,
    label,
    on,
    danger = false,
    onclick,
  }: { glyph: string; label: string; on: boolean; danger?: boolean; onclick: () => void } = $props();

  const p = $derived(app.palette);
  const color = $derived(danger ? p.danger : p.accent);
  let el = $state<HTMLDivElement>();

  // The selected item is the highlight's target (`target.cover()`).
  $effect(() => {
    if (!el || !on) return;
    const place = () => {
      const [l, t] = [el!.offsetLeft, el!.offsetTop];
      profile.setNavTarget([l, l + el!.offsetWidth, t, t + el!.offsetHeight]);
    };
    place();
    const resize = new ResizeObserver(place);
    resize.observe(el);
    resize.observe(el.parentElement!);
    return () => resize.disconnect();
  });
</script>

<div
  bind:this={el}
  class="item rel"
  data-nav-item
  class:on
  role="presentation"
  {onclick}
  style="height:34px;padding:0 8px;border-radius:{rad(8)}px;font-size:{ts(FONT + 0.5)}px;font-weight:{on ? 600 : 500};color:{rgb(danger ? p.danger : on ? p.text : p.muted)};--hover-bg:{withAlpha(color, 0.1)};--hover-text:{rgb(danger ? p.danger : p.text)}"
>
  <div style="width:18px;display:flex;justify-content:center;color:{rgb(on || danger ? color : p.muted)}"><Icon {glyph} size={14} /></div>
  <div class="label truncate">{label}</div>
</div>

<style>
  .item {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
  }
  .item:not(.on):hover {
    background: var(--hover-bg);
    color: var(--hover-text) !important;
  }
  .label {
    flex: 1 1 0%;
    min-width: 0;
  }
</style>
