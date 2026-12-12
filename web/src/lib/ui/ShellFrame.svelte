<!-- The dialog window (`shell::frame`): fills most of the app, up to a comfortable reading
     size, with frosted glass behind its translucent surface. `anim` 0..1 drives the rise and
     the glass; `opacity` replaces the fade (Settings fades with the "peek" too). -->
<script lang="ts">
  import { mobileShell, shellOpened } from '../mobileShell.svelte';
  shellOpened();
  import type { Snippet } from 'svelte';
  import { app } from '../state.svelte';
  import { easeOutQuint } from '../anim.svelte';
  import { contentSolid, rad, rgb, rgba, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import { GLASS_BLUR } from '../shell';
  import Frost from './Frost.svelte';
  import { snap } from '../snap';

  let {
    anim,
    opacity = undefined,
    children,
  }: { anim: number; opacity?: number; children: Snippet } = $props();

  const p = $derived(app.palette);
  const eased = $derived(easeOutQuint(anim));
  const shownOpacity = $derived(opacity ?? eased);
  let shift = $state('0px 0px');
</script>

<!-- The glass and the surface are siblings: an element with `opacity` below 1 would hide the
     app from the glass's backdrop filter. -->
<div
  class="frame shell-frame"
  class:mobile={app.layout.mobile}
  class:page={mobileShell.page}
  role="presentation"
  use:snap={{ moves: eased, set: (t) => (shift = t) }}
  onpointerdown={(e) => e.stopPropagation()}
  style="translate:{shift};transform:translate3d(0, {(1 - eased) * 18}px, 0) scale({0.978 + 0.022 * eased});border-radius:{rad(16)}px;will-change:transform"
>
  <Frost blur={GLASS_BLUR} opacity={shownOpacity} radius={rad(16) - 1} inset={1} />
  <div
    class="surface"
    style="opacity:{shownOpacity};border-radius:{rad(16)}px;background:{withAlpha(contentSolid(p), 0.58)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.2)};color:{rgb(p.text)}"
  >
    {@render children()}
  </div>
</div>

<style>
  .frame {
    position: relative;
    flex-shrink: 0;
    width: 1160px;
    max-width: 94%;
    height: 92%;
    max-height: 980px;
  }
  .surface {
    position: absolute;
    inset: 0;
    overflow: hidden;
    display: flex;
  }
</style>
