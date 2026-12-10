<!-- Signed-in layout, like Discord (`room::room_view`): the group rail and the channel
     column with the profile card under both, the content, and a right panel. -->
<script module lang="ts">
  import { lazy } from '../lazy.svelte';

  const shareView = lazy(() => import('./ShareModal.svelte'));
  const profileEditorView = lazy(() => import('./ProfileEditor.svelte'));
</script>

<script lang="ts">
  import { app, isDm } from '../state.svelte';
  import { stage } from '../stage.svelte';
  import { contentBg } from '../theme';
  import Members from './Members.svelte';
  import LeftColumn from './LeftColumn.svelte';
  import RoomContent from './RoomContent.svelte';
  import ActiveNow from './ActiveNow.svelte';
  import DmProfile from './DmProfile.svelte';
  import FriendsPage from './FriendsPage.svelte';
  import Lazy from './Lazy.svelte';
  import ConnectionPill from './ConnectionPill.svelte';
  import SideGlow from './stage/SideGlow.svelte';

  const p = $derived(app.palette);
  const cinema = $derived(stage.cinemaActive());
  const full = $derived(app.fullscreen && !!app.selected);
</script>

<div class="layout">
  <div class="left-slot" class:cinema-collapsed={cinema} class:gone={full}>
    <LeftColumn />
  </div>
  <div class="main">
    {#if app.selected}
      <RoomContent />
      {#if !cinema && !full && app.layout.right !== 'Hidden' && !(app.chat.stage_view && !isDm(app.selected) && app.stageChatOn())}
        {@const partner = app.dmPartner()}
        {#if partner}<div class="panel"><DmProfile friend={partner} /><SideGlow side="right" /></div>
        {:else if !isDm(app.selected)}<div class="panel"><Members /><SideGlow side="right" /></div>{/if}
      {/if}
    {:else if app.home}
      <div class="grow" style="position:relative;height:100%;display:flex;background:{contentBg(p)}"><FriendsPage /></div>
      {#if app.layout.right !== 'Hidden'}<div class="panel"><ActiveNow /></div>{/if}
    {:else}
      <div class="grow" style="height:100%;background:{contentBg(p)}"></div>
    {/if}
  </div>
  {#if app.selected}<Lazy view={shareView} when={app.share_open || app.share_modal_anim > 0.01} />{/if}
  <Lazy view={profileEditorView} when={app.profile_open || app.profile_anim > 0.01} />
  {#if !full}<ConnectionPill />{/if}
</div>

<style>
  .layout {
    position: relative;
    display: flex;
    width: 100%;
    height: 100%;
    min-height: 0;
  }
  .main {
    position: relative;
    flex: 1 1 0%;
    height: 100%;
    min-width: 0;
    display: flex;
    overflow: hidden;
  }
  .panel {
    position: relative;
    height: 100%;
    display: flex;
    flex-shrink: 0;
  }
  .left-slot {
    height: 100%;
    display: flex;
    flex-shrink: 0;
    max-width: 520px;
    overflow: hidden;
    transition:
      max-width 0.32s cubic-bezier(0.22, 1, 0.36, 1),
      opacity 0.22s var(--ease);
  }
  .left-slot.gone {
    display: none;
  }
  .left-slot.cinema-collapsed {
    max-width: 0;
    opacity: 0;
    pointer-events: none;
  }
</style>
