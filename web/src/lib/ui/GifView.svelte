<!-- A GIF in a message (`chat::gif_view`, plus the message row's star and the click that
     opens the picture viewer). `plain` is for the message on its way: no star, no click. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { extras, gifResultOf } from '../chatExtras.svelte';
  import { rad, rgb, rgba, ts } from '../theme';
  import GifStar from './GifStar.svelte';
  import type { ChatGif } from '../types';

  let { gif, plain = false }: { gif: ChatGif; plain?: boolean } = $props();
  const p = $derived(app.palette);
  /** The size a GIF shows at in the chat. */
  const size = $derived.by((): [number, number] => {
    const scale = Math.min(400 / Math.max(gif.width, 1), 300 / Math.max(gif.height, 1), 1);
    return [Math.max(gif.width * scale, 60), Math.max(gif.height * scale, 40)];
  });
  const favorite = $derived(gifResultOf(gif));
  let loaded = $state(false);
</script>

<div
  class="gif gif-group"
  class:click={!plain}
  role="presentation"
  onclick={() => {
    if (!plain) extras.openImage(gif.url);
  }}
  style="margin-top:4px;width:{size[0]}px;max-width:100%;aspect-ratio:{size[0]} / {size[1]};border-radius:{rad(8)}px;background:{rgba(p.glass_elevated)}"
>
  <img src={gif.url} alt="" data-animated="true" loading="lazy" draggable="false" style="opacity:{loaded ? 1 : 0}" onload={() => (loaded = true)} />
  {#if !loaded}
    <div class="label" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">GIF</div>
  {/if}
  {#if !plain && favorite}<GifStar gif={favorite} />{/if}
</div>

<style>
  .gif {
    position: relative;
    overflow: hidden;
  }
  .gif.click {
    cursor: pointer;
  }
  .gif img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .label {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 600;
  }
</style>
