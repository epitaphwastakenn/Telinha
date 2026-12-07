<!-- A themed card's animated layer (`ProfileTheme::ambience` / `paint_ambience`): two slow lights
     and the theme's own scene, painted over the whole box (`radius` rounds its corners). -->
<script lang="ts">
  import { artTime } from '../anim.svelte';
  import { Pen, mix } from '../art/pen';
  import { findTheme } from '../art/profileThemes';
  import { byTheme } from '../art/registry';

  let { id, radius = 0, t, style = '' }: { id: string; radius?: number; t: number; style?: string } = $props();

  let canvas = $state<HTMLCanvasElement>();
  let box = $state({ w: 0, h: 0 });
  let visible = $state(true);
  const time = $derived(artTime(t));

  $effect(() => {
    if (!canvas) return;
    const resize = new ResizeObserver(([entry]) => {
      const r = entry.contentRect;
      box = { w: r.width, h: r.height };
    });
    resize.observe(canvas);
    const seen = new IntersectionObserver(([entry]) => (visible = entry.isIntersecting));
    seen.observe(canvas);
    return () => {
      resize.disconnect();
      seen.disconnect();
    };
  });

  $effect(() => {
    const [w, h, at, themeId, r] = [box.w, box.h, time, id, radius];
    if (!canvas || !visible || !(w > 0 && h > 0)) return;
    const dpr = devicePixelRatio || 1;
    const [pw, ph] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (canvas.width !== pw || canvas.height !== ph) {
      canvas.width = pw;
      canvas.height = ph;
    }
    const ctx = canvas.getContext('2d')!;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, pw, ph);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const theme = findTheme(themeId);
    if (!theme || !(w >= 8 && h >= 8)) return;
    const pen = new Pen(ctx, w, h);
    // Two slow lights give every theme some depth.
    const drift = Math.sin(at * 0.2);
    pen.glowBox(w * (0.85 + drift * 0.05), h * 0.35, w * 0.45, h * 0.3, theme.accent, 0.18);
    pen.glowBox(w * (0.15 - drift * 0.05), h * 0.85, w * 0.45, h * 0.25, mix(theme.accent, theme.bottom, 0.4), 0.16);
    byTheme(themeId)?.ambience(pen, r, at);
  });
</script>

<div class="inset0" style="overflow:hidden;pointer-events:none;{style}">
  <canvas bind:this={canvas} style="position:absolute;inset:0;width:100%;height:100%"></canvas>
</div>
