<!-- A text field of the friends area (`input::field_input`): label on top, a box with an
     optional glyph, the placeholder and, for the search, a clear button. The box takes the
     accent border and glow while it has the keyboard. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { friends, type FriendField } from '../friends.svelte';
  import { FONT, FONT_XS, hover, hoverBorder, INPUT_H, rad, rgb, rgba, ts } from '../theme';
  import { glowCss } from '../style';
  import * as icons from '../icons';
  import Icon from './Icon.svelte';

  let {
    field,
    value = $bindable(),
    label = '',
    placeholder,
    glyph = null,
    clearable = false,
    maxlength,
    onenter,
  }: {
    field: FriendField;
    value: string;
    label?: string;
    placeholder: string;
    glyph?: string | null;
    clearable?: boolean;
    maxlength?: number;
    onenter?: () => void;
  } = $props();

  const p = $derived(app.palette);
  let input = $state<HTMLInputElement>();
  let active = $state(false);

  // `set_field`: the keyboard goes to this field.
  const shownAt = friends.focus.n;
  $effect(() => {
    const request = friends.focus;
    // On a phone only when asked for: the keyboard would cover the page as it opens.
    if (app.mobile && request.n <= shownAt) return;
    if (request.field === field && input) input.focus();
  });
</script>

<div class="field" style="--text:{rgb(p.text)}">
  {#if label}
    <div style="font-size:{ts(FONT_XS + 1)}px;font-weight:600;color:{rgb(p.muted)}">{label}</div>
  {/if}
  <div
    class="box"
    class:active
    style="height:{INPUT_H}px;border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};--border:{rgba(p.glass_border)};--hover-border:{hoverBorder(p)};--accent:{rgb(p.accent)};--glow:{glowCss(p.accent, 0.22, 10)};font-size:{ts(FONT + 1)}px"
  >
    {#if glyph}
      <div style="color:{rgb(active ? p.accent : p.muted)};display:flex"><Icon {glyph} size={13} /></div>
    {/if}
    <input
      bind:this={input}
      bind:value
      {maxlength}
      spellcheck="false"
      autocomplete="off"
      {placeholder}
      onfocus={() => (active = true)}
      onblur={() => (active = false)}
      onkeydown={(e) => e.key === 'Enter' && onenter?.()}
      style="color:{rgb(p.text)};caret-color:{rgb(p.accent)};--muted:{rgb(p.muted)}"
    />
    {#if clearable && value}
      <div
        class="clear"
        role="presentation"
        onclick={(e) => {
          e.stopPropagation();
          value = '';
          input?.focus();
        }}
        style="--hover:{hover(p)};--text:{rgb(p.text)};color:{rgb(p.muted)}"
      >
        <Icon glyph={icons.CLOSE} size={8} />
      </div>
    {/if}
  </div>
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    cursor: text;
  }
  .box {
    flex-shrink: 0;
    position: relative;
    display: flex;
    align-items: center;
    padding: 0 12px;
    gap: 8px;
    border: 1px solid var(--border);
    overflow: hidden;
  }
  .box:not(.active):hover {
    border-color: var(--hover-border);
  }
  .box.active {
    border-color: var(--accent);
    box-shadow: var(--glow);
  }
  input {
    flex: 1 1 0%;
    min-width: 0;
    background: transparent;
    border: 0;
    outline: 0;
    font: inherit;
    line-height: inherit;
    user-select: text;
    -webkit-user-select: text;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  input::placeholder {
    color: var(--muted);
    opacity: 1;
  }
  .clear {
    width: 20px;
    height: 20px;
    flex-shrink: 0;
    border-radius: var(--ctl-sm);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .clear:hover {
    background: var(--hover);
    color: var(--text) !important;
  }
</style>
