<script lang="ts">
  import { app } from '../../state.svelte';
  import { hover, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { elevationCss } from '../../style';
  import { line } from '../../icons';
  import { tip } from '../../tooltip.svelte';
  import { extras } from '../../chatExtras.svelte';
  import type { ChatMessage } from '../../types';
  import LineIcon from '../LineIcon.svelte';
  import { chatScope } from './scope.svelte';

  let { message }: { message: ChatMessage } = $props();
  const scope = chatScope();
  const p = $derived(scope.palette);
  const mine = $derived(scope.me === message.author_id);
  const canDelete = $derived(mine || scope.canModerate);
  const armed = $derived(app.chat.deleteArmed === message.id);
</script>

<div
  class="actions"
  style="border-radius:{rad(8)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(0.5)}"
>
  {#each scope.quickReactions as glyph (glyph)}
    <div class="act quick" role="presentation" onclick={(e) => { e.stopPropagation(); extras.toggleReaction(message.id, glyph); }} use:tip={`Reagir com ${glyph}`} style="border-radius:{rad(6)}px;font-size:{ts(16)}px;--rest:{rgb(p.muted)};--hover:{hover(p)};--color:{rgb(p.text)}">{glyph}</div>
  {/each}
  <div class="act" role="presentation" onclick={(e) => { e.stopPropagation(); extras.openChatPicker({ kind: 'reaction', id: message.id }, e.clientX, e.clientY); }} use:tip={'Adicionar reação'} style="border-radius:{rad(6)}px;--rest:{rgb(p.muted)};--hover:{hover(p)};--color:{rgb(p.text)}">
    <LineIcon name={line.SMILE_PLUS} size={17} />
  </div>
  {#if scope.writable}
    <div class="act" use:tip={'Responder'} role="presentation" onclick={(e) => { e.stopPropagation(); extras.startReply(message.id); }} style="border-radius:{rad(6)}px;--rest:{rgb(p.muted)};--hover:{hover(p)};--color:{rgb(p.text)}">
      <LineIcon name={line.REPLY} size={17} />
    </div>
  {/if}
  {#if mine && message.content}
    <div class="act" role="presentation" onclick={(e) => { e.stopPropagation(); extras.startEdit(message.id); }} use:tip={'Editar'} style="border-radius:{rad(6)}px;--rest:{rgb(p.muted)};--hover:{hover(p)};--color:{rgb(p.text)}">
      <LineIcon name={line.PENCIL} size={17} />
    </div>
  {/if}
  {#if canDelete}
    <div
      class="act"
      use:tip={armed ? 'Clique de novo para apagar' : 'Apagar'}
      role="presentation"
      onclick={(e) => {
        e.stopPropagation();
        if (armed) extras.deleteMessage(scope.room, message.id);
        else app.chat.deleteArmed = message.id;
      }}
      style="border-radius:{rad(6)}px;--rest:{rgb(p.muted)};--hover:{hover(p)};--color:{rgb(p.danger)};background:{armed ? withAlpha(p.danger, 0.2) : ''}"
    >
      <LineIcon name={line.TRASH} size={17} />
    </div>
  {/if}
</div>

<style>
  .actions {
    position: absolute;
    top: -16px;
    right: 16px;
    padding: 2px;
    display: flex;
    gap: 2px;
  }
  .act {
    width: 30px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .act {
    color: var(--rest);
  }
  :global(.mobile) .act {
    width: 38px;
    height: 38px;
  }
  .act.quick {
    transition: transform 0.12s;
  }
  .act.quick:hover {
    transform: scale(1.22);
  }
  .act:hover {
    background: var(--hover);
    color: var(--color);
  }
</style>
