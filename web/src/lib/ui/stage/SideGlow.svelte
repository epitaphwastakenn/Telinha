<script lang="ts">
  import { ambilight } from '../../ambilight.svelte';
  import { app } from '../../state.svelte';
  import { withAlpha } from '../../theme';

  let { side }: { side: 'left' | 'right' } = $props();

  const s = $derived(app.settings);
  const z = $derived(ambilight.zones);
  const on = $derived(s.ambilight && z.active && !app.fullscreen);
  const strength = $derived.by(() => {
    if (!on) return 0;
    const base = Math.min(Math.max(s.ambilight_intensity ?? 105, 20), 200) / 100;
    return Math.min(0.55, 0.3 * base * (0.35 + 0.65 * z.energy));
  });
  const edge = $derived(side === 'left' ? z.left : z.right);
</script>

{#if s.ambilight}
  <div class="glow" class:right={side === 'right'} style="opacity:{on ? 1 : 0}" aria-hidden="true">
    <div class="edge" style="background-color:{withAlpha(edge, strength)}"></div>
    <div class="wash" style="background-color:{withAlpha(z.primary, strength * 0.22)}"></div>
  </div>
{/if}

<style>
  .glow {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
    transition: opacity 0.6s ease;
  }
  .edge,
  .wash {
    position: absolute;
    inset: 0;
    transition: background-color 0.55s linear;
    will-change: background-color;
  }
  .edge {
    -webkit-mask-image: linear-gradient(270deg, #000 0%, rgb(0 0 0 / 0.42) 38%, transparent 100%);
    mask-image: linear-gradient(270deg, #000 0%, rgb(0 0 0 / 0.42) 38%, transparent 100%);
  }
  .right .edge {
    -webkit-mask-image: linear-gradient(90deg, #000 0%, rgb(0 0 0 / 0.42) 38%, transparent 100%);
    mask-image: linear-gradient(90deg, #000 0%, rgb(0 0 0 / 0.42) 38%, transparent 100%);
  }
</style>
