<!-- What the room shows when its stage is up (`room::room_content`'s `body`): the ambient
     glow, the stage and the status bar. `chatShown` is for a private conversation whose
     chat stays under the stage; `cover` (0 to 1) is how far the stage has grown over it
     (`ease_out_cubic(chat.dm_hidden_anim)`). In full screen it is only the stage. -->
<script lang="ts">
  import { untrack, type Snippet } from 'svelte';
  import { ambilight } from '../ambilight.svelte';
  import { app } from '../state.svelte';
  import { stage } from '../stage.svelte';
  import { rgba, withAlpha } from '../theme';
  import Stage from './Stage.svelte';
  import StatusBar from './StatusBar.svelte';

  let {
    fullscreen = false,
    chatShown = false,
    cover = 0,
    banner,
  }: { fullscreen?: boolean; chatShown?: boolean; cover?: number; banner?: Snippet } = $props();
  const p = $derived(app.palette);
  const cinema = $derived(stage.controls.cinemaActive());
  let stageEl = $state<HTMLElement>();

  $effect(() => {
    const el = stageEl;
    if (el && !fullscreen && !cinema) return untrack(() => ambilight.emit(el));
  });
</script>

<div
  class="body"
  class:fill={!chatShown}
  style="{chatShown
    ? `height:${(0.58 + 0.42 * cover) * 100}%;${cover === 0 ? 'flex-shrink:0;' : ''}border-bottom:1px solid ${rgba(p.glass_border)};`
    : ''}{!fullscreen ? `gap:${cinema ? 0 : 12}px;padding:${cinema ? 0 : 16}px;` : ''}"
>
  {#if !fullscreen && !cinema}
    {#if app.settings.ambient && !app.settings.ambilight}
      <div
        style="position:absolute;top:0;left:0;right:0;height:220px;background:linear-gradient(180deg, {withAlpha(p.accent, 0.11)} 0%, {withAlpha(p.accent, 0)} 100%);pointer-events:none"
      ></div>
    {/if}
  {/if}
  {#if !fullscreen}{@render banner?.()}{/if}
  <div class="stage-layer" bind:this={stageEl}><Stage {fullscreen} /></div>
  {#if !fullscreen && !cinema && (app.settings.status_bar || app.rooms.sharing) && !app.layout.mobile}
    <div class="status-layer"><StatusBar /></div>
  {/if}
</div>

<style>
  .body {
    position: relative;
    min-height: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    isolation: isolate;
    transition: padding 0.3s var(--ease);
  }
  .fill {
    flex: 1 1 0%;
  }
  .stage-layer {
    position: relative;
    z-index: 1;
    flex: 1 1 0%;
    min-height: 0;
    min-width: 0;
    display: flex;
  }
  .status-layer {
    position: relative;
    z-index: 1;
    flex-shrink: 0;
  }
</style>
