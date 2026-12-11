<!-- The menu of a right click on a message (`message_text::message_menu_view`): reply, the
     link under the click, copy, edit and delete (the second click confirms). Mount it in
     the overlay layer (Rust priority 1100). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { easeOutCubic } from '../anim.svelte';
  import { extras, MENU_W } from '../chatExtras.svelte';
  import { memory } from '../chatMemory.svelte';
  import { inbox } from '../inbox.svelte';
  import { openUrl } from '../open';
  import { FONT, hover, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import { toast } from '../toasts.svelte';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import LineIcon from './LineIcon.svelte';

  const p = $derived(app.palette);
  const menu = $derived(extras.menu);
  const anim = $derived(easeOutCubic(app.chat.menu_anim));

  const close = () => extras.closeMessageMenu();
  const minutes = (n: number) => () => Date.now() + n * 60_000;
  const tomorrow = () => {
    const at = new Date();
    at.setDate(at.getDate() + 1);
    at.setHours(9, 0, 0, 0);
    return at.getTime();
  };
  const reminderChoices: [string, () => number][] = [['20 min', minutes(20)], ['1 h', minutes(60)], ['3 h', minutes(180)], ['Amanhã', tomorrow]];
  const quick = $derived([...new Set([...app.settings.recent_emojis, '👍', '❤️', '😂', '😮', '🔥'])].slice(0, 5));
  const copy = (text: string) => void navigator.clipboard.writeText(text).catch(() => {});
</script>

{#snippet item(glyph: string, text: string, color: number, click: () => void, extra = '')}
  <div
    class="item"
    role="presentation"
    onclick={click}
    style="font-size:{ts(FONT)}px;color:{rgb(color)};border-radius:{rad(8)}px;--hover:{color === p.danger ? withAlpha(p.danger, 0.12) : hover(p)};{extra}"
  >
    <LineIcon name={glyph} size={16} color={rgb(color)} />
    {text}
  </div>
{/snippet}

{#if menu}
  <div
    class="backdrop"
    role="presentation"
    onmousedown={(e) => {
      if (e.button === 0 || e.button === 2) close();
    }}
    oncontextmenu={(e) => e.preventDefault()}
  >
    <div
      class="list"
      role="presentation"
      onmousedown={(e) => e.stopPropagation()}
      style="left:{menu.x}px;top:{menu.y}px;transform:translate3d(0, {(1 - anim) * -6}px, 0) scale({0.96 + 0.04 * anim});transform-origin:top left;opacity:{app.chat.menu_anim};width:{MENU_W}px;border-radius:{rad(12)}px;background:{withAlpha(p.panel, 0.985)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)};will-change:transform,opacity"
    >
      <div class="emojis">
        {#each quick as glyph (glyph)}
          <div
            class="emoji"
            role="presentation"
            onclick={() => {
              const id = menu.message;
              close();
              extras.toggleReaction(id, glyph);
            }}
            style="border-radius:{rad(8)}px;font-size:{ts(18)}px;--hover:{hover(p)}"
          >{glyph}</div>
        {/each}
      </div>
      {#if menu.can_reply}
        {@const id = menu.message}
        {@render item(line.REPLY, 'Responder', p.text, () => {
          extras.startReply(id);
          close();
        })}
      {/if}
      {#if menu.link}
        {@const link = menu.link}
        {@render item(line.OPEN, 'Abrir link', p.text, () => {
          openUrl(link);
          close();
        })}
        {@render item(line.LINK, 'Copiar link', p.text, () => {
          copy(link);
          close();
          toast('success', 'Link copiado.');
        })}
      {/if}
      {#if menu.text}
        {@const text = menu.text}
        {@render item(line.COPY, menu.selected ? 'Copiar seleção' : 'Copiar texto', p.text, () => {
          copy(text);
          close();
        })}
      {/if}
      {#if menu}
        {@const room = menu.room}
        {@const id = menu.message}
        {@render item(line.bookmark, inbox.isSaved(id) ? 'Remover das salvas' : 'Salvar mensagem', p.text, () => {
          inbox.toggleSaved(room, id);
          close();
        })}
        <div class="remind" style="font-size:{ts(FONT - 1)}px;color:{rgb(p.muted)}">
          <LineIcon name={line.CLOCK} size={16} color={rgb(p.muted)} />
          {#each reminderChoices as [label, at] (label)}
            <div
              class="chip"
              role="presentation"
              use:tip={`Lembrar de mim: ${label}`}
              onclick={() => {
                inbox.remind(room, id, at());
                close();
              }}
              style="border-radius:{rad(6)}px;color:{rgb(p.text)};--hover:{hover(p)}"
            >{label}</div>
          {/each}
        </div>
        {@render item(line.markUnread, 'Marcar como não lida', p.text, () => {
          memory.markUnread(room, id);
          close();
        })}
      {/if}
      {#if menu.can_edit || menu.can_delete}
        <div style="margin:4px 0;height:1px;background:{rgba(p.glass_border)}"></div>
      {/if}
      {#if menu.can_edit}
        {@const id = menu.message}
        {@render item(line.PENCIL, 'Editar mensagem', p.text, () => {
          extras.startEdit(id);
          close();
        })}
      {/if}
      {#if menu.can_delete}
        {@const armed = menu.delete_armed}
        {@const room = menu.room}
        {@const id = menu.message}
        {@render item(
          line.TRASH,
          armed ? 'Confirmar exclusão' : 'Excluir mensagem',
          p.danger,
          () => {
            // First click arms, second deletes.
            if (extras.menu && !extras.menu.delete_armed) extras.menu.delete_armed = true;
            else {
              extras.deleteMessage(room, id);
              close();
            }
          },
          armed ? `--rest:${withAlpha(p.danger, 0.15)};font-weight:600` : '',
        )}
      {/if}
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: absolute;
    inset: 0;
    z-index: 1100;
  }
  .list {
    position: absolute;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .item {
    height: 34px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    background: var(--rest, transparent);
    transition: background-color 0.12s var(--ease);
  }
  .item:hover {
    background: var(--hover);
  }
  .remind {
    height: 34px;
    padding: 0 4px 0 8px;
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .chip {
    height: 26px;
    padding: 0 6px;
    display: flex;
    align-items: center;
    cursor: pointer;
    white-space: nowrap;
    transition: background-color 0.12s var(--ease);
  }
  .chip:hover {
    background: var(--hover);
  }
  .emojis {
    display: flex;
    justify-content: space-between;
    padding-bottom: 4px;
  }
  .emoji {
    width: 36px;
    height: 36px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: transform 0.14s var(--ease), background-color 0.12s var(--ease);
  }
  .emoji:hover {
    background: var(--hover);
    transform: scale(1.18);
  }
</style>
