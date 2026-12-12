<!-- A compact animated dropdown (`dropdown::dropdown_sized` and `dropdown_menu_view`): the
     chosen option in a button that opens the list below it (above it when there is no
     room). The list is drawn over everything, from the window's root. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { clock, easeOutCubic, motion as motionNow, progress } from '../../anim.svelte';
  import { FONT_SM, hover, hoverBorder, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { elevationCss } from '../../style';
  import { line } from '../../icons';
  import LineIcon from '../LineIcon.svelte';

  let {
    items,
    selected,
    width,
    menuWidth,
    compact = false,
    onpick,
  }: {
    items: string[];
    selected: number;
    width: number;
    menuWidth?: number;
    compact?: boolean;
    onpick: (index: number) => void;
  } = $props();

  /** How long the list takes to open, at normal motion. */
  const OPEN_SECONDS = 0.2;

  const p = $derived(app.palette);
  let trigger = $state<HTMLDivElement>();
  let menu = $state<HTMLDivElement>();
  let opened = $state<{ at: number; left: number; top: number; bottom: number; width: number } | null>(null);
  /** When the list was last closed by a press outside it. */
  let closedAt = 0;

  const open = $derived(opened != null);
  const shown = $derived.by(() => {
    void clock.frame;
    return opened ? easeOutCubic(progress(opened.at, OPEN_SECONDS, motionNow())) : 0;
  });
  const label = $derived(items[selected] ?? '');
  // Opens upward when there is no room below the button.
  const height = $derived(Math.min(items.length * 34 + 10, 340));
  const up = $derived(
    opened != null && opened.bottom + 6 + height > app.layout.viewportH - 8 && opened.top - 6 - height > 8,
  );

  function toggle(e: MouseEvent) {
    e.stopPropagation();
    // The press that closed the list (outside it, on this button) is not a request to
    // open it again.
    const justClosed = performance.now() - closedAt < 300;
    if (opened || justClosed) {
      opened = null;
      return;
    }
    const r = trigger!.getBoundingClientRect();
    opened = { at: performance.now(), left: r.left, top: r.top, bottom: r.bottom, width: menuWidth ?? r.width };
  }

  // A press outside the list closes it.
  $effect(() => {
    if (!opened) return;
    const away = (e: PointerEvent) => {
      if (menu?.contains(e.target as Node)) return;
      opened = null;
      closedAt = performance.now();
    };
    addEventListener('pointerdown', away, true);
    return () => removeEventListener('pointerdown', away, true);
  });

  /** Moves the list to the window's root, where nothing clips it. */
  function portal(node: HTMLElement) {
    const root = (node.closest('.root') as HTMLElement | null) ?? document.body;
    root.appendChild(node);
    return { destroy: () => node.remove() };
  }

  const entryT = (i: number) => {
    void clock.frame;
    const m = motionNow();
    if (!opened || m == null) return 1;
    const delay = i * 0.025;
    return easeOutCubic(Math.min(Math.max(((((performance.now() - opened.at) / 1000) * m - delay) / OPEN_SECONDS), 0), 1));
  };
  // Options arrive one after the other: keep frames coming until the last is in.
  $effect(() => {
    void clock.frame;
    if (opened) progress(opened.at, OPEN_SECONDS + items.length * 0.025, motionNow());
  });

  const menuLeft = $derived(opened ? Math.min(Math.max(opened.left, 8), Math.max(app.layout.viewportW - opened.width - 8, 8)) : 0);
</script>

<div style="position:relative;flex-shrink:0">
  <div
    bind:this={trigger}
    class="trigger pointer"
    class:compact
    class:idle={!open}
    role="button"
    tabindex="-1"
    onkeydown={() => {}}
    onclick={toggle}
    style="width:{width}px;border-radius:{rad(compact ? 7 : 9)}px;background:{rgba(p.glass_elevated)};border:1px solid {open ? rgb(p.accent) : rgba(p.glass_border)};--hover-bg:{hover(p)};--hover-border:{hoverBorder(p)}"
  >
    <div class="truncate" style="flex:1 1 0%;min-width:0;font-size:{ts(compact ? 11.5 : FONT_SM + 0.5)}px;font-weight:{compact ? 600 : 500};color:{rgb(p.text)}">{label}</div>
    <div style="display:flex;transform:rotate({shown * 180}deg)">
      <LineIcon name={line.CHEVRON_DOWN} size={compact ? 12 : 15} color={rgb(open ? p.accent : p.muted)} />
    </div>
  </div>
</div>

{#if opened}
  <div
    use:portal
    bind:this={menu}
    class="scroll-y"
    role="listbox"
    tabindex="-1"
    style="position:fixed;z-index:1900;left:{menuLeft}px;{up
      ? `bottom:${app.layout.viewportH - opened.top}px;margin-bottom:${6 - (1 - shown) * 8}px;`
      : `top:${opened.bottom}px;margin-top:${6 - (1 - shown) * 8}px;`}width:{opened.width}px;max-height:340px;padding:4px;display:flex;flex-direction:column;gap:2px;border-radius:{rad(11)}px;background:{rgb(p.elevated)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)};opacity:{shown};color:{rgb(p.text)}"
  >
    {#each items as item, i (i)}
      {@const on = i === selected}
      {@const t = entryT(i)}
      <div
        class="option pointer"
        role="option"
        aria-selected={on}
        tabindex="-1"
        onkeydown={() => {}}
        onclick={(e) => {
          e.stopPropagation();
          opened = null;
          onpick(i);
        }}
        style="margin-left:{(1 - t) * -6}px;opacity:{t};border-radius:{rad(7)}px;font-size:{ts(FONT_SM + 0.5)}px;font-weight:{on ? 600 : 500};color:{rgb(on ? p.accent : p.text)};{on
          ? `background:${withAlpha(p.accent, 0.12)};`
          : ''}--hover-bg:{hover(p)}"
      >
        <div style="width:16px;flex-shrink:0;display:flex;justify-content:center">
          {#if on}<LineIcon name={line.CHECK} size={14} color={rgb(p.accent)} />{/if}
        </div>
        <div class="truncate" style="flex:1 1 0%;min-width:0">{item}</div>
      </div>
    {/each}
  </div>
{/if}

<style>
  .trigger {
    height: 34px;
    padding: 0 10px 0 12px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .trigger.compact {
    height: 26px;
    padding: 0 7px 0 9px;
    gap: 4px;
  }
  .trigger.idle:hover {
    border-color: var(--hover-border) !important;
    background: var(--hover-bg) !important;
  }
  .option {
    height: 32px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .option:hover {
    background: var(--hover-bg) !important;
  }
</style>
