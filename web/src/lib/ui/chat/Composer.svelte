<script lang="ts">
  import { tick } from 'svelte';
  import { app, maxMessage } from '../../state.svelte';
  import { active, contentSolid, FONT, hover, rad, readableName, rgb, rgba, ts, withAlpha } from '../../theme';
  import { matchingPeople, typedMention, type Person } from '../../chatText';
  import { ensureEmojis, search as searchEmojis, typedShortcode, type Emoji } from '../../emoji';
  import { line } from '../../icons';
  import { tip } from '../../tooltip.svelte';
  import { extras } from '../../chatExtras.svelte';
  import { matchingSlash, typedSlash, type SlashCommand } from '../../slash';
  import { chosenIndex, emojiSuggestions, mentionSuggestions, replaceBefore, stepChosen, toggleWrap, wrapMarkers } from '../../chat/composer';
  import Attachments from '../Attachments.svelte';
  import LineIcon from '../LineIcon.svelte';
  import ComposerFooter from './ComposerFooter.svelte';
  import ReplyBar from './ReplyBar.svelte';
  import SuggestionList from './SuggestionList.svelte';
  import { chatScope } from './scope.svelte';

  let { toPresent }: { toPresent: () => void } = $props();
  const scope = chatScope();
  const p = $derived(scope.palette);
  const room = $derived(scope.room);
  const writable = $derived(scope.writable);
  const channel = $derived(scope.channel);

  let input = $state<HTMLTextAreaElement>();
  const placeholder = $derived.by(() => {
    const friend = app.friends.dmPartner();
    if (friend) return `Conversar com @${friend.user.username}`;
    if (channel) return `Conversar em #${channel.name}`;
    return 'Conversar';
  });
  const count = $derived([...app.chat.draft].length);
  const gifOn = $derived(app.chat.picker?.kind === 'gif');
  const emojiOn = $derived(app.chat.picker?.kind === 'emoji');
  let focused = $state(false);

  // The keyboard goes to the composer of a room that opens; on a phone only when tapped
  // (the keyboard would cover the chat, and the composer can be off screen behind a panel).
  $effect(() => {
    void room;
    if (input && writable && !app.layout.mobile) input.focus();
  });

  function wrapSelection(marker: string) {
    if (!input) return;
    const wrapped = toggleWrap(app.chat.draft, input.selectionStart, input.selectionEnd, marker);
    app.chat.draft = wrapped.draft;
    void tick().then(() => input?.setSelectionRange(wrapped.start, wrapped.end));
  }

  const growsAlone = CSS.supports('field-sizing', 'content');

  function grow() {
    if (!input || growsAlone) return;
    input.style.height = '0px';
    input.style.height = `${Math.min(input.scrollHeight, 220)}px`;
  }

  // Where the caret is: the `@name` or `:emoji` being typed ends there.
  let caret = $state(0);
  function syncCaret() {
    caret = input && document.activeElement === input ? input.selectionStart : app.chat.draft.length;
  }

  $effect(() => {
    void app.chat.draft;
    void tick().then(() => {
      grow();
      syncCaret();
    });
  });

  $effect(() => {
    document.addEventListener('selectionchange', syncCaret);
    return () => document.removeEventListener('selectionchange', syncCaret);
  });

  // `@name` suggestions come before `:emoji:` ones, and only while the composer has the keyboard.
  const before = $derived(app.chat.draft.slice(0, Math.min(caret, app.chat.draft.length)));
  const people = $derived.by((): Person[] => {
    if (!focused || !writable) return [];
    const partial = typedMention(before);
    return partial == null ? [] : matchingPeople(app.chat.people(), partial, mentionSuggestions);
  });
  const commands = $derived.by((): SlashCommand[] => {
    if (!focused || !writable || app.chat.editing) return [];
    const partial = typedSlash(before);
    return partial == null ? [] : matchingSlash(partial);
  });
  const shortcodes = $derived.by((): Emoji[] => {
    if (!focused || !writable || people.length > 0 || commands.length > 0) return [];
    const partial = typedShortcode(before);
    return partial == null ? [] : searchEmojis(partial, emojiSuggestions);
  });
  $effect(() => {
    if (focused && writable && typedShortcode(before) != null) void ensureEmojis().catch(() => []);
  });
  const suggestions = $derived(Math.max(people.length, shortcodes.length, commands.length));
  const chosen = $derived(chosenIndex(app.chat.suggest, suggestions));

  /** Puts `text` in place of the `remove` characters before the caret, caret after it. */
  function replaceBeforeCaret(remove: number, text: string) {
    const replaced = replaceBefore(app.chat.draft, caret, remove, text);
    app.chat.draft = replaced.draft;
    const at = replaced.at;
    caret = at;
    app.chat.suggest = 0;
    void tick().then(() => {
      if (!input) return;
      if (!app.layout.mobile) input.focus();
      input.setSelectionRange(at, at);
      grow();
    });
  }

  /** Replaces the `@partial` before the caret with the chosen person's name (`complete_mention`). */
  function completeMention(person: Person) {
    const partial = typedMention(before);
    if (partial == null) return;
    replaceBeforeCaret(partial.length + 1, `@${person.name} `);
  }

  /** Replaces the `:partial` before the caret with the chosen emoji (`complete_shortcode`). */
  function completeShortcode(glyph: string) {
    const partial = typedShortcode(before);
    if (partial == null) return;
    replaceBeforeCaret(partial.length + 1, `${glyph} `);
    app.settings.recent_emojis = [glyph, ...app.settings.recent_emojis.filter((g) => g !== glyph)].slice(0, 27);
  }

  function completeCommand(command: SlashCommand) {
    app.chat.draft = '';
    caret = 0;
    replaceBeforeCaret(0, command.takesText ? `/${command.name} ` : `/${command.name}`);
  }

  function complete(index: number) {
    if (commands.length > 0) completeCommand(commands[index]);
    else if (people.length > 0) completeMention(people[index]);
    else if (shortcodes.length > 0) completeShortcode(shortcodes[index].glyph);
  }

  /** Composer keys (`chat_key`). A phone's Enter starts a new line (its keyboard has no
   * Shift+Enter): the send button sends, and suggestions are chosen by tapping them. */
  function keydown(e: KeyboardEvent) {
    if (e.isComposing) return;
    const marker = e.ctrlKey && !e.shiftKey && !e.altKey ? wrapMarkers[e.key.toLowerCase()] : undefined;
    if (marker) {
      e.preventDefault();
      wrapSelection(marker);
      return;
    }
    const shiftEnter = e.key === 'Enter' && e.shiftKey;
    if (!shiftEnter && suggestions > 0 && (e.key === 'Tab' || (e.key === 'Enter' && !app.layout.mobile))) {
      e.preventDefault();
      complete(chosen);
    } else if (suggestions > 0 && e.key === 'ArrowUp') {
      e.preventDefault();
      app.chat.suggest = stepChosen(chosen, suggestions, -1);
    } else if (suggestions > 0 && e.key === 'ArrowDown') {
      e.preventDefault();
      app.chat.suggest = stepChosen(chosen, suggestions, 1);
    } else if (e.key === 'Enter' && !e.shiftKey && !app.layout.mobile) {
      e.preventDefault();
      void app.chat.send();
    } else if (e.key === 'ArrowUp' && app.chat.draft === '') {
      if (app.chat.editLastMessage()) e.preventDefault();
    } else if (e.key === 'Escape') {
      if (app.chat.editing) extras.cancelEdit();
      else if (app.chat.replying) app.chat.replying = null;
      else toPresent();
    }
  }

  function typed() {
    app.chat.suggest = 0;
    syncCaret();
    app.chat.noteTyping();
  }

  // Suggestions open above the "Editando" / "Respondendo a" bar when there is one.
  const raised = $derived(app.chat.editing || app.chat.replying ? 32 : 0);
