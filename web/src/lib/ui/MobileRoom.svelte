<!-- The signed-in layout on a phone: the same pieces as Room, one at a time, like Discord's
     app. The content fills the screen; sliding it right (or the header's menu button)
     shows the groups and channels under it, sliding it left shows the members. -->
<script module lang="ts">
  import { lazy } from '../lazy.svelte';

  const shareView = lazy(() => import('./ShareModal.svelte'));
  const profileEditorView = lazy(() => import('./ProfileEditor.svelte'));
</script>

<script lang="ts">
  import { onDestroy } from 'svelte';
  import { app, isDm, mobilePeek } from '../state.svelte';
  import { stage } from '../stage.svelte';
  import { contentBg, rgb } from '../theme';
  import { animating, onFrame, spring } from '../anim.svelte';
  import ActiveNow from './ActiveNow.svelte';
  import DmProfile from './DmProfile.svelte';
  import FriendsPage from './FriendsPage.svelte';
  import LeftColumn from './LeftColumn.svelte';
  import Members from './Members.svelte';
  import Lazy from './Lazy.svelte';
  import RoomContent from './RoomContent.svelte';

  const p = $derived(app.palette);
  const leftW = $derived(app.layout.viewportW - mobilePeek);
  const rightW = $derived(app.layout.columns.rightW);
  const hasRight = $derived(app.rooms.selected ? !!app.friends.dmPartner() || !isDm(app.rooms.selected) : app.rooms.home);
  const target = $derived(app.layout.mobilePanel === 'left' ? leftW : app.layout.mobilePanel === 'right' && hasRight ? -rightW : 0);

  // Where the content is (px to the right), and how fast it moves.
  let x = $state(0);
  let velocity = 0;
  let drag: { id: number; startX: number; startY: number; from: number; moving: boolean; last: number; at: number; vx: number } | null = null;
  /** A drag just ended: the click it makes must not reach what is under the finger. */
  let swallowClick = false;

  const stop = onFrame((dt) => {
    if (drag?.moving) return;
    // Critically damped: it never swings past, which would flash the other panel.
    [x, velocity] = spring(x, velocity, target, 420, 1, dt);
  });
  onDestroy(stop);

  $effect(() => {
    void target;
    animating();
  });

  // A panel sliding in puts the keyboard away (it belongs to the chat underneath).
  $effect(() => {
    if (app.layout.mobilePanel !== 'none') (document.activeElement as HTMLElement | null)?.blur?.();
  });

  const clampX = (v: number) => Math.min(Math.max(v, hasRight ? -rightW : 0), leftW);

  function begin(id: number, clientX: number, clientY: number, at: number, target: EventTarget | null) {
    // Typing and picking keep their own gestures.
    if (app.window.fullscreen || stage.zoom.gestureOwned) return;
    if ((target as HTMLElement | null)?.closest?.('input, textarea, [contenteditable], .no-swipe')) return;
    drag = { id, startX: clientX, startY: clientY, from: x, moving: false, last: clientX, at, vx: 0 };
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
    app.layout.mobilePanel = best[0];
    animating();
  }

  function swipe(node: HTMLElement) {
    const down = (e: PointerEvent) => {
      if (!e.isPrimary || (e.pointerType === 'mouse' && e.button !== 0)) {
        drag = null;
        return;
      }
      begin(e.pointerId, e.clientX, e.clientY, e.timeStamp, e.target);
    };
    const fresh = (e: PointerEvent) => {
      if (e.isPrimary) stage.zoom.gestureOwned = false;
    };
    const move = (e: PointerEvent) => {
      if (stage.zoom.gestureOwned) {
        if (drag?.moving) end();
        else drag = null;
        return;
      }
      if (drag && e.pointerId === drag.id) moveTo(e.clientX, e.clientY, e.timeStamp);
    };
    const up = (e: PointerEvent) => {
      if (drag && e.pointerId === drag.id) end();
    };
    const cancel = (e: PointerEvent) => {
      if (drag && e.pointerId === drag.id) {
        if (drag.moving) end();
        else drag = null;
      }
    };
    addEventListener('pointerdown', fresh, { capture: true, passive: true });
    node.addEventListener('pointerdown', down, { passive: true });
    addEventListener('pointermove', move, { passive: true });
    addEventListener('pointerup', up, { passive: true });
    addEventListener('pointercancel', cancel, { passive: true });
    return {
      destroy() {
        removeEventListener('pointerdown', fresh, { capture: true });
        node.removeEventListener('pointerdown', down);
        removeEventListener('pointermove', move);
        removeEventListener('pointerup', up);
        removeEventListener('pointercancel', cancel);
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
  class="layout mobile-swipe"
  use:swipe
  onclickcapture={click}
>
  {#if x > 0.5 || app.layout.mobilePanel === 'left'}
    <div class="panel" style="left:0;width:{leftW}px;visibility:{x > 0.5 ? 'visible' : 'hidden'}">
      <LeftColumn />
    </div>
  {/if}
  {#if x < -0.5 || (app.layout.mobilePanel === 'right' && hasRight)}
    <div class="panel" style="right:0;width:{rightW}px;visibility:{x < -0.5 ? 'visible' : 'hidden'}">
      {#if app.rooms.selected}
        {@const partner = app.friends.dmPartner()}
        {#if partner}<DmProfile friend={partner} />
        {:else if !isDm(app.rooms.selected)}<Members />{/if}
      {:else if app.rooms.home}
        <ActiveNow />
      {/if}
    </div>
  {/if}
  <div
    class="content"
    style="translate:{x}px 0;{Math.abs(x) > 0.5 ? 'box-shadow:0 0 28px rgba(0,0,0,0.45);' : ''}"
  >
    {#if Math.abs(x) > 0.5}<div class="inset0" style="background:{rgb(p.base)}"></div>{/if}
    <div class="inset0" style="background:{contentBg(p)}"></div>
    {#if app.rooms.selected}
      <RoomContent />
    {:else if app.rooms.home}
      <div class="grow" style="position:relative;height:100%;display:flex"><FriendsPage /></div>
    {/if}
    {#if Math.abs(x) > 0.5}
      <!-- The strip of content beside an open panel: a tap there slides it back. -->
      <div class="shield" role="presentation" onclick={() => (app.layout.mobilePanel = 'none')}></div>
    {/if}
  </div>
  {#if app.rooms.selected}<Lazy view={shareView} when={app.dialogs.shareOpen || app.dialogs.shareModalAnim > 0.01} />{/if}
  <Lazy view={profileEditorView} when={app.dialogs.profileOpen || app.dialogs.profileAnim > 0.01} />
</div>

<style>
  .layout {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 0;
    /* Clipped, never scrolled: focusing a field behind a panel would slide it all aside. */
    overflow: clip;
    touch-action: pan-y pinch-zoom;
  }
  :global(:where(.mobile-swipe) :where(*:not(input, textarea, [contenteditable], .no-swipe, .no-swipe *))) {
    touch-action: pan-y pinch-zoom;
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
