<!-- An avatar wearing decoration `decoration` (`decorations::decorated_avatar`): its art
     painted behind and in front of the photo. -->
<script lang="ts">
  import Avatar from './Avatar.svelte';
  import ArtCanvas from './ArtCanvas.svelte';
  import { knownDecoration } from '../art/decorations';

  let {
    user = null,
    version = 0,
    size,
    decoration = null,
    t,
  }: { user?: string | null; version?: number; size: number; decoration?: string | null; t: number } = $props();
  const id = $derived(knownDecoration(decoration));
  const margin = $derived(size * 0.45);
</script>

<div class="rel noshrink" style="width:{size}px;height:{size}px">
  {#if id}
    <ArtCanvas kind="decoration" {id} front={false} {size} {t} style="left:{-margin}px;top:{-margin}px;width:{size + margin * 2}px;height:{size + margin * 2}px" />
  {/if}
  <div class="rel"><Avatar {user} {version} {size} /></div>
  {#if id}
    <ArtCanvas kind="decoration" {id} front={true} {size} {t} style="left:{-margin}px;top:{-margin}px;width:{size + margin * 2}px;height:{size + margin * 2}px" />
  {/if}
</div>
