<!-- A Lucide line icon tinted with `color` (`icons::line_icon`): an SVG mask over the color. -->
<script lang="ts">
  import { ts } from '../theme';
  let { name, size, color = 'currentColor', style = '' }: { name: string; size: number; color?: string; style?: string } = $props();
</script>

<div
  class="line-icon"
  style="width:{ts(size)}px;height:{ts(size)}px;background:{color};-webkit-mask-image:url(/icons/{name}.svg);mask-image:url(/icons/{name}.svg);{style}"
></div>
