<script lang="ts">
  import { app } from '../../state.svelte';
  import { motionSpeed, withAlpha } from '../../theme';

  const skeletonRows = [0.62, 0.34, 0.78, 0.46, 0.7];
  const p = $derived(app.palette);
</script>

<div class="skeleton" class:still={motionSpeed(app.settings) == null} style="--shade:{withAlpha(p.text, 0.08)}">
  {#each skeletonRows as width, i (i)}
    <div class="sk-row">
      <div class="sk-avatar"></div>
      <div class="grow">
        <div class="sk-line" style="width:{Math.round(width * 40) + 10}%;height:11px"></div>
        <div class="sk-line" style="width:{Math.round(width * 100)}%;height:13px;margin-top:8px"></div>
      </div>
    </div>
  {/each}
</div>

<style>
  .skeleton {
    margin-top: auto;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 22px;
    animation: skeleton 1.2s ease-in-out infinite alternate;
  }
  .skeleton.still {
    animation: none;
  }
  .sk-row {
    display: flex;
    gap: 16px;
  }
  .sk-avatar {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
    border-radius: 9999px;
    background: var(--shade);
  }
  .sk-line {
    border-radius: 6px;
    background: var(--shade);
  }
  @keyframes skeleton {
    from {
      opacity: 1;
    }
    to {
      opacity: 0.45;
    }
  }
</style>
