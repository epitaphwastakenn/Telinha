<!-- A rounded panel of a settings page (`settings::card`). `gap` 0 for the ones that hold toggle
     rows (they have their own padding). -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../../state.svelte';
  import { rad, rgba, withAlpha } from '../../theme';

  let {
    gap = 12,
    opacity = 1,
    style = '',
    children,
  }: { gap?: number; opacity?: number; style?: string; children: Snippet } = $props();
  const p = $derived(app.palette);
</script>

<div
  style="padding:16px;border-radius:{rad(14)}px;background:{withAlpha(p.elevated, 0.45)};border:1px solid {rgba(p.glass_border)};display:flex;flex-direction:column;gap:{gap}px;{opacity !== 1 ? `opacity:${opacity};` : ''}{style}"
>
  {@render children()}
</div>
