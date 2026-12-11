<!-- A stream on the stage (`stage::stream_tile`): its video, or who is live; the audience
     count, and the controls that come with the mouse. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { app, isDm } from '../../state.svelte';
  import { clock, easeOutQuint, popTransition, useClockWhen } from '../../anim.svelte';
  import { FONT_SM, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import * as icons from '../../icons';
  import { line } from '../../icons';
  import { avatarVersion, DRAW_SWATCHES, DRAW_WIDTHS, keysShown, QUICK_REACTIONS, stage, themeOf } from '../../stage.svelte';
  import { themePalette } from '../../profile.svelte';
  import { findTheme } from '../../art/profileThemes';
  import { gradient } from '../../style';
  import type { StreamInfo } from '../../types';
  import { tip } from '../../tooltip.svelte';
  import { buildCssFilter, filterBadgeLabel, svgFilterId } from '../../videoFilters';
  import AmbienceCanvas from '../AmbienceCanvas.svelte';
  import Avatar from '../Avatar.svelte';
  import Badge from '../Badge.svelte';
  import Icon from '../Icon.svelte';
  import LineIcon from '../LineIcon.svelte';
  import FloatingReactions from './FloatingReactions.svelte';
  import FrameView from './FrameView.svelte';
  import OverlayBtn from './OverlayBtn.svelte';
  import ScreenGifs from './ScreenGifs.svelte';
  import StreamAnnotations from './StreamAnnotations.svelte';
  import TileIdle from './TileIdle.svelte';
  import VideoFilterDefs from './VideoFilterDefs.svelte';

  // `extra` is the style the stage lays over the tile (the grow/fling of a pin).
  let { stream, fullscreen, bare = false, extra = '' }: { stream: StreamInfo; fullscreen: boolean; bare?: boolean; extra?: string } = $props();

  let tileEl: HTMLDivElement | null = $state(null);
  let tileW = $state(0);
  let tileH = $state(0);

  onMount(() => {
    if (!tileEl) return;
    const update = () => {
      if (!tileEl) return;
      tileW = tileEl.clientWidth;
      tileH = tileEl.clientHeight;
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(tileEl);
    return () => ro.disconnect();
  });

  const p = $derived(app.palette);
  const id = $derived(stream.user_id);
  const isMe = $derived(app.me() === id);
  const pinned = $derived(stage.focused === id);
  const hovered = $derived(
    stage.stream_hover_visual === id ||
      stage.stream_menu === id ||
      stage.moreMenu?.stream === id ||
      stage.filter_menu_stream === id ||
      stage.reaction_bar_stream === id,
  );
  const hoverAnim = $derived(stage.stream_hover_visual === id ? easeOutQuint(stage.stream_hover_anim) : hovered ? 1 : 0);
  const frame = $derived(stage.frames[id] ?? null);
  const filterCfg = $derived(stage.filterOf(id));
  const filterSvgId = $derived(svgFilterId('main', id));
  const videoCssFilter = $derived(buildCssFilter(filterCfg, filterSvgId));
  const filterLabel = $derived(filterBadgeLabel(filterCfg));
  const reactionBarOpen = $derived(stage.reaction_bar_stream === id);
  const reactionChoices = $derived(
    [...new Set([...QUICK_REACTIONS, ...app.settings.recent_emojis])].slice(0, 9),
  );
  const viewers = $derived(stage.viewersOf(id));
  const inPip = $derived(stage.pipUser() === id);
  const nameColor = $derived(app.nameColorFor(id, 0, 0xffffff));
  const dm = $derived(!!app.selected && isDm(app.selected));
  const dmHidden = $derived(app.chat.dm_hidden);
  const dmUnread = $derived(dmHidden && app.selected ? app.dmUnread(app.selected.id) : 0);
  const muted = $derived(stage.isMuted(id));
  const watching = $derived(app.watching.has(id));
  const laserOn = $derived(stage.laser_mode === id);
  const drawOn = $derived(stage.draw_mode === id);
  const drawLocked = $derived(stage.isDrawLocked(id));
  const cinema = $derived(stage.cinemaActive());
  const idle = $derived(
    stage.controlsIdle && stage.stream_menu !== id && stage.moreMenu?.stream !== id && stage.filter_menu_stream !== id && stage.reaction_bar_stream !== id && stage.draw_mode !== id,
  );
  const drawCount = $derived(stage.drawingCount(id));
  const myDrawCount = $derived(stage.ownDrawingCount(id));
  const activeBrushColor = $derived(stage.effectiveDrawColor(id));
  const stats = $derived(app.settings.stream_stats ? stage.stream_stats[id] : undefined);
  const shutter = $derived(stage.shutter?.id === id ? stage.shutter.at : null);
  const dims = $derived(stage.frame_dims[id]);
  const frameSize = $derived(frame instanceof ImageBitmap && frame.width > 0 && frame.height > 0 ? { w: frame.width, h: frame.height } : frame instanceof MediaStream && dims && dims.w > 0 && dims.h > 0 ? dims : null);
  const streamAspect = $derived.by(() => {
    if (frameSize) return frameSize.w / frameSize.h;
    return stream.width > 0 && stream.height > 0 ? stream.width / stream.height : 16 / 9;
  });

  const narrow = $derived(tileW > 0 && tileW < 470);
  const zoom = $derived(stage.stream_zooms[id] ?? null);
  const zoomScale = $derived(zoom?.scale ?? 1);
  const isZoomed = $derived(zoomScale > 1.01);

  /** CSS transform for `FrameView` so the `object-fit: contain` video scales & pans
   *  around the exact fitted video rectangle. */
  const frameZoomStyle = $derived.by(() => {
    if (!zoom || zoom.scale <= 1.001 || tileW <= 0 || tileH <= 0) return '';
    const containerAspect = tileW / tileH;
    let fitX = 0;
    let fitY = 0;
    let fitW = tileW;
    let fitH = tileH;
    if (containerAspect > streamAspect) {
      fitH = tileH;
      fitW = fitH * streamAspect;
      fitX = (tileW - fitW) * 0.5;
    } else {
      fitW = tileW;
      fitH = fitW / streamAspect;
      fitY = (tileH - fitH) * 0.5;
    }
    const s = zoom.scale;
    const tx = fitX * (1 - s) - zoom.panX * s * fitW;
    const ty = fitY * (1 - s) - zoom.panY * s * fitH;
    return `transform-origin: 0 0; transform: translate3d(${tx}px, ${ty}px, 0) scale(${s}); will-change: transform;`;
  });

  const theme = $derived(!fullscreen && !bare ? findTheme(themeOf(id)) : undefined);
  const hasFrame = $derived(!!frame);
  let entering = $state(false);
  $effect(() => {
    void hasFrame;
    if (!theme || app.settings.motion === 0) return;
    entering = true;
    const timer = setTimeout(() => (entering = false), 2200);
    return () => {
      clearTimeout(timer);
      entering = false;
    };
  });
  useClockWhen(() => entering);
  const themeT = $derived(entering ? clock.t : hasFrame ? -1 : app.artT(stage.hovered_stream === id, clock.t));

  const edgeOnly =
    '-webkit-mask-image:linear-gradient(to bottom, #000 18px, transparent 64px),linear-gradient(to top, #000 18px, transparent 64px),linear-gradient(to right, #000 18px, transparent 64px),linear-gradient(to left, #000 18px, transparent 64px);mask-image:linear-gradient(to bottom, #000 18px, transparent 64px),linear-gradient(to top, #000 18px, transparent 64px),linear-gradient(to right, #000 18px, transparent 64px),linear-gradient(to left, #000 18px, transparent 64px);';

  const border = $derived(
    pinned ? withAlpha(p.accent, 0.7) : hovered ? withAlpha(p.text, 0.14 + 0.2 * hoverAnim) : theme ? withAlpha(theme.accent, 0.45) : rgba(p.glass_border),
  );
</script>

<div
  bind:this={tileEl}
  class="tile"
  role="presentation"
  onmouseenter={() => stage.hoverTile(id, true)}
  onmousemove={() => stage.pokeControls()}
  onmouseleave={() => {
    stage.holdControls(false);
    stage.hoverTile(id, false);
  }}
  onclick={frame
    ? (e) => {
        // A double click on the video (disabled while drawing so quick dots don't toggle fullscreen).
        if (e.detail === 2 && !drawOn) {
          if (!app.fullscreen) stage.focused = id;
          void stage.toggleFullscreen();
        }
      }
    : undefined}
  onmousedown={(e) => {
    if (e.button !== 2) return;
    stage.toggleStreamMenu(id, e.clientX, e.clientY);
  }}
  oncontextmenu={(e) => e.preventDefault()}
  style="background:{frame ? '#000000ff' : theme ? gradient(180, rgb(theme.top), 0, rgb(theme.bottom), 1) : rgba(p.glass_elevated)};{idle && frame && (fullscreen || bare) ? 'cursor:none;' : ''}{!fullscreen && !bare
    ? `border-radius:${rad(12)}px;border:1px solid ${border};`
    : ''}{extra}"
>
  {#if frame}
    <VideoFilterDefs scope="main" streamId={id} config={filterCfg} />
    <FrameView
      source={frame}
      streamId={id}
      onMeta={(w, h) => stage.setFrameDims(id, w, h)}
      onFirstFrame={() => stage.notifyFirstFrame(id)}
      style="{frameZoomStyle}{videoCssFilter ? `filter:${videoCssFilter};` : ''}"
    />
    <ScreenGifs streamId={id} {frame} aspect={streamAspect} frameStyle={frameZoomStyle} />
    <StreamAnnotations streamId={id} {frame} aspect={streamAspect} interactive={watching} />
    <FloatingReactions streamId={id} />
    {#if shutter != null}
      {#key shutter}<div class="shutter"></div>{/key}
    {/if}
  {:else}
    {#if theme}
      <AmbienceCanvas id={theme.id} radius={rad(12)} t={themeT} />
    {/if}
    <TileIdle {stream} palette={theme ? themePalette(theme, p) : null} />
  {/if}
  {#if theme}
    {#key hasFrame}
      <AmbienceCanvas id={theme.id} radius={rad(12)} front enter t={themeT} style={hasFrame && !entering ? edgeOnly : ''} />
    {/key}
  {/if}

  <!-- Audience count (and a marker on your own local preview). -->
  <div class="badges">
    {#if inPip}
      <div class="pill" style="border-radius:{rad(5)}px;background:{withAlpha(p.accent, 0.85)};font-size:{ts(9.5)}px;font-weight:600">Em janela destacada</div>
    {/if}
    {#if isMe && frame}
      <div class="pill" style="border-radius:{rad(5)}px;background:{withAlpha(0, 0.5)};font-size:{ts(9.5)}px;font-weight:600">Prévia local</div>
    {/if}
    {#if stats}
      <div class="pill stats" style="border-radius:{rad(5)}px;background:{withAlpha(0, 0.62)};font-size:{ts(10)}px;font-weight:600">
        {frameSize ? `${frameSize.w}×${frameSize.h} · ` : ''}{stats.fps} FPS · {stats.mbps.toFixed(1)} Mbps
      </div>
    {/if}
    {#if viewers > 0}
      <div class="pill viewers" use:tip={`Assistindo: ${stage.viewerNames(id).join(', ')}`} style="gap:4px;border-radius:{rad(5)}px;background:{withAlpha(0, 0.5)};font-size:{ts(10)}px;font-weight:600">
        <Icon glyph={icons.EYE} size={10} />
        {viewers}
      </div>
    {/if}
    {#if isZoomed && frame}
      <div
        class="pill zoom-pill"
        role="button"
        tabindex="-1"
        use:tip={'Clique para voltar ao tamanho normal (1×)'}
        onkeydown={() => {}}
        onclick={(e) => {
          e.stopPropagation();
          stage.resetZoom(id);
        }}
        style="gap:4px;border-radius:{rad(5)}px;background:{withAlpha(p.accent, 0.88)};font-size:{ts(10)}px;font-weight:600"
      >
        {zoomScale.toFixed(1)}×
      </div>
    {/if}
    {#if filterLabel && frame}
      <div
        class="pill zoom-pill"
        role="button"
        tabindex="-1"
        use:tip={'Filtro de imagem ativo (clique para ajustar ou desligar)'}
        onkeydown={() => {}}
        onclick={(e) => {
          e.stopPropagation();
          stage.toggleFilterMenu(id, e.clientX, e.clientY);
        }}
        style="gap:4px;border-radius:{rad(5)}px;background:{withAlpha(p.accent, 0.84)};font-size:{ts(9.5)}px;font-weight:600"
      >
        <LineIcon name={line.SUN_DIM} size={10.5} color="#ffffff" />
        {filterLabel}
      </div>
    {/if}
    {#if isMe && drawCount > 0}
      <div
        class="pill zoom-pill"
        role="button"
        tabindex="-1"
        use:tip={'Limpar todos os desenhos da sua tela (C)'}
        onkeydown={() => {}}
        onclick={(e) => {
          e.stopPropagation();
          stage.clearAllDrawings(id, true);
        }}
        style="gap:4px;border-radius:{rad(5)}px;background:{withAlpha(p.danger, 0.9)};font-size:{ts(10)}px;font-weight:600"
      >
        <LineIcon name={line.ERASER} size={10.5} color="#ffffff" />
        Limpar ({drawCount})
      </div>
    {/if}
  </div>

  <!-- Floating Draw Palette (shown at bottom-center while draw mode is active on this stream) -->
  {#if drawOn && watching && frame}
    <div class="draw-bar-wrap">
      <div
        class="draw-bar"
        class:narrow
        transition:popTransition={{ y: 8, scale: 0.94, duration: 165 }}
        role="toolbar"
        tabindex="-1"
        style="border-radius:{rad(narrow ? 16 : 999)}px;border:1px solid {rgba(p.glass_border)}"
        onkeydown={(e) => e.stopPropagation()}
        onpointerdown={(e) => e.stopPropagation()}
        onmousedown={(e) => e.stopPropagation()}
        onclick={(e) => e.stopPropagation()}
      >
      <div class="draw-swatches">
        {#each DRAW_SWATCHES as swatch (swatch)}
          {@const selected = activeBrushColor === swatch}
          <button
            type="button"
            class="draw-swatch"
            aria-label="Cor"
            onclick={() => stage.setDrawColor(stage.draw_color === swatch ? null : swatch)}
            style="background:{rgb(swatch)};border:2px solid {selected ? '#ffffff' : 'rgb(255 255 255 / 0.22)'};box-shadow:{selected ? '0 0 0 2px ' + rgb(swatch) : 'none'}"
          ></button>
        {/each}
      </div>

      {#if !narrow}<div class="draw-sep"></div>{/if}

      <div class="draw-widths">
        {#each [0, 1, 2] as w (w)}
          {@const wOn = stage.draw_width === w}
          {@const dotPx = [5, 8, 12][w]}
          <button
            type="button"
            class="draw-tool-btn"
            use:tip={`Espessura: ${DRAW_WIDTHS[w]}`}
            aria-label={DRAW_WIDTHS[w]}
            onclick={() => stage.setDrawWidth(w)}
            style="background:{wOn ? withAlpha(p.accent, 0.28) : 'transparent'};border:1px solid {wOn ? withAlpha(p.accent, 0.85) : 'transparent'}"
          >
            <span
              style="width:{dotPx}px;height:{dotPx}px;border-radius:9999px;background:{wOn ? rgb(activeBrushColor) : '#e5e7eb'}"
            ></span>
          </button>
        {/each}
      </div>

      <div class="draw-sep"></div>

      <button
        type="button"
        class="draw-tool-btn"
        disabled={myDrawCount === 0}
        use:tip={'Desfazer último traço (Ctrl+Z)'}
        aria-label="Desfazer"
        onclick={() => stage.undoOwnDrawing(id)}
      >
        <LineIcon name={line.UNDO} size={14} color={myDrawCount > 0 ? '#ffffff' : 'rgb(255 255 255 / 0.32)'} />
      </button>

      <button
        type="button"
        class="draw-tool-btn"
        disabled={isMe ? drawCount === 0 : myDrawCount === 0}
        use:tip={isMe ? 'Limpar todos os desenhos da tela (C)' : 'Apagar todos os meus desenhos (C)'}
        aria-label="Limpar desenhos"
        onclick={() => (isMe ? stage.clearAllDrawings(id, true) : stage.clearOwnDrawings(id))}
      >
        <LineIcon
          name={line.ERASER}
          size={14}
          color={(isMe ? drawCount > 0 : myDrawCount > 0) ? rgb(p.danger) : 'rgb(255 255 255 / 0.32)'}
        />
      </button>

      <button
        type="button"
        class="draw-tool-btn"
        use:tip={'Sair do modo desenho (Esc)'}
        aria-label="Sair do modo desenho"
        onclick={() => stage.toggleDrawMode(id)}
      >
        <LineIcon name={line.X} size={14} color="#ffffff" />
      </button>
      </div>
    </div>
  {:else if reactionBarOpen && frame}
    <div class="draw-bar-wrap">
      <div
        class="draw-bar"
        transition:popTransition={{ y: 8, scale: 0.94, duration: 155 }}
        role="toolbar"
        tabindex="-1"
        style="border-radius:{rad(999)}px;border:1px solid {rgba(p.glass_border)};padding:0 6px;gap:2px"
        onkeydown={(e) => e.stopPropagation()}
        onpointerdown={(e) => e.stopPropagation()}
        onmousedown={(e) => e.stopPropagation()}
        onclick={(e) => e.stopPropagation()}
      >
        {#each reactionChoices as emoji (emoji)}
          <button
            type="button"
            class="react-btn"
            aria-label={`Reagir com ${emoji}`}
            onclick={() => stage.sendReaction(id, emoji)}
          >
            {emoji}
          </button>
        {/each}
        <div class="draw-sep" style="margin:0 3px"></div>
        <button
          type="button"
          class="gif-btn"
          use:tip={drawLocked ? 'Quem está transmitindo não liberou GIFs para você' : 'Mandar um GIF na tela (G)'}
          aria-label="Mandar um GIF na tela"
          onclick={() => stage.openGifPicker(id)}
          style="border-radius:{rad(999)}px;font-size:{ts(10.5)}px;opacity:{drawLocked ? 0.45 : 1}"
        >
          GIF
        </button>
        <div class="draw-sep" style="margin:0 3px"></div>
        <button
          type="button"
          class="draw-tool-btn"
          use:tip={'Fechar reações (Esc)'}
          aria-label="Fechar reações"
          onclick={() => stage.toggleReactionBar(id)}
        >
          <LineIcon name={line.X} size={13} color="#ffffff" />
        </button>
      </div>
    </div>
  {/if}

  {#if hovered}
    <div class="shade" style="opacity:{hoverAnim};background:linear-gradient(180deg, {withAlpha(0, 0.55)} 0%, {withAlpha(0, 0)} 100%)"></div>
    <div
      class="controls"
      role="toolbar"
      tabindex="-1"
      onmouseenter={() => stage.holdControls(true)}
      onmouseleave={() => stage.holdControls(false)}
      style="top:10px;transform:translate3d(0, {(1 - hoverAnim) * -6}px, 0);opacity:{hoverAnim};pointer-events:{idle ? 'none' : 'auto'}"
    >
      {#if frame}
        <OverlayBtn
          path={line.SMILE_PLUS}
          on={reactionBarOpen}
          tip="Reagir ao vivo (R)"
          onclick={(e) => {
            e.stopPropagation();
            stage.toggleReactionBar(id);
          }}
        />
      {/if}
      {#if watching && frame}
        <OverlayBtn
          path={drawLocked ? line.LOCK : line.PENCIL}
          on={drawOn}
          tip={drawLocked
            ? 'Quem está transmitindo não liberou desenhos para você'
            : drawOn
              ? 'Sair do modo desenho (D ou Esc)'
              : 'Desenhar na tela (D)'}
          onclick={(e) => {
            e.stopPropagation();
            stage.toggleDrawMode(id);
          }}
        />
      {/if}
      <OverlayBtn
        glyph={muted ? icons.MUTE : icons.VOLUME}
        on={stage.stream_menu === id}
        tip="Volume (M silencia)"
        onclick={(e) => {
          e.stopPropagation();
          stage.toggleStreamMenu(id, e.clientX, e.clientY);
        }}
      />
      {#if watching && !app.mobile}
        <OverlayBtn
          path={line.PIP}
          on={inPip}
          tip={inPip ? 'Voltar para o app (P)' : 'Destacar tela (P)'}
          onclick={(e) => {
            e.stopPropagation();
            void stage.togglePip(id);
          }}
        />
      {/if}
      {#if cinema}
        <OverlayBtn
          path={line.CINEMA}
          on
          tip="Sair do Modo Cinema (T ou Esc)"
          onclick={(e) => {
            e.stopPropagation();
            stage.toggleCinemaMode();
          }}
        />
      {/if}
      {#if app.streams.length > 1 || pinned}
        <OverlayBtn
          glyph={pinned ? icons.UNPIN : icons.PIN}
          on={pinned}
          tip={pinned ? 'Desafixar' : 'Fixar no palco'}
          onclick={(e) => {
            e.stopPropagation();
            stage.togglePin(id);
          }}
        />
      {/if}
      <OverlayBtn
        glyph={fullscreen ? icons.EXIT_FULLSCREEN : icons.FULLSCREEN}
        tip={{ text: fullscreen ? 'Sair da tela cheia' : 'Tela cheia', keys: keysShown('tela-cheia') }}
        onclick={(e) => {
          e.stopPropagation();
          stage.focused = id;
          void stage.toggleFullscreen();
        }}
      />
      <OverlayBtn
        path={line.MORE}
        on={stage.moreMenu?.stream === id}
        tip="Mais opções"
        onclick={(e) => {
          e.stopPropagation();
          const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
          stage.toggleMoreMenu(id, r.right, r.bottom);
        }}
      >
        {#if !fullscreen && dm && dmUnread > 0}
          <div style="position:absolute;top:-6px;right:-6px"><Badge count={dmUnread} /></div>
        {/if}
      </OverlayBtn>
      {#if frame}
        <OverlayBtn
          glyph={icons.CLOSE}
          tip="Parar de assistir"
          onclick={(e) => {
            e.stopPropagation();
            stage.stopWatching(id);
          }}
        />
      {/if}
    </div>
    {#if frame}
      <div class="who" style="bottom:10px;transform:translate3d(0, {(1 - hoverAnim) * 6}px, 0);opacity:{hoverAnim};border-radius:{rad(8)}px;background:{withAlpha(0, 0.55)}">
        <Avatar user={id} version={avatarVersion(id)} size={18} />
        <div style="font-size:{ts(FONT_SM)}px;font-weight:600;color:{rgb(nameColor)}">{stream.display_name}</div>
        <div style="font-size:{ts(10.5)}px;color:{rgb(0xc8ccd4)}">{stream.height}p{stream.fps}</div>
      </div>
    {/if}
  {/if}
</div>

<style>
  .shutter {
    position: absolute;
    inset: 0;
    z-index: 3;
    background: #ffffff;
    pointer-events: none;
    animation: shutter 260ms ease-out both;
  }
  @keyframes shutter {
    from {
      opacity: 0.75;
    }
    to {
      opacity: 0;
    }
  }
  .pill.stats {
    font-variant-numeric: tabular-nums;
  }
  .pill.viewers {
    pointer-events: auto;
  }
  .tile {
    flex: 1 1 0%;
    min-width: 0;
    min-height: 0;
    position: relative;
    overflow: hidden;
  }
  .badges {
    position: absolute;
    top: 10px;
    left: 10px;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .pill {
    height: 18px;
    padding: 0 6px;
    display: flex;
    align-items: center;
    color: #ffffff;
  }
  .zoom-pill {
    cursor: pointer;
    pointer-events: auto;
  }
  :global(.mobile) .zoom-pill {
    height: 28px;
    padding: 0 10px;
  }
  .zoom-pill:hover {
    filter: brightness(1.12);
  }
  .shade {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 90px;
    pointer-events: none;
  }
  .controls {
    position: absolute;
    right: 10px;
    display: flex;
    gap: 6px;
  }
  .who {
    position: absolute;
    left: 10px;
    padding: 4px 8px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .draw-bar-wrap {
    position: absolute;
    bottom: 12px;
    left: 0;
    right: 0;
    z-index: 4;
    display: flex;
    justify-content: center;
    pointer-events: none;
  }
  .draw-bar {
    height: 36px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 6px;
    background: rgba(14, 14, 18, 0.86);
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.5);
    pointer-events: auto;
    will-change: transform, opacity;
  }
  .draw-bar.narrow {
    height: auto;
    padding: 8px 10px;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px 6px;
  }
  .draw-bar.narrow .draw-swatches {
    flex-basis: 100%;
    justify-content: center;
    gap: 10px;
  }
  .draw-bar.narrow .draw-swatch {
    width: 28px;
    height: 28px;
  }
  .draw-bar.narrow .draw-tool-btn {
    width: 36px;
    height: 36px;
  }
  .draw-bar.narrow .draw-sep {
    margin: 0 4px;
  }
  .draw-swatches,
  .draw-widths {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .draw-swatch {
    width: 18px;
    height: 18px;
    padding: 0;
    border-radius: 9999px;
    cursor: pointer;
    transition: transform 0.14s var(--ease), box-shadow 0.14s var(--ease);
  }
  .draw-swatch:hover {
    transform: scale(1.16);
  }
  .draw-swatch:active {
    transform: scale(0.95);
  }
  .draw-sep {
    width: 1px;
    height: 18px;
    background: rgb(255 255 255 / 0.16);
  }
  .draw-tool-btn {
    width: 26px;
    height: 26px;
    padding: 0;
    border-radius: var(--ctl);
    border: 1px solid transparent;
    background: transparent;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 0.14s var(--ease), transform 0.12s var(--ease);
  }
  .draw-tool-btn:hover:not(:disabled) {
    background: rgb(255 255 255 / 0.14);
  }
  .draw-tool-btn:active:not(:disabled) {
    transform: scale(0.93);
  }
  .draw-tool-btn:disabled {
    cursor: default;
  }
  .react-btn {
    width: 30px;
    height: 30px;
    padding: 0;
    border: none;
    border-radius: var(--ctl);
    background: transparent;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 17px;
    line-height: 1;
    cursor: pointer;
    transition: transform 0.14s var(--ease), background-color 0.12s var(--ease);
  }
  .react-btn:hover {
    background: rgb(255 255 255 / 0.14);
    transform: scale(1.25) translateY(-1px);
  }
  .react-btn:active {
    transform: scale(0.9);
  }
  .gif-btn {
    height: 24px;
    padding: 0 9px;
    border: 1px solid rgb(255 255 255 / 0.28);
    background: transparent;
    color: #ffffff;
    font-weight: 600;
    letter-spacing: 0.04em;
    cursor: pointer;
    transition: background-color 0.14s var(--ease), transform 0.12s var(--ease);
  }
  .gif-btn:hover {
    background: rgb(255 255 255 / 0.14);
  }
  .gif-btn:active {
    transform: scale(0.93);
  }
</style>
