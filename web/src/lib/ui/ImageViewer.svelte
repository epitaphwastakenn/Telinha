<!-- A picture from the chat opened over everything (`image_viewer::image_viewer_view`): the
     window darkens, the picture shows as large as fits, and it can be saved, its link
     copied or opened in the browser, or its post opened. Mount it in the overlay layer
     (Rust priority 1450). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { easeOutCubic } from '../anim.svelte';
  import { extras, imageUrl, isKey, previewKey } from '../chatExtras.svelte';
  import { openUrl } from '../open';
  import { FONT_SM, rad, ts, withAlpha } from '../theme';
  import { toast } from '../toasts.svelte';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';

  const viewer = $derived(extras.viewer);
  const anim = $derived(extras.viewer_anim);
  const grow = $derived(easeOutCubic(anim));
  // While the full picture comes, the preview the chat already shows.
  const chatPicture = $derived(viewer ? isKey(viewer.image) : false);
  const natural = $derived(viewer ? (viewer.full ?? viewer.preview) : null);
  const box = $derived.by((): [number, number] => {
    const [maxW, maxH] = [app.layout.viewportW * 0.9, app.layout.viewportH * 0.78];
    if (!natural) return [Math.min(maxW, 480), Math.min(maxH, 320)];
    const scale = Math.min(maxW / natural.w, maxH / natural.h, viewer?.full ? 1 : 2);
    return [natural.w * scale, natural.h * scale];
  });
  const src = $derived.by(() => {
    if (!viewer) return '';
    return imageUrl(viewer.full || !chatPicture ? viewer.image : previewKey(viewer.image));
  });

  const copy = (text: string) => void navigator.clipboard.writeText(text).catch(() => {});
  const gallery = $derived(viewer && chatPicture ? extras.gallery(viewer.image) : []);
  const place = $derived(viewer ? gallery.indexOf(viewer.image) : -1);
  const zoomMax = 8;
  let zoom = $state(1);
  let panX = $state(0);
  let panY = $state(0);
  let dragging = $state(false);

  $effect(() => {
    void viewer?.image;
    zoom = 1;
    panX = 0;
    panY = 0;
  });

  function zoomTo(next: number, x = 0, y = 0) {
    const level = Math.min(Math.max(next, 1), zoomMax);
    const ratio = level / zoom;
    panX = level === 1 ? 0 : x - (x - panX) * ratio;
    panY = level === 1 ? 0 : y - (y - panY) * ratio;
    zoom = level;
  }

  function fromCenter(e: MouseEvent): [number, number] {
    return [e.clientX - app.layout.viewportW / 2, e.clientY - app.layout.viewportH / 2];
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    const [x, y] = fromCenter(e);
    zoomTo(zoom * Math.exp(-e.deltaY * 0.0016), x, y);
  }

  function pictureDown(e: MouseEvent) {
    e.stopPropagation();
    if (zoom <= 1) return;
    dragging = true;
    const start = [e.clientX - panX, e.clientY - panY];
    const move = (ev: MouseEvent) => {
      panX = ev.clientX - start[0];
      panY = ev.clientY - start[1];
    };
    const up = () => {
      dragging = false;
      removeEventListener('mousemove', move);
      removeEventListener('mouseup', up);
    };
    addEventListener('mousemove', move);
    addEventListener('mouseup', up);
  }

  const fingers = new Map<number, [number, number]>();
  let pinchFrom: { dist: number; x: number; y: number } | null = null;
  let swipeFrom: [number, number] | null = null;

  function pinchShape() {
    const [a, b] = [...fingers.values()];
    return { dist: Math.max(1, Math.hypot(a[0] - b[0], a[1] - b[1])), x: (a[0] + b[0]) / 2 - app.layout.viewportW / 2, y: (a[1] + b[1]) / 2 - app.layout.viewportH / 2 };
  }

  function touchDown(e: PointerEvent) {
    if (e.pointerType !== 'touch') return;
    if (e.isPrimary) fingers.clear();
    fingers.set(e.pointerId, [e.clientX, e.clientY]);
    pinchFrom = fingers.size === 2 ? pinchShape() : null;
    swipeFrom = fingers.size === 1 && zoom <= 1 ? [e.clientX, e.clientY] : null;
  }

  function touchMove(e: PointerEvent) {
    const last = fingers.get(e.pointerId);
    if (e.pointerType !== 'touch' || !last) return;
    fingers.set(e.pointerId, [e.clientX, e.clientY]);
    if (pinchFrom && fingers.size >= 2) {
      const next = pinchShape();
      zoomTo(zoom * (next.dist / pinchFrom.dist), next.x, next.y);
      if (zoom > 1) {
        panX += next.x - pinchFrom.x;
        panY += next.y - pinchFrom.y;
      }
      pinchFrom = next;
    } else if (fingers.size === 1 && zoom > 1) {
      panX += e.clientX - last[0];
      panY += e.clientY - last[1];
    }
  }

  function touchUp(e: PointerEvent) {
    if (e.pointerType !== 'touch' || !fingers.delete(e.pointerId)) return;
    if (pinchFrom) {
      pinchFrom = null;
      if (zoom < 1.06) zoomTo(1);
    } else if (swipeFrom && fingers.size === 0 && zoom <= 1) {
      const dx = e.clientX - swipeFrom[0];
      const dy = e.clientY - swipeFrom[1];
      if (Math.abs(dx) > 56 && Math.abs(dx) > Math.abs(dy) * 1.5) extras.stepImage(dx < 0 ? 1 : -1);
    }
    swipeFrom = null;
  }

  function doubleClick(e: MouseEvent) {
    const [x, y] = fromCenter(e);
    zoomTo(zoom > 1 ? 1 : 2.5, x, y);
  }

  $effect(() => {
    if (!viewer) return;
    const key = (e: KeyboardEvent) => {
      if (e.key === 'ArrowLeft') extras.stepImage(-1);
      else if (e.key === 'ArrowRight') extras.stepImage(1);
      else if (e.key === '+' || e.key === '=') zoomTo(zoom * 1.4);
      else if (e.key === '-') zoomTo(zoom / 1.4);
      else if (e.key === '0') zoomTo(1);
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    addEventListener('keydown', key, true);
    return () => removeEventListener('keydown', key, true);
  });
</script>

{#snippet button(glyph: string, label: string, click: () => void)}
  <div
    class="button"
    role="presentation"
    use:tip={label}
    onclick={click}
    style="border-radius:{rad(10)}px"
  >
    <LineIcon name={glyph} size={17} color="#ffffff" />
  </div>
{/snippet}

{#if viewer}
  <div
    class="viewer"
    role="presentation"
    onmousedown={(e) => {
      if (e.button === 0) extras.closeImageViewer();
    }}
    onwheel={wheel}
    onpointerdown={touchDown}
    onpointermove={touchMove}
    onpointerup={touchUp}
    onpointercancel={touchUp}
    style="background:{withAlpha(0x000000, 0.86 * anim)}"
  >
    {#if gallery.length > 1}
      <div class="count" style="opacity:{anim};font-size:{ts(FONT_SM + 1)}px">{place + 1} de {gallery.length}</div>
      {#if place > 0}
        <div class="side left" role="presentation" use:tip={'Anterior (←)'} onmousedown={(e) => e.stopPropagation()} onclick={() => extras.stepImage(-1)}><LineIcon name={line.chevronLeft} size={24} color="#ffffff" /></div>
      {/if}
      {#if place < gallery.length - 1}
        <div class="side right" role="presentation" use:tip={'Próxima (→)'} onmousedown={(e) => e.stopPropagation()} onclick={() => extras.stepImage(1)}><LineIcon name={line.chevronRight} size={24} color="#ffffff" /></div>
      {/if}
    {/if}
    <div class="tools" style="opacity:{anim}" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      {@render button(line.DOWNLOAD, 'Baixar', () => void extras.saveViewedImage())}
      {#if !chatPicture}
        {@const image = viewer.image}
        {@render button(line.LINK, 'Copiar link da imagem', () => {
          copy(image);
          toast('success', 'Link da imagem copiado.');
        })}
        {@render button(line.OPEN, 'Abrir no navegador', () => openUrl(image))}
      {/if}
      {#if viewer.link}
        {@const link = viewer.link}
        {@render button(line.MESSAGE, 'Ir para a publicação', () => openUrl(link))}
      {/if}
      <div style="width:8px"></div>
      {@render button(line.X, 'Fechar (Esc)', () => extras.closeImageViewer())}
    </div>
    <div class="stage">
      <div
        class="picture"
        role="presentation"
        onmousedown={pictureDown}
        ondblclick={doubleClick}
        style="width:{box[0] * (0.92 + 0.08 * grow)}px;height:{box[1] * (0.92 + 0.08 * grow)}px;opacity:{anim};border-radius:{rad(8)}px;transform:translate({panX}px, {panY}px) scale({zoom});cursor:{zoom > 1 ? (dragging ? 'grabbing' : 'grab') : 'zoom-in'}"
      >
        {#if natural}
          <img {src} alt="" draggable="false" />
        {:else if !viewer.failed}
          <LoadingDots color={0xffffff} />
        {/if}
      </div>
      {#if !chatPicture}
        {@const image = viewer.image}
        <div
          class="browser"
          role="presentation"
          onmousedown={(e) => e.stopPropagation()}
          onclick={() => openUrl(image)}
          style="font-size:{ts(FONT_SM + 1)}px;opacity:{0.75 * anim}"
        >
          {viewer.failed ? 'Não foi possível carregar em tamanho original. Abrir no navegador' : 'Abrir no navegador'}
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .viewer {
    position: absolute;
    inset: 0;
    z-index: 1450;
    touch-action: none;
  }
  .tools {
    position: absolute;
    top: 16px;
    right: 16px;
    display: flex;
    align-items: center;
    gap: 8px;
    z-index: 1;
  }
  .button {
    width: 38px;
    height: 38px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    background: rgba(0, 0, 0, 0.45);
    border: 1px solid rgba(255, 255, 255, 0.12);
  }
  .button:hover {
    background: rgba(255, 255, 255, 0.16);
  }
  .count {
    position: absolute;
    top: 24px;
    left: 24px;
    z-index: 1;
    color: #ffffff;
    font-weight: 600;
  }
  .side {
    position: absolute;
    top: 50%;
    z-index: 2;
    width: 46px;
    height: 46px;
    margin-top: -23px;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    background: rgba(0, 0, 0, 0.45);
    border: 1px solid rgba(255, 255, 255, 0.12);
  }
  .side:hover {
    background: rgba(255, 255, 255, 0.16);
  }
  .side.left {
    left: 20px;
  }
  .side.right {
    right: 20px;
  }
  .stage {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    pointer-events: none;
  }
  .stage > * {
    pointer-events: auto;
  }
  .picture {
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }
  .picture img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  .browser {
    color: #fff;
    cursor: pointer;
  }
  .browser:hover {
    opacity: 1 !important;
    text-decoration: underline;
  }
</style>
