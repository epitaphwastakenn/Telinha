<!-- The big dialog's backdrop and window (`shell::scrim`, `scrim_color` and `shell::frame`):
     the app behind it dimmed and softly blurred, a wide glass window over it. The frame's
     children (the nav column and the page) go in the default slot. -->
<script lang="ts">
  import { mobileShell, shellOpened } from '../../mobileShell.svelte';
  shellOpened();
  import { snap } from '../../snap';
  let snapShift = $state('0px 0px');
  import type { Snippet } from 'svelte';
  import { app } from '../../state.svelte';
  import { easeOutQuint } from '../../anim.svelte';
  import { contentSolid, rad, rgb, rgba, withAlpha } from '../../theme';
  import { elevationCss } from '../../style';
  import { frostCss } from '../../shell';

  /** How much the app behind a dialog is blurred, and how much a dialog's glass blurs. */
  const SCRIM_BLUR = 7;
  const GLASS_BLUR = 30;

  let { anim, open = true, onclose, z = 1250, children }: { anim: number; open?: boolean; onclose: () => void; z?: number; children: Snippet } = $props();
  const p = $derived(app.palette);
  const eased = $derived(easeOutQuint(anim));
</script>

<div
  class="backdrop"
  role="presentation"
  data-group-dialog
  data-shell-backdrop
  onmousedown={(e) => open && e.button === 0 && onclose()}
  style="z-index:{z};background:{withAlpha(0, 0.36 * anim)};pointer-events:{open ? 'auto' : 'none'}"
>
  <!-- `shell::scrim`: constant blur faded via GPU opacity. -->
  <div class="inset0" style="opacity:{eased};backdrop-filter:{frostCss(SCRIM_BLUR)};-webkit-backdrop-filter:{frostCss(SCRIM_BLUR)};pointer-events:none"></div>
  <div class="slot shell-frame" class:mobile={app.mobile} class:page={mobileShell.page} role="presentation" onmousedown={(e) => e.stopPropagation()} style="transform:translate3d(0, {(1 - eased) * 18}px, 0) scale({0.978 + 0.022 * eased});will-change:transform">
    <!-- `shell::glass`: the window's frosted glass, inset from the border. -->
    <div
      class="abs"
      style="inset:1px;border-radius:{rad(16) - 1}px;opacity:{eased};backdrop-filter:{frostCss(GLASS_BLUR)};-webkit-backdrop-filter:{frostCss(GLASS_BLUR)};pointer-events:none"
    ></div>
    <div
      class="frame"
      use:snap={{ moves: eased, set: (t) => (snapShift = t) }}
      style="translate:{snapShift};opacity:{eased};border-radius:{rad(16)}px;background:{withAlpha(contentSolid(p), 0.58)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.2)};color:{rgb(p.text)}"
    >
      {@render children()}
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: absolute;
    top: 40px;
    left: 0;
    right: 0;
    bottom: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .slot {
    position: relative;
    flex-shrink: 0;
    width: 1160px;
    max-width: 94%;
    height: 92%;
    max-height: 980px;
  }
  .frame {
    position: absolute;
    inset: 0;
    overflow: hidden;
    display: flex;
  }
</style>
