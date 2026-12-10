<!-- Photo framing: the round crop (drag to pan), zoom, file, GIF link and Klipy (`profile::photo_editor`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { hooks, profile } from '../../profile.svelte';
  import { FONT_SM, hover, rgb, rgba, ts, withAlpha } from '../../theme';
  import { glowCss } from '../../style';
  import * as icons from '../../icons';
  import Btn from '../Btn.svelte';
  import Icon from '../Icon.svelte';
  import LoadingDots from '../LoadingDots.svelte';
  import ProfileAvatar from './ProfileAvatar.svelte';
  import ProfileField from './ProfileField.svelte';

  const p = $derived(app.palette);
  const canFrame = $derived(profile.source != null);
  const animated = $derived(profile.source?.animated ?? false);
</script>

{#snippet zoomButton(glyph: string, amount: number)}
  <div
    class="zoom noshrink"
    role="presentation"
    onclick={() => profile.zoomAvatar(amount)}
    style="width:30px;height:30px;border-radius:var(--ctl);background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)};--hover:{hover(p)}"
  >
    <Icon {glyph} size={11} />
  </div>
{/snippet}

<div style="display:flex;gap:16px;align-items:center">
  <div
    class="noshrink"
    role="presentation"
    onpointerdown={(e) => {
      if (canFrame && e.button === 0) {
        e.preventDefault();
        profile.startDrag(e);
      }
    }}
    style="padding:3px;border-radius:9999px;border:2px solid {withAlpha(p.accent, 0.8)};box-shadow:{glowCss(p.accent, 0.3, 20)};{canFrame ? 'cursor:grab' : ''}"
  >
    <ProfileAvatar src={profile.avatarPreview} size={112} t={0} />
  </div>
  <div class="col" style="flex:1 1 0%;min-width:0;gap:8px">
    <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
      {#if canFrame}
        {animated
          ? 'GIF animado. Arraste para enquadrar; a animação volta ao soltar.'
          : 'Arraste a foto para escolher o enquadramento.'}
      {:else}
        JPG, PNG, WebP ou GIF animado. A foto final é circular.
      {/if}
    </div>
    <div style="display:flex;align-items:center;gap:8px">
      <Btn glyph={icons.UPLOAD} text="Escolher arquivo" tone="secondary" style="height:32px" onclick={() => profile.chooseAvatar()} />
      {#if canFrame}
        {@render zoomButton('\u{E738}', -0.25)}
        <div style="width:44px;text-align:center;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{Math.round(profile.crop_zoom * 100)}%</div>
        {@render zoomButton(icons.ADD, 0.25)}
      {/if}
    </div>
    <div class="link-row" style="display:flex;align-items:flex-end;gap:8px">
      <div style="flex:1 1 0%;min-width:0">
        <ProfileField field="GifLink" bind:value={profile.gif_link} placeholder="Link do Tenor, do Klipy ou .gif" />
      </div>
      {#if profile.gif_loading}
        <Btn tone="secondary" style="width:90px;height:38px"><LoadingDots color={p.accent} /></Btn>
      {:else}
        <Btn
          glyph={icons.DOWNLOAD}
          text="Usar GIF"
          tone="secondary"
          style="height:38px"
          tip="Links do Tenor, do Klipy (endereço da imagem) ou de qualquer .gif"
          onclick={() => profile.fetchGif()}
        />
      {/if}
      {#if app.features.gifs}<Btn glyph={icons.SEARCH} text="Buscar no Klipy" tone="secondary" style="height:38px" onclick={() => hooks.openGifPicker?.('Avatar')} />{/if}
    </div>
  </div>
</div>

<style>
  .zoom {
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .zoom:hover {
    background: var(--hover) !important;
  }
</style>
