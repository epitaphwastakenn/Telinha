<!-- Avatar borders as tiles wearing your photo (`profile::decoration_picker`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { clock, STILL, useClockWhen } from '../../anim.svelte';
  import { profile } from '../../profile.svelte';
  import { DECORATIONS } from '../../art/decorations';
  import { active, hoverBorder, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { tintOf } from '../../art/profileThemes';
  import { baseOf, hueOf, withHue } from '../../art/variant';
  import ProfileAvatar from './ProfileAvatar.svelte';
  import HueRow from './HueRow.svelte';

  const p = $derived(app.palette);
  const current = $derived(baseOf(profile.decoration));
  const hue = $derived(hueOf(profile.decoration));
  let hovered = $state<string | null>(null);
  useClockWhen(() => app.settings.motion !== 0 && (!!hovered || current != null));
  const tileT = (id: string | null) => ((id ?? '') === hovered || id === current ? clock.t : STILL);
  const tiles = $derived<[string | null, string][]>([[null, 'Nenhuma'], ...DECORATIONS]);
</script>

<HueRow {hue} color={tintOf(current)} disabled={current == null} onchange={(next) => current && (profile.decoration = withHue(current, next))} />
<div style="display:grid;grid-template-columns:repeat(4, minmax(0, 1fr));gap:8px">
  {#each tiles as [id, label] (id ?? 'none')}
    {@const on = current === id}
    {@const t = tileT(id)}
    <div
      class="tile"
      role="presentation"
      onclick={() => id !== current && (profile.decoration = id)}
      onpointerenter={() => (hovered = id ?? '')}
      onpointerleave={() => hovered === (id ?? '') && (hovered = null)}
      style="padding:12px 0;border-radius:{rad(12)}px;background:{on ? active(p) : rgba(p.glass_elevated)};border:1px solid {on ? withAlpha(p.accent, 0.8) : rgba(p.glass_border)};--hover-border:{hoverBorder(p)}"
    >
      <div style="width:60px;height:60px;display:flex;align-items:center;justify-content:center">
        <ProfileAvatar src={profile.avatarPreview} size={42} decoration={on && id ? withHue(id, hue) : id} {t} />
      </div>
      <div style="font-size:{ts(10.5)}px;font-weight:{on ? 600 : 400};color:{rgb(on ? p.text : p.muted)}">{label}</div>
    </div>
  {/each}
</div>

<style>
  .tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  .tile:hover {
    border-color: var(--hover-border) !important;
  }
</style>
