<!-- A theme to pick, in a miniature of its colors with its name and accent (`theme_card`);
     `custom` is the index of one of the user's own themes (it can be deleted). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { settingsUi } from '../../settings.svelte';
  import { sameDesign } from '../../settingsModel';
  import * as icons from '../../icons';
  import { tip } from '../../tooltip.svelte';
  import { designColors, FONT, hoverBorder, rad, rgb, rgba, ts, withAlpha, type ThemeDesign } from '../../theme';
  import Icon from '../Icon.svelte';
  import Radio from './Radio.svelte';
  import ThemePreview from './ThemePreview.svelte';

  let { design, custom = null }: { design: ThemeDesign; custom?: number | null } = $props();

  const p = $derived(app.palette);
  const on = $derived(sameDesign(app.settings.design, design));
  const colors = $derived(designColors(design, app.settings.theme));
</script>

<div
  class="card"
  class:on
  role="presentation"
  onclick={(e) => settingsUi.pickTheme(design, e.clientX, e.clientY)}
  style="border-radius:{rad(12)}px;background:{withAlpha(p.elevated, on ? 0.8 : 0.4)};border:1px solid {on ? rgb(p.accent) : rgba(p.glass_border)};--hover-border:{hoverBorder(p)}"
>
  <ThemePreview {colors} gradient={design.gradient} mode={app.settings.theme} height={82} />
  <div style="margin-top:8px;padding:0 2px;height:24px;display:flex;align-items:center;gap:8px">
    <div style="width:12px;height:12px;flex-shrink:0;border-radius:9999px;background:{rgb(colors.accent)}"></div>
    <div class="truncate" style="flex:1 1 0%;min-width:0;font-size:{ts(FONT)}px;font-weight:600">{design.name}</div>
    {#if custom != null}
      <div
        class="delete"
        role="presentation"
        use:tip={'Excluir tema'}
        onclick={(e) => {
          e.stopPropagation();
          settingsUi.deleteCustomTheme(custom);
        }}
        style="border-radius:{rad(7)}px;color:{rgb(p.muted)};--danger:{rgb(p.danger)};--danger-bg:{withAlpha(p.danger, 0.15)}"
      >
        <Icon glyph={icons.DELETE} size={12} />
      </div>
    {/if}
    <Radio {on} />
  </div>
</div>

<style>
  .card {
    padding: 8px;
    cursor: pointer;
  }
  .card:not(.on):hover {
    border-color: var(--hover-border) !important;
  }
  .delete {
    width: 24px;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .delete:hover {
    background: var(--danger-bg);
    color: var(--danger) !important;
  }
</style>
