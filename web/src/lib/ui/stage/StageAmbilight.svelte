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

  const halo = (color: number, a: number, at: string, size: string) =>
    `radial-gradient(${size} at ${at}, ${withAlpha(color, a)} 0%, ${withAlpha(color, a * 0.6)} 30%, ${withAlpha(color, a * 0.22)} 60%, transparent 100%)`;
</script>

{#if s.ambilight || stage.cinema_mode}
  <div class="ambi-wrap" style="opacity:{enabled ? 1 : 0}" aria-hidden="true">
    <div class="glow" style="background:{halo(z.top, strength, '50% 0%', '46% 150px')}"></div>
    <div class="glow" style="background:{halo(z.bottom, strength * 0.95, '50% 100%', '46% 150px')}"></div>
    <div class="glow" style="background:{halo(z.left, strength * 0.9, '0% 50%', '170px 42%')}"></div>
    <div class="glow" style="background:{halo(z.right, strength * 0.9, '100% 50%', '170px 42%')}"></div>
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
    inset: 0;
  }
</style>
