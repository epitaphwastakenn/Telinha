<script lang="ts">
  import { app } from '../state.svelte';
  import { popTransition } from '../anim.svelte';
  import { roomMenus, roomMenuW, timeLeft } from '../roomMenu.svelte';
  import { FONT, hover, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import { line } from '../icons';
  import { toast } from '../toasts.svelte';
  import LineIcon from './LineIcon.svelte';

  const p = $derived(app.palette);
  const menu = $derived(roomMenus.menu);
  const spans: [string, number | null][] = [['1 hora', 60], ['8 horas', 480], ['24 horas', 1440], ['Até eu reativar', null]];
  const dndSpans: [string, number | null][] = [['1 hora', 60], ['8 horas', 480], ['Até eu desligar', null]];

  function hasUnread(room: string, group: boolean): boolean {
    if (group) return Object.keys(app.chat.unread).some((key) => key === room || key.startsWith(`${room}/`));
    return !!app.chat.unread[room];
  }

  function muteUntil(room: string): number | undefined {
    const own = app.settings.muted_rooms[room];
    if (own != null) return own;
    return app.settings.muted_rooms[room.split('/')[0]];
  }

  const close = () => roomMenus.close();
</script>

{#snippet item(icon: string, text: string, click: () => void, color = p.text)}
  <div class="item" role="presentation" onclick={click} style="font-size:{ts(FONT)}px;color:{rgb(color)};border-radius:{rad(8)}px;--hover:{hover(p)}">
    <LineIcon name={icon} size={16} color={rgb(color)} />
    {text}
  </div>
{/snippet}

{#snippet heading(text: string)}
  <div class="truncate" style="padding:4px 8px 6px;font-size:{ts(11)}px;font-weight:600;color:{rgb(p.muted)}">{text}</div>
{/snippet}

{#if menu}
  <div class="backdrop" role="presentation" onpointerdown={close} oncontextmenu={(e) => { e.preventDefault(); close(); }}>
    <div
      class="list"
      transition:popTransition={{ y: -6, scale: 0.96, duration: 145 }}
      role="presentation"
      onpointerdown={(e) => e.stopPropagation()}
      style="left:{menu.x}px;top:{menu.y}px;width:{roomMenuW}px;border-radius:{rad(12)}px;background:{withAlpha(p.panel, 0.985)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)};transform-origin:top left"
    >
      {#if menu.kind === 'dnd'}
        {@render heading('Não perturbe')}
        {#if app.account.dndOn()}
          <div style="padding:0 8px 6px;font-size:{ts(FONT - 1)}px;color:{rgb(p.text)}">Ligado {timeLeft(app.settings.dnd_until ?? 0).replace('reativar', 'desligar')}.</div>
          {@render item(line.bell, 'Desligar agora', () => {
            app.account.setDnd(false);
            close();
          })}
        {:else}
          {#each dndSpans as [label, minutes] (label)}
            {@render item(line.moon, label, () => {
              app.account.setDnd(minutes);
              close();
              toast('info', 'Não perturbe ligado: sem sons nem avisos.');
            })}
          {/each}
          <div style="padding:6px 8px 2px;font-size:{ts(11)}px;color:{rgb(p.muted)}">Sem sons, avisos do Windows nem pisca-pisca. Os contadores continuam. Só neste aparelho.</div>
        {/if}
      {:else}
        {@const room = menu.room}
        {@const muted = app.account.isMuted(room)}
        {@render heading(menu.label)}
        {#if hasUnread(room, menu.group)}
          {@render item(line.CHECK, 'Marcar como lido', () => {
            if (menu.kind === 'room' && menu.group) app.chat.markGroupRead(room);
            else app.chat.markReadNow(room);
            close();
          })}
        {/if}
        {#if muted}
          <div style="padding:0 8px 6px;font-size:{ts(FONT - 1)}px;color:{rgb(p.text)}">Silenciado {timeLeft(muteUntil(room) ?? 0)}.</div>
          {@render item(line.bell, 'Reativar avisos', () => {
            app.account.unmuteRoom(room);
            close();
          })}
        {:else}
          {#each spans as [label, minutes] (label)}
            {@render item(line.bellOff, minutes == null ? label : `Silenciar por ${label}`, () => {
              app.account.muteRoom(room, minutes);
              close();
            })}
          {/each}
          <div style="padding:6px 8px 2px;font-size:{ts(11)}px;color:{rgb(p.muted)}">Menções e respostas a você continuam avisando.</div>
        {/if}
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
    gap: 2px;
  }
  .item {
    height: 34px;
    flex-shrink: 0;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    transition: background-color 0.12s var(--ease);
  }
  .item:hover {
    background: var(--hover);
  }
</style>
