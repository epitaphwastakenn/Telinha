<!-- Btn with colors of its own (`btn(.., cp, ..)` on a themed card): a button (`widgets::btn`): it lights up as the mouse comes on (0.16 s, eased),
     lifts a little, and the filled ones get a sheen crossing them once. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../../state.svelte';
  import { calm } from '../../anim.svelte';
  import { active, BTN_H, FONT, hover, hoverBorder, mix, rad, readableName, rgb, rgba, ts, withAlpha, type Palette } from '../../theme';
  import { boxShadow, glow, gradient } from '../../style';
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
  const onAccent = $derived(readableName(0xffffff, p.accent));
  const isCalm = $derived(calm());

  const look = $derived.by(() => {
    switch (tone) {
      case 'primary':
        return {
          bg: gradient(180, rgb(mix(p.accent, 0xffffff, 0.1)), 0, rgb(p.accent), 1),
          border: withAlpha(0xffffff, 0.14),
          color: rgb(onAccent),
          shadow: boxShadow(glow(p.accent, 0.28, 14)),
          shadowLit: boxShadow(glow(p.accent, 0.52, isCalm ? 14 : 22)),
        };
      case 'danger':
        return {
          bg: rgb(p.danger),
          border: withAlpha(0xffffff, 0.14),
          color: '#ffffff',
          shadow: boxShadow(glow(p.danger, 0.3, 14)),
          shadowLit: boxShadow(glow(p.danger, 0.55, isCalm ? 14 : 22)),
        };
      case 'secondary':
        return {
          bg: rgba(p.glass_elevated),
          border: rgba(p.glass_border),
          color: rgb(p.text),
          shadow: 'none',
          shadowLit: boxShadow(glow(p.accent, 0.12, isCalm ? 0 : 10)),
        };
      default:
        return { bg: 'transparent', border: 'transparent', color: rgb(p.muted), shadow: 'none', shadowLit: 'none' };
    }
  });
</script>

<div
  class="btn tone-{tone}"
  class:calm={isCalm}
  class:on
  role="button"
  tabindex="-1"
  use:tipAction={tip}
  {onclick}
  onkeydown={() => {}}
  style="height:{BTN_H}px;border-radius:{rad(10)}px;font-size:{ts(FONT)}px;background:{look.bg};{tone !== 'ghost' ? `border:1px solid ${look.border};` : ''}color:{look.color};--shadow:{look.shadow};--shadow-lit:{look.shadowLit};--light:{filled ? withAlpha(0xffffff, 0.1) : hover(p)};--hover-border:{hoverBorder(p)};--active:{active(p)};--text:{rgb(p.text)};{style}"
>
  <div class="light"></div>
  {#if filled && !isCalm}
    <div class="sheen"><div class="a"></div><div class="b"></div></div>
  {/if}
  {#if glyph}<Icon {glyph} size={13} />{/if}
  {#if text}<span class="label">{text}</span>{/if}
  {@render children?.()}
</div>

<style>
  .btn {
    position: relative;
    overflow: hidden;
    cursor: pointer;
    padding: 0 14px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    font-weight: 500;
    box-shadow: var(--shadow);
    transition:
      transform var(--hover-time) var(--ease),
      box-shadow var(--hover-time) var(--ease),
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
  .btn:hover {
    transform: translate3d(0, -1.5px, 0);
    box-shadow: var(--shadow-lit);
  }
  .btn.calm:hover {
    transform: none;
  }
  .btn:not(.calm):active {
    transform: translate3d(0, 0, 0) scale(0.98);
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
  /* A sheen crossing the main buttons once as the mouse arrives. */
  .sheen {
    position: absolute !important;
    top: 0;
    bottom: 0;
    left: 0;
    width: 100%;
    display: flex;
    transform: translate3d(-30%, 0, 0);
    opacity: 0;
    pointer-events: none;
  }
  .sheen .a {
    width: 22px;
    height: 100%;
    background: linear-gradient(90deg, rgb(255 255 255 / 0), rgb(255 255 255 / 0.28));
  }
  .sheen .b {
    width: 22px;
    height: 100%;
    background: linear-gradient(90deg, rgb(255 255 255 / 0.28), rgb(255 255 255 / 0));
  }
  .btn:hover .sheen {
    animation: sheen var(--sheen-time) linear 1;
  }
  @keyframes sheen {
    /* x: -0.3 + ease_out_cubic(t) · 1.6 of the width; opacity: min(1 - t, 4t). */
    0% { transform: translate3d(-30%, 0, 0); opacity: 0; }
    10% { transform: translate3d(13.4%, 0, 0); opacity: 0.4; }
    20% { transform: translate3d(48.1%, 0, 0); opacity: 0.8; }
    25% { transform: translate3d(62.5%, 0, 0); opacity: 0.75; }
    40% { transform: translate3d(95.4%, 0, 0); opacity: 0.6; }
    60% { transform: translate3d(120.2%, 0, 0); opacity: 0.4; }
    80% { transform: translate3d(128.7%, 0, 0); opacity: 0.2; }
    100% { transform: translate3d(130%, 0, 0); opacity: 0; }
  }
</style>
