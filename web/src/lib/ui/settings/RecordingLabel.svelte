<!-- "Aperte as teclas…" while a shortcut is being recorded, pulsing. Mounted only then, so the
     clock runs only then (`pulse` books its frames only while drawn). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { clock, pulseValue, useClock } from '../../anim.svelte';
  import { FONT_SM, rgb, ts } from '../../theme';

  useClock();
  const p = $derived(app.palette);
</script>

<div style="font-size:{ts(FONT_SM)}px;font-weight:600;color:{rgb(p.accent)};opacity:{0.55 + 0.45 * pulseValue(clock.t, 1.2)}">
  Aperte as teclas…
</div>
