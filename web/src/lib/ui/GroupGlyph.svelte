<!-- A group's colored initials tile (`widgets::group_glyph`). -->
<script lang="ts">
  import { glyphInitials, groupColor } from '../style';
  import { rad, rgb, ts } from '../theme';
  let { name, size }: { name: string; size: number } = $props();
  const color = $derived(groupColor(name));
</script>

<div
  class="center noshrink"
  style="width:{size}px;height:{size}px;border-radius:{rad(size * 0.3)}px;background:{rgb(color)};color:#ffffff;font-size:{ts(Math.max(size * 0.36, 10))}px;font-weight:600"
>
  {glyphInitials(name)}
</div>
