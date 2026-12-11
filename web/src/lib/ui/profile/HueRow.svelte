<script lang="ts">
  import { app } from '../../state.svelte';
  import { hueShift } from '../../art/variant';
  import { elevationCss, ringCss } from '../../style';
  import { FONT_SM, rgb, rgba, ts } from '../../theme';
  import * as icons from '../../icons';
  import Btn from '../Btn.svelte';

  let { hue, color, disabled = false, onchange }: { hue: number; color: number; disabled?: boolean; onchange: (hue: number) => void } = $props();

  const p = $derived(app.palette);
  const [step, last] = [10, 350];
  let dragging = $state(false);
  let focused = $state(false);
  const position = $derived(Math.min(hue, last) / last);
  const stops = $derived(Array.from({ length: 36 }, (_, i) => rgb(hueShift(color, i * step))).join(','));
  const shown = $derived(hueShift(color, hue));

  function move(e: PointerEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const f = Math.min(Math.max((e.clientX - box.left - 9) / Math.max(box.width - 18, 1), 0), 1);
    const next = Math.round((f * last) / step) * step;
    if (next !== hue) onchange(next);
  }

  function key(e: KeyboardEvent) {
    const by = e.key === 'ArrowRight' || e.key === 'ArrowUp' ? step : e.key === 'ArrowLeft' || e.key === 'ArrowDown' ? -step : 0;
    if (!by) return;
    e.preventDefault();
    onchange(Math.min(Math.max(hue + by, 0), last));
  }
</script>

<div style="display:flex;align-items:center;gap:12px;{disabled ? 'opacity:0.45;pointer-events:none' : ''}">
  <div style="flex-shrink:0;font-size:{ts(FONT_SM + 0.5)}px;font-weight:600;color:{rgb(p.text)}">Matiz</div>
  <div
    class="track no-swipe"
    role="slider"
    tabindex={disabled ? -1 : 0}
    aria-label="Matiz"
    aria-valuemin={0}
    aria-valuemax={last}
    aria-valuenow={hue}
    onpointerdown={(e) => {
      if (e.button !== 0) return;
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      dragging = true;
      move(e);
    }}
    onpointermove={(e) => dragging && move(e)}
    onpointerup={() => (dragging = false)}
    onpointercancel={() => (dragging = false)}
    onfocus={() => (focused = true)}
    onblur={() => (focused = false)}
    onkeydown={key}
  >
    <div class="abs" style="top:9px;left:0;right:0;height:10px;border-radius:9999px;background:linear-gradient(90deg,{stops});border:1px solid {rgba(p.glass_border)}"></div>
    <div
      class="abs"
      style="top:5px;left:calc({position} * (100% - 18px));width:18px;height:18px;border-radius:9999px;background:{rgb(shown)};border:2px solid #ffffff;box-shadow:{dragging || focused ? ringCss(shown) : elevationCss(0.5)}"
    ></div>
  </div>
  <div style="width:56px;flex-shrink:0;text-align:right;font-size:{ts(FONT_SM + 0.5)}px;font-weight:600;color:{rgb(hue ? p.text : p.muted)}">
    {hue ? `${hue}°` : 'Original'}
  </div>
  <Btn glyph={icons.REFRESH} tone="ghost" tip="Voltar à cor original" style="height:28px" onclick={() => onchange(0)} />
</div>

<style>
  .track {
    position: relative;
    flex: 1 1 0%;
    height: 28px;
    cursor: pointer;
    touch-action: pan-y;
    outline: none;
  }
</style>