</script>

<div class="composer-box rel noshrink">
  <SuggestionList {commands} {people} {shortcodes} {chosen} {raised} {completeCommand} {completeMention} {completeShortcode} />
  <ReplyBar />
  <Attachments />
  <div
    class="composer"
    role="presentation"
    onclick={() => input?.focus()}
    style="border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};border:1px solid {focused ? withAlpha(p.accent, 0.6) : rgba(p.glass_border)};{app.chat.editing ? 'padding-left:14px' : ''}"
  >
    {#if !app.chat.editing && app.info.features.images}
      <div class="icon-button" role="presentation" onclick={(e) => { e.stopPropagation(); extras.choosePictures(); }} use:tip={'Mandar imagem (ou cole / arraste aqui)'} style="border-radius:{rad(6)}px;--hover:{hover(p)}">
        <div class="attach center" style="--bg:{rgb(p.muted)};--bg-hover:{rgb(p.text)}">
          <LineIcon name={line.PLUS} size={15} color={rgb(contentSolid(p))} />
        </div>
      </div>
    {/if}
    <textarea
      bind:this={input}
      bind:value={app.chat.draft}
      rows="1"
      {placeholder}
      onkeydown={keydown}
      oninput={typed}
      onkeyup={syncCaret}
      onpointerup={syncCaret}
      onpaste={(e) => extras.onPaste(e)}
      onfocus={() => {
        focused = true;
        syncCaret();
      }}
      onblur={() => (focused = false)}
      style="font-size:{ts(FONT + 2)}px;line-height:{ts(22)}px;color:{rgb(p.text)};caret-color:{rgb(p.accent)};--placeholder:{rgb(p.muted)}"
    ></textarea>
    {#if count > maxMessage - 200}
      <div style="font-size:{ts(11)}px;color:{rgb(count > maxMessage ? p.danger : p.muted)}">{maxMessage - count}</div>
    {/if}
    {#if app.info.features.gifs}
    <div class="icon-button gif" role="presentation" onclick={(e) => { e.stopPropagation(); extras.openChatPicker({ kind: 'gif' }); }} use:tip={'GIFs do Klipy'} style="border-radius:{rad(6)}px;--hover:{hover(p)};--muted:{rgb(gifOn ? p.text : p.muted)};--text:{rgb(p.text)};background:{gifOn ? active(p) : ''}">
      <div class="gif-mark" style="border-radius:{rad(4)}px;font-size:{ts(9.5)}px">GIF</div>
    </div>
    {/if}
    <div class="icon-button emoji" role="presentation" onclick={(e) => { e.stopPropagation(); extras.openChatPicker({ kind: 'emoji' }); }} use:tip={'Emojis'} style="border-radius:{rad(6)}px;--hover:{hover(p)};--muted:{rgb(emojiOn ? p.text : p.muted)};background:{emojiOn ? active(p) : ''}">
      <div class="smile"><LineIcon name={line.SMILE} size={21} /></div>
    </div>
    {#if app.layout.mobile && (app.chat.draft.trim() || extras.attachments.length || app.chat.editing)}
      <!-- A phone's Enter makes a new line: this sends. Pressing it keeps the keyboard up. -->
      <div
        class="send noshrink center"
        role="presentation"
        onpointerdown={(e) => e.preventDefault()}
        onclick={(e) => {
          e.stopPropagation();
          void app.chat.send();
        }}
        style="background:{rgb(p.accent)}"
      >
        <LineIcon name={line.SEND} size={18} color={rgb(readableName(0xffffff, p.accent))} />
      </div>
    {/if}
  </div>
  <ComposerFooter />
</div>

<style>
  .send {
    width: 32px;
    height: 32px;
    border-radius: var(--ctl);
  }
  .composer-box {
    padding: 0 16px 16px;
  }
  .composer {
    position: relative;
    min-height: 42px;
    padding: 5px 6px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: text;
    transition: border-color 0.16s var(--ease), box-shadow 0.16s var(--ease);
  }
  .icon-button {
    height: 32px;
    min-width: 32px;
    padding: 0 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
    transition: background-color 0.12s var(--ease), transform 0.12s var(--ease);
  }
  .icon-button:hover {
    background: var(--hover);
  }
  .icon-button:active {
    transform: scale(0.94);
  }
  .attach {
    width: 20px;
    height: 20px;
    border-radius: var(--ctl-sm);
    background: var(--bg);
  }
  .icon-button:hover .attach {
    background: var(--bg-hover);
  }
  .gif-mark {
    padding: 0 4px;
    height: 18px;
    border: 2px solid var(--muted);
    display: flex;
    align-items: center;
    font-weight: 600;
    color: var(--muted);
  }
  .gif:hover .gif-mark {
    border-color: var(--text);
    color: var(--text);
  }
  .smile {
    color: var(--muted);
    display: flex;
  }
  .emoji:hover .smile {
    color: #f5b942;
  }
  textarea {
    flex: 1 1 0%;
    min-width: 0;
    max-height: 220px;
    field-sizing: content;
    resize: none;
    border: none;
    outline: none;
    background: transparent;
    font-family: inherit;
    padding: 0;
    overflow-y: auto;
    scrollbar-width: none;
    user-select: text;
    -webkit-user-select: text;
  }
  textarea::placeholder {
    color: var(--placeholder);
    opacity: 1;
  }
</style>
