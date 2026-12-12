<!-- Collapsed right panel (`friends::side_rail`): a thin rail with the button that opens it
     again, and whatever `children` adds under it. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../state.svelte';
  import { channelBg, hover, rad, RAIL_W, rgb, rgba } from '../theme';
  import { shown } from '../shortcuts';
  import { tip } from '../tooltip.svelte';
  import LineIcon from './LineIcon.svelte';
  import Ambilight from './Ambilight.svelte';
  import ResizeHandle from './ResizeHandle.svelte';
  let { glyph, label, children }: { glyph: string; label: string; children?: Snippet } = $props();
  const p = $derived(app.palette);
</script>

<div
  class="rail rel noshrink"
  style="width:{RAIL_W}px;background:{channelBg(p)};border-left:1px solid {rgba(p.glass_border)}"
>
  <Ambilight behind />
  <ResizeHandle right={false} active={app.layout.resizingMembers} kind="members" />
  <div
    class="expand center"
    role="presentation"
    use:tip={{ text: label, keys: shown(app.settings, 'pessoas') }}
    onclick={() => app.layout.toggleMembers()}
    style="width:36px;height:36px;border-radius:{rad(9)}px;--hover:{hover(p)}"
  >
    <LineIcon name={glyph} size={18} color={rgb(p.muted)} />
  </div>
  {@render children?.()}
</div>

<style>
  .rail {
    isolation: isolate;
    height: 100%;
    padding: 8px 0;
    gap: 8px;
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .expand {
    cursor: pointer;
  }
  .expand:hover {
    background: var(--hover);
  }
</style>
