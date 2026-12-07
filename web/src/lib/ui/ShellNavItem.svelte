<!-- A page of the dialog's column (`shell::nav_item`). The selected one's background is the
     nav's sliding highlight: pass the dialog's `nav` and `on`. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import type { NavSlider } from '../navSlider.svelte';
  import { FONT, rad, rgb, ts, withAlpha } from '../theme';
  import Icon from './Icon.svelte';

  let {
    glyph,
    label,
    on = false,
    danger = false,
    nav = undefined,
    onclick,
  }: { glyph: string; label: string; on?: boolean; danger?: boolean; nav?: NavSlider; onclick?: (e: MouseEvent) => void } = $props();

  const p = $derived(app.palette);
  const color = $derived(danger ? p.danger : p.accent);

  type Params = { nav: NavSlider | undefined; on: boolean };
  function track(node: HTMLElement, params: Params) {
    let current = params;
    let sel = current.nav?.select(node, current.on);
    return {
      update(next: Params) {
        if (next.nav !== current.nav) {
          sel?.destroy();
          sel = next.nav?.select(node, next.on);
        } else sel?.update(next.on);
        current = next;
      },
      destroy() {
        sel?.destroy();
      },
    };
  }
</script>

<div
  class="item"
  data-nav-item
  class:on
  role="presentation"
  use:track={{ nav, on }}
  {onclick}
  style="border-radius:{rad(8)}px;font-size:{ts(FONT + 0.5)}px;font-weight:{on ? 600 : 500};color:{rgb(danger ? p.danger : on ? p.text : p.muted)};--hover:{withAlpha(color, 0.1)};--hover-text:{rgb(danger ? p.danger : p.text)}"
>
  <div class="glyph" style="color:{rgb(on || danger ? color : p.muted)}"><Icon {glyph} size={14} /></div>
  <div class="label truncate">{label}</div>
</div>

<style>
  .item {
    position: relative;
    height: 34px;
    flex-shrink: 0;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
  }
  .item:not(.on):hover {
    background: var(--hover);
    color: var(--hover-text) !important;
  }
  .glyph {
    width: 18px;
    display: flex;
    justify-content: center;
  }
  .label {
    flex: 1 1 0%;
    min-width: 0;
  }
</style>
