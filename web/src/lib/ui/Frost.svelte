<!-- Frosted glass (`shell::frost`): what is behind this element's area shows blurred by `blur`,
     inside corners of `radius` and `inset` from its edges (to leave a border crisp). Make it
     the element's first child, over its translucent background. -->
<script lang="ts">
  import { frostCss } from '../shell';
  let { blur, opacity = 1, radius = 0, inset = 0 }: { blur: number; opacity?: number; radius?: number; inset?: number } = $props();
  const filter = $derived(frostCss(blur));
</script>

<div
  class="abs"
  style="top:{inset}px;left:{inset}px;right:{inset}px;bottom:{inset}px;border-radius:{Math.max(radius, 0)}px;opacity:{opacity};pointer-events:none;-webkit-backdrop-filter:{filter};backdrop-filter:{filter}"
></div>
