<!-- A canvas painting animated profile art (avatar borders, nameplates) at time `t`
     (`anim::art_frame`): only while on screen, frozen while the window is in the back,
     at the still pose for art held still until hovered. -->
<script lang="ts">
  import { artTime } from '../anim.svelte';
  import { Pen } from '../art/pen';
  import { paintDecoration, MARGIN } from '../art/decorations';
  import { paintNameplate } from '../art/nameplates';

  let {
    kind,
    id,
    front = false,
    size = 0,
    radius = 0,
    t,
    flat = false,
    style = '',
  }: {
    kind: 'decoration' | 'nameplate' | 'ambience';
    id: string;
    front?: boolean;
    size?: number;
    radius?: number;
    t: number;
    flat?: boolean;
    style?: string;
  } = $props();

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
    const [w, h, at] = [box.w, box.h, time];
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
    if (kind === 'decoration') {
      const pen = new Pen(ctx, w, h);
      pen.shift(size * MARGIN, size * MARGIN);
      paintDecoration(id, pen, front, size, at);
    } else if (kind === 'nameplate') {
      const pen = new Pen(ctx, w, h);
      if (flat) pen.flatBottom();
      paintNameplate(id, pen, radius, at);
    }
  });
</script>

<canvas bind:this={canvas} class="abs" style="pointer-events:none;{style}"></canvas>
