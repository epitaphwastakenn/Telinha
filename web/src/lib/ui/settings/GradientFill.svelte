<!-- A theme gradient filling its parent (`GradientPaint::fill`): its colors in the mode shown,
     at its strength. -->
<script lang="ts">
  import { gradientColors, rgb, type ThemeGradient, type ThemeMode } from '../../theme';
  import { gradient as css } from '../../style';

  let { gradient, mode }: { gradient: ThemeGradient; mode: ThemeMode } = $props();
  let w = $state(0);
  let h = $state(0);
  const colors = $derived(gradientColors(gradient, mode));
</script>

<div
  class="inset0"
  bind:clientWidth={w}
  bind:clientHeight={h}
  style="opacity:{gradient.strength};background:{css(gradient.angle, rgb(colors[0]), gradient.start, rgb(colors[1]), gradient.end, w, h)}"
></div>
