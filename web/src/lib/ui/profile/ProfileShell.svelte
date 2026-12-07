<!-- The frame shared by the big dialogs (`shell.rs`): the dimmed, softly blurred backdrop, and a wide
     window like Discord's with a categorized column on the left (`nav`) and the page on the right. -->
<script lang="ts">
  import { mobileShell, shellOpened } from '../../mobileShell.svelte';
  shellOpened();
  import { snap } from '../../snap';
  let snapShift = $state('0px 0px');
  import type { Snippet } from 'svelte';
  import { app } from '../../state.svelte';
  import { easeOutQuint } from '../../anim.svelte';
  import { profile } from '../../profile.svelte';
  import { rad, rgb, rgba, contentSolid, channelSolid, withAlpha } from '../../theme';
  import { elevationCss } from '../../style';
  import { frostCss } from '../../shell';

  let {
    anim,
    onclose,
    nav,
    children,
  }: { anim: number; onclose: () => void; nav: Snippet; children: Snippet } = $props();

  const p = $derived(app.palette);
  const eased = $derived(easeOutQuint(anim));
  /** How much the app behind a dialog is blurred, and how much a dialog's glass blurs. */
  const SCRIM_BLUR = 7;
  const GLASS_BLUR = 30;
  const NAV_W = 248;
</script>

<!-- The backdrop (`profile-modal-backdrop`): a press on it closes the dialog. -->
<div
  class="inset0"
  role="presentation"
  onmousedown={(e) => app.profile_open && e.button === 0 && onclose()}
  style="background:{withAlpha(0, 0.36 * anim)};display:flex;align-items:center;justify-content:center;pointer-events:{app.profile_open ? 'auto' : 'none'}"
>
  <div class="inset0" style="opacity:{eased};backdrop-filter:{frostCss(SCRIM_BLUR)};-webkit-backdrop-filter:{frostCss(SCRIM_BLUR)};pointer-events:none"></div>
  <!-- `shell::frame` -->
  <div
    class="rel shell-frame"
    class:mobile={app.mobile}
    class:page={mobileShell.page}
    use:snap={{ moves: eased, set: (t) => (snapShift = t) }}
    role="presentation"
    onmousedown={(e) => e.stopPropagation()}
    style="translate:{snapShift};transform:translate3d(0, {(1 - eased) * 18}px, 0) scale({0.978 + 0.022 * eased});opacity:{eased};width:1160px;max-width:94%;height:92%;max-height:980px;border-radius:{rad(16)}px;overflow:hidden;background:{withAlpha(contentSolid(p), 0.58)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.2)};display:flex;color:{rgb(p.text)};isolation:isolate;will-change:transform"
  >
    <div
      class="abs"
      style="inset:1px;z-index:-1;border-radius:{Math.max(rad(16) - 1, 0)}px;backdrop-filter:{frostCss(GLASS_BLUR)};-webkit-backdrop-filter:{frostCss(GLASS_BLUR)};pointer-events:none"
    ></div>
    <!-- `shell::nav`: the left column; the selected item's highlight slides to it. -->
    <div
      class="scroll-y rel shell-nav"
      style="width:{NAV_W}px;height:100%;padding:12px 10px;display:flex;flex-direction:column;gap:2px;flex-shrink:0;border-radius:{rad(16)}px 0 0 {rad(16)}px;background:{withAlpha(channelSolid(p), 0.32)};border-right:1px solid {rgba(p.glass_border)}"
    >
      {#if profile.nav_at}
        {@const [left, right, top, bottom] = profile.nav_at}
        <div
          class="abs"
          style="left:0;top:0;transform:translate3d({left}px, {top}px, 0);width:{Math.max(right - left, 0)}px;height:{Math.max(bottom - top, 0)}px;border-radius:{rad(8)}px;background:{withAlpha(p.accent, 0.18)};will-change:transform"
        >
          <div class="abs" style="left:-10px;top:8px;bottom:8px;width:3px;border-radius:0 3px 3px 0;background:{rgb(p.accent)}"></div>
        </div>
      {/if}
      {@render nav()}
    </div>
    {@render children()}
  </div>
</div>
