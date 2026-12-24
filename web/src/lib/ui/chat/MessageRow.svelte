<script lang="ts">
  import { app } from '../../state.svelte';
  import { FONT, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { nameFamily, nameSize, nameStyle } from '../../fonts';
  import { nudgeCss } from '../../gpuiFonts';
  import { tip } from '../../tooltip.svelte';
  import { extras, linkUnder, selectionIn } from '../../chatExtras.svelte';
  import { profile } from '../../profile.svelte';
  import { rowPadding } from '../../chat/layout';
  import { pinged, type Row } from '../../chat/rows';
  import ChatPicture from '../ChatPicture.svelte';
  import DecoratedAvatar from '../DecoratedAvatar.svelte';
  import Embeds from '../Embeds.svelte';
  import GifView from '../GifView.svelte';
  import MessageActions from './MessageActions.svelte';
  import MessageText from './MessageText.svelte';
  import Reactions from './Reactions.svelte';
  import ReplyLine from './ReplyLine.svelte';
  import { chatScope, mentionGold } from './scope.svelte';

  let { row, hovered, recent, freshFrom }: { row: Row; hovered: boolean; recent: boolean; freshFrom: number } = $props();
  const scope = chatScope();
  const p = $derived(scope.palette);
  const bodyFont = $derived(scope.bodyFont);
  const style = $derived(scope.style);
  const room = $derived(scope.room);
  const message = $derived(row.message);
  const look = $derived(row.look);
  const head = $derived(row.head);
  const mine = $derived(scope.me === message.author_id);
  const author = $derived(scope.personLook(message.author_id, message.author));
  const lit = $derived(pinged(message, look, scope.me));
  const replying = $derived(message.reply_to != null);
  const editing = $derived(app.chat.editing === message.id);
  const glow = $derived(scope.flashGlow(message.id));
  const pad = $derived(rowPadding(style, mine, scope.narrow, head));
  const litBg = $derived(glow != null ? withAlpha(p.accent, 0.24 * glow) : editing ? withAlpha(p.accent, 0.08) : null);
</script>

<div
  class="row msg-row style-{style}"
  class:mine
  class:hot={hovered}
  class:fresh={freshFrom > 0 && !mine && message.created_at > freshFrom}
  data-msg={message.id}
  role="presentation"
  oncontextmenu={(e) => {
    e.preventDefault();
    e.stopPropagation();
    extras.openMessageMenu(message.id, { x: e.clientX, y: e.clientY }, mine && !!message.content, mine || scope.canModerate, {
      link: linkUnder(e),
      selection: selectionIn(e.currentTarget as Element),
    });
  }}
  onpointerenter={(e) => {
    if (e.pointerType !== 'touch') app.chat.hovered = message.id;
  }}
  onclick={app.layout.mobile
    ? (e) => {
        if ((e.target as Element).closest('a, img, video, button, [role="button"], .pointer')) return;
        app.chat.hovered = app.chat.hovered === message.id ? null : message.id;
        app.chat.deleteArmed = null;
      }
    : undefined}
  onpointerleave={(e) => {
    if (e.pointerType === 'touch') return;
    if (app.chat.hovered === message.id) {
      app.chat.hovered = null;
      app.chat.deleteArmed = null;
    }
  }}
  style="padding:{pad[2]}px {pad[1]}px {pad[3]}px {pad[0]}px;background:{litBg ?? (lit ? withAlpha(mentionGold, 0.09) : '')};--row-hover:{litBg ?? (lit ? withAlpha(mentionGold, 0.14) : withAlpha(p.base, 0.22))}"
>
  {#if lit}<div class="abs" style="left:0;top:0;bottom:0;width:2px;background:{rgb(mentionGold)}"></div>{/if}
  {#if replying && style === 0}
    <div class="abs" style="left:31px;top:22px;width:22px;height:11px;border-left:2px solid {withAlpha(p.muted, 0.45)};border-top:2px solid {withAlpha(p.muted, 0.45)};border-top-left-radius:6px"></div>
  {/if}
  {#if head && (style === 0 || (style === 2 && !mine))}
    {@const [size, left, top] = style === 2 ? [32, 12, 12] : [32, 16, replying ? 34 : 12]}
    <div class="abs pointer" role="presentation" onclick={(e) => { e.stopPropagation(); profile.openCard(message.author_id, e.clientX, e.clientY); }} style="left:{left}px;top:{top}px">
      <DecoratedAvatar user={message.author_id} version={author.version} {size} decoration={author.decoration} t={scope.artClock(hovered)} />
    </div>
  {:else if hovered && style === 0}
    <div class="abs" style="left:4px;width:52px;top:4px;display:flex;justify-content:center;font-size:{ts(10)}px;color:{rgb(p.muted)}">{look.clock}</div>
  {/if}
  {#snippet body()}
    <div class="col" style="min-width:0">
      {#if replying}<ReplyLine {message} />{/if}
      {#if head && style === 2 && !mine}
        <div style="{nameStyle(author.font, FONT)}font-weight:600;color:{rgb(author.color)}">{author.name}</div>
      {/if}
      {#if head && style === 0}
        <div style="display:flex;align-items:center;gap:8px">
          <div class="name pointer" role="presentation" onclick={(e) => { e.stopPropagation(); profile.openCard(message.author_id, e.clientX, e.clientY); }} style="{nameStyle(author.font, FONT + 2)}font-weight:600;color:{rgb(author.color)}">{author.name}</div>
          <div class="grow"></div>
          <div class="noshrink" use:tip={look.full} style="font-size:{ts(11)}px;color:{rgb(p.muted)}">{look.stamp}</div>
        </div>
      {/if}
      {#if message.content}
        <div style="font-size:{ts(look.jumbo ? 40 : FONT + 2)}px;line-height:{ts(look.jumbo ? 50 : 22)}px;color:{rgb(p.text)};{nudgeCss(bodyFont, ts(look.jumbo ? 40 : FONT + 2), ts(look.jumbo ? 50 : 22))}">
          <MessageText {look} id={message.id} />
          {#if message.edited_at != null}
            <div style="font-size:{ts(10.5)}px;color:{rgb(p.muted)}">(editado)</div>
          {/if}
        </div>
      {/if}
      {#if message.image}<ChatPicture {message} image={message.image} {room} />{/if}
      {#if message.gif}<GifView gif={message.gif} />{/if}
      {#if look.links.length > 0}<Embeds {message} {room} isRecent={recent} />{/if}
      {#if style !== 2}<Reactions {message} />{/if}
    </div>
  {/snippet}
  {#if style === 1}
    <div class="noshrink" style="width:38px;padding-top:4px;font-size:{ts(10.5)}px;color:{rgb(p.muted)}">{look.clock}</div>
    <div class="name truncate noshrink pointer" role="presentation" onclick={(e) => { e.stopPropagation(); profile.openCard(message.author_id, e.clientX, e.clientY); }} style="max-width:180px">
      <div style="{nameStyle(author.font, FONT + 1)}line-height:{ts(22)}px;{nudgeCss(nameFamily(author.font) ?? bodyFont, nameSize(author.font, FONT + 1), ts(22))}font-weight:600;color:{rgb(author.color)}">{author.name}</div>
    </div>
    <div class="grow">{@render body()}</div>
  {:else if style === 2}
    <div
      class="bubble"
      style="border-radius:{rad(16)}px;{mine ? `border-top-right-radius:${head ? 4 : 14}px` : `border-top-left-radius:${head ? 4 : 14}px`};background:{mine ? withAlpha(p.accent, 0.24) : rgba(p.glass_elevated)};border:1px solid {mine ? withAlpha(p.accent, 0.4) : rgba(p.glass_border)}"
    >
      {@render body()}
      <div style="display:flex;justify-content:flex-end;font-size:{ts(10)}px;color:{rgb(p.muted)}">{look.clock}</div>
    </div>
    <Reactions {message} />
  {:else}
    {@render body()}
  {/if}
  {#if hovered}<MessageActions {message} />{/if}
</div>

<style>
  .row {
    position: relative;
    flex-shrink: 0;
  }
  .msg-row {
    content-visibility: auto;
    contain-intrinsic-size: auto 64px;
  }
  .msg-row:hover {
    background: var(--row-hover) !important;
  }
  .msg-row.hot {
    content-visibility: visible;
  }
  .row.fresh {
    animation: message-in var(--message-ms, 180ms) cubic-bezier(0.22, 1, 0.36, 1) backwards;
  }
  @keyframes message-in {
    from {
      opacity: 0;
      transform: translate3d(0, 8px, 0) scale(0.99);
    }
  }
  .row.style-1 {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .row.style-2 {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }
  .row.style-2.mine {
    align-items: flex-end;
  }
  .bubble {
    max-width: 560px;
    min-width: 0;
    padding: 7px 12px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .name:hover {
    text-decoration: underline;
  }
</style>
