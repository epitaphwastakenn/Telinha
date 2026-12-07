<!-- A group's colored initials tile (`widgets::group_glyph`). -->
<script lang="ts">
  import { gradient, glyphInitials, groupColor } from '../style';
  import { mix, rad, rgb, ts, withAlpha } from '../theme';
  let { name, size }: { name: string; size: number } = $props();
  const color = $derived(groupColor(name));
</script>

<div
  class="center noshrink"
  style="width:{size}px;height:{size}px;border-radius:{rad(size * 0.3)}px;background:{gradient(150, rgb(mix(color, 0xffffff, 0.18)), 0, rgb(mix(color, 0x000000, 0.12)), 1, size, size)};border:1px solid {withAlpha(0xffffff, 0.12)};color:#ffffff;font-size:{ts(Math.max(size * 0.36, 10))}px;font-weight:700"
>
  {glyphInitials(name)}
</div>
