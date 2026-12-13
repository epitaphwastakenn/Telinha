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
  const menu = $derived(stage.controls.moreMenu);
  const id = $derived(menu?.stream ?? '');
  const me = $derived(app.account.me());
  const isMe = $derived(!!id && me === id);
  const frame = $derived(!!stage.video.frames[id]);
  const watching = $derived(app.rooms.watching.has(id));
  const dm = $derived(!!app.rooms.selected && isDm(app.rooms.selected));
  const filterLabel = $derived(id ? filterBadgeLabel(stage.filters.of(id)) : null);
  const drawCount = $derived(id ? stage.draw.count(id) : 0);
  const myDrawCount = $derived(id ? stage.draw.ownCount(id) : 0);
  const lowLayer = $derived(!isMe && watching && id ? stage.watch.lowLayer(id) : null);
  const onLow = $derived(!!stage.watch.low[id]);
  const access = $derived(stage.draw.access());
  const allowed = $derived(stage.draw.allowedList());
  const people = $derived.by(() => {
    const room = app.rooms.sharingGroup ?? app.rooms.selected?.id;
    const group = room && app.rooms.selected?.id === room ? app.rooms.selected : room ? app.rooms.groupCache[room] : null;
    const online = new Set(room ? (app.rooms.online[room] ?? []) : []);
    return (group?.members ?? [])
      .filter((m) => m.id !== me)
      .map((m) => ({ id: m.id, name: m.display_name, online: online.has(m.id) }))
      .sort((a, b) => Number(b.online) - Number(a.online) || a.name.localeCompare(b.name));
  });

  let height = $state(0);
  const left = $derived(Math.min(Math.max((menu?.x ?? 0) - width, 12), Math.max(app.layout.viewportW - width - 12, 12)));
  const top = $derived(Math.max(Math.min(menu?.up ? menu.y - height - 8 : (menu?.y ?? 0) + 8, app.layout.viewportH - height - 12), 12));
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
    {#if keys && !app.layout.mobile}
      <span class="key" style="border-radius:{rad(5)}px;font-size:{ts(10)}px;color:{rgb(p.muted)};border:1px solid {rgba(p.glass_border)}">{keys}</span>
    {/if}
    {#if on != null}<Switch {on} />{/if}
  </button>
{/snippet}

{#if menu}
  <div
    class="backdrop"
    role="presentation"
    onmousedown={() => stage.controls.closeMoreMenu()}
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
      {@render row(line.LIVE, 'Apontador laser', 'L', stage.laser.mode === id, false, () => {
        stage.laser.toggleMode(id);
        stage.controls.closeMoreMenu();
      })}
    {/if}
    {#if frame}
      {@render row(line.image, 'Mandar GIF na tela', 'G', null, false, () => stage.gifs.openPicker(id))}
      {@render row(line.SUN_DIM, filterLabel ? `Imagem · ${filterLabel}` : 'Imagem e Anti-HDR', 'H', null, false, () => stage.filters.toggleMenu(id, menu.x - 140, menu.y))}
      {#if !app.window.fullscreen && !app.layout.mobile}
        {@render row(line.CINEMA, 'Modo Cinema', 'T', stage.controls.cinemaMode, false, () => stage.controls.toggleCinemaMode())}
      {/if}
      {@render row(line.camera, 'Capturar print', 'S', null, false, () => {
        void stage.video.printStream(id);
        stage.controls.closeMoreMenu();
      })}
      {@render row(line.stats, 'Estatísticas', 'I', app.settings.stream_stats, false, () => stage.video.toggleStats())}
    {/if}
    {#if dm && !app.window.fullscreen}
      {@render row(app.chat.dmHidden ? line.MESSAGE : line.MESSAGE_OFF, app.chat.dmHidden ? 'Mostrar o chat' : 'Esconder o chat', null, null, false, () => {
        stage.dm.toggleChat();
        stage.controls.closeMoreMenu();
      })}
    {/if}
    {#if !isMe && myDrawCount > 0}
      {@render row(line.ERASER, `Apagar meus desenhos (${myDrawCount})`, 'C', null, true, () => {
        stage.draw.clearOwn(id);
        stage.controls.closeMoreMenu();
      })}
    {/if}

    {#if lowLayer}
      <div class="sep" style="background:{rgba(p.glass_border)}"></div>
      <div class="section">
        <div style="display:flex;align-items:center;gap:7px">
          <LineIcon name={line.stats} size={13} color={rgb(p.muted)} />
          <div style="font-size:{ts(11)}px;font-weight:600;color:{rgb(p.muted)}">Qualidade</div>
        </div>
        <Segmented items={['Automática', 'Original', 'Econômica']} selected={app.settings.stream_quality ?? 0} onpick={(i) => stage.watch.setQuality(i)} />
        <div style="font-size:{ts(10.5)}px;line-height:1.35;color:{rgb(p.muted)}">
          {onLow ? `Assistindo em ${lowLayer.height}p, que pede menos da conexão.` : 'Assistindo na qualidade original.'}
          {(app.settings.stream_quality ?? 0) === 0 ? 'A automática baixa sozinha quando a conexão falha e volta quando ela melhora.' : ''}
        </div>
      </div>
    {/if}

    {#if isMe}
      <div class="sep" style="background:{rgba(p.glass_border)}"></div>
      <div class="section">
        <div style="display:flex;align-items:center;gap:7px">
          <LineIcon name={line.PENCIL} size={13} color={rgb(p.muted)} />
          <div style="font-size:{ts(11)}px;font-weight:600;color:{rgb(p.muted)}">Quem pode desenhar e mandar GIFs</div>
        </div>
        <Segmented items={drawAccessLabels} selected={access} onpick={(i) => stage.draw.setAccess(i)} />
        {#if access === 1}
          <div class="people">
            {#each people as person (person.id)}
              {@const on = allowed.includes(person.id)}
              <button
                type="button"
                class="person"
                onclick={() => stage.draw.toggleAllowed(person.id)}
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
          {@render row(line.ERASER, `Limpar todos os desenhos (${drawCount})`, 'C', null, true, () => stage.draw.clearAll(id, true))}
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
    font-weight: 600;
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
