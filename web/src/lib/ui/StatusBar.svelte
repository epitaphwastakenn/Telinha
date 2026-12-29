<!-- The bar under the stage (`room::room_content`'s status bar): live stream controls while
     sharing, stream status, and monthly traffic usage. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { hover, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import { audioModeNone, audioModeSelected, rateLabels, resolutionLabels, stage } from '../stage.svelte';
  import Icon from './Icon.svelte';
  import LineIcon from './LineIcon.svelte';
  import LiveBadge from './LiveBadge.svelte';
  import Dropdown from './stage/Dropdown.svelte';

  const p = $derived(app.palette);
  const preparing = $derived(app.account.loading && stage.share.running && !app.rooms.sharing);
  const partner = $derived(app.friends.dmPartner());
  const tight = $derived(app.layout.columns.content < 760);
  const veryTight = $derived(app.layout.columns.content < 580);
  const used = $derived((app.account.usage?.reserved_bytes ?? 0) / 1_000_000_000);
  const mine = $derived(app.rooms.selectedStreams.find((s) => app.account.me() === s.user_id));

  const muted = $derived(stage.share.audioMode === audioModeNone || stage.share.audioMuted);
  const screenPings = $derived(app.settings.show_screen_annotations);
  const drawCount = $derived(stage.draw.sharerCount());
  const drawAccess = $derived(stage.draw.access());
  const drawLocked = $derived(drawAccess !== 0);

  const status = $derived.by(() => {
    if (stage.share.reconnecting) return 'Reconectando a transmissão…';
    if (mine) return `${mine.width}×${mine.height} · ${mine.fps} FPS · ${mine.bitrate_kbps} kbps`;
    if (preparing) return 'Conectando ao servidor de mídia…';
    if (app.rooms.watching.size > 0) return app.rooms.watching.size === 1 ? 'Assistindo 1 transmissão' : `Assistindo ${app.rooms.watching.size} transmissões`;
    if (app.rooms.selectedStreams.length > 0) return 'Escolha uma transmissão para assistir';
    if (partner) return `Conversa privada com ${partner.user.display_name}`;
    return 'Pronto para compartilhar';
  });
</script>

<div
  class="bar"
  style="border-radius:{rad(10)}px;background:{withAlpha(p.base, 0.34)};border:1px solid {rgba(p.glass_border)}"
>
  {#if app.rooms.sharing}
    <LiveBadge label="AO VIVO" hz={0.55} />
    {#if !tight}
      <div class="truncate" style="font-size:{ts(11.5)}px;color:{rgb(p.muted)}">{status}</div>
    {/if}
    <div style="flex:1 1 0%"></div>

    <!-- Live controls: change sound, resolution, FPS, screen pings or monitor without dropping -->
    <div style="display:{app.layout.mobile ? 'none' : 'flex'};align-items:center;gap:6px">
      <div
        class="ctrl-pill pointer"
        role="button"
        tabindex="-1"
        use:tip={muted ? 'Ativar áudio da transmissão' : 'Silenciar áudio da transmissão'}
        onkeydown={() => {}}
        onclick={() => stage.share.toggleLiveAudioMute()}
        style="border-radius:{rad(7)}px;background:{muted ? withAlpha(p.danger, 0.16) : rgba(p.glass_elevated)};border:1px solid {muted ? withAlpha(p.danger, 0.55) : rgba(p.glass_border)};color:{rgb(muted ? p.danger : p.text)};--hover:{hover(p)}"
      >
        <Icon glyph={muted ? icons.MUTE : icons.VOLUME} size={11.5} />
        {#if !veryTight}<span>{muted ? 'Mutado' : 'Som'}</span>{/if}
      </div>

      <Dropdown
        compact
        items={resolutionLabels}
        selected={stage.share.resolution}
        width={68}
        menuWidth={110}
        onpick={(i) => stage.share.setLiveResolution(i)}
      />

      <Dropdown
        compact
        items={rateLabels}
        selected={stage.share.fps}
        width={72}
        menuWidth={110}
        onpick={(i) => stage.share.setLiveFps(i)}
      />

      {#if !veryTight}
        <Dropdown
          compact
          items={['Sem som', 'Todos apps', 'Escolher…', 'Tocando']}
          selected={stage.share.audioMode}
          width={98}
          menuWidth={150}
          onpick={(i) => {
            stage.share.setLiveAudioMode(i);
            if (i === audioModeSelected) stage.share.openLiveModal();
          }}
        />
      {/if}

      <div
        class="ctrl-pill pointer"
        role="button"
        tabindex="-1"
        use:tip={screenPings
          ? 'Desenhos, pings e laser visíveis na sua tela física (clique para ocultar)'
          : 'Desenhos, pings e laser ocultos na sua tela física (clique para mostrar)'}
        onkeydown={() => {}}
        onclick={() => {
          app.settings.show_screen_annotations = !app.settings.show_screen_annotations;
          if (!app.settings.show_screen_annotations) stage.screen.clearAnnotations();
          else stage.draw.syncScreen();
          app.saveSettings();
        }}
        style="border-radius:{rad(7)}px;background:{screenPings ? withAlpha(p.accent, 0.18) : rgba(p.glass_elevated)};border:1px solid {screenPings ? withAlpha(p.accent, 0.65) : rgba(p.glass_border)};color:{rgb(screenPings ? p.accent : p.muted)};--hover:{hover(p)}"
      >
        <Icon glyph={icons.BOLT} size={11} />
        {#if !veryTight}<span>Pings</span>{/if}
      </div>

      <div
        class="ctrl-pill pointer"
        role="button"
        tabindex="-1"
        use:tip={`Quem pode desenhar e mandar GIFs na sua tela:${drawAccess === 0 ? 'todos' : drawAccess === 1 ? 'só quem você escolheu' : 'ninguém'}`}
        onkeydown={() => {}}
        onclick={(e) => {
          const me = app.account.me();
          const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
          if (me) stage.controls.toggleMoreMenu(me, r.right, r.top, true);
        }}
        style="border-radius:{rad(7)}px;padding:{drawLocked && !veryTight ? '0 9px' : '0 8px'};background:{drawLocked ? withAlpha(p.danger, 0.18) : rgba(p.glass_elevated)};border:1px solid {drawLocked ? withAlpha(p.danger, 0.65) : rgba(p.glass_border)};color:{rgb(drawLocked ? p.danger : p.text)};--hover:{hover(p)}"
      >
        <LineIcon name={drawLocked ? line.LOCK : line.PENCIL} size={12} color={rgb(drawLocked ? p.danger : p.text)} />
        {#if drawLocked && !veryTight}<span>{drawAccess === 1 ? 'Escolhidos' : 'Trava'}</span>{/if}
      </div>

      <div
        class="ctrl-pill pointer"
        role="button"
        tabindex="-1"
        use:tip={drawCount > 0
          ? `Limpar todos os ${drawCount} desenhos feitos na sua tela`
          : 'Limpar desenhos da sua tela'}
        onkeydown={() => {}}
        onclick={() => stage.draw.clearOnSharedScreen()}
        style="border-radius:{rad(7)}px;padding:{drawCount > 0 ? '0 9px' : '0 8px'};background:{drawCount > 0 ? withAlpha(p.danger, 0.2) : rgba(p.glass_elevated)};border:1px solid {drawCount > 0 ? withAlpha(p.danger, 0.68) : rgba(p.glass_border)};color:{rgb(drawCount > 0 ? p.danger : p.text)};--hover:{hover(p)}"
      >
        <LineIcon name={line.ERASER} size={12} color={rgb(drawCount > 0 ? p.danger : p.text)} />
        {#if drawCount > 0}
          <span>{veryTight ? drawCount : `Limpar (${drawCount})`}</span>
        {/if}
      </div>

      <div
        class="ctrl-pill pointer"
        role="button"
        tabindex="-1"
        use:tip={'Trocar tela ou escolher apps de áudio ao vivo'}
        onkeydown={() => {}}
        onclick={() => stage.share.openLiveModal()}
        style="padding:0 8px;border-radius:{rad(7)}px;background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)};color:{rgb(p.text)};--hover:{hover(p)}"
      >
        <Icon glyph={icons.SETTINGS} size={11.5} />
      </div>
    </div>
  {:else}
    <div style="width:7px;height:7px;border-radius:9999px;background:{rgb(app.rooms.watching.size === 0 ? p.muted : p.blue)}"></div>
    <div style="font-size:{ts(11.5)}px;color:{rgb(p.text)}">{status}</div>
    <div style="flex:1 1 0%"></div>
    {#if partner}
      <div style="display:flex;align-items:center;gap:4px;font-size:{ts(11)}px;color:{rgb(p.accent)}">
        <LineIcon name={line.LOCK} size={11} color={rgb(p.accent)} />
        Só vocês dois
      </div>
    {/if}
    {#if !tight}
      <div style="display:flex;align-items:center;gap:8px;font-size:{ts(11)}px;color:{rgb(p.muted)}">
        <Icon glyph={icons.CLOUD} size={11} />
        Tráfego do app: {used.toFixed(1)} / 1000 GB
      </div>
    {/if}
  {/if}
</div>

<style>
  .bar {
    position: relative;
    height: 36px;
    flex-shrink: 0;
    padding: 0 10px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ctrl-pill {
    height: 26px;
    padding: 0 9px;
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 11.5px;
    font-weight: 600;
    flex-shrink: 0;
    transition:
      background-color var(--hover-time) var(--ease),
      border-color var(--hover-time) var(--ease),
      color var(--hover-time) var(--ease),
      transform 0.12s var(--ease);
  }
  .ctrl-pill:hover {
    background: var(--hover) !important;
  }
  .ctrl-pill:active {
    transform: scale(0.97);
  }
</style>
