<!-- Name fonts as small tiles showing the name in each (`profile::font_picker`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { profile } from '../../profile.svelte';
  import { active, hoverBorder, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { joinFont, NAME_FONTS, nameStyle, splitFont } from '../../fonts';

  const p = $derived(app.palette);
  const sample = $derived(profile.name.trim() === '' ? 'Seu nome' : profile.name.trim());
  const current = $derived(splitFont(profile.font)[0] ?? 'padrao');
  const fx = $derived(splitFont(profile.font)[1]);
</script>

<div class="noshrink" style="display:grid;grid-template-columns:repeat(3, minmax(0, 1fr));gap:8px">
  {#each NAME_FONTS as [id, label] (id)}
    {@const on = id === current}
    <div
      class="tile"
      role="presentation"
      onclick={() => (profile.font = joinFont(id, fx))}
      style="height:58px;padding:0 8px;border-radius:{rad(10)}px;background:{on ? active(p) : rgba(p.glass_elevated)};border:1px solid {on ? withAlpha(p.accent, 0.8) : rgba(p.glass_border)};--hover-border:{hoverBorder(p)}"
    >
      <div class="truncate" style="{nameStyle(id, 15)}color:{rgb(p.text)}">{sample}</div>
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
