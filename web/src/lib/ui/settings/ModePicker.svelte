<!-- Light, dark or OLED, each shown as a miniature of the current theme in that mode, and
     Automático first: half light, half dark, as Windows decides (`mode_picker`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { settingsUi } from '../../settings.svelte';
  import { designColors, FONT, FONT_SM, hoverBorder, rad, rgb, rgba, ts, withAlpha, type ThemeMode } from '../../theme';
  import Radio from './Radio.svelte';
  import ThemePreview from './ThemePreview.svelte';

  const p = $derived(app.palette);
  const editing = $derived(settingsUi.editor.editing);
  const selectedMode = $derived(editing ? settingsUi.editor.mode : app.settings.theme);
  const design = $derived(editing ? settingsUi.draftOrLoaded() : settingsUi.currentDesign());
  const auto = $derived(app.settings.auto_theme && !editing);
  const columns = $derived(app.layout.viewportW < 900 ? 2 : 4);

  const modes: [ThemeMode, string, string][] = [
    ['Light', 'Claro', 'Fundo claro'],
    ['Dark', 'Escuro', 'Fundo escuro'],
    ['Oled', 'OLED', 'Preto absoluto'],
  ];
</script>

<div style="display:grid;grid-template-columns:repeat({columns}, minmax(0, 1fr));gap:12px">
  <!-- Automático first: half light, half dark, as Windows decides. -->
  <div
    class="card"
    class:on={auto}
    role="presentation"
    onclick={(e) => void settingsUi.pickAutoMode(e.clientX, e.clientY)}
    style="border-radius:{rad(12)}px;background:{withAlpha(p.elevated, auto ? 0.8 : 0.4)};border:1px solid {auto ? rgb(p.accent) : rgba(p.glass_border)};--hover-border:{hoverBorder(p)}"
  >
    <div style="position:relative;height:74px;border-radius:{rad(8)}px;overflow:hidden">
      <ThemePreview colors={designColors(design, 'Light')} gradient={design.gradient} mode="Light" height={74} />
      <div style="position:absolute;top:0;bottom:0;right:0;width:50%;overflow:hidden">
        <div style="position:absolute;top:0;right:0;width:200%">
          <ThemePreview colors={designColors(design, 'Dark')} gradient={design.gradient} mode="Dark" height={74} />
        </div>
      </div>
    </div>
    <div style="padding:0 2px;display:flex;align-items:center;gap:8px">
      <div style="flex:1 1 0%;min-width:0">
        <div style="font-size:{ts(FONT)}px;font-weight:600">Automático</div>
        <div class="truncate" style="font-size:{ts(FONT_SM - 1)}px;color:{rgb(p.muted)}">{app.layout.mobile ? 'Segue o sistema' : 'Segue o Windows'}</div>
      </div>
      <Radio on={auto} />
    </div>
  </div>
  {#each modes as [mode, label, hint] (mode)}
    {@const on = selectedMode === mode && !auto}
    <div
      class="card"
      class:on
      role="presentation"
      onclick={(e) => settingsUi.pickMode(mode, e.clientX, e.clientY)}
      style="border-radius:{rad(12)}px;background:{withAlpha(p.elevated, on ? 0.8 : 0.4)};border:1px solid {on ? rgb(p.accent) : rgba(p.glass_border)};--hover-border:{hoverBorder(p)}"
    >
      <ThemePreview colors={designColors(design, mode)} gradient={design.gradient} {mode} height={74} />
      <div style="padding:0 2px;display:flex;align-items:center;gap:8px">
        <div style="flex:1 1 0%;min-width:0">
          <div style="font-size:{ts(FONT)}px;font-weight:600">{label}</div>
          <div class="truncate" style="font-size:{ts(FONT_SM - 1)}px;color:{rgb(p.muted)}">{hint}</div>
        </div>
        <Radio {on} />
      </div>
    </div>
  {/each}
</div>

<style>
  .card {
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    cursor: pointer;
  }
  .card:not(.on):hover {
    border-color: var(--hover-border) !important;
  }
</style>
