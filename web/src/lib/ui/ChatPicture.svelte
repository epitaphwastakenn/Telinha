<!-- A picture of a message (`chat_pictures::chat_picture`): the preview once it is on screen
     (an animated one in full), a tile to load it for pictures older than the newest of
     their chat, or "Imagem apagada"; and `pending`, the dimmed picture of a message on
     its way (`pending_picture`). Nothing downloads until it is on screen. -->
<script lang="ts" module>
  const onSeen = new WeakMap<Element, () => void>();
  let seenObserver: IntersectionObserver | null = null;

  function observeSeen(el: Element, seen: () => void): () => void {
    seenObserver ??= new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        onSeen.get(entry.target)?.();
        onSeen.delete(entry.target);
        seenObserver?.unobserve(entry.target);
      }
    });
    onSeen.set(el, seen);
    seenObserver.observe(el);
    return () => {
      onSeen.delete(el);
      seenObserver?.unobserve(el);
    };
  }
</script>

<script lang="ts">
  import { app } from '../state.svelte';
  import { extras, imageUrl, kilobytes, pictureKey, shownSize } from '../chatExtras.svelte';
  import { FONT_SM, hover, rad, rgb, rgba, ts } from '../theme';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';
  import type { ChatImage, ChatMessage } from '../types';

  let {
    message = null,
    image = null,
    room = '',
    pending = null,
  }: {
    message?: ChatMessage | null;
    image?: ChatImage | null;
    /** The chat's room (`chat_room()`). */
    room?: string;
    /** The picture of a message on its way: its preview and whether it failed. */
    pending?: { thumb: string; width: number; height: number; failed: boolean } | null;
  } = $props();

  const p = $derived(app.palette);
  const [w, h] = $derived(
    pending ? shownSize(pending.width, pending.height) : image ? shownSize(image.width, image.height) : [0, 0],
  );
  const key = $derived(image ? pictureKey(room, image.id, !image.animated) : '');
  const full = $derived(image ? pictureKey(room, image.id, false) : '');
  const unlocked = $derived(message ? !!extras.unlocked[message.id] : false);
  const locked = $derived(!!image && !image.recent && !unlocked);

  let seen = $state(false);
  let loaded = $state(false);
  let failed = $state(false);

  /** `watch_image`: asked for only once it is on screen. */
  function watch(node: HTMLElement) {
    return { destroy: observeSeen(node, () => (seen = true)) };
  }
</script>

{#if pending}
  <div
    class="rel"
    style="margin-top:4px;width:{w}px;max-width:100%;aspect-ratio:{w} / {h};border-radius:{rad(8)}px;overflow:hidden;background:{rgba(p.glass_elevated)}"
  >
    <div class="abs" style="inset:0;opacity:{pending.failed ? 0.35 : 0.55}">
      <img src={pending.thumb} alt="" decoding="async" style="width:100%;height:100%;object-fit:cover" />
    </div>
    {#if !pending.failed}
      <div class="abs center" style="inset:0"><LoadingDots color={0xffffff} /></div>
    {/if}
  </div>
{:else if image && message}
  {#if image.removed}
    <!-- Deleted on the server when the pictures of everyone passed the storage cap. -->
    <div
      class="gone"
      style="margin-top:4px;width:{w}px;max-width:100%;aspect-ratio:{w} / {h};border-radius:{rad(8)}px;background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)}"
    >
      <LineIcon name={line.MESSAGE_OFF} size={20} color={rgb(p.muted)} />
      <div style="font-size:{ts(FONT_SM)}px;font-weight:600;color:{rgb(p.muted)}">Imagem apagada</div>
      <div style="font-size:{ts(11)}px;color:{rgb(p.muted)};text-align:center">
        As mais antigas saem quando as imagens passam do espaço do Telinha.
      </div>
    </div>
  {:else if locked && !loaded}
    <!-- Old pictures are not downloaded until someone asks. -->
    <div
      class="gone old"
      role="presentation"
      use:tip={'Só as imagens mais recentes do chat carregam sozinhas'}
      onclick={(e) => {
        e.stopPropagation();
        extras.unlocked[message.id] = true;
      }}
      style="margin-top:4px;width:{w}px;max-width:100%;aspect-ratio:{w} / {h};border-radius:{rad(8)}px;background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)};cursor:pointer;--hover:{hover(p)}"
    >
      <LineIcon name={line.DOWNLOAD} size={22} color={rgb(p.muted)} />
      <div style="font-size:{ts(FONT_SM)}px;font-weight:600;color:{rgb(p.text)}">Imagem antiga</div>
      <div style="font-size:{ts(11)}px;color:{rgb(p.muted)}">Clique para carregar · {kilobytes(image.bytes)}</div>
    </div>
  {:else}
    <div
      class="frame center"
      class:ready={loaded}
      role="presentation"
      use:watch
      onclick={() => {
        if (loaded) extras.openImage(full);
      }}
      style="margin-top:4px;width:{w}px;max-width:100%;aspect-ratio:{w} / {h};border-radius:{rad(8)}px;background:{rgba(p.glass_elevated)}"
    >
      {#if seen && !failed}
        <img
          src={imageUrl(key)}
          alt=""
          data-animated={image.animated ? 'true' : 'false'}
          draggable="false"
          decoding="async"
          style="opacity:{loaded ? 1 : 0}"
          onload={() => (loaded = true)}
          onerror={() => (failed = true)}
        />
      {/if}
      {#if failed}
        <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">Não foi possível carregar a imagem</div>
      {:else if !loaded}
        <LoadingDots color={p.muted} />
      {/if}
    </div>
  {/if}
{/if}

<style>
  .gone {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    padding: 0 12px;
    overflow: hidden;
  }
  .old:hover {
    background: var(--hover) !important;
  }
  .frame {
    position: relative;
    overflow: hidden;
  }
  .frame.ready {
    cursor: pointer;
  }
  .frame img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
