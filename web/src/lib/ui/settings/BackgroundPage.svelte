<!-- Configurações → Fundo (`background_page`): compact single-page stack of cards without
     nested tabs, including lightweight atmospheric weather & Ambilight behind the glass. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { FONT_SM, hover, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import Segmented from '../Segmented.svelte';
  import SliderBar from '../SliderBar.svelte';
  import Card from './Card.svelte';
  import PhotoSettings from './PhotoSettings.svelte';
  import RowText from './RowText.svelte';
  import ToggleRow from './ToggleRow.svelte';

  const p = $derived(app.palette);
  const s = $derived(app.settings);

  const WEATHER_ITEMS: [number, string, string][] = [
    [0, '✕', 'Desligado'],
    [1, '🌧️', 'Chuva'],
    [2, '❄️', 'Neve'],
    [3, '🌸', 'Sakura'],
    [4, '✨', 'Vagalumes'],
    [5, '🌌', 'Estrelas'],
    [6, '🔥', 'Brasas'],
  ];

  function pickWeather(mode: number) {
    app.settings.weather_mode = mode;
    app.saveSettings();
  }
</script>

<div style="display:flex;flex-direction:column;gap:12px">
  <PhotoSettings />

  <!-- Lightweight Atmospheric Weather behind the glass -->
  <Card gap={12}>
    <RowText
      title="Clima e partículas atrás do vidro"
      description="Efeito super leve (30 FPS, pausa sozinho em segundo plano) desenhado atrás do vidro fosco."
    />
    <div style="display:flex;flex-wrap:wrap;gap:6px">
      {#each WEATHER_ITEMS as [id, emoji, label] (id)}
        {@const on = (s.weather_mode ?? 0) === id}
        <button
          type="button"
          class="weather-pill"
          class:on
          onclick={() => pickWeather(id)}
          style="border-radius:{rad(999)}px;font-size:{ts(FONT_SM)}px;font-weight:{on ? 700 : 500};background:{on ? withAlpha(p.accent, 0.2) : rgba(p.glass_elevated)};border:1px solid {on ? withAlpha(p.accent, 0.72) : rgba(p.glass_border)};color:{rgb(on ? p.text : p.muted)};--hover:{hover(p)}"
        >
          <span>{emoji}</span>
          <span>{label}</span>
        </button>
      {/each}
    </div>

    {#if (s.weather_mode ?? 0) > 0}
      <div style="display:grid;grid-template-columns:repeat(auto-fit, minmax(200px, 1fr));gap:14px;padding-top:4px">
        <div style="display:flex;flex-direction:column;gap:4px">
          <div style="font-size:{ts(FONT_SM)}px;font-weight:500;color:{rgb(p.muted)}">Quantidade</div>
          <SliderBar kind="WeatherAmount" label="{s.weather_amount ?? 50}%" />
        </div>
        <div style="display:flex;flex-direction:column;gap:4px">
          <div style="font-size:{ts(FONT_SM)}px;font-weight:500;color:{rgb(p.muted)}">Velocidade</div>
          <SliderBar kind="WeatherSpeed" label="{s.weather_speed ?? 80}%" />
        </div>
      </div>
    {/if}
  </Card>

  <!-- Ambilight bleed quick controls on Background page too -->
  <Card gap={10}>
    <ToggleRow
      title="Ambilight dinâmico nas transmissões"
      description="Lê as cores das bordas do vídeo assistido e projeta um brilho suave em volta do palco e no Modo Cinema."
      on={s.ambilight}
      toggle={() => {
        app.settings.ambilight = !app.settings.ambilight;
        app.saveSettings();
      }}
    />
    {#if s.ambilight}
      <div style="display:grid;grid-template-columns:repeat(auto-fit, minmax(210px, 1fr));gap:14px;align-items:end;padding-top:2px">
        <div style="display:flex;flex-direction:column;gap:6px">
          <div style="font-size:{ts(FONT_SM)}px;font-weight:500;color:{rgb(p.muted)}">Cor do Ambilight</div>
          <Segmented
            items={['Vídeo ao vivo', 'Cor do tema']}
            selected={s.ambilight_mode ?? 0}
            onpick={(i) => {
              app.settings.ambilight_mode = i;
              app.saveSettings();
            }}
          />
        </div>
        <div style="display:flex;flex-direction:column;gap:4px">
          <div style="font-size:{ts(FONT_SM)}px;font-weight:500;color:{rgb(p.muted)}">Intensidade</div>
          <SliderBar kind="AmbilightIntensity" label="{s.ambilight_intensity ?? 105}%" />
        </div>
      </div>
      <ToggleRow
        title="Espalhar cores do vídeo atrás do vidro do app"
        description="Quando alguém estiver transmitindo, a luz ambiente do fundo acompanha suavemente a cena."
        on={s.ambilight_bleed}
        toggle={() => {
          app.settings.ambilight_bleed = !app.settings.ambilight_bleed;
          app.saveSettings();
        }}
      />
    {/if}
  </Card>
</div>

<style>
  .weather-pill {
    height: 30px;
    padding: 0 12px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    transition:
      background-color 0.14s var(--ease),
      border-color 0.14s var(--ease),
      color 0.14s var(--ease),
      transform 0.12s var(--ease);
  }
  .weather-pill:not(.on):hover {
    background: var(--hover) !important;
  }
  .weather-pill:active {
    transform: scale(0.96);
  }
</style>
