<!-- The HSV color wheel dialog (`picker.rs`): a hue ring around a saturation/value triangle,
     what the color is now against what it was, and quick swatches. Drawn over everything
     from the window's root (priority 1800); `settingsUi.picker` says what it edits. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { easeOutCubic } from '../anim.svelte';
  import { settingsUi } from '../settings.svelte';
  import { SIZE, center, ringInner, ringOuter, vertices, wheelPixels } from '../colorWheel';
  import * as icons from '../icons';
  import { elevationCss } from '../style';
  import { ACCENT_SWATCHES, FONT_SM, hsvToRgb, rad, readableName, rgb, rgba, ts, withAlpha } from '../theme';
  import Btn from './Btn.svelte';
  import Icon from './Icon.svelte';

  const p = $derived(app.palette);
  const picker = $derived(settingsUi.picker);
  const color = $derived(picker ? hsvToRgb(picker.h, picker.s, picker.v) : 0);
  const shown = $derived(picker ? easeOutCubic(picker.anim) : 0);

  let canvas = $state<HTMLCanvasElement>();
  let drawn = -1000;

  // The wheel is drawn again when the hue changes.
  $effect(() => {
    const hue = picker?.h;
    if (hue == null || !canvas) return;
    if (Math.abs(drawn - hue) <= 0.25) return;
    drawn = hue;
    const ctx = canvas.getContext('2d')!;
    ctx.putImageData(new ImageData(wheelPixels(hue) as unknown as ImageDataArray, SIZE, SIZE), 0, 0);
  });

  $effect(() => {
    if (!picker) drawn = -1000;
  });

  const markers = $derived.by(() => {
    if (!picker) return null;
    const ringMid = (ringInner() + ringOuter()) / 2;
    const angle = (picker.h * Math.PI) / 180;
    const hx = center() + ringMid * Math.cos(angle);
    const hy = center() - ringMid * Math.sin(angle);
    const [[x1, y1], [x2, y2], [x3, y3]] = vertices();
    const wh = picker.s * picker.v;
    const ww = picker.v * (1 - picker.s);
    const wb = 1 - picker.v;
    return { hx, hy, sx: wh * x1 + ww * x2 + wb * x3, sy: wh * y1 + ww * y2 + wb * y3 };
  });

  const texts = $derived.by(() => {
    const t = picker?.target;
    switch (t?.kind) {
      case 'accent': return ['Cor de destaque', 'Cores aplicadas ficam salvas em Suas cores.'];
      case 'themeColor': return ['Cor do tema', 'Arraste no anel para o tom e no triângulo para o brilho.'];
      case 'gradientColor': return ['Cor do gradiente', 'Aparece atrás do vidro do app inteiro.'];
      case 'fadeColor': return ['Cor do esmaecer', 'A cor em que a imagem se dissolve na borda.'];
      case 'custom': return [t.title, t.subtitle];
      default: return ['', ''];
    }
  });

  const saved = $derived(picker?.target.kind === 'accent' && app.settings.saved_accents.length > 0);
  const quick = $derived(saved ? app.settings.saved_accents : ACCENT_SWATCHES);

  function wheelEl(node: HTMLElement) {
    settingsUi.pickerEl = node;
    return {
      destroy() {
        if (settingsUi.pickerEl === node) settingsUi.pickerEl = null;
      },
    };
  }
</script>

{#if picker && markers}
  <div
    class="backdrop"
    role="presentation"
    onpointerdown={() => settingsUi.closePicker(true)}
    style="background:{withAlpha(0, 0.35 * picker.anim)}"
  >
    <div
      class="modal"
      role="presentation"
      onpointerdown={(e) => e.stopPropagation()}
      style="border-radius:{rad(18)}px;background:{withAlpha(p.panel, 0.99)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.3)};opacity:{picker.anim};margin-top:{(1 - shown) * 16}px;color:{rgb(p.text)}"
    >
      <div style="display:flex;align-items:center;gap:12px">
        <div
          class="center"
          style="width:34px;height:34px;border-radius:{rad(10)}px;background:{withAlpha(color, 0.18)};color:{rgb(color)}"
        >
          <Icon glyph={icons.PALETTE} size={15} />
        </div>
        <div style="flex:1 1 0%">
          <div style="font-size:{ts(16)}px;font-weight:600">{texts[0]}</div>
          <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{texts[1]}</div>
        </div>
      </div>
      <div style="display:flex;gap:20px;align-items:flex-start">
        <div
          class="wheel no-swipe"
          role="presentation"
          use:wheelEl
          onpointerdown={(e) => settingsUi.pickerPick(e.clientX, e.clientY, true)}
        >
          <canvas bind:this={canvas} width={SIZE} height={SIZE} class="abs" style="inset:0;width:100%;height:100%"></canvas>
          <div
            class="abs"
            style="left:{markers.hx - 9}px;top:{markers.hy - 9}px;width:18px;height:18px;border-radius:9999px;border:2px solid #ffffff;background:{rgb(hsvToRgb(picker.h, 1, 1))};box-shadow:{elevationCss(0.8)}"
          ></div>
          <div
            class="abs"
            style="left:{markers.sx - 8}px;top:{markers.sy - 8}px;width:16px;height:16px;border-radius:9999px;border:2px solid #ffffff;background:{rgb(color)};box-shadow:{elevationCss(0.8)}"
          ></div>
        </div>
        <div style="flex:1 1 0%;min-width:0;display:flex;flex-direction:column;gap:12px">
          <div
            style="height:84px;border-radius:{rad(12)}px;overflow:hidden;border:1px solid {rgba(p.glass_border)};display:flex"
          >
            <div
              class="half"
              style="background:{rgb(picker.start)};font-size:{ts(10)}px;color:{rgb(readableName(0xffffff, picker.start))}"
            >
              Atual
            </div>
            <div
              class="half"
              style="background:{rgb(color)};font-size:{ts(10)}px;color:{rgb(readableName(0xffffff, color))}"
            >
              Nova
            </div>
          </div>
          <div style="font-size:{ts(FONT_SM - 1)}px;font-weight:600;color:{rgb(p.muted)}">{saved ? 'Suas cores' : 'Sugestões'}</div>
          <div style="display:flex;flex-wrap:wrap;gap:6px">
            {#each quick as swatch, i (i)}
              <div
                class="swatch"
                role="presentation"
                onclick={() => settingsUi.pickerSet(swatch)}
                style="background:{rgb(swatch)};border:2px solid {swatch === color ? rgb(p.text) : rgba(p.glass_border)}"
              ></div>
            {/each}
          </div>
        </div>
      </div>
      <div style="display:flex;justify-content:flex-end;gap:8px">
        <Btn tone="ghost" text="Cancelar" onclick={() => settingsUi.closePicker(false)} />
        <Btn tone="primary" glyph={icons.CHECK} text="Aplicar" onclick={() => settingsUi.closePicker(true)} />
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 1800;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .modal {
    width: 520px;
    max-width: 95%;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .wheel {
    touch-action: none;
    position: relative;
    width: 232px;
    height: 232px;
    flex-shrink: 0;
    cursor: pointer;
  }
  .half {
    flex: 1 1 0%;
    display: flex;
    align-items: flex-end;
    padding: 6px;
  }
  .swatch {
    width: 22px;
    height: 22px;
    border-radius: 9999px;
    cursor: pointer;
  }
  .swatch:hover {
    opacity: 0.8;
  }
</style>
