<!-- The left column of a big dialog (`shell::nav`); its first child is usually `ShellNavHeader`.
     The selected `ShellNavItem` (given the same `nav`) is where the highlight springs to. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../state.svelte';
  import type { NavSlider } from '../navSlider.svelte';
  import { channelSolid, rad, rgb, rgba, withAlpha } from '../theme';
  import { NAV_W } from '../shell';

  let { nav, children }: { nav: NavSlider; children: Snippet } = $props();
  const p = $derived(app.palette);
  const css = $derived(nav.slider.css);
</script>

<div
  class="nav scroll-y shell-nav"
  use:nav.origin
  style="width:{NAV_W}px;border-radius:{rad(16)}px 0 0 {rad(16)}px;background:{withAlpha(channelSolid(p), 0.32)};border-right:1px solid {rgba(p.glass_border)}"
>
  {#if css}
    <div style="{css}border-radius:{rad(8)}px;background:{withAlpha(p.accent, 0.18)}">
      <div class="bar" style="background:{rgb(p.accent)}"></div>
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
  .bar {
    position: absolute;
    left: -10px;
    top: 8px;
    bottom: 8px;
    width: 3px;
    border-radius: 0 3px 3px 0;
  }
</style>
