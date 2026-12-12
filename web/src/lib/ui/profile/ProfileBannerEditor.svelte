<!-- The banner page (`profile::banner_editor`): preview, image or GIF, color swatches and a GIF link. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { clock, useClock } from '../../anim.svelte';
  import { hex, hooks, parseColor, profile, CARD_W } from '../../profile.svelte';
  import { ACCENT_SWATCHES, rad, rgb } from '../../theme';
  import * as icons from '../../icons';
  import Btn from '../Btn.svelte';
  import LoadingDots from '../LoadingDots.svelte';
  import ColorWheelButton from './ColorWheelButton.svelte';
  import ProfileBanner from './ProfileBanner.svelte';
  import ProfileField from './ProfileField.svelte';

  useClock();
  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const draft = $derived(profile.draft());
  const current = $derived(parseColor(profile.banner_color));
  const hasBanner = $derived(draft.banner != null || draft.banner_color != null);

  /** A color swatch or the wheel replaces a picture banner. */
  function dropPicture() {
    if (profile.bannerPreview != null) profile.removeBannerDraft();
  }
</script>

<div class="col" style="gap:8px">
  <div style="width:{CARD_W}px;border-radius:{rad(16)}px">
    <ProfileBanner image={draft.banner} color={draft.banner_color} theme={draft.theme} {p} height={96} radius={16} {t} />
  </div>
  <div style="display:flex;flex-wrap:wrap;align-items:center;gap:7px">
    <Btn glyph={icons.UPLOAD} text="Imagem ou GIF" tone="secondary" style="height:30px" onclick={() => profile.chooseBanner()} />
    {#each ACCENT_SWATCHES as color (color)}
      {@const on = draft.banner == null && current === color}
      <div
        class="swatch"
        role="presentation"
        onclick={() => {
          dropPicture();
          profile.banner_color = hex(color);
        }}
        style="width:22px;height:22px;border-radius:9999px;background:{rgb(color)};border:2px solid {on ? rgb(p.text) : 'transparent'}"
      ></div>
    {/each}
    <ColorWheelButton
      size={22}
      custom={draft.banner == null && current != null && !ACCENT_SWATCHES.includes(current) ? current : null}
      {p}
      tip="Qualquer cor"
      onclick={() => {
        dropPicture();
        profile.openColorPicker('ProfileBanner');
      }}
    />
    {#if hasBanner}
      <Btn glyph={icons.DELETE} text="Remover" tone="ghost" style="height:30px" onclick={() => profile.removeBannerDraft()} />
    {/if}
  </div>
  <div class="link-row" style="display:flex;align-items:flex-end;gap:8px">
    <div style="flex:1 1 0%;min-width:0">
      <ProfileField field="BannerLink" bind:value={profile.banner_link} placeholder="Link do Tenor, do Klipy ou .gif" />
    </div>
    {#if profile.banner_loading}
      <Btn tone="secondary" style="width:90px;height:38px"><LoadingDots color={p.accent} /></Btn>
    {:else}
      <Btn glyph={icons.DOWNLOAD} text="Usar GIF" tone="secondary" style="height:38px" onclick={() => profile.fetchBannerGif()} />
    {/if}
    {#if app.info.features.gifs}<Btn glyph={icons.SEARCH} text="Buscar no Klipy" tone="secondary" style="height:38px" onclick={() => hooks.openGifPicker?.('Banner')} />{/if}
  </div>
</div>

<style>
  .swatch {
    cursor: pointer;
  }
  .swatch:hover {
    opacity: 0.85;
  }
</style>
