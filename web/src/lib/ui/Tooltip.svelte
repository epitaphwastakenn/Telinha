<!-- The tooltip shown over everything (`widgets::Tip`), placed like GPUI's. GPUI draws it as
     a view of its own, outside the app's tree: in the window's default text style (Segoe UI,
     regular), not the interface font. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { tooltip } from '../tooltip.svelte';
  import { rad, rgb, rgba, ts } from '../theme';
  import { elevationCss } from '../style';

  const p = $derived(app.palette);
  let el = $state<HTMLDivElement>();
  let size = $state({ w: 0, h: 0 });

  $effect(() => {
    if (!el) return;
    const observer = new ResizeObserver(() => (size = { w: el!.offsetWidth, h: el!.offsetHeight }));
    observer.observe(el);
    return () => observer.disconnect();
  });

  const place = $derived.by(() => {
    const [vw, vh] = [app.layout.viewportW, app.layout.viewportH];
    let x = tooltip.x + 1;
    let y = tooltip.y + 1;
    if (x + size.w > vw) {
      const flipped = tooltip.x - size.w - 1;
      x = flipped >= 0 ? flipped : Math.max(0, x - (x + size.w) - vw);
    }
    if (y + size.h > vh) {
      const flipped = tooltip.y - size.h - 1;
      y = flipped >= 0 ? flipped : Math.max(0, y - (y + size.h) - vh);
    }
    return { x, y };
  });
</script>

{#if tooltip.shown}
  <div
    bind:this={el}
    class="abs"
    style="left:{place.x}px;top:{place.y}px;z-index:5000;pointer-events:none;padding:4px {tooltip.keys ? 4 : 8}px 4px 8px;display:flex;align-items:center;gap:8px;border-radius:{rad(7)}px;background:{rgb(p.elevated)};border:1px solid {rgb(p.border)};box-shadow:{elevationCss(0.7)};font-family:'Segoe UI';font-weight:400;font-style:normal;font-size:{ts(11.5)}px;color:{rgb(p.text)};white-space:nowrap"
  >
    {tooltip.text}
    {#if tooltip.keys}
      <div
        style="padding:0 6px;height:20px;display:flex;align-items:center;border-radius:{rad(5)}px;background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)};border-bottom-width:2px;font-size:{ts(10.5)}px;font-weight:600;color:{rgb(p.muted)}"
      >
        {tooltip.keys}
      </div>
    {/if}
  </div>
{/if}
