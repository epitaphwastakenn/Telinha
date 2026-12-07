<!-- 4-Zone Floating Ambilight Halo behind the Stage (`StageBody.svelte`):
     Projects smooth top/bottom/left/right edge light sampled from the live video stream
     (or theme hues), interpolated continuously on the GPU via CSS transitions. -->
<script lang="ts">
  import { ambilight } from '../../ambilight.svelte';
  import { app } from '../../state.svelte';
  import { stage } from '../../stage.svelte';
  import { withAlpha } from '../../theme';

  const s = $derived(app.settings);
  const z = $derived(ambilight.zones);
  const enabled = $derived((s.ambilight || stage.cinema_mode) && z.active);
  const strength = $derived.by(() => {
    if (!enabled) return 0;
    const base = Math.min(Math.max(s.ambilight_intensity ?? 105, 20), 200) / 100;
    const cinema = stage.cinema_mode ? 1.38 : 1;
    return Math.min(0.92, 0.42 * base * cinema * (0.35 + 0.65 * z.energy));
  });
</script>

{#if s.ambilight || stage.cinema_mode}
  <div class="ambi-wrap" style="opacity:{enabled ? 1 : 0}" aria-hidden="true">
    <div class="glow top" style="background:{withAlpha(z.top, strength)}"></div>
    <div class="glow bottom" style="background:{withAlpha(z.bottom, strength * 0.95)}"></div>
    <div class="glow left" style="background:{withAlpha(z.left, strength * 0.9)}"></div>
    <div class="glow right" style="background:{withAlpha(z.right, strength * 0.9)}"></div>
  </div>
{/if}

<style>
  .ambi-wrap {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
    z-index: 0;
    transition: opacity 0.45s ease;
  }
  .glow {
    position: absolute;
    border-radius: 9999px;
    filter: blur(54px);
    will-change: background-color;
    transition: background-color 0.55s linear;
  }
  .glow.top {
    top: -36px;
    left: 10%;
    right: 10%;
    height: 150px;
  }
  .glow.bottom {
    bottom: -36px;
    left: 10%;
    right: 10%;
    height: 150px;
  }
  .glow.left {
    left: -40px;
    top: 12%;
    bottom: 12%;
    width: 170px;
  }
  .glow.right {
    right: -40px;
    top: 12%;
    bottom: 12%;
    width: 170px;
  }
</style>
