<script lang="ts">
  import { app } from '../../state.svelte';
  import { line } from '../../icons';
  import { watchCamera } from '../../rtcViewer';
  import { avatarVersion, stage } from '../../stage.svelte';
  import type { StreamInfo } from '../../types';
  import { tip } from '../../tooltip.svelte';
  import Avatar from '../Avatar.svelte';
  import LineIcon from '../LineIcon.svelte';

  let { stream, tileW, tileH }: { stream: StreamInfo; tileW: number; tileH: number } = $props();

  const margin = 12;
  const chip = 34;
  const camera = stage.camera;
  const id = $derived(stream.user_id);
  const isMe = $derived(app.account.me() === id);
  const prefs = $derived(camera.bubble);
  const touch = $derived(app.layout.mobile);
  const side = $derived(Math.min(tileW, tileH));
  const smallest = $derived(Math.min(touch ? 64 : 72, Math.max(40, side * 0.3)));
  const largest = $derived(Math.max(smallest, side * 0.62));
  const diameter = $derived(Math.min(largest, Math.max(smallest, prefs.size * side)));
  const box = $derived(prefs.collapsed ? chip : diameter);
  const left = $derived(margin + prefs.x * Math.max(0, tileW - box - margin * 2));
  const top = $derived(margin + prefs.y * Math.max(0, tileH - box - margin * 2));
  const trackKey = $derived(`${stream.camera_session_id}/${stream.camera_track}`);
  const room = $derived(app.rooms.watchRooms[id] ?? null);

  let remote = $state.raw<MediaStream | null>(null);
  let video = $state<HTMLVideoElement>();
  let playing = $state(false);
  let hovered = $state(false);
  let tapped = $state(false);
  let dragging = $state(false);
  let resizing = $state(false);
  const source = $derived(isMe ? camera.local : remote);
  const tools = $derived(hovered || tapped || dragging || resizing);

  $effect(() => {
    void trackKey;
    if (isMe || prefs.collapsed || stage.watch.away || !room) return;
    const stop = watchCamera(room, id, (next) => (remote = next));
    return () => {
      stop();
      remote = null;
    };
  });

  $effect(() => {
    const el = video;
    const next = source;
    if (!el) return;
    if (el.srcObject !== next) {
      playing = false;
      el.srcObject = next;
      if (next) el.play().catch(() => {});
    }
  });

  $effect(() => {
    if (!tapped) return;
    const timer = setTimeout(() => (tapped = false), 3500);
    return () => clearTimeout(timer);
  });

  let grab: { x: number; y: number; left: number; top: number; moved: boolean } | null = null;

  function dragStart(e: PointerEvent) {
    if (e.button !== 0) return;
    e.stopPropagation();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    grab = { x: e.clientX, y: e.clientY, left, top, moved: false };
  }

  function dragMove(e: PointerEvent) {
    if (!grab) return;
    const dx = e.clientX - grab.x;
    const dy = e.clientY - grab.y;
    if (!grab.moved && Math.hypot(dx, dy) < 5) return;
    grab.moved = true;
    dragging = true;
    const freeX = Math.max(1, tileW - box - margin * 2);
    const freeY = Math.max(1, tileH - box - margin * 2);
    prefs.x = Math.min(1, Math.max(0, (grab.left + dx - margin) / freeX));
    prefs.y = Math.min(1, Math.max(0, (grab.top + dy - margin) / freeY));
  }

  function dragEnd(e: PointerEvent, cancelled = false) {
    const moved = grab?.moved ?? false;
    if (!grab) return;
    grab = null;
    dragging = false;
    if (moved) camera.saveBubble();
    else if (!cancelled) tap(e);
  }

  function tap(e: PointerEvent) {
    if (prefs.collapsed) setCollapsed(false);
    else if (e.pointerType !== 'mouse') tapped = !tapped;
  }

  function setCollapsed(collapsed: boolean) {
    prefs.collapsed = collapsed;
    tapped = false;
    camera.saveBubble();
  }

  let pull: { cx: number; cy: number } | null = null;

  function resizeStart(e: PointerEvent) {
    if (e.button !== 0) return;
    e.stopPropagation();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const rect = (e.currentTarget as HTMLElement).parentElement!.getBoundingClientRect();
    pull = { cx: rect.left + rect.width / 2, cy: rect.top + rect.height / 2 };
    resizing = true;
  }

  function resizeMove(e: PointerEvent) {
    if (!pull || side <= 0) return;
    const wanted = Math.hypot(e.clientX - pull.cx, e.clientY - pull.cy) * 2;
    prefs.size = Math.min(1, Math.min(largest, Math.max(smallest, wanted)) / side);
  }

  function resizeEnd() {
    if (!pull) return;
    pull = null;
    resizing = false;
    camera.saveBubble();
  }

  function wheel(e: WheelEvent) {
    if (prefs.collapsed || side <= 0) return;
    e.preventDefault();
    e.stopPropagation();
    const wanted = diameter * (e.deltaY < 0 ? 1.1 : 1 / 1.1);
    prefs.size = Math.min(1, Math.min(largest, Math.max(smallest, wanted)) / side);
    camera.saveBubble();
  }

  const quiet = (e: Event) => e.stopPropagation();
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  class="bubble"
  class:collapsed={prefs.collapsed}
  class:moving={dragging || resizing}
  onpointerdown={dragStart}
  onpointermove={dragMove}
  onpointerup={(e) => dragEnd(e)}
  onpointercancel={(e) => dragEnd(e, true)}
  onpointerenter={(e) => e.pointerType === 'mouse' && (hovered = true)}
  onpointerleave={() => (hovered = false)}
  onmousedown={quiet}
  onclick={quiet}
  ondblclick={quiet}
  oncontextmenu={(e) => {
    e.preventDefault();
    e.stopPropagation();
  }}
  onwheel={wheel}
  use:tip={prefs.collapsed ? `Mostrar a câmera de ${stream.display_name}` : null}
  style="left:{left}px;top:{top}px;width:{box}px;height:{box}px"
