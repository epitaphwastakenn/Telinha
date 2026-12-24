<!-- A themed card's animated layer (`ProfileTheme::ambience` / `paint_ambience`): two slow lights
     and the theme's own scene, painted over the whole box (`radius` rounds its corners). -->
<script lang="ts">
  import { animating, artTime, clock, seconds } from '../anim.svelte';
  import { Pen, mix } from '../art/pen';
  import { findTheme } from '../art/profileThemes';
  import { byTheme } from '../art/registry';
  import { baseOf } from '../art/variant';
  import { app } from '../state.svelte';
  import { observeSize, observeVisible, canvasScale, holdFrame } from './ArtCanvas.svelte';

  let { id, radius = 0, t, front = false, enter = false, style = '' }: { id: string; radius?: number; t: number; front?: boolean; enter?: boolean; style?: string } = $props();

  const entranceTime = 1.9;
  const longestStep = 0.05;
  let age = 0;
  let seenAt = 0;
  let bornFor: string | null = null;

  let canvas = $state<HTMLCanvasElement>();
  let box = $state({ w: 0, h: 0 });
  let visible = $state(true);
  const time = $derived(artTime(t));
  let painted = false;

  $effect(() => {
    if (!canvas) return;
    const el = canvas;
    const stopSize = observeSize(el, (w, h) => (box = { w, h }));
    const stopSeen = observeVisible(el, (v) => (visible = v));
    return () => {
      stopSize();
      stopSeen();
    };
  });

  $effect(() => {
    const [w, h] = [box.w, box.h];
    if (!canvas || !visible || !(w > 0 && h > 0)) return;
    const [at, themeId, r] = [time, id, radius];
    const dpr = canvasScale(app.layout.mobile);
    const [pw, ph] = [Math.round(w * dpr), Math.round(h * dpr)];
    const resized = canvas.width !== pw || canvas.height !== ph;
    if (t >= 0 && painted && !resized && holdFrame()) return;
    painted = true;
    if (resized) {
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
    if (front) {
      pen.hue = theme.hue;
      const art = byTheme(themeId);
      art?.frame?.(pen, r, at);
      if (enter && art?.entrance && t >= 0 && app.settings.motion !== 0) {
        const now = seconds();
        if (bornFor !== baseOf(themeId)) {
          bornFor = baseOf(themeId);
          age = 0;
          seenAt = now;
        }
        age += Math.min(now - seenAt, longestStep);
        seenAt = now;
        const k = age / (art.entranceTime ?? entranceTime);
        if (k < 1) {
          void clock.frame;
          animating();
          art.entrance(pen, r, k);
        }
      }
      return;
    }
    // Two slow lights give every theme some depth.
    const drift = Math.sin(at * 0.2);
    pen.glowBox(w * (0.85 + drift * 0.05), h * 0.35, w * 0.45, h * 0.3, theme.accent, 0.18);
    pen.glowBox(w * (0.15 - drift * 0.05), h * 0.85, w * 0.45, h * 0.25, mix(theme.accent, theme.bottom, 0.4), 0.16);
    pen.hue = theme.hue;
    byTheme(themeId)?.ambience(pen, r, at);
  });
</script>

<div class="inset0" style="overflow:hidden;pointer-events:none;{front ? `inset:-1px;border-radius:${radius}px;` : ''}{style}">
  <canvas bind:this={canvas} style="position:absolute;inset:0;width:100%;height:100%"></canvas>
</div>
