<script lang="ts">
  import { app } from '../../state.svelte';
  import { profile } from '../../profile.svelte';
  import { active, hoverBorder, rad, readableName, rgb, rgba, ts, withAlpha } from '../../theme';
  import { joinFont, NAME_STYLES, nameStyle, splitFont } from '../../fonts';

  const p = $derived(app.palette);
  const draft = $derived(profile.draft());
  const sample = $derived(profile.name.trim() === '' ? 'Seu nome' : profile.name.trim());
  const face = $derived(splitFont(profile.font)[0]);
  const current = $derived(splitFont(profile.font)[1]);
  const nameColor = $derived(draft.name_color != null ? readableName(draft.name_color, p.panel) : p.text);
  const live = $derived(app.settings.motion !== 0);
  const tiles = $derived<[string | null, string][]>([[null, 'Nenhum'], ...NAME_STYLES.map(([id, label]): [string, string] => [id, label])]);
</script>

<div class="noshrink" style="display:grid;grid-template-columns:repeat(3, minmax(0, 1fr));gap:8px">
  {#each tiles as [id, label] (id ?? 'none')}
    {@const on = id === current}
    <div
      class="tile"
      role="presentation"
      onclick={() => (profile.font = joinFont(face, id))}
      style="height:58px;padding:0 8px;border-radius:{rad(10)}px;background:{on ? active(p) : rgba(p.glass_elevated)};border:1px solid {on ? withAlpha(p.accent, 0.8) : rgba(p.glass_border)};--hover-border:{hoverBorder(p)}"
    >
      <div class="truncate" style="{nameStyle(joinFont(face, id), 15, live)}font-weight:600;color:{rgb(nameColor)}">{sample}</div>
      <div style="font-size:{ts(10)}px;color:{rgb(on ? p.accent : p.muted)}">{label}</div>
    </div>
  {/each}
</div>

<style>
  .tile {
    display: flex;
    flex-direction: column;
    justify-content: center;
    cursor: pointer;
    overflow: hidden;
  }
  .tile:hover {
    border-color: var(--hover-border) !important;
  }
</style>
