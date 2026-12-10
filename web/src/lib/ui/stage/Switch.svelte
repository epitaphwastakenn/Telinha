<!-- iOS-style switch (`widgets::switch`) with smooth spring thumb & track glide. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { readableName, rgb, rgba } from '../../theme';
  import { elevationCss, glowCss } from '../../style';

  let { on }: { on: boolean } = $props();
  const p = $derived(app.palette);
</script>

<div
  class="track noshrink"
  style="background:{on ? rgb(p.accent) : rgba(p.glass_border)};box-shadow:{on ? glowCss(p.accent, 0.35, 10) : 'none'}"
>
  <div
    class="thumb"
    style="transform:translate3d({on ? 16 : 0}px, 0, 0);background:{rgb(on ? readableName(0xffffff, p.accent) : 0xffffff)};box-shadow:{elevationCss(0.5)}"
  ></div>
</div>

<style>
  .track {
    width: 38px;
    height: 22px;
    border-radius: var(--ctl);
    padding: 3px;
    display: flex;
    align-items: center;
    transition:
      background-color 0.2s var(--ease),
      box-shadow 0.2s var(--ease);
  }
  .thumb {
    width: 16px;
    height: 16px;
    border-radius: var(--ctl-sm);
    will-change: transform;
    transition:
      transform 0.24s cubic-bezier(0.34, 1.38, 0.64, 1),
      background-color 0.18s var(--ease);
  }
</style>
