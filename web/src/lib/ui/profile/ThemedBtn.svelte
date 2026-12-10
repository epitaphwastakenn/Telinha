<!-- Btn with colors of its own (`btn(.., cp, ..)` on a themed card): a button (`widgets::btn`): it lights up as the mouse comes on (0.16 s, eased). -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../../state.svelte';
  import { active, BTN_H, FONT, hover, hoverBorder, onAccent, rad, rgb, rgba, ts, withAlpha, type Palette } from '../../theme';
  import { tip as tipAction, type TipOptions } from '../../tooltip.svelte';
  import Icon from '../Icon.svelte';

  type Tone = 'primary' | 'secondary' | 'ghost' | 'danger';
  let {
    glyph = null,
    text = '',
    tone,
    style = '',
    tip = null,
    onclick,
    children,
    on = false,
    palette = null,
  }: {
    glyph?: string | null;
    text?: string;
    tone: Tone;
    style?: string;
    tip?: string | TipOptions | null;
    onclick?: (e: MouseEvent) => void;
    children?: Snippet;
    on?: boolean;
    /** Colors to wear (a themed card's), else the app's. */
    palette?: Palette | null;
  } = $props();

  const p = $derived(palette ?? app.palette);
  const filled = $derived(tone === 'primary' || tone === 'danger');

  const look = $derived.by(() => {
    switch (tone) {
      case 'primary':
        return { bg: rgb(p.accent), border: 'transparent', color: rgb(onAccent(p)) };
      case 'danger':
        return { bg: rgb(p.danger), border: 'transparent', color: '#ffffff' };
      case 'secondary':
        return { bg: rgba(p.glass_elevated), border: rgba(p.glass_border), color: rgb(p.text) };
      default:
        return { bg: 'transparent', border: 'transparent', color: rgb(p.muted) };
    }
  });
</script>

<div
  class="btn tone-{tone}"
  class:on
  role="button"
  tabindex="-1"
  use:tipAction={tip}
  {onclick}
  onkeydown={() => {}}
  style="height:{BTN_H}px;border-radius:{rad(8)}px;font-size:{ts(FONT)}px;background:{look.bg};{tone !== 'ghost' ? `border:1px solid ${look.border};` : ''}color:{look.color};--light:{filled ? withAlpha(0xffffff, 0.1) : hover(p)};--hover-border:{hoverBorder(p)};--active:{active(p)};--text:{rgb(p.text)};{style}"
>
  <div class="light"></div>
  {#if glyph}<Icon {glyph} size={13} />{/if}
  {#if text}<span class="label">{text}</span>{/if}
  {@render children?.()}
</div>

<style>
  .btn {
    position: relative;
    overflow: hidden;
    cursor: pointer;
    padding: 0 12px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    font-weight: 500;
    transition:
      border-color var(--hover-time) var(--ease),
      background-color var(--hover-time) var(--ease),
      color var(--hover-time) var(--ease),
      opacity 0.12s var(--ease);
  }
  .btn > :global(*) {
    position: relative;
  }
  .light {
    position: absolute !important;
    inset: 0;
    background: var(--light);
    opacity: 0;
    transition: opacity var(--hover-time) var(--ease);
  }
  .btn:hover .light {
    opacity: 1;
  }
  .tone-primary:active,
  .tone-danger:active {
    opacity: 0.82;
  }
  .tone-secondary:hover {
    border-color: var(--hover-border) !important;
  }
  .tone-secondary:active,
  .tone-ghost:active {
    background: var(--active) !important;
  }
  .tone-ghost:hover {
    color: var(--text) !important;
  }
  .label {
    white-space: nowrap;
  }
</style>
