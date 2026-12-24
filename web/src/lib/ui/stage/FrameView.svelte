<!-- Video of a stream, fitted inside its tile (`img(frame).object_fit(Contain)`): a decoded
     frame (`ImageBitmap`, drawn on a canvas), a `MediaStream` or the address of a picture. -->
<script module lang="ts">
  export const videoElements = new Map<string, HTMLVideoElement>();
  const attached = new WeakSet<MediaStream>();

  export function getVideoElement(streamId: string): HTMLVideoElement | undefined {
    return videoElements.get(streamId);
  }
</script>

<script lang="ts">
  import { invoke } from '../../api';
  import type { Frame } from '../../stage.svelte';

  let {
    source,
    style = '',
    streamId,
    onMeta,
    onFirstFrame,
  }: { source: Frame; style?: string; streamId?: string; onMeta?: (w: number, h: number) => void; onFirstFrame?: () => void } = $props();
  let canvas = $state<HTMLCanvasElement>();
  let video = $state<HTMLVideoElement>();
  let ctx: CanvasRenderingContext2D | null = null;
  let ctxCanvas: HTMLCanvasElement | null = null;

  $effect(() => {
    if (!canvas || !(source instanceof ImageBitmap)) return;
    if (canvas.width !== source.width) canvas.width = source.width;
    if (canvas.height !== source.height) canvas.height = source.height;
    if (ctxCanvas !== canvas) {
      ctx = canvas.getContext('2d', { alpha: false });
      ctxCanvas = canvas;
    }
    ctx?.drawImage(source, 0, 0);
  });

  $effect(() => {
    if (!video || !(source instanceof MediaStream)) return;
    if (video.srcObject !== source) {
      video.srcObject = source;
      if (attached.has(source) && streamId) void invoke('watch_keyframe', { user: streamId }).catch(() => {});
      attached.add(source);
      video.play().catch(() => {});
    }
  });

  $effect(() => {
    const el = video;
    const id = streamId;
    if (!el || !id) return;
    videoElements.set(id, el);
    return () => {
      if (videoElements.get(id) === el) videoElements.delete(id);
    };
  });

  const reportMeta = () => {
    if (video && video.videoWidth > 0 && video.videoHeight > 0) onMeta?.(video.videoWidth, video.videoHeight);
  };

  const reportFirst = () => {
    reportMeta();
    onFirstFrame?.();
  };
</script>

{#if typeof source === 'string'}
  <img class="frame" src={source} {style} alt="" draggable="false" />
{:else if source instanceof MediaStream}
  <!-- The sound comes from the engine, not from the element. -->
  <video
    class="frame"
    bind:this={video}
    {style}
    autoplay
    muted
    playsinline
    onloadedmetadata={reportMeta}
    onresize={reportMeta}
    onloadeddata={reportFirst}
    onplaying={reportFirst}
  ></video>
{:else}
  <canvas class="frame" bind:this={canvas} {style}></canvas>
{/if}

<style>
  .frame {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    pointer-events: none;
  }
</style>
