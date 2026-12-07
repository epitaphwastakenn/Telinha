<!-- Banner strip (`profile_card::banner_strip` / `plain_banner`): the uploaded image, else the chosen
     color, else (for a themed profile) the theme's scene, else a neutral gradient. Rounded itself
     because GPUI clips children to a rectangle, not to the card's corners. -->
<script lang="ts">
  import { findTheme } from '../../art/profileThemes';
  import { mix, rad, rgb, type Palette } from '../../theme';
  import { gradient } from '../../style';
  import ArtCanvas from '../ArtCanvas.svelte';

  let {
    image,
    color,
    theme = null,
    p,
    height,
    radius,
    plain = false,
    t,
    style = '',
  }: {
    image: string | null;
    color: number | null;
    theme?: string | null;
    p: Palette;
    height: number;
    radius: number;
    /** `plain_banner`: ignore the theme. */
    plain?: boolean;
    /** The clock's time, for the theme's scene. */
    t: number;
    style?: string;
  } = $props();

  const scene = $derived(!plain && image == null && color == null ? findTheme(theme) : undefined);
  let width = $state(0);
  let failed = $state(false);
  $effect(() => {
    void image;
    failed = false;
  });
  const corners = $derived(`${rad(radius)}px ${rad(radius)}px 0 0`);
  const background = $derived.by(() => {
    if (image != null && !failed) return '';
    if (color != null) return gradient(135, rgb(mix(color, 0xffffff, 0.12)), 0, rgb(mix(color, p.panel, 0.45)), 1, width, height);
    return gradient(160, rgb(mix(p.elevated, 0xffffff, 0.06)), 0, rgb(p.base), 1, width, height);
  });
</script>

{#if scene}
  <div
    class="rel"
    bind:clientWidth={width}
    style="height:{height}px;width:100%;border-radius:{corners};overflow:hidden;background:{gradient(160, rgb(mix(scene.accent, scene.top, 0.6)), 0, rgb(scene.top), 1, width, height)};{style}"
  >
    <ArtCanvas kind="nameplate" id={scene.nameplate} radius={rad(radius)} flat {t} style="inset:0;width:100%;height:100%" />
  </div>
{:else}
  <div bind:clientWidth={width} style="height:{height}px;width:100%;border-radius:{corners};overflow:hidden;background:{background};{style}">
    {#if image != null && !failed}
      <img src={image} alt="" draggable="false" onerror={() => (failed = true)} style="width:100%;height:100%;object-fit:cover" />
    {/if}
  </div>
{/if}
