<!-- The accent color: the theme's own, quick swatches, the user's saved ones and the color
     wheel (`accent_picker`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { settingsUi } from '../../settings.svelte';
  import * as icons from '../../icons';
  import { glowCss } from '../../style';
  import { tip } from '../../tooltip.svelte';
  import { ACCENT_SWATCHES, designColors, FONT_SM, readableName, rgb, rgba, ts } from '../../theme';
  import ColorWheel from '../ColorWheel.svelte';
  import Icon from '../Icon.svelte';

  const p = $derived(app.palette);
  const themeAccent = $derived(app.settings.design ? designColors(app.settings.design, app.settings.theme).accent : p.accent);
  const current = $derived(app.settings.accent_override);
</script>

{#snippet swatch(color: number, on: boolean, label: string, onclick: (e: MouseEvent) => void, onright?: () => void)}
  <div
    class="swatch"
    role="presentation"
    use:tip={label}
    {onclick}
    onpointerdown={(e) => {
      if (e.button === 2) onright?.();
    }}
    oncontextmenu={(e) => e.preventDefault()}
    style="border:2px solid {on ? rgb(p.text) : 'transparent'}"
  >
    <div
      class="inner"
      style="background:{rgb(color)};color:{rgb(readableName(0xffffff, color))};{on ? `box-shadow:${glowCss(color, 0.6, 10)};` : ''}"
    >
      {#if on}<Icon glyph={icons.CHECK} size={10} />{/if}
    </div>
  </div>
{/snippet}

<div style="display:flex;flex-direction:column;gap:12px">
  <div class="wrap">
    {@render swatch(themeAccent, current == null, 'Cor do tema', (e) => settingsUi.pickAccent(null, e.clientX, e.clientY))}
    <div style="width:1px;height:20px;margin:0 4px;background:{rgba(p.glass_border)}"></div>
    {#each ACCENT_SWATCHES as color (color)}
      {@render swatch(color, current === color, 'Usar esta cor', (e) => settingsUi.pickAccent(color, e.clientX, e.clientY))}
    {/each}
  </div>
  <div class="wrap">
    <div style="margin-right:4px;font-size:{ts(FONT_SM - 1)}px;font-weight:700;color:{rgb(p.muted)}">SUAS CORES</div>
    {#each app.settings.saved_accents as color (color)}
      {@render swatch(
        color,
        current === color,
        'Clique direito para remover',
        (e) => settingsUi.pickAccent(color, e.clientX, e.clientY),
        () => settingsUi.removeSavedAccent(color),
      )}
    {/each}
    <ColorWheel size={30} tip="Escolher outra cor" onclick={() => settingsUi.openPicker({ kind: 'accent' })} />
  </div>
</div>

<style>
  .wrap {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .swatch {
    width: 30px;
    height: 30px;
    flex-shrink: 0;
    border-radius: 9999px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .inner {
    width: 22px;
    height: 22px;
    border-radius: 9999px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
</style>
