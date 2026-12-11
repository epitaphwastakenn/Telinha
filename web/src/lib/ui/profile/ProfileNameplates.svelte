<!-- Nameplates as list rows wearing your photo and name (`profile::nameplate_picker`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { clock, STILL, useClockWhen } from '../../anim.svelte';
  import { profile } from '../../profile.svelte';
  import { NAMEPLATES } from '../../art/nameplates';
  import { active, FONT_SM, hoverBorder, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { tintOf } from '../../art/profileThemes';
  import { baseOf, hueOf, withHue } from '../../art/variant';
  import NameplateRow from './NameplateRow.svelte';
  import HueRow from './HueRow.svelte';

  const p = $derived(app.palette);
  const draft = $derived(profile.draft());
  const current = $derived(baseOf(profile.nameplate));
  const hue = $derived(hueOf(profile.nameplate));
  let hovered = $state<string | null>(null);
  useClockWhen(() => app.settings.motion !== 0 && (!!hovered || current != null));
  const tileT = (id: string | null) => ((id ?? '') === hovered || id === current ? clock.t : STILL);
  const tiles = $derived<[string | null, string][]>([[null, 'Nenhuma'], ...NAMEPLATES]);
</script>

<HueRow {hue} color={tintOf(current)} disabled={current == null} onchange={(next) => current && (profile.nameplate = withHue(current, next))} />
<div class="noshrink" style="display:grid;grid-template-columns:repeat(2, minmax(0, 1fr));gap:12px">
  {#each tiles as [id, label] (id ?? 'none')}
    {@const on = current === id}
    {@const t = tileT(id)}
    <div
      class="tile col noshrink"
      role="presentation"
      onclick={() => id !== current && (profile.nameplate = id)}
      onpointerenter={() => (hovered = id ?? '')}
      onpointerleave={() => hovered === (id ?? '') && (hovered = null)}
      style="padding:6px;gap:6px;border-radius:{rad(12)}px;background:{on ? active(p) : 'transparent'};border:1px solid {on ? withAlpha(p.accent, 0.8) : rgba(p.glass_border)};--hover-border:{hoverBorder(p)}"
    >
      <NameplateRow id={on && id ? withHue(id, hue) : id} {draft} {p} {t} />
      <div style="padding:0 4px;font-size:{ts(FONT_SM)}px;font-weight:{on ? 600 : 400};color:{rgb(on ? p.text : p.muted)}">{label}</div>
    </div>
  {/each}
</div>

<style>
  .tile {
    cursor: pointer;
  }
  .tile:hover {
    border-color: var(--hover-border) !important;
  }
</style>
