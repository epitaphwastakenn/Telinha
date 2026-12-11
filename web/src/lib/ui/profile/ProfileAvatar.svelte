<!-- An avatar picture wearing decoration `decoration` (`decorations::decorated_avatar`) from any
     image URL: the editor's draft photo as much as a saved one. -->
<script lang="ts">
  import ArtCanvas from '../ArtCanvas.svelte';
  import { knownDecoration } from '../../art/decorations';

  let { src, size, decoration = null, t }: { src: string; size: number; decoration?: string | null; t: number } = $props();
  let failed = $state(false);
  $effect(() => {
    void src;
    failed = false;
  });
  const id = $derived(knownDecoration(decoration));
  const margin = $derived(size * 0.45);
  const frame = $derived(`left:${-margin}px;top:${-margin}px;width:${size + margin * 2}px;height:${size + margin * 2}px`);
</script>

<div class="rel noshrink" style="width:{size}px;height:{size}px">
  {#if id}
    <ArtCanvas kind="decoration" {id} front={false} {size} {t} style={frame} />
  {/if}
  <div class="rel" style="width:{size}px;height:{size}px;border-radius:9999px;overflow:hidden;flex-shrink:0">
    <img src={failed ? '/avatar.png' : src} alt="" draggable="false" onerror={() => (failed = true)} style="width:100%;height:100%;object-fit:cover" />
  </div>
  {#if id}
    <ArtCanvas kind="decoration" {id} front={true} {size} {t} style={frame} />
  {/if}
</div>
