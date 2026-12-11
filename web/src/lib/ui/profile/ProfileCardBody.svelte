<!-- The card itself (`profile_card::card_body`), without positioning, `CARD_W` wide: banner, avatar,
     name, tags and "sobre mim". Used by the popover, and as the editor's live preview. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cardPalette, AVATAR, AVATAR_RING, BANNER_H, CARD_W, roleLabel, themeAt, type ProfileInfo } from '../../profile.svelte';
  import { FONT, FONT_SM, rad, readableName, rgb, rgba, ts, withAlpha, type Palette } from '../../theme';
  import { elevationCss, gradient } from '../../style';
  import { nameStyle } from '../../fonts';
  import { app } from '../../state.svelte';
  import { findTheme } from '../../art/profileThemes';
  import * as icons from '../../icons';
  import AmbienceCanvas from '../AmbienceCanvas.svelte';
  import Icon from '../Icon.svelte';
  import ProfileAvatar from './ProfileAvatar.svelte';
  import ProfileBanner from './ProfileBanner.svelte';
  import RoleDot from './RoleDot.svelte';

  let {
    info,
    viewer,
    t,
    children,
  }: { info: ProfileInfo; viewer: Palette; t: number; children?: Snippet } = $props();

  const theme = $derived(findTheme(info.theme));
  const p = $derived(cardPalette(info, viewer));
  const nameColor = $derived(info.name_color != null ? readableName(info.name_color, p.panel) : p.text);
  const role = $derived(roleLabel(info.role));
  // The cutout around the avatar matches the card right under the banner.
  const cutout = $derived(theme ? themeAt(theme, 0.28) : p.panel);
  const surface = $derived(
    theme
      ? `background:${gradient(180, rgb(theme.top), 0, rgb(theme.bottom), 1)};border:1px solid ${withAlpha(theme.accent, 0.45)};box-shadow:${elevationCss(1.2)}`
      : `background:${rgb(p.panel)};border:1px solid ${rgba(p.glass_border)};box-shadow:${elevationCss(1.2)}`,
  );
  const pill = 'padding:0 8px;height:22px;display:flex;align-items:center;gap:5px;border-radius:var(--ctl-sm);font-size:var(--pill-size);';
</script>

<div class="rel" style="width:{CARD_W}px;border-radius:{rad(16)}px;color:{rgb(p.text)};{surface};--pill-size:{ts(11)}px;{theme ? '--name-fx-shade:0%' : ''}">
  {#if theme}
    <AmbienceCanvas id={theme.id} radius={rad(16)} {t} />
  {/if}
  <div class="rel">
    <ProfileBanner image={info.banner} color={info.banner_color} theme={info.theme} {p} height={BANNER_H} radius={16} {t} />
  </div>
  <div
    class="abs"
    style="top:{BANNER_H - AVATAR / 2}px;left:16px;padding:{AVATAR_RING}px;border-radius:9999px;background:{rgb(cutout)}"
  >
    <ProfileAvatar src={info.avatar} size={AVATAR} decoration={info.decoration} {t} />
  </div>
  <div class="rel col" style="padding:{AVATAR / 2 + 14}px 16px 16px;gap:12px">
    <div>
      <div style="{nameStyle(info.font, 20, app.settings.motion !== 0)}font-weight:600;color:{rgb(nameColor)}">{info.display_name}</div>
      <div style="font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">@{info.username}</div>
    </div>
    {#if role || info.status || info.roles.length > 0}
      <div style="display:flex;flex-wrap:wrap;gap:6px">
        {#if role}
          <div style="{pill}background:{withAlpha(role[1], 0.14)};font-weight:600;color:{rgb(role[1])}">
            <Icon glyph={icons.STAR} size={9} />
            {role[0]}
          </div>
        {/if}
        {#each info.roles as [name, color]}
          <div style="{pill}background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)};font-weight:600;color:{rgb(p.text)}">
            <RoleDot {color} size={8} {p} />
            {name}
          </div>
        {/each}
        {#if info.status}
          <div style="{pill}background:{rgba(p.glass_elevated)};color:{rgb(p.text)}">
            <div class="noshrink" style="width:7px;height:7px;border-radius:9999px;background:{rgb(info.status[1])}"></div>
            {info.status[0]}
          </div>
        {/if}
      </div>
    {/if}
    <div class="col" style="padding:12px;border-radius:{rad(10)}px;background:{withAlpha(p.base, 0.45)};gap:4px">
      <div style="font-size:{ts(FONT_SM - 1)}px;font-weight:600;color:{rgb(p.muted)}">Sobre mim</div>
      <div style="font-size:{ts(FONT)}px;color:{rgb(info.bio === '' ? p.muted : p.text)}">
        {info.bio === '' ? 'Nenhuma descrição ainda.' : info.bio}
      </div>
    </div>
  </div>
  {@render children?.()}
  {#if theme}
    <AmbienceCanvas id={theme.id} radius={rad(16)} front enter {t} />
  {/if}
</div>
