<!-- Pure GPU-composited floating live emoji reactions + springy Hype Combo pill.
     Uses CSS `@keyframes` (`translate3d` + `scale` + `rotate`) so 0% JS runs per frame. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { stage, type ReactionCombo, type StageReaction } from '../../stage.svelte';
  import { rad, rgb, ts, withAlpha } from '../../theme';

  let {
    streamId,
    overrideReactions,
    compact = false,
  }: {
    streamId: string;
    overrideReactions?: StageReaction[];
    compact?: boolean;
  } = $props();

  const p = $derived(app.palette);
  const shown = $derived(app.settings.show_stage_annotations && app.settings.show_floating_reactions);
  const reactions = $derived<StageReaction[]>(
    shown ? (overrideReactions ?? stage.stage_reactions[streamId] ?? []) : [],
  );
  const combo = $derived<ReactionCombo | null>(
    shown && !overrideReactions ? (stage.stage_combos[streamId] ?? null) : null,
  );
</script>

{#if reactions.length > 0 || (combo && combo.count >= 2)}
  <div class="layer" aria-hidden="true">
    {#each reactions as r (r.id)}
      <div
        class="floater"
        style="right:{r.lane}%;--sway:{r.sway.toFixed(1)}px;--rot:{r.rot.toFixed(1)}deg;--sc:{(compact ? r.scale * 0.78 : r.scale).toFixed(2)};font-size:{compact ? 22 : 30}px"
      >
        {r.emoji}
      </div>
    {/each}

    {#if combo && combo.count >= 2 && !compact}
      {#key combo.bump}
        <div
          class="combo"
          style="border-radius:{rad(999)}px;background:{withAlpha(0x0b0d14, 0.82)};border:1px solid {withAlpha(p.accent, 0.65)};box-shadow:0 6px 20px {withAlpha(p.accent, 0.28)}"
        >
          <span style="font-size:{ts(17)}px;line-height:1">{combo.emoji}</span>
          <span style="font-size:{ts(12.5)}px;font-weight:800;color:{rgb(combo.count >= 10 ? 0xfacc15 : 0xffffff)};font-variant-numeric:tabular-nums">
            ×{combo.count}
          </span>
        </div>
      {/key}
    {/if}
  </div>
{/if}

<style>
  .layer {
    position: absolute;
    inset: 0;
    z-index: 3;
    pointer-events: none;
    overflow: hidden;
  }
  .floater {
    position: absolute;
    bottom: 22px;
    line-height: 1;
    filter: drop-shadow(0 4px 10px rgb(0 0 0 / 0.48));
    will-change: transform, opacity;
    animation: float-up 2350ms cubic-bezier(0.22, 0.82, 0.36, 1) forwards;
  }
  @keyframes float-up {
    0% {
      opacity: 0;
      transform: translate3d(0, 14px, 0) scale(0.35) rotate(0deg);
    }
    12% {
      opacity: 1;
      transform: translate3d(calc(var(--sway) * 0.35), -18px, 0) scale(calc(var(--sc) * 1.16)) rotate(calc(var(--rot) * 0.35));
    }
    52% {
      opacity: 0.96;
      transform: translate3d(calc(var(--sway) * -0.65), -120px, 0) scale(var(--sc)) rotate(calc(var(--rot) * -0.5));
    }
    100% {
      opacity: 0;
      transform: translate3d(var(--sway), -235px, 0) scale(calc(var(--sc) * 0.82)) rotate(var(--rot));
    }
  }
  .combo {
    position: absolute;
    right: 14px;
    bottom: 54px;
    height: 30px;
    padding: 0 10px;
    display: flex;
    align-items: center;
    gap: 5px;
    backdrop-filter: blur(10px);
    will-change: transform, opacity;
    animation: combo-pop 280ms cubic-bezier(0.34, 1.56, 0.64, 1) both;
  }
  @keyframes combo-pop {
    from {
      transform: translate3d(0, 4px, 0) scale(0.76);
    }
    to {
      transform: translate3d(0, 0, 0) scale(1);
    }
  }
</style>
