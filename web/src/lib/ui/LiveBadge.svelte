<!-- "Live" placard (`widgets::live_badge`): a solid red tag with a blinking tally light. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { clock, pulseValue, useClock } from '../anim.svelte';
  import { rad, rgb, ts } from '../theme';
  let { label, hz = 0.8 }: { label: string; hz?: number } = $props();
  useClock();
  const p = $derived(app.palette);
  const pulse = $derived(pulseValue(clock.t, hz));
</script>

<div
  class="noshrink"
  style="display:flex;align-items:center;gap:5px;padding:0 6px 0 5px;height:18px;border-radius:{rad(4)}px;background:{rgb(p.danger)}"
>
  <div style="width:6px;height:6px;border-radius:1px;background:#ffffff;opacity:{0.55 + pulse * 0.45}"></div>
  <div style="font-size:{ts(9.5)}px;font-weight:700;letter-spacing:0.04em;color:#ffffff">{label}</div>
</div>
