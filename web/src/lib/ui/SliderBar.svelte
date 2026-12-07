<!-- A slider with its value beside it (`SealScreenApp::slider`): drag the track or use the
     arrow keys once it has the focus. `label` replaces the value shown ("Sólido"). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { settingsUi } from '../settings.svelte';
  import { sliderLabel, sliderRange, type SliderKind } from '../settingsModel';
  import { elevationCss, glowCss, gradient } from '../style';
  import { FONT, rgb, rgba, ts, withAlpha } from '../theme';

  let { kind, label = undefined }: { kind: SliderKind; label?: string } = $props();

  const p = $derived(app.palette);
  const range = $derived(sliderRange(kind));
  const value = $derived(settingsUi.sliderValue(kind));
  const position = $derived((value - range[0]) / (range[1] - range[0]));
  const active = $derived(settingsUi.slider_drag === kind || settingsUi.slider_focus === kind);

  function track(node: HTMLElement) {
    settingsUi.sliderEls[kind] = node;
    return {
      destroy() {
        if (settingsUi.sliderEls[kind] === node) delete settingsUi.sliderEls[kind];
      },
    };
  }
</script>

<div style="display:flex;align-items:center;gap:12px">
  <div
    class="track"
    role="presentation"
    use:track
    onpointerdown={(e) => {
      if (e.button !== 0) return;
      settingsUi.startSliderDrag(kind, e.clientX);
    }}
  >
    <div class="abs" style="top:11px;width:100%;height:6px;border-radius:9999px;background:{rgba(p.glass_border)}"></div>
    <div
      class="abs"
      style="top:11px;width:{position * 100}%;height:6px;border-radius:9999px;background:{gradient(90, withAlpha(p.accent, 0.55), 0, rgb(p.accent), 1)}"
    ></div>
    <div
      class="abs"
      style="top:5px;left:{position * 100}%;margin-left:-9px;width:18px;height:18px;border-radius:9999px;background:#ffffff;border:2px solid {rgb(p.accent)};box-shadow:{active ? glowCss(p.accent, 0.7, 12) : elevationCss(0.5)}"
    ></div>
  </div>
  <div
    style="width:52px;flex-shrink:0;text-align:right;font-size:{ts(FONT)}px;font-weight:600;color:{rgb(active ? p.accent : p.text)}"
  >
    {label ?? sliderLabel(kind, value)}
  </div>
</div>

<style>
  .track {
    position: relative;
    flex: 1 1 0%;
    height: 28px;
    cursor: pointer;
  }
</style>
