<!-- Video of a stream, fitted inside its tile (`img(frame).object_fit(Contain)`): a decoded
     frame (`ImageBitmap`, drawn on a canvas), a `MediaStream` or the address of a picture. -->
<script lang="ts">
  import type { Frame } from '../../stage.svelte';

  let { source, style = '' }: { source: Frame; style?: string } = $props();
  let canvas = $state<HTMLCanvasElement>();
  let video = $state<HTMLVideoElement>();

  $effect(() => {
    if (!canvas || !(source instanceof ImageBitmap)) return;
    if (canvas.width !== source.width) canvas.width = source.width;
    if (canvas.height !== source.height) canvas.height = source.height;
    canvas.getContext('2d')?.drawImage(source, 0, 0);
  });

  $effect(() => {
    if (video && source instanceof MediaStream) video.srcObject = source;
  });
</script>

{#if typeof source === 'string'}
  <img class="frame" src={source} {style} alt="" draggable="false" />
{:else if source instanceof MediaStream}
  <!-- The sound comes from the engine, not from the element. -->
  <video class="frame" bind:this={video} {style} autoplay muted playsinline></video>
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
