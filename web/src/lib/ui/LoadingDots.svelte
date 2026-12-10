<!-- Three bouncing dots (`widgets::loading_dots`). -->
<script lang="ts">
  import { clock, pulseValue, useClock } from '../anim.svelte';
  import { withAlpha } from '../theme';
  let { color, style = '' }: { color: number; style?: string } = $props();
  useClock();
  const HZ = 1.4;
</script>

<div style="display:flex;align-items:center;gap:4px;{style}">
  {#each [0, 1, 2] as i (i)}
    {@const phase = pulseValue(clock.t - i * 0.16, HZ)}
    <div style="width:5px;height:5px;transform:translate3d(0,{-phase * 4}px,0);border-radius:9999px;background:{withAlpha(color, 0.35 + phase * 0.65)}"></div>
  {/each}
</div>
