<!-- The app's ambient light (`room::app_light`): soft glows in the accent and two
     neighbouring hues drifting slowly behind the glass, brighter while a stream shows. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { ambilight } from '../ambilight.svelte';
  import { calm, clock, useClockWhen } from '../anim.svelte';
  import { stage } from '../stage.svelte';
  import { hsvToRgb, rgbToHsv, withAlpha } from '../theme';

  const p = $derived(app.palette);
  const s = $derived(app.settings);
  const wave = (x: number) => Math.sin(x) * 0.5 + 0.5;
  const still = $derived(s.still_art || s.motion === 0);

  useClockWhen(() => s.ambient && !still && !app.layout.mobile);

  const lights = $derived.by(() => {
    const strength = [0.5, 0.5, 0.8, 1.15][Math.min(s.ambient_level, 3)];
    const live = app.rooms.framesLive || app.rooms.sharing;
    let t = still || app.layout.mobile ? 0 : clock.t;
    if (calm()) t *= 0.5;
    const [w, h] = [app.layout.viewportW, app.layout.viewportH];
    if (!(w > 8 && h > 8)) return [];
    const z = ambilight.zones;
    const useVideo = s.ambilight && s.ambilight_bleed && z.active;
    const [hue, sat, val] = rgbToHsv(p.accent);
    const colors = useVideo
      ? [z.primary, z.secondary, z.bottom]
      : [p.accent, hsvToRgb((hue + 38) % 360, sat, val), hsvToRgb((hue + 322) % 360, sat * 0.85, val)];
    const ambiScale = useVideo ? ((s.ambilight_intensity ?? 105) / 100) * (0.45 + 0.65 * z.energy) : 1;
    const cinemaBoost = stage.controls.cinemaMode ? 1.28 : 1;
    const boost = (live ? 1.35 : 1) * ambiScale * cinemaBoost;
    return colors.map((color, i) => {
      const x = w * (0.12 + 0.76 * wave(t * 0.045 + i * 2.1));
      const y = i === 2 ? h * (0.86 + 0.08 * wave(t * 0.05)) : h * (0.04 + 0.1 * wave(t * 0.06 + i * 1.3));
      const alpha = Math.min(0.85, strength * boost * (0.22 + 0.07 * wave(t * 0.25 + i * 1.7)) * (i === 2 ? 0.7 : 1));
      const [rx, ry] = [w * 0.34, h * 0.3];
      const [ow, oh] = [rx * 3.1, ry * 3.1];
      const bg = `radial-gradient(closest-side, ${withAlpha(color, alpha)} 0%, ${withAlpha(color, alpha * 0.55)} 35%, ${withAlpha(color, alpha * 0.18)} 65%, transparent 100%)`;
      return { x: x - ow / 2, y: y - oh / 2, w: ow, h: oh, bg };
    });
  });
</script>

{#if s.ambient || (s.ambilight && s.ambilight_bleed && ambilight.zones.active)}
  <div class="inset0" style="pointer-events:none;overflow:hidden">
    {#each lights as l, i (i)}
      <div
        class="abs"
        style="left:0;top:0;transform:translate3d({l.x}px,{l.y}px,0);width:{l.w}px;height:{l.h}px;background:{l.bg}"
      ></div>
    {/each}
  </div>
{/if}
