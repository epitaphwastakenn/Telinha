<!-- Profile themes as small cards wearing your photo and name (`profile::theme_picker`). Picking one also
     puts on its nameplate and border, and drops a plain banner color so its scene shows. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { clock, STILL, useClockWhen } from '../../anim.svelte';
  import { profile, themeAt, themePalette } from '../../profile.svelte';
  import { findTheme, THEMES, tintOf, type ProfileTheme } from '../../art/profileThemes';
  import { baseOf, hueOf, withHue } from '../../art/variant';
  import { active, FONT_SM, hoverBorder, rad, readableName, rgb, rgba, ts, withAlpha } from '../../theme';
  import { gradient } from '../../style';
  import { nameStyle } from '../../fonts';
  import AmbienceCanvas from '../AmbienceCanvas.svelte';
  import ProfileAvatar from './ProfileAvatar.svelte';
  import ProfileBanner from './ProfileBanner.svelte';
  import HueRow from './HueRow.svelte';

  const p = $derived(app.palette);
  const draft = $derived(profile.draft());
  const current = $derived(baseOf(profile.theme));
  const hue = $derived(hueOf(profile.theme));
  let hovered = $state<string | null>(null);
  const moving = (key: string | null) => key != null && (key !== '' || draft.decoration != null);
  useClockWhen(() => app.settings.motion !== 0 && (moving(hovered) || moving(current ?? '')));
  const tileT = (key: string) => (key === hovered || key === (current ?? '') ? clock.t : STILL);
  const tiles = $derived<(ProfileTheme | null)[]>([null, ...THEMES.map((theme) => (theme.id === current && hue ? (findTheme(profile.theme) ?? theme) : theme))]);
  const [bannerH, avatarSize] = [54, 40];

  function pick(theme: ProfileTheme | null) {
    profile.theme = theme?.id ?? null;
    if (theme) {
      profile.nameplate = theme.nameplate;
      profile.decoration = theme.decoration;
      if (profile.bannerPreview == null) profile.banner_color = '';
    }
  }

  function turn(next: number) {
    const base = findTheme(current);
    if (!base || !profile.theme) return;
    profile.theme = withHue(profile.theme, next);
    if (baseOf(profile.nameplate) === base.nameplate) profile.nameplate = withHue(base.nameplate, next);
    if (baseOf(profile.decoration) === base.decoration) profile.decoration = withHue(base.decoration, next);
  }
</script>

<div class="col noshrink" style="gap:12px">
  <div style="font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">
    O tema pinta o seu cartão e já coloca a placa de nome e a borda que combinam. Dá para trocar cada uma depois nas outras páginas.
  </div>
  <HueRow {hue} color={tintOf(current)} disabled={current == null} onchange={turn} />
  <div class="noshrink" style="display:grid;grid-template-columns:repeat(2, minmax(0, 1fr));gap:8px">
    {#each tiles as theme (baseOf(theme?.id) ?? 'none')}
      {@const id = baseOf(theme?.id)}
      {@const on = current === id}
      {@const tp = theme ? themePalette(theme, p) : p}
      {@const nameColor = draft.name_color != null ? readableName(draft.name_color, tp.panel) : tp.text}
      {@const t = tileT(id ?? '')}
      <div
        class="tile col noshrink"
        role="presentation"
        onclick={() => id !== current && pick(theme)}
        onpointerenter={() => (hovered = id ?? '')}
        onpointerleave={() => hovered === (id ?? '') && (hovered = null)}
        style="padding:5px;gap:6px;border-radius:{rad(15)}px;background:{on ? active(p) : 'transparent'};border:1px solid {on ? withAlpha(p.accent, 0.8) : 'transparent'};--hover-border:{hoverBorder(p)}"
      >
        <div
          class="rel"
          style="height:132px;border-radius:{rad(12)}px;{theme
            ? `background:${gradient(180, rgb(theme.top), 0, rgb(theme.bottom), 1)};border:1px solid ${withAlpha(theme.accent, 0.4)}`
            : `background:${rgb(p.panel)};border:1px solid ${rgba(p.glass_border)}`}"
        >
          {#if theme}
            <AmbienceCanvas id={theme.id} radius={rad(12)} {t} />
          {/if}
          <!-- Pinned by its edges. -->
          <div class="abs" style="top:0;left:0;right:0">
            {#if theme}
              <ProfileBanner image={null} color={null} theme={theme.id} {p} height={bannerH} radius={11} {t} />
            {:else}
              <ProfileBanner image={draft.banner} color={draft.banner_color} {p} height={bannerH} radius={11} plain {t} />
            {/if}
          </div>
          <div
            class="abs"
            style="top:{bannerH - avatarSize / 2 - 4}px;left:10px;padding:4px;border-radius:9999px;background:{rgb(theme ? themeAt(theme, 0.4) : p.panel)}"
          >
            <ProfileAvatar
              src={draft.avatar}
              size={avatarSize}
              decoration={theme ? theme.decoration : id == null ? draft.decoration : null}
              {t}
            />
          </div>
          <div class="abs" style="left:12px;right:10px;bottom:10px">
            <div class="truncate" style="{nameStyle(draft.font, 14)}font-weight:600;color:{rgb(nameColor)};{theme ? '--name-fx-shade:0%' : ''}">{draft.display_name}</div>
            <div class="truncate" style="font-size:{ts(10.5)}px;color:{rgb(tp.muted)}">@{draft.username}</div>
          </div>
          {#if theme}
            <AmbienceCanvas id={theme.id} radius={rad(12)} front {t} />
          {/if}
        </div>
        <div style="padding:0 4px 2px;display:flex;align-items:center;gap:6px">
          {#if theme}
            <div style="width:8px;height:8px;border-radius:9999px;background:{rgb(theme.accent)}"></div>
          {/if}
          <div style="font-size:{ts(FONT_SM)}px;font-weight:{on ? 600 : 400};color:{rgb(on ? p.text : p.muted)}">
            {theme ? theme.name : 'Nenhum'}
          </div>
        </div>
      </div>
    {/each}
  </div>
</div>

<style>
  .tile {
    cursor: pointer;
  }
  .tile:hover {
    border-color: var(--hover-border) !important;
  }
</style>
