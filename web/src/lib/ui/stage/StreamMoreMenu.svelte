<script lang="ts">
  import { app, isDm } from '../../state.svelte';
  import { popTransition } from '../../anim.svelte';
  import { avatarVersion, drawAccessLabels, stage } from '../../stage.svelte';
  import { elevationCss } from '../../style';
  import { FONT_SM, hover, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { line } from '../../icons';
  import { filterBadgeLabel } from '../../videoFilters';
  import Avatar from '../Avatar.svelte';
  import LineIcon from '../LineIcon.svelte';
  import Segmented from '../Segmented.svelte';
  import Switch from './Switch.svelte';

  const width = 288;
  const p = $derived(app.palette);
  const menu = $derived(stage.moreMenu);
  const id = $derived(menu?.stream ?? '');
  const me = $derived(app.me());
  const isMe = $derived(!!id && me === id);
  const frame = $derived(!!stage.frames[id]);
  const watching = $derived(app.watching.has(id));
  const pinned = $derived(stage.focused === id);
  const dm = $derived(!!app.selected && isDm(app.selected));
  const filterLabel = $derived(id ? filterBadgeLabel(stage.filterOf(id)) : null);
  const drawCount = $derived(id ? stage.drawingCount(id) : 0);
  const myDrawCount = $derived(id ? stage.ownDrawingCount(id) : 0);
  const access = $derived(stage.drawAccess());
  const allowed = $derived(stage.drawAllowedList());
  const people = $derived.by(() => {
    const room = app.sharing_group ?? app.selected?.id;
    const group = room && app.selected?.id === room ? app.selected : room ? app.group_cache[room] : null;
    const online = new Set(room ? (app.room_online[room] ?? []) : []);
    return (group?.members ?? [])
      .filter((m) => m.id !== me)
      .map((m) => ({ id: m.id, name: m.display_name, online: online.has(m.id) }))
      .sort((a, b) => Number(b.online) - Number(a.online) || a.name.localeCompare(b.name));
  });

  let height = $state(0);
  const left = $derived(Math.min(Math.max((menu?.x ?? 0) - width, 12), Math.max(app.viewport_w - width - 12, 12)));
  const top = $derived(Math.max(Math.min(menu?.up ? menu.y - height - 8 : (menu?.y ?? 0) + 8, app.viewport_h - height - 12), 12));
</script>

{#snippet row(icon: string, label: string, keys: string | null, on: boolean | null, danger: boolean, onpick: () => void)}
  <button
    type="button"
    class="row"
    onclick={onpick}
    style="border-radius:{rad(9)}px;font-size:{ts(FONT_SM)}px;color:{rgb(danger ? p.danger : p.text)};--hover:{hover(p)}"
  >
    <LineIcon name={icon} size={15} color={rgb(danger ? p.danger : on ? p.accent : p.muted)} />
    <span class="truncate" style="flex:1 1 0%;text-align:left">{label}</span>
    {#if keys}
      <span class="key" style="border-radius:{rad(5)}px;font-size:{ts(10)}px;color:{rgb(p.muted)};border:1px solid {rgba(p.glass_border)}">{keys}</span>
    {/if}
    {#if on != null}<Switch {on} />{/if}
  </button>
{/snippet}

{#if menu}
  <div
    class="backdrop"
    role="presentation"
    onmousedown={() => stage.closeMoreMenu()}
    oncontextmenu={(e) => e.preventDefault()}
  ></div>
  <div
    class="menu"
    bind:clientHeight={height}
    transition:popTransition={{ y: -6, scale: 0.96, duration: 150 }}
    role="menu"
    tabindex="-1"
    style="left:{left}px;top:{top}px;width:{width}px;border-radius:{rad(14)}px;background:{withAlpha(p.panel, 0.985)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)};color:{rgb(p.text)};transform-origin:{menu.up ? 'bottom' : 'top'} right"
  >
    {#if watching && frame}
      {@render row(line.LIVE, 'Apontador laser', 'L', stage.laser_mode === id, false, () => {
        stage.toggleLaserMode(id);
        stage.closeMoreMenu();
      })}
    {/if}
    {#if frame}
      {@render row(line.image, 'Mandar GIF na tela', 'G', null, false, () => stage.openGifPicker(id))}
      {@render row(line.SUN_DIM, filterLabel ? `Imagem · ${filterLabel}` : 'Imagem e Anti-HDR', 'H', null, false, () => stage.toggleFilterMenu(id, menu.x - 140, menu.y))}
      {#if !app.fullscreen && !app.mobile}
        {@render row(line.CINEMA, 'Modo Cinema', 'T', stage.cinema_mode, false, () => stage.toggleCinemaMode())}
      {/if}
      {@render row(line.camera, 'Capturar print', 'S', null, false, () => {
        void stage.printStream(id);
        stage.closeMoreMenu();
      })}
      {@render row(line.stats, 'Estatísticas', 'I', app.settings.stream_stats, false, () => stage.toggleStats())}
    {/if}
    {#if app.streams.length > 1 || pinned}
      {@render row(pinned ? 'pin-off' : 'pin', pinned ? 'Desafixar do palco' : 'Fixar no palco', null, null, false, () => {
        stage.togglePin(id);
        stage.closeMoreMenu();
      })}
    {/if}
    {#if dm && !app.fullscreen}
      {@render row(app.chat.dm_hidden ? line.MESSAGE : line.MESSAGE_OFF, app.chat.dm_hidden ? 'Mostrar o chat' : 'Esconder o chat', null, null, false, () => {
        stage.toggleDmChat();
        stage.closeMoreMenu();
      })}
    {/if}
    {#if !isMe && myDrawCount > 0}
      {@render row(line.ERASER, `Apagar meus desenhos (${myDrawCount})`, 'C', null, true, () => {
        stage.clearOwnDrawings(id);
        stage.closeMoreMenu();
      })}
    {/if}

    {#if isMe}
      <div class="sep" style="background:{rgba(p.glass_border)}"></div>
      <div class="section">
        <div style="display:flex;align-items:center;gap:7px">
          <LineIcon name={line.PENCIL} size={13} color={rgb(p.muted)} />
          <div style="font-size:{ts(10.5)}px;font-weight:700;letter-spacing:0.04em;color:{rgb(p.muted)}">QUEM PODE DESENHAR E MANDAR GIFS</div>
        </div>
        <Segmented items={drawAccessLabels} selected={access} onpick={(i) => stage.setDrawAccess(i)} />
        {#if access === 1}
          <div class="people">
            {#each people as person (person.id)}
              {@const on = allowed.includes(person.id)}
              <button
                type="button"
                class="person"
                onclick={() => stage.toggleDrawAllowed(person.id)}
                style="border-radius:{rad(8)}px;font-size:{ts(FONT_SM)}px;color:{rgb(p.text)};--hover:{hover(p)}"
              >
                <Avatar user={person.id} version={avatarVersion(person.id)} size={22} />
                <span class="truncate" style="flex:1 1 0%;text-align:left;opacity:{person.online ? 1 : 0.55}">{person.name}</span>
                <span
                  class="check"
                  style="border-radius:{rad(6)}px;background:{on ? rgb(p.accent) : 'transparent'};border:1.5px solid {on ? rgb(p.accent) : rgba(p.glass_border)}"
                >
                  {#if on}<LineIcon name={line.CHECK} size={12} color="#ffffff" />{/if}
                </span>
              </button>
            {:else}
              <div style="padding:6px 4px;font-size:{ts(11)}px;color:{rgb(p.muted)}">Ninguém mais nesta sala ainda.</div>
            {/each}
          </div>
        {/if}
        <div style="font-size:{ts(10.5)}px;line-height:1.35;color:{rgb(p.muted)}">
          {access === 0 ? 'Qualquer pessoa assistindo pode desenhar e mandar GIFs.' : access === 1 ? 'Só quem você marcar pode desenhar e mandar GIFs.' : 'Só você desenha e manda GIFs na sua tela.'}
          Cada desenho some sozinho depois de 20 segundos, e cada GIF toca uma vez, por até 5 segundos, e some.
        </div>
        {#if drawCount > 0}
          {@render row(line.ERASER, `Limpar todos os desenhos (${drawCount})`, 'C', null, true, () => stage.clearAllDrawings(id, true))}
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 1040;
  }
  .menu {
    position: fixed;
    z-index: 1041;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 1px;
    will-change: transform, opacity;
  }
  .row {
    height: 34px;
    padding: 0 9px;
    border: none;
    background: transparent;
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
    transition: background-color 0.12s var(--ease);
  }
  .row:hover {
    background: var(--hover);
  }
  .key {
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
  }
  .sep {
    height: 1px;
    margin: 5px 4px;
  }
  .section {
    padding: 4px 4px 4px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .section .row {
    margin: 0 -4px;
  }
  .people {
    max-height: 176px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .person {
    height: 32px;
    padding: 0 6px;
    border: none;
    background: transparent;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    flex-shrink: 0;
    transition: background-color 0.12s var(--ease);
  }
  .person:hover {
    background: var(--hover);
  }
  .check {
    width: 18px;
    height: 18px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    transition: background-color 0.12s var(--ease), border-color 0.12s var(--ease);
  }
</style>
