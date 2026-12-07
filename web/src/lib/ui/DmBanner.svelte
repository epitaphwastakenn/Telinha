<!-- A profile's banner strip (`profile_card::banner_strip`): the uploaded image, else the
     chosen color, else (for a themed profile) the theme's scene, else a neutral gradient.
     `height` tall, top corners of `radius` (0 for square panels). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { bannerUrl } from '../api';
  import { findTheme } from '../art/profileThemes';
  import { knownNameplate } from '../art/nameplates';
  import { gradient } from '../style';
  import { mix, rad, rgb } from '../theme';
  import ArtCanvas from './ArtCanvas.svelte';
  import type { User } from '../types';

  let { user, height, radius = 0, t }: { user: User; height: number; radius?: number; t: number } = $props();
  const p = $derived(app.palette);
  const theme = $derived(findTheme(user.profile_theme));
  const hasImage = $derived(user.banner_version > 0);
  let failed = $state(false);
  let width = $state(0);
  const image = $derived(hasImage && !failed);
  const plain = $derived.by(() => {
    if (user.banner_color != null) {
      return gradient(135, rgb(mix(user.banner_color, 0xffffff, 0.12)), 0, rgb(mix(user.banner_color, p.panel, 0.45)), 1, width, height);
    }
    return gradient(160, rgb(mix(p.elevated, 0xffffff, 0.06)), 0, rgb(p.base), 1, width, height);
  });
</script>

{#if !image && user.banner_color == null && theme}
  <div
    class="strip"
    bind:clientWidth={width}
    style="height:{height}px;border-radius:{rad(radius)}px {rad(radius)}px 0 0;background:{gradient(160, rgb(mix(theme.accent, theme.top, 0.6)), 0, rgb(theme.top), 1, width, height)}"
  >
    {#if knownNameplate(theme.nameplate)}
      <ArtCanvas kind="nameplate" id={theme.nameplate} radius={rad(radius)} {t} flat style="inset:0;width:100%;height:100%" />
    {/if}
  </div>
{:else}
  <div class="strip" bind:clientWidth={width} style="height:{height}px;border-radius:{rad(radius)}px {rad(radius)}px 0 0;{image ? '' : `background:${plain}`}">
    {#if image}
      <img src={bannerUrl(user.id, user.banner_version)} alt="" draggable="false" onerror={() => (failed = true)} />
    {/if}
  </div>
{/if}

<style>
  .strip {
    position: relative;
    width: 100%;
    overflow: hidden;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
