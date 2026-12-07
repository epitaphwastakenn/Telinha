<!-- A text field (`SealScreenApp::field_input`): a native input made to look like GPUI's. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { app } from '../../state.svelte';
  import { FONT, FONT_XS, hoverBorder, INPUT_H, rad, rgb, rgba, ts } from '../../theme';
  import { glowCss } from '../../style';

  let {
    value = $bindable(''),
    placeholder = '',
    label = '',
    maxlength = undefined,
    autofocus = false,
    selectAll = false,
    focusTick = 0,
  }: {
    value?: string;
    placeholder?: string;
    label?: string;
    maxlength?: number;
    autofocus?: boolean;
    selectAll?: boolean;
    focusTick?: number;
  } = $props();

  const p = $derived(app.palette);
  let input = $state<HTMLInputElement>();
  let active = $state(false);

  function take(all: boolean) {
    if (!input) return;
    input.focus();
    if (all) input.select();
    else input.setSelectionRange(input.value.length, input.value.length);
  }

  onMount(() => {
    if (autofocus) take(selectAll);
  });
  // `set_field`: the keyboard comes here, the caret at the end.
  let seen = untrack(() => focusTick);
  $effect(() => {
    if (focusTick !== seen) {
      seen = focusTick;
      take(false);
    }
  });
</script>

<div class="field" role="presentation" onclick={() => input?.focus()} style="--hover:{hoverBorder(p)}">
  {#if label}
    <div style="font-size:{ts(FONT_XS + 1)}px;font-weight:600;color:{rgb(p.muted)}">{label}</div>
  {/if}
  <div
    class="box"
    class:active
    style="height:{INPUT_H}px;border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};border:1px solid {active ? rgb(p.accent) : rgba(p.glass_border)};{active ? `box-shadow:${glowCss(p.accent, 0.22, 10)};` : ''}font-size:{ts(FONT + 1)}px;color:{rgb(value ? p.text : p.muted)};--muted:{rgb(p.muted)}"
  >
    <input
      bind:this={input}
      bind:value
      {maxlength}
      {placeholder}
      spellcheck="false"
      autocomplete="off"
      onfocus={() => (active = true)}
      onblur={() => (active = false)}
      style="color:{rgb(p.text)};caret-color:{rgb(p.accent)}"
    />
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
    overflow: hidden;
  }
  .box:not(.active):hover {
    border-color: var(--hover) !important;
  }
  input {
    flex: 1 1 0%;
    min-width: 0;
    height: 100%;
    background: transparent;
    border: none;
    outline: none;
    font: inherit;
    user-select: text;
    -webkit-user-select: text;
    white-space: nowrap;
  }
  input::placeholder {
    color: var(--muted);
    opacity: 1;
  }
</style>
