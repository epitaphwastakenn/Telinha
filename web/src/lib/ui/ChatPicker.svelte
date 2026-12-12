<!-- The emoji or GIF picker floating over everything (`chat::chat_picker_view`): a backdrop
     that closes it, and the panel above the composer, next to a message or under a field.
     Mount it in the overlay layer (Rust priority 1300, over the profile editor too). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { easeOutCubic } from '../anim.svelte';
  import { extras } from '../chatExtras.svelte';
  import { rad, rgb, rgba } from '../theme';
  import { elevationCss } from '../style';
  import EmojiPicker from './EmojiPicker.svelte';
  import GifPicker from './GifPicker.svelte';

  const p = $derived(app.palette);
  const picker = $derived(extras.picker);
  const gif = $derived(picker?.kind === 'gif');
  const forScreen = $derived(gif && extras.gif_for?.target === 'screen');
  // On a phone: the screen's width, and as tall as fits above the composer.
  const width = $derived(app.layout.mobile ? app.layout.viewportW - 16 : gif ? 460 : 440);
  const height = $derived(app.layout.mobile ? Math.min(gif ? 500 : 460, app.layout.viewportH * 0.62) : gif ? (forScreen ? 610 : 500) : 460);

  /** Where a picker opens: above the composer, right-aligned, or next to a message (`picker_origin`). */
  const origin = $derived.by(() => {
    const [vw, vh] = [app.layout.viewportW, app.layout.viewportH];
    const [ax, ay] = extras.picker_at;
    let x: number, y: number;
    if (picker?.kind === 'reaction') {
      [x, y] = [ax - width, ay - height / 2];
    } else if (picker?.kind === 'into') {
      // Under the field's button, ending at it.
      [x, y] = [ax - width + 16, ay + 18];
    } else if (extras.gif_for) {
      // From the profile editor: in the middle of the window.
      [x, y] = [(vw - width) / 2, (vh - height) / 2];
    } else {
      void app.chat.draft;
      const b = (document.querySelector('.chat-view .composer') as HTMLElement | null)?.getBoundingClientRect();
      [x, y] = b ? [b.right - width, b.top - height - 8] : [(vw - width) / 2, (vh - height) / 2];
    }
    const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
    const top = app.layout.mobile ? 8 : 48;
    return [clamp(x, 8, Math.max(vw - width - 8, 8)), clamp(y, top, Math.max(vh - height - 8, top))];
  });
  const shown = $derived(easeOutCubic(app.chat.pickerAnim));
</script>

{#if picker}
  <div
    class="backdrop"
    role="presentation"
    onmousedown={(e) => {
      if (e.button === 0) extras.closeChatPicker();
    }}
  >
    <div
      class="picker"
      role="presentation"
      onmousedown={(e) => e.stopPropagation()}
      style="left:{origin[0]}px;top:{origin[1]}px;transform:translate3d(0, {(1 - shown) * 10}px, 0) scale({0.965 + 0.035 * shown});transform-origin:bottom right;width:{width}px;height:{height}px;opacity:{app.chat.pickerAnim};border-radius:{rad(14)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.2)};will-change:transform,opacity"
    >
      {#if gif}<GifPicker />{:else}<EmojiPicker />{/if}
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: absolute;
    inset: 0;
    z-index: 1300;
  }
  .picker {
    position: absolute;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
</style>
