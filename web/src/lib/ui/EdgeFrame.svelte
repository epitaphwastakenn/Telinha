<script lang="ts">
  import { artTime } from '../anim.svelte';
  import { Pen } from '../art/pen';
  import { findTheme } from '../art/profileThemes';
  import { byTheme } from '../art/registry';
  import { app } from '../state.svelte';
  import { canvasScale, observeSize } from './ArtCanvas.svelte';

  let { id, radius = 0 }: { id: string; radius?: number } = $props();

  const [solid, reach] = [18, 64];
  let host = $state<HTMLDivElement>();
  let box = $state({ w: 0, h: 0, scale: 1 });
  let canvases = $state<HTMLCanvasElement[]>([]);
  const scale = $derived(box.scale);
  const size = $derived([Math.round(box.w * scale), Math.round(box.h * scale)]);

  const pieces = $derived.by(() => {
    const [w, h] = size;
    const band = Math.round(reach * scale);
    if (!(w > 0 && h > 0)) return [];
    if (w <= band * 2 || h <= band * 2) return [[0, 0, w, h]];
    return [[0, 0, w, band], [0, h - band, w, band], [0, band, band, h - band * 2], [w - band, band, band, h - band * 2]];
  });

  $effect(() => (host ? observeSize(host, (w, h) => (box = { w, h, scale: canvasScale(app.layout.mobile) })) : undefined));

  function layer(w: number, h: number): OffscreenCanvasRenderingContext2D {
    return new OffscreenCanvas(w, h).getContext('2d')!;
  }

  function edges(w: number, h: number): OffscreenCanvas {
    const ctx = layer(w, h);
    for (const [x, y] of [[0, reach], [0, -reach], [reach, 0], [-reach, 0]]) {
      const [fromX, fromY] = [x < 0 ? w : 0, y < 0 ? h : 0];
      const fade = ctx.createLinearGradient(fromX, fromY, fromX + x * scale, fromY + y * scale);
      fade.addColorStop(solid / reach, '#000');
      fade.addColorStop(1, 'transparent');
      ctx.fillStyle = fade;
      ctx.fillRect(0, 0, w, h);
    }
    return ctx.canvas;
  }

  $effect(() => {
    const [[w, h], theme, art] = [size, findTheme(id), byTheme(id)];
    if (!pieces.length || !theme || !art?.frame || !(box.w >= 8 && box.h >= 8)) return;
    const ctx = layer(w, h);
    ctx.save();
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
    const pen = new Pen(ctx as unknown as CanvasRenderingContext2D, box.w, box.h, scale);
    pen.hue = theme.hue;
    art.frame(pen, radius, artTime(-1));
    ctx.restore();
    ctx.globalCompositeOperation = 'destination-in';
    ctx.drawImage(edges(w, h), 0, 0);
    pieces.forEach(([x, y, pw, ph], i) => {
      const canvas = canvases[i];
      if (!canvas) return;
      canvas.width = pw;
      canvas.height = ph;
      canvas.getContext('2d')!.drawImage(ctx.canvas, -x, -y);
    });
  });
</script>

<div class="inset0" bind:this={host} style="inset:-1px;pointer-events:none">
  {#each pieces as [x, y, w, h], i (i)}
    <canvas bind:this={canvases[i]} style="position:absolute;left:{(x / size[0]) * 100}%;top:{(y / size[1]) * 100}%;width:{(w / size[0]) * 100}%;height:{(h / size[1]) * 100}%"></canvas>
  {/each}
</div>
