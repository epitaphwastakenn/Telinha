<!-- Right-hand panel frame (`friends::side_panel`): same width, handle and colors as the
     people list. `bare` drops the padding and gap (the friend's profile fills it). -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../state.svelte';
  import { channelBg, rgba } from '../theme';
  import Ambilight from './Ambilight.svelte';
  import ResizeHandle from './ResizeHandle.svelte';
  let { bare = false, children }: { bare?: boolean; children: Snippet } = $props();
  const p = $derived(app.palette);
</script>

<div
  class="panel rel noshrink"
  style="width:{app.layout.columns.rightW}px;padding:{bare ? 0 : 14}px;gap:{bare ? 0 : 12}px;background:{channelBg(p)};border-left:1px solid {rgba(p.glass_border)}"
>
  <Ambilight behind />
  <ResizeHandle right={false} active={app.layout.resizingMembers} kind="members" />
  {@render children()}
</div>

<style>
  .panel {
    isolation: isolate;
    height: 100%;
    display: flex;
    flex-direction: column;
  }
</style>
