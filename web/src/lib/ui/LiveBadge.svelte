<!-- Pulsing "live" pill (`widgets::live_badge`). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { clock, pulseValue, useClock } from '../anim.svelte';
  import { rad, rgb, ts, withAlpha } from '../theme';
  import { glowCss } from '../style';
  let { label, hz = 0.8 }: { label: string; hz?: number } = $props();
  useClock();
  const p = $derived(app.palette);
  const pulse = $derived(pulseValue(clock.t, hz));
</script>

<div
  class="noshrink"
  style="display:flex;align-items:center;gap:5px;padding:0 7px;height:18px;border-radius:{rad(5)}px;background:{withAlpha(p.danger, 0.16 + pulse * 0.08)};border:1px solid {withAlpha(p.danger, 0.35 + pulse * 0.25)}"
>
  <div style="width:6px;height:6px;border-radius:9999px;background:{rgb(p.danger)};box-shadow:{glowCss(p.danger, 0.4 + pulse * 0.5, 6)}"></div>
  <div style="font-size:{ts(9)}px;font-weight:700;color:{rgb(p.danger)}">{label}</div>
</div>
