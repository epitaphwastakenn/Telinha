<!-- The account page's banner (`banner_strip` at 92 px): the picture, the color or the theme's
     scene drawn at time `t`. The page shows `AccountBannerLive` when the scene moves. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import ProfileBanner from '../profile/ProfileBanner.svelte';

  let {
    image,
    color,
    theme,
    t,
  }: { image: string | null; color: number | null; theme: string | null; t: number } = $props();
</script>

<ProfileBanner {image} {color} {theme} p={app.palette} height={92} radius={13} {t} />
