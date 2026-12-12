<!-- The layer behind everything, at the size of a miniature of the window (`backdrop_view` with a
     smaller viewport): the photo (covering it, framed as set, with its fade and vignette), else the
     theme's gradient. The gradient also shows while a new photo fades in over it. -->
<script lang="ts">
  import { invoke, media } from '../../api';
  import { app } from '../../state.svelte';
  import { draft } from '../../draft.svelte';
  import { easeOutCubic } from '../../anim.svelte';
  import { settingsUi } from '../../settings.svelte';
  import { fadeDegrees } from '../../settingsModel';
  import { gradientColors, rgb } from '../../theme';
  import { gradient as css } from '../../style';

  let { width: W, height: H }: { width: number; height: number } = $props();

  const PARALLAX_MAX = 0.06;
  const s = $derived(app.settings);

  /** The theme's gradient as it shows now: the draft's while the theme is edited. */
  const paint = $derived.by(() => {
    const d = draft.gradient;
    const g = d ? d.gradient : s.design?.gradient;
    if (!g) return null;
    const colors = gradientColors(g, d ? d.mode : s.theme);
    return { colors, angle: g.angle, start: g.start, end: g.end, strength: g.strength };
  });

  const shown = $derived(s.backdrop && settingsUi.photo && settingsUi.photo.file === s.backdrop.file ? settingsUi.photo : null);
  const fadeIn = $derived(easeOutCubic(app.motion.photoFade));

  let fade = $state<{ key: string; path: string; degrees: number } | null>(null);
  let vignette = $state<string | null>(null);

  $effect(() => {
    const b = s.backdrop;
    const degrees = b ? fadeDegrees(b) : null;
    const color = b ? (b.fade_color ?? settingsUi.photoEdgeColor()) : null;
    if (!b || degrees == null || color == null) {
      fade = null;
      return;
    }
    const shape = Math.round((Math.max(W, 1) / Math.max(H, 1)) * 100);
    const key = JSON.stringify([degrees, b.fade_size, color, shape]);
    if (fade?.key === key) return;
    void invoke<string>('backdrop_fade', {
      degrees, size: b.fade_size, color, width: Math.max(W, 1), height: Math.max(H, 1),
    }).then((path) => (fade = { key, path, degrees }));
  });

  $effect(() => {
    if (s.backdrop && s.backdrop.vignette > 0 && !vignette) {
      void invoke<string>('backdrop_vignette').then((path) => (vignette = path));
    }
  });

  const frame = $derived.by(() => {
    const b = s.backdrop;
    if (!b || !shown) return null;
    // Drifting needs room to drift into: the photo grows a little.
    const drift = b.parallax ? (PARALLAX_MAX * Math.min(b.parallax_amount, 100)) / 100 : 0;
    const room = 1 + drift * 2;
    const scale = ((Math.max(W / shown.width, H / shown.height) * Math.min(Math.max(b.zoom, 100), 250)) / 100) * room;
    const [w, h] = [shown.width * scale, shown.height * scale];
    const [dx, dy] = b.parallax ? app.motion.parallax : [0, 0];
    return {
      x: ((W - w) * Math.min(b.x, 100)) / 100 - dx * W * drift,
      y: ((H - h) * Math.min(b.y, 100)) / 100 - dy * H * drift,
      w,
      h,
      shown: (Math.min(b.strength, 100) / 100) * fadeIn,
    };
  });
</script>

{#if shown || paint}
  <div class="inset0" style="overflow:hidden;pointer-events:none">
    {#if paint && (!shown || fadeIn < 1)}
      <div
        class="inset0"
        style="opacity:{paint.strength};background:{css(paint.angle, rgb(paint.colors[0]), paint.start, rgb(paint.colors[1]), paint.end, W, H)}"
      ></div>
    {/if}
    {#if shown && frame && s.backdrop}
      <img
        class="abs"
        src={media(shown.path)}
        data-animated={shown.animated ? 'true' : 'false'}
        alt=""
        style="left:{frame.x}px;top:{frame.y}px;width:{frame.w}px;height:{frame.h}px;opacity:{frame.shown};max-width:none"
      />
      {#if fade && fade.degrees === fadeDegrees(s.backdrop)}
        <img class="inset0" src={media(fade.path)} alt="" data-animated="false" style="width:100%;height:100%;opacity:{frame.shown}" />
      {/if}
      {#if vignette && s.backdrop.vignette > 0}
        <img
          class="inset0"
          src={media(vignette)}
          data-animated="false"
          alt=""
          style="width:100%;height:100%;opacity:{(Math.min(s.backdrop.vignette, 100) / 100) * fadeIn}"
        />
      {/if}
    {/if}
  </div>
{/if}
