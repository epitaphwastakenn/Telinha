<!-- Small red counter (`friends::badge`). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { rgb, ts } from '../theme';
  let { count }: { count: number } = $props();
  const p = $derived(app.palette);
</script>

<div
  class="center noshrink"
  style="min-width:16px;height:16px;padding:0 4px;border-radius:var(--ctl-sm);background:{rgb(p.danger)};font-size:{ts(10)}px;font-weight:700;color:#ffffff"
>
  {count > 99 ? '99+' : count}
</div>
