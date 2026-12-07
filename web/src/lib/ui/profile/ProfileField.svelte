<!-- The editor's text fields (`input::field_input` and `field_area`): a one-line box with an optional
     icon and emoji button, or a multi-line one with a character counter. Native inputs styled like
     the app's own; the server's limits are enforced while typing (`insert_text`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { hooks, profile, type ProfileField } from '../../profile.svelte';
  import { FONT, FONT_XS, hover, hoverBorder, INPUT_H, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { glowCss } from '../../style';
  import { line } from '../../icons';
  import { tip } from '../../tooltip.svelte';
  import Icon from '../Icon.svelte';
  import LineIcon from '../LineIcon.svelte';

  let {
    field,
    value = $bindable(),
    label = '',
    placeholder = '',
    secret = false,
    glyph = null,
    emoji = false,
    max = null,
    multiline = false,
  }: {
    field: ProfileField;
    value: string;
    label?: string;
    placeholder?: string;
    secret?: boolean;
    glyph?: string | null;
    emoji?: boolean;
    /** Limit in UTF-16 units (counted as the server does). */
    max?: number | null;
    multiline?: boolean;
  } = $props();

  const p = $derived(app.palette);
  let el = $state<HTMLInputElement | HTMLTextAreaElement>();
  let active = $state(false);

  // The page that opens takes the keyboard in its field (`open_profile_tab` -> `set_field`).
  $effect(() => {
    void profile.focus_seq;
    if (el && profile.focus_field === field) el.focus();
  });

  /** Control characters out, and no more than `room` UTF-16 units (an emoji is often two). */
  function clean(text: string): string {
    if (max == null) return text;
    let room = max;
    let out = '';
    for (const c of text) {
      if (/[\u0000-\u001f\u007f-\u009f]/.test(c)) continue;
      if (c.length > room) break;
      out += c;
      room -= c.length;
    }
    return out;
  }

  function onInput(e: Event) {
    const target = e.currentTarget as HTMLInputElement | HTMLTextAreaElement;
    const next = clean(target.value);
    if (next !== target.value) target.value = next;
    value = next;
    grow();
  }

  /** The text box grows with its text. */
  function grow() {
    if (!multiline || !el) return;
    el.style.height = '0px';
    el.style.height = `${el.scrollHeight}px`;
  }
  $effect(() => {
    void value;
    grow();
  });

  function insert(text: string) {
    if (!el) return;
    const [a, b] = [el.selectionStart ?? value.length, el.selectionEnd ?? value.length];
    value = clean(value.slice(0, a) + text + value.slice(b));
    el.focus();
  }

  function openEmoji(e: MouseEvent) {
    e.stopPropagation();
    if (field === 'ProfileName' || field === 'ProfileBio') hooks.openEmojiPicker?.(field, { x: e.clientX, y: e.clientY }, insert);
  }

  const count = $derived(value.length);
</script>

{#snippet emojiButton()}
  <div
    class="emoji noshrink"
    role="presentation"
    use:tip={'Emojis'}
    onpointerdown={(e) => e.stopPropagation()}
    onclick={openEmoji}
    style="width:26px;height:26px;border-radius:{rad(7)}px;--hover:{hover(p)}"
  >
    <LineIcon name={line.SMILE} size={17} color={rgb(p.muted)} />
  </div>
{/snippet}

{#if multiline}
  <div class="col noshrink" style="gap:6px;cursor:text">
    <div
      style="display:flex;justify-content:space-between;font-size:{ts(FONT_XS + 1)}px;font-weight:600;color:{rgb(p.muted)}"
    >
      <span>{label}</span>
      <span>{count}/{max}</span>
    </div>
    <div
      class="box rel"
      class:active
      style="min-height:84px;padding:12px 40px 12px 12px;border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};border:1px solid {active ? rgb(p.accent) : rgba(p.glass_border)};{active ? `box-shadow:${glowCss(p.accent, 0.22, 10)};` : ''}font-size:{ts(FONT + 1)}px;--hb:{hoverBorder(p)}"
    >
      <textarea
        bind:this={el}
        {value}
        {placeholder}
        rows="1"
        data-profile-field={field}
        oninput={onInput}
        onfocus={() => (active = true)}
        onblur={() => (active = false)}
        style="--selection:{withAlpha(p.accent, 0.22)};--muted:{rgb(p.muted)};color:{rgb(p.text)};caret-color:{rgb(p.accent)}"
      ></textarea>
      {#if emoji}
        <div class="abs" style="top:8px;right:8px">{@render emojiButton()}</div>
      {/if}
    </div>
  </div>
{:else}
  <div class="col noshrink" style="gap:6px;cursor:text">
    {#if label}
      <div style="font-size:{ts(FONT_XS + 1)}px;font-weight:600;color:{rgb(p.muted)}">{label}</div>
    {/if}
    <div
      class="box rel"
      class:active
      style="height:{INPUT_H}px;padding:0 12px;display:flex;align-items:center;gap:8px;border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};border:1px solid {active ? rgb(p.accent) : rgba(p.glass_border)};{active ? `box-shadow:${glowCss(p.accent, 0.22, 10)};` : ''}font-size:{ts(FONT + 1)}px;overflow:hidden;--hb:{hoverBorder(p)}"
    >
      {#if glyph}
        <div style="color:{rgb(active ? p.accent : p.muted)}"><Icon glyph={glyph} size={13} /></div>
      {/if}
      <input
        bind:this={el}
        type={secret ? 'password' : 'text'}
        {value}
        {placeholder}
        spellcheck="false"
        autocomplete="off"
        data-profile-field={field}
        oninput={onInput}
        onfocus={() => (active = true)}
        onblur={() => (active = false)}
        style="--selection:{withAlpha(p.accent, 0.22)};--muted:{rgb(p.muted)};color:{rgb(p.text)};caret-color:{rgb(p.accent)}"
      />
      {#if emoji}{@render emojiButton()}{/if}
    </div>
  </div>
{/if}

<style>
  .box:not(.active):hover {
    border-color: var(--hb) !important;
  }
  input,
  textarea {
    font: inherit;
    background: transparent;
    border: 0;
    outline: 0;
    padding: 0;
    margin: 0;
    user-select: text;
    -webkit-user-select: text;
  }
  input {
    flex: 1 1 0%;
    min-width: 0;
    width: 100%;
  }
  textarea {
    display: block;
    width: 100%;
    resize: none;
    overflow: hidden;
  }
  input::placeholder,
  textarea::placeholder {
    color: var(--muted);
    opacity: 1;
  }
  input::selection,
  textarea::selection {
    background: var(--selection);
  }
  .emoji {
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .emoji:hover {
    background: var(--hover);
  }
</style>
