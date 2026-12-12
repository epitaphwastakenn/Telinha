<script lang="ts">
  import { app } from '../state.svelte';
  import { FONT_SM, motionMs, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import { line } from '../icons';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';

  const graceMs = 2500;
  const backMs = 1800;
  const p = $derived(app.palette);
  const offline = $derived(app.rooms.offline.length > 0);
  let lost = $state(false);
  let back = $state(false);

  $effect(() => {
    if (offline) {
      back = false;
      const timer = setTimeout(() => (lost = true), graceMs);
      return () => clearTimeout(timer);
    }
    if (!lost) return;
    lost = false;
    back = true;
    const timer = setTimeout(() => (back = false), backMs);
    return () => clearTimeout(timer);
  });
</script>

{#if lost || back}
  <div class="wrap">
    <div
      class="pill pop"
      style="background:{withAlpha(p.panel, 0.985)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(0.8)};font-size:{ts(FONT_SM)}px;color:{rgb(p.text)};animation-duration:{motionMs(app.settings, 200)}ms"
    >
      {#if lost}
        <LoadingDots color={p.accent} />
        Sem conexão. Tentando voltar…
      {:else}
        <LineIcon name={line.CHECK} size={15} color={rgb(p.green)} />
        Conectado de novo
      {/if}
    </div>
  </div>
{/if}

<style>
  .wrap {
    position: absolute;
    top: 58px;
    left: 0;
    right: 0;
    z-index: 900;
    display: flex;
    justify-content: center;
    pointer-events: none;
  }
  .pill {
    height: 34px;
    padding: 0 14px;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 600;
  }
</style>
