<!-- Background layer for a row whose owner wears nameplate `id` (`nameplates::nameplate`):
     the first child of a relative row, under its content. -->
<script lang="ts">
  import ArtCanvas from './ArtCanvas.svelte';
  import { knownNameplate } from '../art/nameplates';
  import { rad } from '../theme';
  let { id, radius, t, opacity = 1 }: { id: string | null; radius: number; t: number; opacity?: number } = $props();
  const known = $derived(knownNameplate(id));
</script>

{#if known}
  <div class="plate inset0" style="border-radius:{rad(radius)}px;overflow:hidden;opacity:{opacity};pointer-events:none">
    <ArtCanvas kind="nameplate" id={known} radius={rad(radius)} {t} style="inset:0;width:100%;height:100%" />
  </div>
{/if}

<style>
  .plate ~ :global(*) {
    text-shadow: 0 1px 2px #000000b0;
    --name-fx-shade: 0%;
    --name-fx-shadow: drop-shadow(0 1px 1px #000000a0);
  }
</style>