>
  {#if prefs.collapsed}
    <LineIcon name={line.VIDEO} size={16} color="#ffffff" />
  {:else}
    <div class="lens">
      {#if !playing}
        <div class="waiting"><Avatar user={id} version={avatarVersion(id)} size={Math.round(diameter * 0.5)} /></div>
      {/if}
      <video
        bind:this={video}
        autoplay
        muted
        playsinline
        onplaying={() => (playing = true)}
        style="opacity:{playing ? 1 : 0};{isMe && camera.mirrored ? 'transform:scaleX(-1);' : ''}"
      ></video>
    </div>
    <div class="tools" class:shown={tools}>
      {#if isMe && camera.canSwitch}
        <div
          class="tool"
          role="button"
          tabindex="-1"
          use:tip={touch ? 'Virar a câmera' : 'Trocar de câmera'}
          onpointerdown={quiet}
          onkeydown={() => {}}
          onclick={(e) => {
            e.stopPropagation();
            void camera.switchCamera();
          }}
        >
          <LineIcon name={line.SWITCH_CAMERA} size={14} color="#ffffff" />
        </div>
      {/if}
      <div
        class="tool"
        role="button"
        tabindex="-1"
        use:tip={isMe ? 'Esconder a prévia da sua câmera (ela continua ligada)' : 'Esconder esta câmera'}
        onpointerdown={quiet}
        onkeydown={() => {}}
        onclick={(e) => {
          e.stopPropagation();
          setCollapsed(true);
        }}
      >
        <LineIcon name={line.MINUS} size={14} color="#ffffff" />
      </div>
    </div>
    <div
      class="grip"
      class:shown={tools}
      class:touch
      onpointerdown={resizeStart}
      onpointermove={resizeMove}
      onpointerup={resizeEnd}
      onpointercancel={resizeEnd}
    ></div>
  {/if}
</div>

<style>
  .bubble {
    position: absolute;
    z-index: 2;
    border-radius: 9999px;
    cursor: grab;
    touch-action: none;
    user-select: none;
    -webkit-user-select: none;
    transition:
      width 160ms ease-out,
      height 160ms ease-out;
  }
  .bubble.moving {
    cursor: grabbing;
    transition: none;
  }
  .bubble.collapsed {
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    background: rgb(0 0 0 / 0.55);
    box-shadow: 0 0 0 1px rgb(255 255 255 / 0.22);
  }
  .bubble.collapsed:hover {
    background: rgb(0 0 0 / 0.75);
  }
  .lens {
    position: absolute;
    inset: 0;
    border-radius: 9999px;
    overflow: hidden;
    background: #101014;
    box-shadow:
      0 0 0 2px rgb(255 255 255 / 0.9),
      0 8px 26px rgb(0 0 0 / 0.5);
  }
  .lens video {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    pointer-events: none;
    transition: opacity 200ms ease-out;
  }
  .waiting {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    opacity: 0.7;
  }
  .tools {
    position: absolute;
    top: -4px;
    right: -4px;
    display: flex;
    gap: 4px;
    opacity: 0;
    pointer-events: none;
    transition: opacity 140ms ease-out;
  }
  .tools.shown {
    opacity: 1;
    pointer-events: auto;
  }
  .tool {
    width: 26px;
    height: 26px;
    border-radius: 9999px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    background: rgb(0 0 0 / 0.7);
    box-shadow: 0 0 0 1px rgb(255 255 255 / 0.22);
  }
  .tool:hover {
    background: rgb(0 0 0 / 0.9);
  }
  .grip {
    position: absolute;
    right: 8%;
    bottom: 8%;
    width: 16px;
    height: 16px;
    margin: -4px;
    border-radius: 9999px;
    cursor: nwse-resize;
    touch-action: none;
    background: #ffffff;
    box-shadow: 0 1px 6px rgb(0 0 0 / 0.55);
    opacity: 0;
    pointer-events: none;
    transition: opacity 140ms ease-out;
  }
  .grip.touch {
    width: 24px;
    height: 24px;
    margin: -8px;
  }
  .grip.shown {
    opacity: 1;
    pointer-events: auto;
  }
</style>
