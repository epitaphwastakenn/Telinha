<!-- A row of the dialog's column (`shell::nav_item`); the selected one's background is the
     nav's sliding highlight. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { FONT, rad, rgb, ts, withAlpha } from '../../theme';
  import Icon from '../Icon.svelte';

  let {
    glyph, label, on = false, danger = false, onclick,
  }: { glyph: string; label: string; on?: boolean; danger?: boolean; onclick: () => void } = $props();
  const p = $derived(app.palette);
  const color = $derived(danger ? p.danger : p.accent);
</script>

<div
  class="item"
  data-nav-item
  class:off={!on}
  role="presentation"
  data-nav-on={on ? '' : undefined}
  {onclick}
  style="border-radius:{rad(8)}px;font-size:{ts(FONT + 0.5)}px;font-weight:{on ? 600 : 500};color:{rgb(danger ? p.danger : on ? p.text : p.muted)};--hover:{withAlpha(color, 0.1)};--hover-text:{rgb(danger ? p.danger : p.text)}"
>
  <div style="width:18px;display:flex;justify-content:center;color:{rgb(on || danger ? color : p.muted)}">
    <Icon glyph={glyph} size={14} />
  </div>
  <div class="truncate grow">{label}</div>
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
  .item.off:hover {
    background: var(--hover);
    color: var(--hover-text) !important;
  }
</style>
