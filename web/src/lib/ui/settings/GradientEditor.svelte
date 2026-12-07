<!-- The gradient of the theme in use: on or off, its two colors and how it runs
     (`gradient_editor`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { settingsUi } from '../../settings.svelte';
  import { FONT_SM, hover, hoverBorder, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import Card from './Card.svelte';
  import GradientFill from './GradientFill.svelte';
  import SliderRow from './SliderRow.svelte';
  import ToggleRow from './ToggleRow.svelte';

  const p = $derived(app.palette);
  const gradient = $derived(app.settings.design?.gradient ?? null);
  const light = $derived(app.settings.theme === 'Light');
  const colors = $derived(gradient ? (light ? gradient.light : gradient.dark) : null);
  const labels = ['Cor inicial', 'Cor final'];
</script>

<Card>
  <ToggleRow
    title="Gradiente do tema"
    description="Fica atrás do vidro de todo o app. Cada tema guarda o seu, e Escuro e Claro têm cores próprias."
    on={gradient != null}
    toggle={() => settingsUi.toggleGradient()}
  />
  {#if gradient && colors}
    <div
      style="position:relative;height:64px;border-radius:{rad(10)}px;overflow:hidden;background:{rgb(p.base)};border:1px solid {rgba(p.glass_border)}"
    >
      <GradientFill {gradient} mode={app.settings.theme} />
    </div>
    <div style="display:flex;gap:8px">
      {#each labels as label, i (i)}
        <div
          class="tile"
          role="presentation"
          onclick={() => settingsUi.openPicker({ kind: 'gradientColor', index: i })}
          style="border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)};--hover-border:{hoverBorder(p)};--hover:{hover(p)}"
        >
          <div
            style="width:28px;height:28px;border-radius:{rad(7)}px;background:{rgb(colors[i])};border:1px solid {withAlpha(0xffffff, 0.15)}"
          ></div>
          <div style="font-size:{ts(FONT_SM)}px;font-weight:500;color:{rgb(p.text)}">{label}</div>
        </div>
      {/each}
    </div>
    <div style="display:grid;grid-template-columns:repeat(2, minmax(0, 1fr));column-gap:16px;row-gap:12px">
      <SliderRow title="Ângulo" kind="GradientAngle" />
      <SliderRow title="Intensidade" kind="GradientStrength" />
      <SliderRow title="Começa em" kind="GradientStart" />
      <SliderRow title="Termina em" kind="GradientEnd" />
    </div>
  {/if}
</Card>

<style>
  .tile {
    flex: 1 1 0%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px;
    cursor: pointer;
  }
  .tile:hover {
    border-color: var(--hover-border) !important;
    background: var(--hover) !important;
  }
</style>
