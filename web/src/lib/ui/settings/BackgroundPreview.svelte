<!-- Compact preview bar (`background_preview`): miniature window on the left, Glass opacity
     slider + Peek button on the right. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { settingsUi } from '../../settings.svelte';
  import * as icons from '../../icons';
  import { channelBg, contentBg, FONT_SM, rad, railBg, RAIL_W, rgb, rgba, ts, withAlpha } from '../../theme';
  import Btn from '../Btn.svelte';
  import SliderBar from '../SliderBar.svelte';
  import BackdropMini from './BackdropMini.svelte';

  let { opacity }: { opacity: number } = $props();

  const p = $derived(app.palette);
  const height = 112;
  const aspect = $derived(Math.min(Math.max(app.layout.viewportW / Math.max(app.layout.viewportH, 1), 1), 2.4));
  const width = $derived(height * aspect);
  const scale = $derived(height / Math.max(app.layout.viewportH, 1));
  const glass = $derived(app.settings.glass_opacity);
  const glassLabel = $derived(glass >= 100 ? 'Sólido' : `${glass}%`);
</script>

{#snippet bar(length: number, color: number)}
  <div style="height:3px;width:{length * 100}%;flex-shrink:0;border-radius:9999px;background:{withAlpha(color, 0.75)}"></div>
{/snippet}

{#snippet tile(color: number)}
  <div style="width:8px;height:8px;border-radius:9999px;flex-shrink:0;background:{withAlpha(color, 0.8)}"></div>
{/snippet}

{#snippet column(points: number, surface: string, center: boolean, content: import('svelte').Snippet)}
  <div
    style="width:{Math.round(points * scale)}px;height:100%;flex-shrink:0;background:{surface};padding:4px;display:flex;flex-direction:column;gap:3.5px;{center ? 'align-items:center;' : ''}"
  >
    {@render content()}
  </div>
{/snippet}

<div style="flex-shrink:0;padding:0 36px 8px;display:flex;align-items:center;gap:16px;opacity:{opacity}">
  <div
    style="position:relative;width:{width}px;height:{height}px;flex-shrink:0;border-radius:{rad(10)}px;overflow:hidden;border:1px solid {rgba(p.glass_border)};background:{rgb(p.base)}"
  >
    <BackdropMini {width} {height} />
    <div class="inset0" style="display:flex;flex-direction:column">
      <div style="height:{Math.round(40 * scale)}px;flex-shrink:0;background:{railBg(p)}"></div>
      <div style="flex:1 1 0%;min-height:0;display:flex">
        {#snippet railColumn()}
          {@render tile(p.accent)}
          {@render tile(p.elevated)}
          {@render tile(p.elevated)}
        {/snippet}
        {@render column(RAIL_W, railBg(p), true, railColumn)}
        {#snippet channelColumn()}
          {@render bar(0.7, p.text)}
          <div style="height:7px;flex-shrink:0;border-radius:3px;background:{withAlpha(p.accent, 0.25)}"></div>
          {@render bar(0.8, p.muted)}
          {@render bar(0.55, p.muted)}
        {/snippet}
        {@render column(app.settings.sidebar_width, channelBg(p), false, channelColumn)}
        <div
          style="flex:1 1 0%;min-width:0;height:100%;background:{contentBg(p)};padding:5px;display:flex;flex-direction:column;gap:4px"
        >
          {@render bar(0.35, p.text)}
          {@render bar(0.8, p.muted)}
          {@render bar(0.6, p.muted)}
          <div style="flex:1 1 0%"></div>
          <div style="height:9px;flex-shrink:0;border-radius:3px;background:{withAlpha(p.elevated, 0.85)}"></div>
        </div>
        {#if app.layout.membersOpen}
          {#snippet membersColumn()}
            {@render bar(0.6, p.muted)}
            {@render bar(0.45, p.muted)}
            {@render bar(0.5, p.muted)}
          {/snippet}
          {@render column(app.layout.membersWidth, channelBg(p), false, membersColumn)}
        {/if}
      </div>
    </div>
  </div>

  <div style="flex:1 1 0%;min-width:0;display:flex;flex-direction:column;gap:8px">
    <div style="display:flex;align-items:center;gap:12px">
      <div style="flex-shrink:0;font-size:{ts(FONT_SM)}px;font-weight:600;color:{rgb(p.text)}">Vidro</div>
      <div style="flex:1 1 0%;min-width:0">
        <SliderBar kind="Glass" label={glassLabel} />
      </div>
    </div>
    <div style="display:flex;align-items:center;gap:8px">
      <div
        role="presentation"
        onpointerdown={(e) => {
          if (e.button !== 0) return;
          e.stopPropagation();
          settingsUi.peek = true;
        }}
      >
        <Btn tone="secondary" glyph={icons.EYE} text="Segure para ver no app" style="height:30px" />
      </div>
    </div>
  </div>
</div>
