<script lang="ts">
  import { app } from '../../state.svelte';
  import { FONT_SM, rgb, ts } from '../../theme';
  import { nameStyle } from '../../fonts';
  import { nudge } from '../../gpuiFonts';
  import { line } from '../../icons';
  import type { ChatMessage } from '../../types';
  import DecoratedAvatar from '../DecoratedAvatar.svelte';
  import LineIcon from '../LineIcon.svelte';
  import { chatScope } from './scope.svelte';

  let { message }: { message: ChatMessage } = $props();
  const scope = chatScope();
  const p = $derived(scope.palette);
  const bodyFont = $derived(scope.bodyFont);
  const live = $derived(message.reply_to ? scope.byId.get(message.reply_to) : undefined);
</script>

{#if !live && !message.reply}
  <div style:--nudge="{nudge(bodyFont, ts(FONT_SM), ts(20))}px" class="reply-line" style="font-size:{ts(FONT_SM)}px;line-height:{ts(20)}px;color:{rgb(p.muted)}">
    <LineIcon name={line.MESSAGE_OFF} size={13} color={rgb(p.muted)} />
    <div class="gone" style="font-style:italic">A mensagem original foi apagada</div>
  </div>
{:else}
  {@const author = live ? live.author_id : message.reply!.author_id}
  {@const profile = live ? live.author : message.reply!.author}
  {@const text = scope.previewText(live ? live.content : message.reply!.content).replaceAll('\n', ' ')}
  {@const gif = live ? !!live.gif : message.reply!.gif}
  {@const picture = live ? !!live.image : message.reply!.image}
  {@const look = scope.personLook(author, profile)}
  <div
    style:--nudge="{nudge(bodyFont, ts(FONT_SM), ts(20))}px"
    class="reply-line pointer"
    role="presentation"
    onclick={(e) => {
      e.stopPropagation();
      if (message.reply_to) app.chat.jumpToMessage(message.reply_to);
    }}
    style="font-size:{ts(FONT_SM)}px;line-height:{ts(20)}px;color:{rgb(p.muted)};--text:{rgb(p.text)}"
  >
    <DecoratedAvatar user={author} version={look.version} size={16} decoration={null} t={-1} />
    <div class="noshrink" style="{nameStyle(look.font, FONT_SM)}font-weight:600;color:{rgb(look.color)};opacity:0.9">
      {message.reply_ping ? '@' : ''}{look.name}
    </div>
    {#if text.trim()}
      <div class="preview truncate">{text}</div>
    {:else}
      <div class="preview truncate" style="font-style:italic">
        {picture ? 'Clique para ver a imagem' : gif ? 'Clique para ver o GIF' : 'Clique para ver a mensagem'}
      </div>
    {/if}
  </div>
{/if}

<style>
  .reply-line {
    height: 20px;
    margin-bottom: 2px;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .reply-line > .preview,
  .reply-line > .gone {
    position: relative;
    top: var(--nudge, 0px);
  }
  .reply-line:hover .preview {
    color: var(--text);
  }
</style>
