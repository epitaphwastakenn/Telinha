<!-- A compact animated dropdown (`dropdown.rs`): the chosen option in a button that opens the
     list below it (the list itself is `DropdownMenu`, drawn over everything from the root). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { clock, easeOutCubic, progress } from '../anim.svelte';
  import { settingsUi } from '../settings.svelte';
  import { DROPDOWN_W, OPEN_SECONDS } from '../settingsModel';
  import { FONT_SM, hover, hoverBorder, motionSpeed, rad, rgb, rgba, ts } from '../theme';
  import { line } from '../icons';
  import LineIcon from './LineIcon.svelte';

  let {
    id,
    items,
    selected,
    onpick,
    width = DROPDOWN_W,
  }: { id: string; items: string[]; selected: number; onpick: (index: number) => void; width?: number } = $props();

  const p = $derived(app.palette);
  const open = $derived(settingsUi.dropdown_open?.id === id ? settingsUi.dropdown_open : null);
  const shown = $derived.by(() => {
    void clock.frame;
    return open ? easeOutCubic(progress(open.at, OPEN_SECONDS, motionSpeed(app.settings))) : 0;
  });
  let trigger = $state<HTMLElement>();
</script>

<div style="position:relative;flex-shrink:0">
  <div
    bind:this={trigger}
    class="trigger"
    class:open={!!open}
    role="presentation"
    onclick={(e) => {
      e.stopPropagation();
      if (trigger) settingsUi.toggleDropdown(id, items, selected, onpick, trigger);
    }}
    style="width:{width}px;border-radius:{rad(9)}px;background:{rgba(p.glass_elevated)};border:1px solid {open ? rgb(p.accent) : rgba(p.glass_border)};--hover-border:{hoverBorder(p)};--hover:{hover(p)}"
  >
    <div class="label truncate" style="font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.text)}">{items[selected] ?? ''}</div>
    <div style="display:flex;transform:rotate({shown * 180}deg)">
      <LineIcon name={line.CHEVRON_DOWN} size={15} color={rgb(open ? p.accent : p.muted)} />
    </div>
  </div>
</div>

<style>
  .trigger {
    height: 34px;
    padding: 0 10px 0 12px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  .trigger:not(.open):hover {
    border-color: var(--hover-border) !important;
    background: var(--hover) !important;
  }
  .label {
    flex: 1 1 0%;
    min-width: 0;
    font-weight: 500;
  }
</style>
