<!-- An avatar wearing decoration `decoration` (`decorations::decorated_avatar`): its art
     painted behind and in front of the photo. -->
<script lang="ts">
  import Avatar from './Avatar.svelte';
  import ArtCanvas from './ArtCanvas.svelte';
  import { avatarUrl } from '../api';
  import { knownDecoration } from '../art/decorations';
  import { photoMask, type PhotoMask } from '../art/photoMask';
  import { isAnimated } from '../stillWhenAway';

  let {
    user = null,
    version = 0,
    size,
    decoration = null,
    t,
  }: { user?: string | null; version?: number; size: number; decoration?: string | null; t: number } = $props();
  const id = $derived(knownDecoration(decoration));
  const margin = $derived(size * 0.45);
  const photo = $derived(user && version > 0 ? avatarUrl(user, version) : '/avatar.png');
  let made = $state.raw<{ url: string; mask: PhotoMask | null } | null>(null);
  const mask = $derived(made?.url === photo ? made.mask : null);

  $effect(() => {
    if (!id) return;
    const url = photo;
    let current = true;
    void photoMask(url, isAnimated).then((found) => {
      if (current) made = { url, mask: found };
    });
    return () => (current = false);
  });
</script>

<div class="rel noshrink" style="width:{size}px;height:{size}px">
  {#if id && !mask}
    <ArtCanvas kind="decoration" {id} front={false} {size} {t} style="left:{-margin}px;top:{-margin}px;width:{size + margin * 2}px;height:{size + margin * 2}px" />
  {/if}
  <div class="rel"><Avatar {user} {version} {size} /></div>
  {#if id}
    <ArtCanvas kind="decoration" {id} front={true} {mask} {size} {t} style="left:{-margin}px;top:{-margin}px;width:{size + margin * 2}px;height:{size + margin * 2}px" />
  {/if}
</div>
