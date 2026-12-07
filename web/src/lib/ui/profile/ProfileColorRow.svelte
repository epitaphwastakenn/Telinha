<!-- Name color: swatches, the color wheel and a reset (`profile::color_row`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { hex, parseColor, profile } from '../../profile.svelte';
  import { ACCENT_SWATCHES, rgb } from '../../theme';
  import { glowCss } from '../../style';
  import * as icons from '../../icons';
  import Btn from '../Btn.svelte';
  import ColorWheelButton from './ColorWheelButton.svelte';

  const p = $derived(app.palette);
  const current = $derived(parseColor(profile.color));
</script>

<div style="display:flex;flex-wrap:wrap;align-items:center;gap:7px">
  {#each ACCENT_SWATCHES as color (color)}
    {@const on = current === color}
    <div
      class="swatch"
      role="presentation"
      onclick={() => (profile.color = hex(color))}
      style="width:26px;height:26px;border-radius:9999px;background:{rgb(color)};border:2px solid {on ? rgb(p.text) : 'transparent'};{on ? `box-shadow:${glowCss(color, 0.6, 10)}` : ''}"
    ></div>
  {/each}
  <ColorWheelButton
    size={26}
    custom={current != null && !ACCENT_SWATCHES.includes(current) ? current : null}
    {p}
    tip="Escolher qualquer cor"
    onclick={() => profile.openColorPicker('ProfileName')}
  />
  <Btn glyph={icons.REFRESH} text="Padrão" tone="ghost" style="height:28px" onclick={() => (profile.color = '')} />
</div>

<style>
  .swatch {
    cursor: pointer;
  }
  .swatch:hover {
    opacity: 0.85;
  }
</style>
