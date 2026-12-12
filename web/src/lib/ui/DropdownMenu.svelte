<!-- The open dropdown's list, under its button (`dropdown_menu_view`): drawn over everything
     from the window's root, above the dialogs (priority 1900). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { animating, clock, easeOutCubic, elapsed } from '../anim.svelte';
  import { settingsUi } from '../settings.svelte';
  import { OPEN_SECONDS } from '../settingsModel';
  import { elevationCss } from '../style';
  import { FONT_SM, hover, motionSpeed, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { line } from '../icons';
  import LineIcon from './LineIcon.svelte';

  const p = $derived(app.palette);
  const open = $derived(settingsUi.dropdown_open);
  const menu = $derived(open && settingsUi.dropdown_menu?.id === open.id ? settingsUi.dropdown_menu : null);

  // It follows its button as the page scrolls.
  $effect(() => {
    if (!menu) return;
    const follow = () => animating();
    addEventListener('scroll', follow, { capture: true, passive: true });
    return () => removeEventListener('scroll', follow, { capture: true });
  });

  const view = $derived.by(() => {
    void clock.frame;
    if (!open || !menu || !menu.trigger.isConnected) return null;
    const motion = motionSpeed(app.settings);
    const e = elapsed(open.at, motion);
    const total = OPEN_SECONDS + (menu.items.length - 1) * 0.025;
    if (e != null && e < total) animating();
    const shown = e == null ? 1 : easeOutCubic(e / OPEN_SECONDS);
    const r = menu.trigger.getBoundingClientRect();
    // Opens upward when there is no room below the button.
    const height = Math.min(menu.items.length * 34 + 10, 340);
    const up = r.bottom + 6 + height > app.layout.viewportH - 8 && r.top - 6 - height > 8;
    // Options arrive one after the other.
    const entries = menu.items.map((_, i) => (e == null ? 1 : easeOutCubic(Math.min(Math.max((e - i * 0.025) / OPEN_SECONDS, 0), 1))));
    const left = Math.min(Math.max(r.left, 8), Math.max(app.layout.viewportW - 8 - r.width, 8));
    return { r, up, shown, entries, left };
  });
</script>

{#if menu && view}
  {@const { r, up, shown, entries, left } = view}
  <div
    class="anchor"
    style="left:{left}px;{up ? `bottom:${app.layout.viewportH - r.top + 6}px;` : `top:${r.bottom + 6}px;`}"
  >
    <div
      class="list scroll-y"
      data-dropdown-menu
      role="presentation"
      style="transform:translate3d(0, {(1 - shown) * (up ? 6 : -6)}px, 0) scale({0.97 + 0.03 * shown});transform-origin:{up ? 'bottom' : 'top'} center;width:{r.width}px;border-radius:{rad(11)}px;background:{rgb(p.elevated)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)};opacity:{shown};--hover:{hover(p)};will-change:transform,opacity"
    >
      {#each menu.items as item, i (i)}
        {@const on = i === menu.selected}
        <div
          class="option"
          role="presentation"
          onclick={(e) => {
            e.stopPropagation();
            settingsUi.pickDropdown(i);
          }}
          style="transform:translate3d({(1 - entries[i]) * -6}px, 0, 0);opacity:{entries[i]};border-radius:{rad(7)}px;font-size:{ts(FONT_SM + 0.5)}px;font-weight:{on ? 600 : 500};color:{rgb(on ? p.accent : p.text)};{on ? `background:${withAlpha(p.accent, 0.12)};` : ''}"
        >
          <div style="width:16px;flex-shrink:0;display:flex;justify-content:center">
            {#if on}<LineIcon name={line.CHECK} size={14} color={rgb(p.accent)} />{/if}
          </div>
          <div class="truncate" style="flex:1 1 0%;min-width:0">{item}</div>
        </div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .anchor {
    position: fixed;
    z-index: 1900;
  }
  .list {
    max-height: 340px;
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .option {
    flex-shrink: 0;
    height: 32px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    transition: background-color 0.12s var(--ease);
  }
  .option:hover {
    background: var(--hover) !important;
  }
</style>
