<script lang="ts">
  import { clipFrameAt, clipSpan, gifClip, type GifClip, type GifStyle } from '../../gifClip';
  import type { Held } from '../../keeper';
  import { app } from '../../state.svelte';
  import { stage, type Frame, type StageGif } from '../../stage.svelte';
  import { rad, rgb, ts } from '../../theme';

  let {
    streamId,
    frame,
    aspect = 16 / 9,
    frameStyle = '',
    overrideGifs = undefined,
  }: {
    streamId: string;
    frame: Frame | null;
    aspect?: number;
    frameStyle?: string;
    overrideGifs?: StageGif[];
  } = $props();

  let boxW = $state(0);
  let boxH = $state(0);
  let aim = $state({ x: 0.5, y: 0.5 });
  let previewOn = $state(false);
  let uncut = $state(false);

  const p = $derived(app.palette);
  const gifs = $derived<StageGif[]>(
    !app.settings.show_stage_annotations ? [] : (overrideGifs ?? stage.gifs.items[streamId] ?? []),
  );
  const placing = $derived(!overrideGifs && stage.gifs.placing?.target === streamId ? stage.gifs.placing.gif : null);
  const showLabels = $derived(app.settings.show_annotation_labels ?? true);
  const videoAspect = $derived.by(() => {
    if (frame instanceof ImageBitmap && frame.width > 0 && frame.height > 0) return frame.width / frame.height;
    const dims = stage.video.dims[streamId];
    if (frame instanceof MediaStream && dims && dims.w > 0 && dims.h > 0) return dims.w / dims.h;
    return aspect > 0 ? aspect : 16 / 9;
  });
  const fit = $derived.by(() => {
    if (boxW <= 0 || boxH <= 0) return { x: 0, y: 0, w: 0, h: 0 };
    if (boxW / boxH > videoAspect) {
      const w = boxH * videoAspect;
      return { x: (boxW - w) * 0.5, y: 0, w, h: boxH };
    }
    const h = boxW / videoAspect;
    return { x: 0, y: (boxH - h) * 0.5, w: boxW, h };
  });
  const style = $derived(stage.gifs.style());
  const ghost = $derived(placing ? place(placing.width, placing.height, style.cover, aim.x, aim.y) : null);

  function place(width: number, height: number, cover: number, x: number, y: number): { x: number; y: number; w: number; h: number; full: boolean } {
    if (cover >= 0.995 || width <= 0 || height <= 0) return { x: 0, y: 0, w: fit.w, h: fit.h, full: true };
    const scale = Math.min((fit.w * cover) / width, (fit.h * cover) / height);
    const [w, h] = [width * scale, height * scale];
    const left = Math.min(Math.max(x * fit.w - w * 0.5, 0), Math.max(fit.w - w, 0));
    const top = Math.min(Math.max(y * fit.h - h * 0.5, 0), Math.max(fit.h - h, 0));
    return { x: left, y: top, w, h, full: false };
  }

  function aimAt(e: MouseEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    if (box.width <= 0 || box.height <= 0) return;
    aim = { x: Math.min(1, Math.max(0, (e.clientX - box.left) / box.width)), y: Math.min(1, Math.max(0, (e.clientY - box.top) / box.height)) };
  }

  function drop(e: MouseEvent) {
    e.stopPropagation();
    aimAt(e);
    if (!ghost || fit.w <= 0 || fit.h <= 0) return;
    const at = place(placing!.width, placing!.height, style.cover, aim.x, aim.y);
    stage.gifs.place((at.x + at.w * 0.5) / fit.w, (at.y + at.h * 0.5) / fit.h);
  }

  function playOnce(node: HTMLElement, gif: StageGif) {
    const { url, at, ms, plain, speed } = gif;
    const canvas = node.querySelector('canvas');
    const ctx = canvas?.getContext('2d');
    let raf = 0;
    let gone = false;
    const run = (clip: GifClip | null) => {
      if (gone) return;
      if (clip && canvas) {
        canvas.width = clip.width;
        canvas.height = clip.height;
      }
      let shown = -1;
      const tick = () => {
        const elapsed = Date.now() - at;
        const index = clip ? clipFrameAt(clip, elapsed * speed) : -1;
        if (clip && ctx && index !== shown) {
          ctx.clearRect(0, 0, clip.width, clip.height);
          ctx.drawImage(clip.frames[index], 0, 0);
          shown = index;
        }
        node.style.opacity = String(Math.max(0, Math.min(1, elapsed / 120, (ms - elapsed) / 200)));
        if (elapsed < ms) raf = requestAnimationFrame(tick);
      };
      tick();
    };
    const held = plain ? null : gifClip(url, gif);
    if (held) void held.value.then((clip) => clip && run(clip));
    else run(null);
    return {
      destroy() {
        gone = true;
        held?.release();
        cancelAnimationFrame(raf);
      },
    };
  }

  function preview(node: HTMLCanvasElement, shown: { url: string; style: GifStyle }) {
    const ctx = node.getContext('2d');
    let raf = 0;
    let run = 0;
    let held: Held<GifClip> | null = null;
    let playing: Held<GifClip> | null = null;
    const play = ({ url, style }: { url: string; style: GifStyle }) => {
      const mine = ++run;
      if (held !== playing) held?.release();
      const next = gifClip(url, style);
      held = next;
      void next.value.then((clip) => {
        if (mine !== run || !clip || !ctx) return;
        cancelAnimationFrame(raf);
        playing?.release();
        playing = next;
        node.width = clip.width;
        node.height = clip.height;
        const span = clipSpan(clip, style);
        const began = performance.now();
        let drawn = -1;
        previewOn = true;
        uncut = style.cutout && !clip.cut;
        const tick = () => {
          const index = clipFrameAt(clip, ((performance.now() - began) % span) * style.speed);
          if (index !== drawn) {
            ctx.clearRect(0, 0, clip.width, clip.height);
            ctx.drawImage(clip.frames[index], 0, 0);
            drawn = index;
          }
          raf = requestAnimationFrame(tick);
        };
        tick();
      });
    };
    play(shown);
    return {
      update: play,
      destroy() {
        run++;
        cancelAnimationFrame(raf);
        held?.release();
        playing?.release();
        previewOn = false;
        uncut = false;
      },
    };
  }
