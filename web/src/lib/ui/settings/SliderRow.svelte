<!-- A slider with its title above it (`slider_row`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import type { SliderKind } from '../../settingsModel';
  import { FONT_SM, rgb, ts } from '../../theme';
  import SliderBar from '../SliderBar.svelte';

  let { title, kind }: { title: string; kind: SliderKind } = $props();
  const p = $derived(app.palette);
</script>

<div style="display:flex;flex-direction:column;gap:4px">
  <div style="font-size:{ts(FONT_SM)}px;font-weight:500;color:{rgb(p.muted)}">{title}</div>
  <SliderBar {kind} />
</div>
