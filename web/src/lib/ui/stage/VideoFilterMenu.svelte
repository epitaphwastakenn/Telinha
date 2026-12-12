<!-- Live Anti-HDR & Video Image Filter popover (`stage.filter_menu_stream`):
     1-click presets (including Anti-HDR for blown-out Windows HDR streams and Shadow Boost
     for dark horror games) + live fine-tune GPU sliders remembered per friend. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { popTransition } from '../../anim.svelte';
  import { avatarVersion, stage } from '../../stage.svelte';
  import { elevationCss } from '../../style';
  import { active, FONT, FONT_SM, hover, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import * as icons from '../../icons';
  import { line } from '../../icons';
  import {
    FILTER_PRESETS,
    isFilterActive,
    type StreamFilterConfig,
  } from '../../videoFilters';
  import Avatar from '../Avatar.svelte';
  import Icon from '../Icon.svelte';
  import LineIcon from '../LineIcon.svelte';

  const p = $derived(app.palette);
  const uid = $derived(stage.filters.menuStream);
  const name = $derived(uid ? (app.rooms.selectedStreams.find((s) => s.user_id === uid)?.display_name ?? 'Transmissão') : '');
  const cfg = $derived<StreamFilterConfig>(uid ? stage.filters.of(uid) : FILTER_PRESETS[0].config);
  const modified = $derived(isFilterActive(cfg));

  function updateField(key: keyof Omit<StreamFilterConfig, 'preset'>, value: number) {
    if (!uid) return;
    stage.filters.set(uid, { ...cfg, preset: 'custom', [key]: Math.round(value) });
  }
</script>

{#snippet sliderRow(label: string, value: number, min: number, max: number, unit: string, onchange: (v: number) => void)}
  <div class="slider-row">
    <div style="display:flex;align-items:center;justify-content:space-between;font-size:{ts(11)}px">
      <span style="color:{rgb(p.muted)};font-weight:600">{label}</span>
      <span style="color:{rgb(p.text)};font-weight:600;font-variant-numeric:tabular-nums">{value}{unit}</span>
    </div>
    <input
      type="range"
      class="native-range"
      {min}
      {max}
      step="1"
      {value}
      oninput={(e) => onchange(Number((e.currentTarget as HTMLInputElement).value))}
      style="--accent:{rgb(p.accent)};--track:{rgba(p.glass_border)}"
    />
  </div>
{/snippet}

{#if uid}
  <div
    class="backdrop"
    role="presentation"
    onpointerdown={() => stage.filters.closeMenu()}
    oncontextmenu={(e) => {
      e.preventDefault();
      stage.filters.closeMenu();
    }}
  >
    <div
      class="menu"
      transition:popTransition={{ y: 8, scale: 0.96, duration: 165 }}
      role="dialog"
      aria-label="Filtro de imagem da transmissão"
      tabindex="-1"
      onpointerdown={(e) => e.stopPropagation()}
      style="left:{stage.filters.menuX}px;top:{stage.filters.menuY}px;border-radius:{rad(16)}px;background:{withAlpha(p.panel, 0.985)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)};color:{rgb(p.text)};transform-origin:top center"
    >
      <div style="display:flex;align-items:center;gap:9px">
        <Avatar user={uid} version={avatarVersion(uid)} size={28} />
        <div style="flex:1 1 0%;min-width:0">
          <div class="truncate" style="font-size:{ts(FONT)}px;font-weight:600">Imagem · {name}</div>
          <div style="font-size:{ts(10.5)}px;color:{rgb(p.muted)}">Só para você · lembra por amigo</div>
        </div>
        {#if modified}
          <button
            type="button"
            class="mini-btn"
            onclick={() => stage.filters.reset(uid)}
            style="border-radius:{rad(7)}px;color:{rgb(p.accent)};background:{withAlpha(p.accent, 0.12)};border:1px solid {withAlpha(p.accent, 0.35)};font-size:{ts(10.5)}px"
          >
            Resetar
          </button>
        {/if}
        <button
          type="button"
          class="close-btn"
          aria-label="Fechar"
          onclick={() => stage.filters.closeMenu()}
          style="border-radius:{rad(7)}px;color:{rgb(p.muted)};--bg:{hover(p)};--fg:{rgb(p.text)}"
        >
          <Icon glyph={icons.CLOSE} size={10} />
        </button>
      </div>

      <div class="preset-grid">
        {#each FILTER_PRESETS as preset (preset.id)}
          {@const on = cfg.preset === preset.id || (preset.id === 'none' && !modified)}
          <button
            type="button"
            class="preset-chip"
            class:on
            title={preset.description}
            onclick={() => stage.filters.applyPreset(uid, preset.id, preset.config)}
            style="border-radius:{rad(9)}px;font-size:{ts(FONT_SM - 0.5)}px;font-weight:{on ? 700 : 600};color:{rgb(on ? p.accent : p.text)};background:{on ? active(p) : rgba(p.glass_elevated)};border:1px solid {on ? withAlpha(p.accent, 0.65) : rgba(p.glass_border)};--hover:{hover(p)}"
          >
            {#if preset.id.startsWith('anti-hdr')}
              <LineIcon name={line.SUN_DIM} size={13} color={rgb(on ? p.accent : p.muted)} />
            {/if}
            <span class="truncate">{preset.label}</span>
          </button>
        {/each}
      </div>

      <div style="height:1px;background:{rgba(p.glass_border)}"></div>

      <div class="sliders">
        {@render sliderRow('Anti-HDR (reduzir estouro)', cfg.antiHdr, 0, 100, '%', (v) => updateField('antiHdr', v))}
        {@render sliderRow('Clarear sombras (jogos escuros)', cfg.shadows, 0, 100, '%', (v) => updateField('shadows', v))}
        {@render sliderRow('Brilho', cfg.brightness, 50, 140, '%', (v) => updateField('brightness', v))}
        {@render sliderRow('Contraste', cfg.contrast, 70, 160, '%', (v) => updateField('contrast', v))}
        {@render sliderRow('Saturação', cfg.saturation, 0, 180, '%', (v) => updateField('saturation', v))}
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 1050;
  }
  .menu {
    position: fixed;
    width: 304px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 11px;
    will-change: transform, opacity;
  }
  .mini-btn {
    height: 24px;
    padding: 0 8px;
    font-weight: 600;
    cursor: pointer;
    transition: transform 0.12s var(--ease), filter 0.12s var(--ease);
  }
  .mini-btn:hover {
    filter: brightness(1.1);
  }
  .mini-btn:active {
    transform: scale(0.95);
  }
  .close-btn {
    width: 26px;
    height: 26px;
    border: none;
    background: transparent;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 0.12s var(--ease), color 0.12s var(--ease);
  }
  .close-btn:hover {
    background: var(--bg);
    color: var(--fg) !important;
  }
  .preset-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
  }
  .preset-chip {
    height: 31px;
    padding: 0 9px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    cursor: pointer;
    transition:
      background-color 0.14s var(--ease),
      border-color 0.14s var(--ease),
      transform 0.12s var(--ease);
  }
  .preset-chip:not(.on):hover {
    background: var(--hover) !important;
  }
  .preset-chip:active {
    transform: scale(0.97);
  }
  .sliders {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .slider-row {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .native-range {
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    height: 5px;
    border-radius: 9999px;
    background: var(--track);
    outline: none;
    cursor: pointer;
  }
  .native-range::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 14px;
    height: 14px;
    border-radius: 9999px;
    background: #ffffff;
    border: 2px solid var(--accent);
    box-shadow: 0 1px 4px rgb(0 0 0 / 0.45);
    transition: transform 0.12s var(--ease);
  }
  .native-range::-webkit-slider-thumb:hover {
    transform: scale(1.15);
  }
</style>
