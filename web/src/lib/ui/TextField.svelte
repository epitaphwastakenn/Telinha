<!-- A text field (`input.rs`'s `field_input`): an optional label over a INPUT_H box with a
     glyph, the text (bullets when secret) and a placeholder in `muted`. A native input
     styled like GPUI's: the accent border and glow while it has the keyboard, the hover
     border otherwise. `right` is for what sits at the end (a clear or emoji button). -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../state.svelte';
  import { FONT, FONT_XS, hoverBorder, INPUT_H, rad, rgb, rgba, ts, active as activeColor } from '../theme';
  import { glowCss } from '../style';
  import Icon from './Icon.svelte';

  let {
    value = $bindable(''),
    placeholder = '',
    label = '',
    glyph = null,
    secret = false,
    id = undefined,
    maxlength = undefined,
    readonly = false,
    style = '',
    input = $bindable(null),
    oninput,
    onenter,
    onkeydown,
    onfocus,
    onblur,
    right,
  }: {
    value?: string;
    placeholder?: string;
    label?: string;
    /** Glyph of the icon font shown at the start. */
    glyph?: string | null;
    secret?: boolean;
    id?: string;
    maxlength?: number;
    readonly?: boolean;
    /** Extra style for the outer column. */
    style?: string;
    input?: HTMLInputElement | null;
    oninput?: (value: string) => void;
    onenter?: () => void;
    onkeydown?: (e: KeyboardEvent) => void;
    onfocus?: (e: FocusEvent) => void;
    onblur?: (e: FocusEvent) => void;
    right?: Snippet;
  } = $props();

  const p = $derived(app.palette);
  let focused = $state(false);
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="field" {style} onclick={() => input?.focus()}>
  {#if label}
    <div class="label" style="font-size:{ts(FONT_XS + 1)}px;color:{rgb(p.muted)}">{label}</div>
  {/if}
  <div
    class="box"
    class:focused
    style="height:{INPUT_H}px;border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};--border:{rgba(p.glass_border)};--accent:{rgb(p.accent)};--hover-border:{hoverBorder(p)};--glow:{glowCss(p.accent, 0.22, 10)};--select:{activeColor(p)};font-size:{ts(FONT + 1)}px"
  >
    {#if glyph}
      <div style="color:{rgb(focused ? p.accent : p.muted)};display:flex"><Icon {glyph} size={13} /></div>
    {/if}
    <input
      bind:this={input}
      bind:value
      {id}
      {maxlength}
      {readonly}
      {placeholder}
      type={secret ? 'password' : 'text'}
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      style="color:{rgb(p.text)};--placeholder:{rgb(p.muted)};caret-color:{rgb(p.accent)}"
      oninput={() => oninput?.(value)}
      onfocus={(e) => {
        focused = true;
        onfocus?.(e);
      }}
      onblur={(e) => {
        focused = false;
        onblur?.(e);
      }}
      onkeydown={(e) => {
        onkeydown?.(e);
        if (e.key === 'Enter' && !e.defaultPrevented) onenter?.();
      }}
    />
    {@render right?.()}
  </div>
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    cursor: text;
  }
  .label {
    font-weight: 600;
  }
  .box {
    flex-shrink: 0;
    position: relative;
    display: flex;
    align-items: center;
    padding: 0 12px;
    gap: 8px;
    overflow: hidden;
    border: 1px solid var(--border);
  }
  .box:hover {
    border-color: var(--hover-border);
  }
  .box.focused {
    border-color: var(--accent);
    box-shadow: var(--glow);
  }
  input {
    flex: 1 1 0%;
    min-width: 0;
    height: 100%;
    background: transparent;
    border: none;
    outline: none;
    font: inherit;
    line-height: normal;
    white-space: nowrap;
    text-overflow: ellipsis;
    user-select: text;
    -webkit-user-select: text;
    cursor: text;
  }
  input::placeholder {
    color: var(--placeholder);
    opacity: 1;
  }
  input::selection {
    background: var(--select);
  }
  input::-ms-reveal,
  input::-ms-clear {
    display: none;
  }
</style>
