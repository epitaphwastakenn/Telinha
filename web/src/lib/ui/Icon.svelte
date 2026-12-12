<!-- A glyph of the Windows icon font, sized in (scaled) points (`icons::icon`). Where that
     font is missing (the phone), the same icon from Lucide. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { ts } from '../theme';
  import { GLYPH_LUCIDE } from '../icons';
  let { glyph, size, color = undefined, style = '' }: { glyph: string; size: number; color?: string; style?: string } = $props();
  const lucide = $derived(app.layout.mobile ? GLYPH_LUCIDE[glyph] : undefined);
</script>

{#if lucide}
  <div
    class="line-icon"
    style="width:{ts(size)}px;height:{ts(size)}px;background:{color ?? 'currentColor'};-webkit-mask-image:url(/icons/{lucide}.svg);mask-image:url(/icons/{lucide}.svg);{style}"
  ></div>
{:else}
  <div class="icon" style="font-size:{ts(size)}px;line-height:{ts(size)}px;{color ? `color:${color};` : ''}{style}">{glyph}</div>
{/if}
