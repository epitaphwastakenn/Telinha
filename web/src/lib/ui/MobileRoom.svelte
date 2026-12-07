<!-- The signed-in layout on a phone: the same pieces as Room, one at a time, like Discord's
     app. The content fills the screen; sliding it right (or the header's menu button)
     shows the groups and channels under it, sliding it left shows the members. -->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import { app, isDm, MOBILE_PEEK } from '../state.svelte';
  import { contentBg, rgb } from '../theme';
  import { onFrame, spring } from '../anim.svelte';
  import ActiveNow from './ActiveNow.svelte';
  import Backdrop from './Backdrop.svelte';
  import DmProfile from './DmProfile.svelte';
  import FriendsPage from './FriendsPage.svelte';
  import LeftColumn from './LeftColumn.svelte';
  import Members from './Members.svelte';
  import ProfileEditor from './ProfileEditor.svelte';
  import RoomContent from './RoomContent.svelte';
  import ShareModal from './ShareModal.svelte';

  const p = $derived(app.palette);
  const leftW = $derived(app.viewport_w - MOBILE_PEEK);
  const rightW = $derived(app.layout.right_w);
  const hasRight = $derived(app.selected ? !!app.dmPartner() || !isDm(app.selected) : app.home);
  const target = $derived(app.mobile_panel === 'left' ? leftW : app.mobile_panel === 'right' && hasRight ? -rightW : 0);

  // Where the content is (px to the right), and how fast it moves.
  let x = $state(0);
  let velocity = 0;
  let drag: { startX: number; startY: number; from: number; moving: boolean; last: number; at: number; vx: number } | null = null;
  /** A drag just ended: the click it makes must not reach what is under the finger. */
  let swallowClick = false;

  const stop = onFrame((dt) => {
    if (drag?.moving) return;
    // Critically damped: it never swings past, which would flash the other panel.
    [x, velocity] = spring(x, velocity, target, 420, 1, dt);
  });
  onDestroy(stop);

  // A panel sliding in puts the keyboard away (it belongs to the chat underneath).
  $effect(() => {
    if (app.mobile_panel !== 'none') (document.activeElement as HTMLElement | null)?.blur?.();
  });

  const clampX = (v: number) => Math.min(Math.max(v, hasRight ? -rightW : 0), leftW);

  // The gesture, from a finger (touch events: Android's web view keeps sending those once
  // a slide has begun, and the page's scroll can be held off) or the mouse (the preview).
  function begin(clientX: number, clientY: number, at: number, target: EventTarget | null) {
    // Typing and picking keep their own gestures.
    if ((target as HTMLElement | null)?.closest?.('input, textarea, [contenteditable], .no-swipe')) return;
    drag = { startX: clientX, startY: clientY, from: x, moving: false, last: clientX, at, vx: 0 };
  }

  /** True while the finger slides the content (its scrolling is to be held off). */
  function moveTo(clientX: number, clientY: number, at: number): boolean {
    if (!drag) return false;
    const dx = clientX - drag.startX;
    const dy = clientY - drag.startY;
    if (!drag.moving) {
      // Sideways first: a slide. Up or down first: a scroll, and it stays one.
      if (Math.abs(dy) > 8 && Math.abs(dy) >= Math.abs(dx)) {
        drag = null;
        return false;
      }
      if (Math.abs(dx) < 8) return false;
      drag.moving = true;
      (document.activeElement as HTMLElement | null)?.blur?.();
    }
    const dt = Math.max(at - drag.at, 1) / 1000;
    drag.vx = drag.vx * 0.4 + ((clientX - drag.last) / dt) * 0.6;
    drag.last = clientX;
    drag.at = at;
    x = clampX(drag.from + dx);
    return true;
  }

  function end() {
    if (!drag) return;
    const moved = drag.moving;
    const from = drag.from;
    // A finger that stopped before lifting throws nothing.
    const vx = performance.now() - drag.at > 90 ? 0 : drag.vx;
    drag = null;
    if (!moved) return;
    swallowClick = true;
    setTimeout(() => (swallowClick = false), 0);
    velocity = vx;
    // A fling goes the way it was thrown; a slow drag settles where it is closest. From
    // where it started, past a fifth of the way already counts.
    const stops: ['left' | 'none' | 'right', number][] = [['left', leftW], ['none', 0]];
    if (hasRight) stops.push(['right', -rightW]);
    const aim = Math.abs(vx) > 400 ? x + Math.sign(vx) * leftW : from + (x - from) * 2.5;
    let best = stops[0];
    for (const s of stops) if (Math.abs(s[1] - aim) < Math.abs(best[1] - aim)) best = s;
    // A fling never skips over the content to the other panel.
    if (best[1] !== 0 && x !== 0 && Math.sign(best[1]) !== Math.sign(x)) best = ['none', 0];
    app.mobile_panel = best[0];
  }

  function swipe(node: HTMLElement) {
    const touchStart = (e: TouchEvent) => {
      if (e.touches.length === 1) begin(e.touches[0].clientX, e.touches[0].clientY, e.timeStamp, e.target);
      else drag = null;
    };
    const touchMove = (e: TouchEvent) => {
      const t = e.touches[0];
      if (t && moveTo(t.clientX, t.clientY, e.timeStamp) && e.cancelable) e.preventDefault();
    };
    const mouseDown = (e: PointerEvent) => {
      if (e.pointerType === 'mouse' && e.button === 0) begin(e.clientX, e.clientY, e.timeStamp, e.target);
    };
    const mouseMove = (e: PointerEvent) => {
      if (e.pointerType === 'mouse') moveTo(e.clientX, e.clientY, e.timeStamp);
    };
    const mouseUp = (e: PointerEvent) => {
      if (e.pointerType === 'mouse') end();
    };
    node.addEventListener('touchstart', touchStart, { passive: true });
    node.addEventListener('touchmove', touchMove, { passive: false });
    node.addEventListener('touchend', end);
    node.addEventListener('touchcancel', end);
    node.addEventListener('pointerdown', mouseDown);
    addEventListener('pointermove', mouseMove);
    addEventListener('pointerup', mouseUp);
    return {
      destroy() {
        node.removeEventListener('touchstart', touchStart);
        node.removeEventListener('touchmove', touchMove);
        node.removeEventListener('touchend', end);
        node.removeEventListener('touchcancel', end);
        node.removeEventListener('pointerdown', mouseDown);
        removeEventListener('pointermove', mouseMove);
        removeEventListener('pointerup', mouseUp);
      },
    };
  }

  function click(e: MouseEvent) {
    if (swallowClick) {
      e.stopPropagation();
      e.preventDefault();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="layout"
  use:swipe
  onclickcapture={click}
>
  <div class="panel" style="left:0;width:{leftW}px;visibility:{x > 0.5 ? 'visible' : 'hidden'}">
    <LeftColumn />
  </div>
  <div class="panel" style="right:0;width:{rightW}px;visibility:{x < -0.5 ? 'visible' : 'hidden'}">
    {#if app.selected}
      {@const partner = app.dmPartner()}
      {#if partner}<DmProfile friend={partner} />
      {:else if !isDm(app.selected)}<Members />{/if}
    {:else if app.home}
      <ActiveNow />
    {/if}
  </div>
  <div
    class="content"
    style="translate:{x}px 0;{Math.abs(x) > 0.5 ? 'box-shadow:0 0 28px rgba(0,0,0,0.45);' : ''}"
  >
    <!-- Its own copy of what is behind the glass, on the solid base, so the panel it slides
         over never shows through it; held still on the screen as the content slides, so it is the same picture
         as the one behind the panels. -->
    <div class="inset0" style="overflow:clip;background:{rgb(p.base)}">
      <div class="inset0" style="translate:{-x}px 0"><Backdrop /></div>
    </div>
    <div class="inset0" style="background:{contentBg(p)}"></div>
    {#if app.selected}
      <RoomContent />
    {:else if app.home}
      <div class="grow" style="position:relative;height:100%;display:flex"><FriendsPage /></div>
    {/if}
    {#if Math.abs(x) > 0.5}
      <!-- The strip of content beside an open panel: a tap there slides it back. -->
      <div class="shield" role="presentation" onclick={() => (app.mobile_panel = 'none')}></div>
    {/if}
  </div>
  {#if app.selected}<ShareModal />{/if}
  <ProfileEditor />
</div>

<style>
  .layout {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 0;
    /* Clipped, never scrolled: focusing a field behind a panel would slide it all aside. */
    overflow: clip;
    touch-action: pan-y;
  }
  .panel {
    position: absolute;
    top: 0;
    bottom: 0;
    display: flex;
  }
  .panel > :global(*) {
    flex: 1 1 0%;
    min-width: 0;
  }
  .content {
    position: absolute;
    inset: 0;
    display: flex;
    will-change: translate;
  }
  .shield {
    position: absolute;
    inset: 0;
    z-index: 10;
  }
</style>