</script>

{#if gifs.length > 0 || placing}
  <div class="layer" aria-hidden="true" bind:clientWidth={boxW} bind:clientHeight={boxH} style="{frameStyle}{placing ? 'z-index:5;' : ''}">
    <div class="fit" style="left:{fit.x}px;top:{fit.y}px;width:{fit.w}px;height:{fit.h}px">
      {#each gifs as gif (gif.id)}
        {@const at = place(gif.width, gif.height, gif.cover, gif.x, gif.y)}
        <div class="gif" use:playOnce={gif} style:left="{at.x}px" style:top="{at.y}px" style:width="{at.w}px" style:height="{at.h}px">
          {#if gif.plain}
            <img src={gif.url} alt="" data-animated="true" draggable="false" style="object-fit:{at.full ? 'cover' : 'fill'}" />
          {:else}
            <canvas style="object-fit:{at.full ? 'cover' : 'fill'}"></canvas>
          {/if}
          {#if showLabels && gif.display_name && at.w >= 90}
            <div class="by truncate" style="border-radius:{rad(999)}px;font-size:{ts(10.5)}px">{gif.display_name}</div>
          {/if}
        </div>
      {/each}
      {#if placing && ghost}
        <div
          class="placer"
          role="presentation"
          onmousemove={aimAt}
          onclick={drop}
          ondblclick={(e) => e.stopPropagation()}
          onmousedown={(e) => {
            e.stopPropagation();
            if (e.button === 2) stage.gifs.cancelPlacing();
          }}
          oncontextmenu={(e) => e.preventDefault()}
        >
          <div class="ghost" style="left:{ghost.x}px;top:{ghost.y}px;width:{ghost.w}px;height:{ghost.h}px;border-radius:{rad(6)}px;outline:2px dashed {rgb(p.accent)}">
            {#if !previewOn}<img src={placing.preview} alt="" data-animated="true" draggable="false" />{/if}
            <canvas class:on={previewOn} use:preview={{ url: placing.url, style }}></canvas>
          </div>
          <div class="hint" style="border-radius:{rad(999)}px;font-size:{ts(11.5)}px">
            {app.layout.mobile ? 'Toque onde o GIF vai cair' : 'Clique onde o GIF vai cair · Esc cancela'}{uncut ? ' · o fundo não é sólido, vai inteiro' : ''}
            {#if app.layout.mobile}
              <button type="button" class="cancel" onclick={(e) => { e.stopPropagation(); stage.gifs.cancelPlacing(); }}>Cancelar</button>
            {/if}
          </div>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
  }
  .fit {
    position: absolute;
    overflow: hidden;
  }
  .gif {
    position: absolute;
    opacity: 0;
    will-change: opacity;
  }
  .gif canvas,
  .gif img {
    width: 100%;
    height: 100%;
    display: block;
  }
  .by {
    position: absolute;
    top: 6px;
    left: 6px;
    max-width: calc(100% - 12px);
    height: 20px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    font-weight: 600;
    color: #ffffff;
    background: rgb(12 14 20 / 0.82);
    border: 1px solid rgb(255 255 255 / 0.18);
  }
  .placer {
    position: absolute;
    inset: 0;
    pointer-events: auto;
    cursor: crosshair;
    background: rgb(0 0 0 / 0.18);
  }
  .ghost {
    position: absolute;
    overflow: hidden;
    opacity: 0.82;
    pointer-events: none;
    box-shadow: 0 8px 28px rgb(0 0 0 / 0.5);
  }
  .ghost img {
    width: 100%;
    height: 100%;
    display: block;
  }
  .ghost canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
  }
  .ghost canvas.on {
    opacity: 1;
  }
  .cancel {
    height: 28px;
    margin: 0 -8px 0 10px;
    padding: 0 10px;
    border: none;
    border-left: 1px solid rgb(255 255 255 / 0.2);
    background: transparent;
    color: #ffffff;
    font: inherit;
    cursor: pointer;
    pointer-events: auto;
  }
  .hint {
    position: absolute;
    left: 50%;
    bottom: 14px;
    transform: translateX(-50%);
    height: 28px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    white-space: nowrap;
    font-weight: 600;
    color: #ffffff;
    background: rgb(12 14 20 / 0.88);
    border: 1px solid rgb(255 255 255 / 0.16);
    pointer-events: none;
  }
</style>
