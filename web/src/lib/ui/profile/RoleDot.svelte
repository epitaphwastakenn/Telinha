<!-- Round role color, a ring when the role has none (`channels::role_dot`). -->
<script lang="ts">
  import type { Palette } from '../../theme';
  import { rgb } from '../../theme';
  let { color, size, p }: { color: number | null; size: number; p: Palette } = $props();
</script>

<div
  class="noshrink"
  style="width:{size}px;height:{size}px;border-radius:9999px;{color != null ? `background:${rgb(color)}` : `border:2px solid ${rgb(p.muted)}`}"
></div>
