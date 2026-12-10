<!-- The toasts in view (`SealScreenApp::toasts_view`): each shows its remaining time as a
     shrinking bar. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { clock, easeOutBack, useClock } from '../anim.svelte';
  import { FONT, rad, rgb, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import * as icons from '../icons';
  import { dismissToast, lifetime, toasts } from '../toasts.svelte';
  import Icon from './Icon.svelte';

  useClock();
  const p = $derived(app.palette);
  const now = $derived(clock.t >= 0 ? performance.now() : 0);
</script>

<div class="stack">
  {#each toasts.list as toast (toast.id)}
    {@const color = toast.kind === 'info' ? p.accent : toast.kind === 'success' ? p.green : p.danger}
    {@const glyph = toast.kind === 'info' ? icons.INFO : toast.kind === 'success' ? icons.SUCCESS : icons.ERROR}
    {@const shown = toast.closing ? toast.anim : easeOutBack(toast.anim)}
    {@const progress = 1 - Math.min((now - toast.born) / lifetime(toast.kind), 1)}
    <div
      class="toast pointer"
      role="button"
      tabindex="-1"
      onclick={() => dismissToast(toast.id)}
      onkeydown={() => {}}
      style="transform:translate3d({(1 - shown) * 44}px, 0, 0) scale({0.96 + 0.04 * toast.anim});opacity:{toast.anim};border-radius:{rad(12)}px;background:{withAlpha(p.panel, 0.97)};border:1px solid {withAlpha(color, 0.45)};box-shadow:{elevationCss(1)};will-change:transform,opacity"
    >
      <div class="body">
        <div class="badge" style="background:{withAlpha(color, 0.16)};color:{rgb(color)}">
          <Icon {glyph} size={12} />
        </div>
        <div class="text" style="font-size:{ts(FONT)}px;color:{rgb(p.text)}">{toast.text}</div>
      </div>
      <div class="bar" style="width:100%;transform:scaleX({progress});transform-origin:left;background:{withAlpha(color, 0.6)}"></div>
    </div>
  {/each}
</div>

<style>
  .stack {
    position: absolute;
    right: 16px;
    bottom: 16px;
    width: 340px;
    max-width: 90%;
    z-index: 1500;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
    pointer-events: none;
  }
  .toast {
    position: relative;
    width: 100%;
    overflow: hidden;
    pointer-events: auto;
  }
  .body {
    padding: 10px 12px;
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .badge {
    margin-top: 1px;
    width: 22px;
    height: 22px;
    flex-shrink: 0;
    border-radius: var(--ctl-sm);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .text {
    flex: 1 1 0%;
    min-width: 0;
    padding-top: 2px;
  }
  .bar {
    position: absolute;
    left: 0;
    bottom: 0;
    height: 2px;
  }
</style>
