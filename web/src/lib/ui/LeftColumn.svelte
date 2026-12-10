<!-- The group rail and the channel column with the profile card under both (the left of
     `room::room_view`); the phone layout shows it as the panel under the content. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { channelBg, railBg, rgba, SERVER_RAIL_W } from '../theme';
  import Rail from './Rail.svelte';
  import Sidebar from './Sidebar.svelte';
  import UserCard from './UserCard.svelte';
  import SideGlow from './stage/SideGlow.svelte';

  const p = $derived(app.palette);
</script>

<div class="left">
  <div class="abs" style="top:0;bottom:0;left:0;width:{SERVER_RAIL_W}px;background:{railBg(p)}"></div>
  <div class="abs" style="top:0;bottom:0;left:{SERVER_RAIL_W}px;right:0;background:{channelBg(p)};border-left:1px solid {rgba(p.glass_border)}"></div>
  <SideGlow side="left" />
  <div class="top">
    <Rail />
    <Sidebar />
  </div>
  {#if app.user}<UserCard />{/if}
</div>

<style>
  .left {
    position: relative;
    height: 100%;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
  }
  .top {
    flex: 1 1 0%;
    min-height: 0;
    display: flex;
    position: relative;
  }
</style>
