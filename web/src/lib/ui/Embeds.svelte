<!-- Previews of the links of a message (`embeds::embeds_view`), like Discord's embeds: a card
     with the site, author, title, description and picture, the picture alone for image
     links, and a player for videos (X posts and video links play right there; YouTube
     opens). It also asks for the previews of the messages near the bottom (`request_embeds`). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { extras, messageLinks, RECENT, type Embed, type EmbedMedia } from '../chatExtras.svelte';
  import { openUrl } from '../open';
  import { appFont } from '../fonts';
  import { nudgeCss } from '../gpuiFonts';
  import { FONT, FONT_SM, rad, rgb, ts, withAlpha } from '../theme';
  import { line } from '../icons';
  import { onScreen } from '../onScreen';
  import EmbedVideo from './EmbedVideo.svelte';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';
  import type { ChatMessage } from '../types';

  /** Largest picture or video in a preview, in points. */
  const MEDIA_W = 400;
  const MEDIA_H = 300;
  /** Widest card. */
  const CARD_W = 432;
  /** Longest description shown, in characters. */
  const DESCRIPTION_MAX = 350;

  let { message, room, isRecent }: { message: ChatMessage; room: string; isRecent?: boolean } = $props();
  const p = $derived(app.palette);

  const links = $derived(messageLinks(message));
  const embeds = $derived(links.map((url) => extras.embeds[url]).filter((e): e is Embed => !!e));
  /** Only the links of the newest messages are looked up. */
  const recent = $derived.by(() => {
    if (isRecent !== undefined) return isRecent;
    const list = app.chat.rooms[room]?.messages;
    if (!list) return false;
    for (let i = list.length - 1; i >= Math.max(0, list.length - RECENT); i--) if (list[i].id === message.id) return true;
    return false;
  });

  $effect(() => {
    if (!recent) return;
    for (const url of links) extras.requestEmbed(url);
  });

  /** Natural sizes of the pictures loaded, by address. */
  let loaded = $state<Record<string, [number, number]>>({});
  let seen = $state<Record<string, true>>({});
  let failed = $state<Record<string, true>>({});
  const onload = (url: string) => (e: Event) => {
    const img = e.currentTarget as HTMLImageElement;
    loaded[url] = [img.naturalWidth, img.naturalHeight];
  };

  /** `width`×`height` shrunk to fit the box (16:9 of the width when unknown). */
  function fit(width: number, height: number): [number, number] {
    if (width <= 0 || height <= 0) return [MEDIA_W, Math.min((MEDIA_W * 9) / 16, MEDIA_H)];
    const scale = Math.min(MEDIA_W / width, MEDIA_H / height, 1);
    return [width * scale, height * scale];
  }
  const shorten = (text: string, max: number) => {
    const chars = [...text];
    return chars.length > max ? `${chars.slice(0, max).join('').trimEnd()}…` : text;
  };
  const fitOf = (url: string, fallback: [number, number] = [0, 0]) => {
    const [w, h] = loaded[url] ?? fallback;
    return fit(w, h);
  };
</script>

