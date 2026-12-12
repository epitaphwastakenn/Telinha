<!-- Picture-in-picture (`pip::PipView`): a small always-on-top window with the stream you are
     watching, so it stays visible while you use other apps. The same button that opens it
     brings the stream back into the app. This is only what the window draws: `PipWindow`
     feeds it, and the main window opens and closes it (`stage.togglePip`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { rgb } from '../../theme';
  import { line } from '../../icons';
  import { tip } from '../../tooltip.svelte';
  import { stage, type Frame, type StageGif, type StageLaser, type StagePing, type StageReaction, type StageStroke } from '../../stage.svelte';
  import { buildCssFilter, normalizeFilter, svgFilterId } from '../../videoFilters';
  import FloatingReactions from './FloatingReactions.svelte';
  import FrameView from './FrameView.svelte';
  import ScreenGifs from './ScreenGifs.svelte';
  import StreamAnnotations from './StreamAnnotations.svelte';
  import VideoFilterDefs from './VideoFilterDefs.svelte';
  import LineIcon from '../LineIcon.svelte';

  let {
    user = '',
    frame,
    name,
    muted,
    pings = [],
    lasers = [],
    drawings = [],
    reactions = [],
    gifs = [],
    onmute,
    onback,
    onclose,
    onFirstFrame,
  }: {
    user?: string;
    frame: Frame | null;
    name: string;
    muted: boolean;
    pings?: StagePing[];
    lasers?: StageLaser[];
    drawings?: StageStroke[];
    reactions?: StageReaction[];
    gifs?: StageGif[];
    onmute: () => void;
    onback: () => void;
    onclose: () => void;
    onFirstFrame?: () => void;
  } = $props();

  const p = $derived(app.palette);
  const filterCfg = $derived(normalizeFilter(app.settings.stream_filters?.[user]));
  const videoCssFilter = $derived(buildCssFilter(filterCfg, svgFilterId('pip', user)));
  /** The mouse is over the window, so the controls are showing. */
  let hover = $state(false);
</script>

{#snippet control(glyph: string, color: number, tipText: string, click: () => void)}
  <div
    class="control"
    role="button"
    tabindex="-1"
    use:tip={tipText}
    onkeydown={() => {}}
    onclick={(e) => {
      e.stopPropagation();
      click();
    }}
  >
    <LineIcon name={glyph} size={16} color={rgb(color)} />
  </div>
{/snippet}

<div
  class="pip"
  role="presentation"
  onmouseenter={() => (hover = true)}
  onmouseleave={() => (hover = false)}
  onclick={(e) => {
    if (e.detail >= 2) onback();
  }}
>
  {#if frame}
    <VideoFilterDefs scope="pip" streamId={user} config={filterCfg} />
    <FrameView
      source={frame}
      streamId={user}
      onMeta={(w, h) => stage.video.setFrameDims(user, w, h)}
      {onFirstFrame}
      style={videoCssFilter ? `filter:${videoCssFilter};` : ''}
    />
    <ScreenGifs streamId={user} {frame} overrideGifs={gifs} />
    <StreamAnnotations streamId={user} {frame} overridePings={pings} overrideLasers={lasers} overrideDrawings={drawings} interactive={false} />
    <FloatingReactions streamId={user} overrideReactions={reactions} compact />
  {:else}
    <div class="loading">Carregando a transmissão…</div>
  {/if}
  <!-- Top strip: drag the window around by it. -->
  <div
    class="strip"
    data-tauri-drag-region
    role="presentation"
    onmousedown={(e) => {
      // A double click here is Windows' own (maximize) unless handled.
      if (e.detail >= 2) {
        e.stopPropagation();
        onback();
      }
    }}
    style="opacity:{hover ? 1 : 0}"
  >
    <div class="dot" style="background:{rgb(p.danger)}"></div>
    <div class="truncate name">{name}</div>
  </div>
  {#if hover}
    <div class="controls">
      {@render control(muted ? line.VOLUME_OFF : line.VOLUME, muted ? p.danger : 0xffffff, muted ? 'Ativar som' : 'Silenciar', onmute)}
      {@render control(line.PIP, 0xffffff, 'Voltar para o app', onback)}
      {@render control(line.X, 0xffffff, 'Fechar (o som continua)', onclose)}
    </div>
  {/if}
</div>

<style>
  .pip {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: #000000;
    color: #ffffff;
  }
  .loading {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    color: #c8ccd4;
  }
  .strip {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 34px;
    padding: 0 10px;
    display: flex;
    align-items: center;
    gap: 7px;
    background: linear-gradient(180deg, rgb(0 0 0 / 0.7) 0%, rgb(0 0 0 / 0) 100%);
  }
  .strip > * {
    pointer-events: none;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 9999px;
    flex-shrink: 0;
  }
  .name {
    min-width: 0;
    font-size: 12px;
    font-weight: 600;
  }
  .controls {
    position: absolute;
    bottom: 10px;
    right: 10px;
    display: flex;
    gap: 6px;
  }
  .control {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    background: rgb(0 0 0 / 0.55);
    border: 1px solid rgb(255 255 255 / 0.14);
  }
  .control:hover {
    background: rgb(0 0 0 / 0.8);
  }
</style>
