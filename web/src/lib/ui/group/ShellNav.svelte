<!-- The dialog's left column (`shell::nav`) with the highlight that springs to the selected
     item (`motion::Slider`, front edges at 1100, back edges at 420). Items mark the
     selected one with `data-nav-on` (`ShellNavItem`). -->
<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { animating, onFrame, spring } from '../../anim.svelte';
  import { app } from '../../state.svelte';
  import { channelSolid, rad, rgb, rgba, withAlpha } from '../../theme';

  const NAV_W = 248;
  /** How bouncy the highlights are: under 1 they overshoot and settle back. */
  const SLIDER_DAMPING = 0.58;
  const LEADING = 1100;
  const TRAILING = 420;

  let { watch = null, children }: { watch?: unknown; children: Snippet } = $props();
  const p = $derived(app.palette);
  let nav = $state<HTMLDivElement>();
  /** Where the highlight's left, right, top and bottom have got to, relative to the nav. */
  let box = $state<number[] | null>(null);
  let target: number[] | null = null;
  let at = [0, 0, 0, 0];
  let speed = [0, 0, 0, 0];

  function pair(low: number, high: number, to: [number, number], dt: number) {
    const forward = to[0] + to[1] > at[low] + at[high];
    const [lowK, highK] = forward ? [TRAILING, LEADING] : [LEADING, TRAILING];
    [at[low], speed[low]] = spring(at[low], speed[low], to[0], lowK, SLIDER_DAMPING, dt);
    [at[high], speed[high]] = spring(at[high], speed[high], to[1], highK, SLIDER_DAMPING, dt);
  }

  let sized: ResizeObserver | null = null;
  let watched: HTMLElement | null = null;

  function measure() {
    const item = nav?.querySelector<HTMLElement>('[data-nav-on]') ?? null;
    if (item !== watched) {
      if (watched) sized?.unobserve(watched);
      if (item) sized?.observe(item);
      watched = item;
    }
    target = item ? [item.offsetLeft, item.offsetLeft + item.offsetWidth, item.offsetTop, item.offsetTop + item.offsetHeight] : null;
    animating();
  }

  function step(dt: number) {
    const to = target;
    if (!to) {
      if (box) box = null;
      return;
    }
    if (!box) {
      // Nothing to slide from: it appears in place.
      at = [...to];
      speed = [0, 0, 0, 0];
    } else {
      pair(0, 1, [to[0], to[1]], dt);
      pair(2, 3, [to[2], to[3]], dt);
    }
    if (!box || box.some((v, i) => v !== at[i])) box = [...at];
  }

  onMount(() => {
    const node = nav!;
    sized = new ResizeObserver(measure);
    sized.observe(node);
    const marks = new MutationObserver(measure);
    marks.observe(node, { subtree: true, childList: true, attributes: true, attributeFilter: ['data-nav-on'] });
    measure();
    const stop = onFrame(step);
    return () => {
      stop();
      sized?.disconnect();
      sized = null;
      watched = null;
      marks.disconnect();
    };
  });
  $effect(() => {
    void watch;
    measure();
  });
</script>

<div
  bind:this={nav}
  class="nav scroll-y shell-nav"
  style="width:{NAV_W}px;border-top-left-radius:{rad(16)}px;border-bottom-left-radius:{rad(16)}px;background:{withAlpha(channelSolid(p), 0.32)};border-right:1px solid {rgba(p.glass_border)}"
>
  {#if box}
    <div
      class="abs"
      style="left:{box[0]}px;top:{box[2]}px;width:{Math.max(box[1] - box[0], 0)}px;height:{Math.max(box[3] - box[2], 0)}px;border-radius:{rad(8)}px;background:{withAlpha(p.accent, 0.18)}"
    >
      <div class="abs" style="left:-10px;top:8px;bottom:8px;width:3px;border-radius:0 3px 3px 0;background:{rgb(p.accent)}"></div>
    </div>
  {/if}
  {@render children()}
</div>

<style>
  .nav {
    position: relative;
    flex-shrink: 0;
    height: 100%;
    padding: 12px 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
</style>
