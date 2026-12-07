<!-- The app's ambient light (`room::app_light`): soft glows in the accent and two
     neighbouring hues drifting slowly behind the glass, brighter while a stream shows. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { ambilight } from '../ambilight.svelte';
  import { calm, clock } from '../anim.svelte';
  import { stage } from '../stage.svelte';
  import { hsvToRgb, rgbToHsv, withAlpha } from '../theme';

  const p = $derived(app.palette);
  const s = $derived(app.settings);
  const wave = (x: number) => Math.sin(x) * 0.5 + 0.5;

  const lights = $derived.by(() => {
    const strength = [0.5, 0.5, 0.8, 1.15][Math.min(s.ambient_level, 3)];
    const live = app.frames_live || app.sharing;
    const still = s.still_art || s.motion === 0;
    let t = still ? 0 : clock.t;
    if (calm()) t *= 0.5;
    const [w, h] = [app.viewport_w, app.viewport_h];
    if (!(w > 8 && h > 8)) return [];
    const z = ambilight.zones;
    const useVideo = s.ambilight && s.ambilight_bleed && z.active;
    const [hue, sat, val] = rgbToHsv(p.accent);
    const colors = useVideo
      ? [z.primary, z.secondary, z.bottom]
      : [p.accent, hsvToRgb((hue + 38) % 360, sat, val), hsvToRgb((hue + 322) % 360, sat * 0.85, val)];
    const ambiScale = useVideo ? ((s.ambilight_intensity ?? 105) / 100) * (0.45 + 0.65 * z.energy) : 1;
    const cinemaBoost = stage.cinema_mode ? 1.28 : 1;
    const boost = (live ? 1.35 : 1) * ambiScale * cinemaBoost;
    return colors.map((color, i) => {
      const x = w * (0.12 + 0.76 * wave(t * 0.045 + i * 2.1));
      const y = i === 2 ? h * (0.86 + 0.08 * wave(t * 0.05)) : h * (0.04 + 0.1 * wave(t * 0.06 + i * 1.3));
      const alpha = Math.min(0.85, strength * boost * (0.22 + 0.07 * wave(t * 0.25 + i * 1.7)) * (i === 2 ? 0.7 : 1));
      // `Pen::glow_box`: a core of 0.45 of the radii, blurred by a gaussian of sigma 0.38·√(rx·ry).
      const [rx, ry] = [w * 0.34, h * 0.3];
      const blur = Math.sqrt(rx * ry) * 0.38;
      const [hx, hy] = [Math.max(rx * 0.45, 0.5), Math.max(ry * 0.45, 0.5)];
      return { x: x - hx, y: y - hy, w: hx * 2, h: hy * 2, r: Math.min(hx, hy), blur, color: withAlpha(color, alpha) };
    });
  });
</script>

{#if s.ambient || (s.ambilight && s.ambilight_bleed && ambilight.zones.active)}
  <div class="inset0" style="pointer-events:none;overflow:hidden">
    {#each lights as l, i (i)}
      <div
        class="abs"
        style="left:0;top:0;transform:translate3d({l.x}px,{l.y}px,0);width:{l.w}px;height:{l.h}px;border-radius:{l.r}px;background:{l.color};filter:blur({l.blur}px);transition:background-color 0.6s linear;will-change:transform,background-color"
      ></div>
    {/each}
  </div>
{/if}
