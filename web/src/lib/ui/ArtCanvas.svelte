<!-- A canvas painting animated profile art (avatar borders, nameplates) at time `t`
     (`anim::art_frame`): only while on screen, frozen while the window is in the back,
     at the still pose for art held still until hovered. -->
<script lang="ts" module>
  import { isWindowPaused } from '../anim.svelte';

  const sized = new WeakMap<Element, (w: number, h: number) => void>();
  const seen = new WeakMap<Element, (v: boolean) => void>();
  let sizeObserver: ResizeObserver | null = null;
  let seenObserver: IntersectionObserver | null = null;

  export function observeSize(el: Element, onSize: (w: number, h: number) => void): () => void {
    sizeObserver ??= new ResizeObserver((entries) => {
      for (const entry of entries) sized.get(entry.target)?.(entry.contentRect.width, entry.contentRect.height);
    });
    sized.set(el, onSize);
    sizeObserver.observe(el);
    return () => {
      sizeObserver?.unobserve(el);
      sized.delete(el);
    };
  }

  export function observeVisible(el: Element, onVisible: (v: boolean) => void): () => void {
    seenObserver ??= new IntersectionObserver((entries) => {
      for (const entry of entries) seen.get(entry.target)?.(entry.isIntersecting);
    });
    seen.set(el, onVisible);
    seenObserver.observe(el);
    return () => {
      seenObserver?.unobserve(el);
      seen.delete(el);
    };
  }

  export function canvasScale(mobile: boolean): number {
    return Math.min(devicePixelRatio || 1, mobile ? 1.25 : 1.5);
  }

  export function holdFrame(): boolean {
    return isWindowPaused() || (typeof document !== 'undefined' && document.hidden);
  }

  export function wipe(ctx: CanvasRenderingContext2D, pw: number, ph: number) {
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = 'source-over';
    ctx.clearRect(0, 0, pw, ph);
  }

  const frameLimit = 32;
  const stillLimit = 48;
  let frameAt = NaN;
  const frameSources = new Map<string, HTMLCanvasElement>();
  const holding = new WeakMap<HTMLCanvasElement, { key: string; at: number }>();
  const stillFrames = new Map<string, HTMLCanvasElement>();

  function frameSource(key: string, at: number): HTMLCanvasElement | undefined {
    if (at !== frameAt) {
      frameAt = at;
      frameSources.clear();
      return undefined;
    }
    const source = frameSources.get(key);
    const held = source && holding.get(source);
    return held && held.at === at && held.key === key ? source : undefined;
  }

  function hold(key: string, at: number, canvas: HTMLCanvasElement) {
    const held = holding.get(canvas);
    if (!held) holding.set(canvas, { key, at });
    else [held.key, held.at] = [key, at];
  }

  function keepFrame(key: string, at: number, canvas: HTMLCanvasElement) {
    hold(key, at, canvas);
    if (frameSources.size < frameLimit) frameSources.set(key, canvas);
  }

  function stillFrame(key: string, pw: number, ph: number, paint: (ctx: CanvasRenderingContext2D) => void): HTMLCanvasElement {
    const cached = stillFrames.get(key);
    if (cached) {
      stillFrames.delete(key);
      stillFrames.set(key, cached);
      return cached;
    }
    let frame: HTMLCanvasElement | undefined;
    if (stillFrames.size >= stillLimit) {
      const oldest = stillFrames.keys().next().value!;
      frame = stillFrames.get(oldest);
      stillFrames.delete(oldest);
    }
    frame ??= document.createElement('canvas');
    frame.width = pw;
    frame.height = ph;
    paint(frame.getContext('2d')!);
    stillFrames.set(key, frame);
    return frame;
  }
</script>

<script lang="ts">
  import { artTime } from '../anim.svelte';
  import { app } from '../state.svelte';
  import { Pen } from '../art/pen';
  import type { PhotoMask } from '../art/photoMask';
  import { decorationPending, paintDecoration, MARGIN } from '../art/decorations';
  import { paintNameplate } from '../art/nameplates';
  import { byTheme } from '../art/registry';

  let {
    kind,
    id,
    front = false,
    mask = null,
    size = 0,
    radius = 0,
    t,
    flat = false,
    style = '',
  }: {
    kind: 'decoration' | 'nameplate' | 'ambience';
    id: string;
    front?: boolean;
    mask?: PhotoMask | null;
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
  const look = $derived.by(() => {
    if (kind === 'decoration') return decorationPending(id) ? '' : `${id}|${mask ? `m${mask.id}` : front ? 1 : 0}|${size}|${box.w}|${box.h}`;
    return kind === 'nameplate' && byTheme(id) ? `placa|${id}|${radius}|${flat}|${box.w}|${box.h}` : '';
  });
  let painted = false;
  let shownLook = '';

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
    const [at, still] = [time, t < 0];
    const dpr = canvasScale(app.layout.mobile);
    const [pw, ph] = [Math.round(w * dpr), Math.round(h * dpr)];
    const resized = canvas.width !== pw || canvas.height !== ph;
    if (!still && painted && !resized && look === shownLook && holdFrame()) return;
    shownLook = look;
    if (resized) {
      canvas.width = pw;
      canvas.height = ph;
      holding.delete(canvas);
    }
    const ctx = canvas.getContext('2d')!;
    const paint = (target: CanvasRenderingContext2D) => {
      target.setTransform(dpr, 0, 0, dpr, 0, 0);
      if (kind === 'decoration') {
        const pen = new Pen(target, w, h, dpr);
        pen.shift(size * MARGIN, size * MARGIN);
        if (mask) {
          paintDecoration(id, pen, false, size, at);
          pen.punch(size, mask.image);
        }
        paintDecoration(id, pen, front, size, at);
      } else if (kind === 'nameplate') {
        const pen = new Pen(target, w, h, dpr);
        if (flat) pen.flatBottom();
        paintNameplate(id, pen, radius, at);
      }
    };
    const key = look;
    if (key && !still) {
      const source = frameSource(key, at);
      if (source === canvas) return;
      wipe(ctx, pw, ph);
      if (source && source.width === pw && source.height === ph) {
        ctx.drawImage(source, 0, 0);
        hold(key, at, canvas);
      } else {
        paint(ctx);
        keepFrame(key, at, canvas);
      }
      painted = true;
      return;
    }
    holding.delete(canvas);
    wipe(ctx, pw, ph);
    if (key && kind === 'decoration') ctx.drawImage(stillFrame(`${key}|${pw}|${ph}`, pw, ph, paint), 0, 0);
    else paint(ctx);
    painted = true;
  });
</script>

<canvas bind:this={canvas} class="abs" style="pointer-events:none;{style}"></canvas>
