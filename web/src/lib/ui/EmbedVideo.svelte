<!-- A video that plays in place (`embeds::video_view`): its poster with a play button until
     it starts, then the picture with its controls. A click on the picture pauses and
     resumes. Played by the web view's `<video>` instead of Rust's player. -->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import { app } from '../state.svelte';
  import { extras, type EmbedMedia } from '../chatExtras.svelte';
  import { openUrl } from '../open';
  import { gradient } from '../style';
  import { FONT_SM, rad, rgb, ts, withAlpha } from '../theme';
  import { line } from '../icons';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';

  const MEDIA_W = 400;
  const MEDIA_H = 300;

  let {
    video,
    poster = null,
    link,
  }: { video: EmbedMedia; poster?: EmbedMedia | null; link: string } = $props();

  const p = $derived(app.palette);
  const playing = $derived(extras.video === video.url);

  let el = $state<HTMLVideoElement>();
  let size = $state<[number, number] | null>(null);
  let ready = $state(false);
  let paused = $state(false);
  let muted = $state(false);
  let position = $state(0);
  let duration = $state<number | null>(null);
  let failed = $state<string | null>(null);

  /** `width`×`height` shrunk to fit `MEDIA_W`×`MEDIA_H` (16:9 of the width when unknown). */
  function fit(width: number, height: number): [number, number] {
    if (width <= 0 || height <= 0) return [MEDIA_W, Math.min((MEDIA_W * 9) / 16, MEDIA_H)];
    const scale = Math.min(MEDIA_W / width, MEDIA_H / height, 1);
    return [width * scale, height * scale];
  }
  const dims = $derived(size ? fit(size[0], size[1]) : fit(video.width, video.height));

  const shorten = (text: string, max: number) => {
    const chars = [...text];
    return chars.length > max ? `${chars.slice(0, max).join('').trimEnd()}…` : text;
  };
  /** `0:07`, `1:23:45`. */
  function clockText(time: number): string {
    const s = Math.floor(time);
    const [h, m, sec] = [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60];
    const pad = (n: number) => String(n).padStart(2, '0');
    return h > 0 ? `${h}:${pad(m)}:${pad(sec)}` : `${m}:${pad(sec)}`;
  }

  const progress = $derived(duration ? Math.min(Math.max(position / duration, 0), 1) : 0);
  const time = $derived(duration != null ? `${clockText(position)} / ${clockText(duration)}` : clockText(position));

  function toggle() {
    if (!el) return;
    if (el.paused) void el.play();
    else el.pause();
  }

  function seek(e: MouseEvent) {
    e.stopPropagation();
    const bar = e.currentTarget as HTMLElement;
    const rect = bar.getBoundingClientRect();
    if (el && duration) el.currentTime = Math.min(Math.max((e.clientX - rect.left) / Math.max(rect.width, 1), 0), 1) * duration;
  }

  onDestroy(() => {
    if (extras.video === video.url) extras.stopVideos();
  });
</script>

{#snippet badge()}
  <div class="abs center" style="inset:0">
    <div class="badge">
      <LineIcon name={line.PLAY} size={22} color="#ffffff" style="margin-left:3px" />
    </div>
  </div>
{/snippet}

{#snippet posterImage(opacity: number)}
  {#if poster}
    <div class="abs" style="inset:0;opacity:{opacity}">
      <img src={poster.url} alt="" draggable="false" style="width:100%;height:100%;object-fit:cover" />
    </div>
  {/if}
{/snippet}

<div
  class="view"
  role="presentation"
  onclick={() => {
    if (!playing) extras.playVideo(video.url);
    else if (failed) openUrl(link);
    else toggle();
  }}
  style="width:{dims[0]}px;height:{dims[1]}px;border-radius:{rad(6)}px"
>
  {#if !playing}
    {@render posterImage(1)}
    {@render badge()}
  {:else if failed}
    {@render posterImage(0.35)}
    <div class="abs failed" style="inset:0;font-size:{ts(FONT_SM)}px">
      <div>Não foi possível tocar o vídeo aqui. Clique para abrir o link.</div>
      <div style="color:{withAlpha(0xffffff, 0.6)}">{shorten(failed, 120)}</div>
    </div>
  {:else}
    <video
      bind:this={el}
      src={video.url}
      autoplay
      playsinline
      {muted}
      style="width:100%;height:100%;object-fit:contain;opacity:{ready ? 1 : 0}"
      onloadedmetadata={() => {
        if (el) size = [el.videoWidth, el.videoHeight];
        if (el && Number.isFinite(el.duration)) duration = el.duration;
      }}
      onloadeddata={() => (ready = true)}
      ontimeupdate={() => (position = el?.currentTime ?? 0)}
      onplay={() => (paused = false)}
      onpause={() => (paused = true)}
      onerror={() => (failed = el?.error?.message || 'formato não suportado')}
    ></video>
    {#if !ready}
      {@render posterImage(1)}
      <div class="abs center" style="inset:0"><LoadingDots color={0xffffff} /></div>
    {/if}
    {#if paused}{@render badge()}{/if}
    <!-- Clicks on the controls stay off the picture under them. -->
    <div
      class="controls"
      role="presentation"
      onclick={(e) => e.stopPropagation()}
      style="background:{gradient(180, withAlpha(0x000000, 0), 0, withAlpha(0x000000, 0.75), 1)}"
    >
      <div class="btn" role="presentation" onclick={toggle}>
        <LineIcon name={paused ? line.PLAY : line.PAUSE} size={15} color="#ffffff" />
      </div>
      <div class="noshrink" style="font-size:{ts(11)}px;color:#ffffff">{time}</div>
      <div class="bar" role="presentation" onclick={seek}>
        <div class="abs" style="top:6px;left:0;right:0;height:4px;border-radius:9999px;background:{withAlpha(0xffffff, 0.3)}"></div>
        <div class="abs" style="top:6px;left:0;width:{progress * 100}%;height:4px;border-radius:9999px;background:{rgb(p.accent)}"></div>
      </div>
      <div class="btn" role="presentation" onclick={() => (muted = !muted)}>
        <LineIcon name={muted ? line.VOLUME_OFF : line.VOLUME} size={15} color="#ffffff" />
      </div>
    </div>
  {/if}
</div>

<style>
  .view {
    position: relative;
    overflow: hidden;
    background: #000;
    cursor: pointer;
  }
  .badge {
    width: 56px;
    height: 56px;
    border-radius: 9999px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.6);
    border: 1px solid rgba(255, 255, 255, 0.25);
  }
  .failed {
    padding: 16px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    text-align: center;
    color: #fff;
  }
  .controls {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 36px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .btn {
    width: 24px;
    height: 24px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .bar {
    position: relative;
    flex: 1 1 0%;
    height: 16px;
    cursor: pointer;
  }
</style>