{#snippet pictureLink(embed: Embed, image: EmbedMedia | null)}
  {@const [w, h] = fitOf(image?.url ?? '')}
  <!-- An image link: the picture alone, opening in the viewer on a click. -->
  <div
    class="clip pointer"
    role="presentation"
    use:onScreen={() => (seen[embed.url] = true)}
    onclick={() => {
      if (image) extras.openImage(image.url, embed.url);
    }}
    style="width:{w}px;height:{h}px;border-radius:{rad(8)}px;background:{withAlpha(p.elevated, 0.5)}"
  >
    {#if image}
      <img src={image.url} alt="" draggable="false" loading="lazy" decoding="async" onload={onload(image.url)} onerror={() => (failed[image.url] = true)} style="opacity:{loaded[image.url] ? 1 : 0}" />
    {/if}
    {#if seen[embed.url] && image && !loaded[image.url] && !failed[image.url]}
      <div class="abs center" style="inset:0"><LoadingDots color={p.accent} /></div>
    {/if}
  </div>
{/snippet}

{#snippet badge()}
  <div class="abs center" style="inset:0">
    <div class="badge"><LineIcon name={line.PLAY} size={22} color="#ffffff" style="margin-left:3px" /></div>
  </div>
{/snippet}

{#snippet card(embed: Embed)}
  {@const pic = embed.image}
  {@const small = embed.thumbnail && !embed.video}
  {@const thumb = small && pic && loaded[pic.url] ? pic : null}
  <!-- A page's card: a colored stripe, then the site, author, title, description and the
       picture or video. -->
  <div
    class="card"
    style="max-width:{CARD_W}px;border-radius:{rad(6)}px;background:{withAlpha(p.elevated, 0.6)};border-left:4px solid {rgb(embed.color ?? p.border)}"
  >
    <div class="body">
      <div style="display:flex;gap:12px">
        <div style="flex:1 1 0%;min-width:0;display:flex;flex-direction:column;gap:6px">
          {#if embed.provider}
            <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{embed.provider}</div>
          {/if}
          {#if embed.author}
            <div style="font-size:{ts(FONT)}px;font-weight:600;color:{rgb(p.text)}">{embed.author}</div>
          {/if}
          {#if embed.title}
            <div
              class="title"
              role="presentation"
              onclick={() => openUrl(embed.url)}
              style="font-size:{ts(FONT + 2)}px;font-weight:600;color:{rgb(p.blue)}"
            >{shorten(embed.title, 200)}</div>
          {/if}
          {#if embed.description}
            <div style="font-size:{ts(FONT + 0.5)}px;line-height:{ts(19)}px;color:{rgb(p.text)};{nudgeCss(appFont(app.settings.app_font), ts(FONT + 0.5), ts(19))}">
              {shorten(embed.description, DESCRIPTION_MAX)}
            </div>
          {/if}
        </div>
        {#if thumb}
          <div
            class="clip pointer noshrink"
            role="presentation"
            onclick={() => extras.openImage(thumb.url, embed.url)}
            style="width:80px;height:80px;border-radius:{rad(6)}px"
          >
            <img src={thumb.url} alt="" draggable="false" loading="lazy" decoding="async" />
          </div>
        {/if}
      </div>
      {#if !small}
        {#if embed.video}
          <EmbedVideo video={embed.video} poster={pic} link={embed.url} />
        {:else if embed.kind === 'youtube'}
          {#if pic}
            {@const [w, h] = fit(pic.width, pic.height)}
            <!-- A YouTube video: its thumbnail with a play button that opens it on YouTube. -->
            <div
              class="clip pointer"
              role="presentation"
              onclick={() => openUrl(embed.url)}
              style="width:{w}px;height:{h}px;border-radius:{rad(6)}px;background:#000"
            >
              <img src={pic.url} alt="" draggable="false" loading="lazy" decoding="async" />
              {@render badge()}
            </div>
          {/if}
        {:else if pic}
          {@const [w, h] = fitOf(pic.url, [pic.width, pic.height])}
          <div
            class="clip pointer"
            role="presentation"
            onclick={() => extras.openImage(pic.url, embed.url)}
            style="width:{w}px;height:{h}px;border-radius:{rad(6)}px;background:{withAlpha(p.base, 0.4)}"
          >
            <img src={pic.url} alt="" draggable="false" loading="lazy" decoding="async" onload={onload(pic.url)} />
          </div>
        {/if}
      {/if}
    </div>
  </div>
  <!-- The small picture shows once it is loaded, like Rust's, which draws it only once decoded. -->
  {#if small && pic && !loaded[pic.url]}
    <img src={pic.url} alt="" decoding="async" style="display:none" onload={onload(pic.url)} />
  {/if}
{/snippet}

{#if embeds.length}
  <div style="margin-top:4px;display:flex;flex-direction:column;gap:8px">
    {#each embeds as embed, index (`${message.id}-${index}`)}
      {#if embed.kind === 'image'}
        {@render pictureLink(embed, embed.image)}
      {:else if embed.kind === 'video'}
        {#if embed.video}<EmbedVideo video={embed.video} poster={null} link={embed.url} />{/if}
      {:else}
        {@render card(embed)}
      {/if}
    {/each}
  </div>
{/if}

<style>
  .clip {
    position: relative;
    overflow: hidden;
  }
  .clip img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .card {
    display: flex;
    overflow: hidden;
  }
  .body {
    flex: 1 1 0%;
    min-width: 0;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .title {
    cursor: pointer;
  }
  .title:hover {
    text-decoration: underline;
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
</style>
