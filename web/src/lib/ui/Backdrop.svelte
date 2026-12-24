<!-- What lies behind the app's glass (`backdrop::backdrop_view`): the theme's gradient,
     or a photo styled in Rust, with its fade and vignette laid over it. -->
<script lang="ts">
  import { invoke, media } from '../api';
  import { app } from '../state.svelte';
  import { easeOutCubic } from '../anim.svelte';
  import { gradientColors, mix, rgb, type PhotoBackdrop } from '../theme';
  import { gradient } from '../style';
  import { draft } from '../draft.svelte';
  import { toast } from '../toasts.svelte';
  import { settingsUi } from '../settings.svelte';
  import { restylesPhoto } from '../settingsModel';

  const PARALLAX_MAX = 0.06;
  const s = $derived(app.settings);
  const p = $derived(app.palette);
  const W = $derived(app.layout.viewportW);
  const H = $derived(app.layout.viewportH);

  /** The theme's gradient as it shows now. */
  const paint = $derived.by(() => {
    // The draft's gradient while a theme is being edited (chosen_gradient).
    const edited = draft.gradient;
    const g = edited ? edited.gradient : s.design?.gradient;
    if (!g) return null;
    const colors = gradientColors(g, edited ? edited.mode : s.theme);
    return { colors, angle: g.angle, start: g.start, end: g.end, strength: g.strength };
  });

  function fadeDegrees(b: PhotoBackdrop): number | null {
    const sides: Record<string, number | null> = { none: null, top: 0, right: 90, bottom: 180, left: 270 };
    const side = sides[b.fade] ?? null;
    if (side == null) return null;
    return (b.fade_angle ?? side) % 360;
  }

  const look = $derived.by(() => {
    const b = s.backdrop;
    if (!b) return null;
    return {
      blur: b.blur, pixel: b.pixel, dither: b.dither, grain: b.grain, saturation: b.saturation, brightness: b.brightness,
      duotone: b.duotone,
      duo: b.duotone > 0 ? [mix(p.base, 0x000000, 0.35), mix(p.accent, 0xffffff, 0.15)] : [0, 0],
      halftone: b.halftone, scanlines: b.scanlines, posterize: b.posterize, chroma: b.chroma, glitch: b.glitch,
      edges: b.edges, bloom: b.bloom, hue: b.hue, invert: b.invert,
    };
  });

  type Shown = { file: string; key: string; path: string; width: number; height: number; edges: number[]; animated: boolean };
  let photo = $state<Shown | null>(null);
  /** The photo and look the settings name now; one load runs at a time, the latest next. */
  let wanted: { file: string; key: string; look: NonNullable<typeof look> } | null = null;
  let busy = false;

  async function pump() {
    if (busy || !wanted || photo?.key === wanted.key) return;
    // A still is styled again as its sliders move (one load at a time, the latest look
    // next); every frame of a GIF waits for the slider to be let go.
    const dragging = settingsUi.slider_drag;
    if (photo?.animated && photo.file === wanted.file && dragging && restylesPhoto(dragging)) return;
    const { file, key, look: l } = wanted;
    busy = true;
    try {
      const pic = await invoke<{ path: string; width: number; height: number; edges: number[]; animated: boolean }>(
        'backdrop_photo', { file, look: l },
      );
      if (wanted?.file === file) {
        // A new photo fades in; a new look of the same one just swaps.
        if (photo?.file !== file) app.motion.photoFade = 0;
        photo = { file, key, ...pic };
      }
    } catch (error) {
      // An unreadable or missing photo is dropped, not tried again at every launch.
      if (app.settings.backdrop?.file === file) {
        app.settings.backdrop = null;
        app.saveSettings();
        toast('error', error instanceof Error ? error.message : String(error));
      }
    } finally {
      busy = false;
      void pump();
    }
  }

  $effect(() => {
    const b = s.backdrop;
    const l = look;
    if (!b || !l) {
      wanted = null;
      photo = null;
      return;
    }
    wanted = { file: b.file, key: JSON.stringify([b.file, l]), look: l };
    void pump();
  });

  const edgeColor = $derived.by(() => {
    const b = s.backdrop;
    if (!b || !photo || photo.file !== b.file) return null;
    const edge = [1, 3, 0, 2][Math.floor((((fadeDegrees(b) ?? 180) + 45) % 360) / 90)];
    return photo.edges[edge];
  });

  let fade = $state<{ key: string; path: string; degrees: number } | null>(null);
  let vignette = $state<string | null>(null);

  $effect(() => {
    const b = s.backdrop;
    const degrees = b ? fadeDegrees(b) : null;
    const color = b ? (b.fade_color ?? edgeColor) : null;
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

  const shown = $derived(s.backdrop && photo && photo.file === s.backdrop.file ? photo : null);
  const fadeIn = $derived(easeOutCubic(app.motion.photoFade));

  const frame = $derived.by(() => {
    const b = s.backdrop;
    if (!b || !shown) return null;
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
      moves: b.parallax || shown.animated,
      shown: (Math.min(b.strength, 100) / 100) * fadeIn,
    };
  });
</script>

{#if shown || paint}
  <div class="inset0" style="overflow:hidden;pointer-events:none">
    {#if paint && (!shown || fadeIn < 1)}
      <div
        class="inset0"
        style="opacity:{paint.strength};background:{gradient(paint.angle, rgb(paint.colors[0]), paint.start, rgb(paint.colors[1]), paint.end, W, H)}"
      ></div>
    {/if}
    {#if shown && frame && s.backdrop}
      <img
        class="abs"
        src={media(shown.path)}
        data-animated={shown.animated ? 'true' : 'false'}
        alt=""
        style="left:0;top:0;transform:{frame.moves ? `translate3d(${frame.x}px,${frame.y}px,0)` : `translate(${frame.x}px,${frame.y}px)`};width:{frame.w}px;height:{frame.h}px;opacity:{frame.shown};max-width:none"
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
