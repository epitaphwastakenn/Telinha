<script lang="ts">
  import { app } from '../../state.svelte';
  import { rad, rgba } from '../../theme';

  let { name, alt = '' }: { name: string; alt?: string } = $props();

  const p = $derived(app.palette);
  const src = $derived(`/onboarding/${name}.webp`);
  let missing = $state(false);
  let zoomed = $state(false);

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  function key(e: KeyboardEvent) {
    if (zoomed && e.key === 'Escape') {
      e.stopPropagation();
      zoomed = false;
    }
  }
</script>

<svelte:window onkeydowncapture={key} />

{#if !missing}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <img class="shot" {src} {alt} draggable="false" loading="lazy" onerror={() => (missing = true)} onclick={() => (zoomed = true)} style="border-radius:{rad(8)}px;border:1px solid {rgba(p.glass_border)}" />
{/if}

{#if zoomed}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="zoom" use:portal onclick={() => (zoomed = false)}>
    <img {src} {alt} draggable="false" style="border-radius:{rad(10)}px" />
  </div>
{/if}

<style>
  .shot {
    display: block;
    width: 100%;
    height: auto;
    cursor: zoom-in;
  }
  .zoom {
    position: fixed;
    inset: 0;
    z-index: 10000;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    background: rgba(0, 0, 0, 0.82);
    cursor: zoom-out;
  }
  .zoom img {
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
  }
</style>
