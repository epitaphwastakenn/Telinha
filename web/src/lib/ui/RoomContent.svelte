<!-- The open group's or private conversation's content (`room::room_content`): its header,
     then the stage or the chat. -->
<script lang="ts">
  import MobilePanelButton from './MobilePanelButton.svelte';
  import { app, isDm } from '../state.svelte';
  import { active, contentBg, hoverBorder, rgb, rgba, ts } from '../theme';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import Btn from './Btn.svelte';
  import Chat from './Chat.svelte';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';
  import DmHeader from './DmHeader.svelte';
  import { groupAdmin, restrictedTip } from '../groupAdmin.svelte';
  import { stage } from '../stage.svelte';
  import { easeOutCubic } from '../anim.svelte';
  import Ambilight from './Ambilight.svelte';
  import CameraButton from './CameraButton.svelte';
  import ChatTools from './ChatTools.svelte';
  import LiveBanner from './LiveBanner.svelte';
  import ShareButton from './ShareButton.svelte';
  import StageBody from './StageBody.svelte';
  import StatusBar from './StatusBar.svelte';

  const p = $derived(app.palette);
  const group = $derived(app.rooms.selected!);
  const compact = $derived(app.layout.columns.content < 540);
  const canInvite = $derived((group.members.find((m) => m.id === app.account.me())?.role ?? 'member') !== 'member');
  const channel = $derived(app.rooms.stageView ? app.rooms.currentStreamChannel() : app.rooms.currentTextChannel());
  const title = $derived(channel?.name ?? (app.rooms.stageView ? 'palco' : 'chat'));
  const fullscreen = $derived(app.window.fullscreen);
  // Groups switch between the chat and the stage; a private conversation keeps its chat
  // under the stage while someone there is live, unless the stage grew over it.
  const dmLive = $derived(stage.dm.live());
  const stageShown = $derived(fullscreen || (!isDm(group) && app.rooms.stageView) || dmLive);
  const cinema = $derived(stage.controls.cinemaActive());
  const cover = $derived(dmLive && !fullscreen ? (cinema ? 1 : easeOutCubic(app.chat.dmHiddenAnim)) : 0);
  const chatShown = $derived(!fullscreen && !cinema && (isDm(group) ? cover < 1 : !app.rooms.stageView));
  const chatRoom = $derived(app.chat.draftRoom);
  const sideChat = $derived(!cinema && !isDm(group) && app.rooms.stageView && app.chat.stageChatOn());
</script>

<div class="content rel" style="background:{cinema || (fullscreen && !app.layout.mobile) ? '#000000' : contentBg(p)}">
  <Ambilight behind main />
  {#if fullscreen}
    <!-- Full screen: the stage alone. -->
  {:else if app.friends.dmPartner()}
    <div class="header-wrap" class:cinema-hide={cinema}>
      <DmHeader friend={app.friends.dmPartner()!}>
        {#snippet share()}<CameraButton />{#if !app.layout.mobile}<ShareButton />{/if}{/snippet}
      </DmHeader>
    </div>
  {:else if !isDm(group)}
    <div class="header header-wrap" class:cinema-hide={cinema} style="border-bottom:1px solid {rgba(p.glass_border)}">
      <MobilePanelButton side="left" />
      <LineIcon name={app.rooms.stageView ? line.STAGE : line.HASH} size={18} color={rgb(p.muted)} />
      <div class="truncate" style="flex-shrink:1;min-width:40px;font-size:{ts(15)}px;font-weight:600;color:{rgb(p.text)}">{title}</div>
      {#if channel?.restricted}
        <div class="noshrink" use:tip={restrictedTip(channel)}><LineIcon name={line.LOCK} size={14} color={rgb(p.muted)} /></div>
      {/if}
      <div class="grow"></div>
      <ChatTools />
      {#if canInvite}
        <Btn
          tone="secondary"
          tip={compact ? 'Convidar' : null}
          onclick={() => groupAdmin.toggleInvite()}
          style="height:30px;{compact ? 'width:32px;padding:0;' : ''}{app.dialogs.inviteMenuOpen ? `border-color:${hoverBorder(p)};background:${active(p)};` : ''}"
        >
          <LineIcon name={line.USER_PLUS} size={15} color={rgb(p.text)} />
          {#if !compact}<span>Convidar</span>{/if}
        </Btn>
      {/if}
      <CameraButton />
      {#if !app.layout.mobile}<ShareButton />{/if}
      <MobilePanelButton side="right" />
    </div>
  {/if}
  {#if app.layout.mobile && !isDm(group) && !app.rooms.stageView && !fullscreen}<LiveBanner />{/if}
  <div class="under rel" class:split={sideChat}>
    <div class="rel col grow" style="min-width:0">
      {#if stageShown}
        <StageBody {fullscreen} {chatShown} {cover} />
      {/if}
      {#if chatShown}
        {#if chatRoom}
          {#key chatRoom}
            <div class="grow col view-enter" style="overflow:hidden">
              <Chat room={chatRoom} />
            </div>
          {/key}
        {:else}
          <div class="grow center"><LoadingDots color={p.accent} /></div>
        {/if}
        {#if !stageShown && app.rooms.sharing && !fullscreen && !app.layout.mobile}
          <div style="padding:0 16px 12px"><StatusBar /></div>
        {/if}
      {/if}
    </div>
    {#if sideChat && chatRoom}
      <div class="side-chat view-enter" style="border-left:1px solid {rgba(p.glass_border)}">
        {#key chatRoom}<Chat room={chatRoom} narrow />{/key}
      </div>
    {/if}
  </div>
</div>

<style>
  .content {
    flex: 1 1 0%;
    height: 100%;
    min-height: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    isolation: isolate;
    transition: background-color 0.32s var(--ease);
  }
  .header-wrap {
    flex-shrink: 0;
    max-height: 120px;
    transition:
      max-height 0.3s var(--ease),
      opacity 0.2s var(--ease);
  }
  .header-wrap.cinema-hide {
    max-height: 0;
    opacity: 0;
    overflow: hidden;
    pointer-events: none;
    border-bottom-color: transparent !important;
  }
  .header {
    height: 44px;
    flex-shrink: 0;
    padding: 0 16px;
    display: flex;
    align-items: center;
    gap: 10px;
    overflow: hidden;
  }
  .under {
    flex: 1 1 0%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .under.split {
    flex-direction: row;
  }
  .side-chat {
    width: 340px;
    flex-shrink: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
</style>
