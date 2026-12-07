<!-- The open group's or private conversation's content (`room::room_content`): its header,
     then the stage or the chat. -->
<script lang="ts">
  import MobilePanelButton from './MobilePanelButton.svelte';
  import { app, isDm } from '../state.svelte';
  import { contentBg, FONT_SM, rad, readableName, rgb, rgba, ts, withAlpha } from '../theme';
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
  import ChatTools from './ChatTools.svelte';
  import LiveBanner from './LiveBanner.svelte';
  import ShareButton from './ShareButton.svelte';
  import StageBody from './StageBody.svelte';
  import StatusBar from './StatusBar.svelte';

  const p = $derived(app.palette);
  const group = $derived(app.selected!);
  const tight = $derived(app.layout.content < 700);
  const compact = $derived(app.layout.content < 540);
  const canInvite = $derived((group.members.find((m) => m.id === app.me())?.role ?? 'member') !== 'member');
  const online = $derived(Math.max(app.room_online[group.id]?.length ?? 0, 1));
  const channel = $derived(app.chat.stage_view ? app.currentStreamChannel() : app.currentTextChannel());
  const title = $derived(channel?.name ?? (app.chat.stage_view ? 'palco' : 'chat'));
  const fullscreen = $derived(app.fullscreen);
  // Groups switch between the chat and the stage; a private conversation keeps its chat
  // under the stage while someone there is live, unless the stage grew over it.
  const dmLive = $derived(stage.dmLive());
  const stageShown = $derived(fullscreen || (!isDm(group) && app.chat.stage_view) || dmLive);
  const cinema = $derived(stage.cinemaActive());
  const cover = $derived(dmLive && !fullscreen ? (cinema ? 1 : easeOutCubic(app.chat.dm_hidden_anim)) : 0);
  const chatShown = $derived(!fullscreen && !cinema && (isDm(group) ? cover < 1 : !app.chat.stage_view));
  const chatRoom = $derived(app.chat.draft_room);
  const sideChat = $derived(!cinema && !isDm(group) && app.chat.stage_view && app.stageChatOn());
</script>

{#snippet chip(color: number, text: string, dot: boolean)}
  <div
    class="noshrink"
    style="display:flex;align-items:center;gap:5px;padding:0 8px;height:22px;border-radius:9999px;background:{dot ? withAlpha(color, 0.12) : rgba(p.glass_elevated)};font-size:{ts(11)}px;font-weight:500;color:{rgb(dot ? color : p.muted)}"
  >
    {#if dot}<div style="width:6px;height:6px;border-radius:9999px;background:{rgb(color)}"></div>{/if}
    {text}
  </div>
{/snippet}

<div class="content rel" style="background:{cinema || (fullscreen && !app.mobile) ? '#000000' : contentBg(p)}">
  {#if fullscreen}
    <!-- Full screen: the stage alone. -->
  {:else if app.dmPartner()}
    <div class="header-wrap" class:cinema-hide={cinema}>
      <DmHeader friend={app.dmPartner()!}>
        {#snippet share()}{#if !app.mobile}<ShareButton />{/if}{/snippet}
      </DmHeader>
    </div>
  {:else if !isDm(group)}
    <div class="header header-wrap" class:cinema-hide={cinema} style="border-bottom:1px solid {rgba(p.glass_border)}">
      <MobilePanelButton side="left" />
      <LineIcon name={app.chat.stage_view ? line.STAGE : line.HASH} size={20} color={rgb(p.muted)} />
      <div class="truncate" style="flex-shrink:1;min-width:40px;font-size:{ts(15)}px;font-weight:700;color:{rgb(p.text)}">{title}</div>
      {#if channel?.restricted}
        <div class="noshrink" use:tip={restrictedTip(channel)}><LineIcon name={line.LOCK} size={14} color={rgb(p.muted)} /></div>
      {/if}
      <div class="chips">
        {#if !tight}
          <div class="noshrink" style="width:1px;height:22px;background:{rgba(p.glass_border)}"></div>
          {@render chip(p.muted, group.members.length === 1 ? '1 integrante' : `${group.members.length} integrantes`, false)}
          {@render chip(p.green, `${online} online`, true)}
          {#if app.streams.length}{@render chip(p.danger, `${app.streams.length} ao vivo`, true)}{/if}
        {/if}
      </div>
      <ChatTools />
      {#if canInvite}
        <Btn
          tone="secondary"
          tip={compact ? 'Convidar' : null}
          onclick={() => groupAdmin.toggleInvite()}
          style="height:32px;{compact ? 'width:36px;padding:0;' : ''}{app.invite_menu_open ? `border-color:${withAlpha(p.accent, 0.6)};background:${withAlpha(p.accent, 0.22)};` : ''}"
        >
          <LineIcon name={line.USER_PLUS} size={15} color={rgb(p.text)} />
          {#if !compact}<span>Convidar</span>{/if}
        </Btn>
      {/if}
      {#if !app.mobile}<ShareButton />{/if}
      <MobilePanelButton side="right" />
    </div>
  {/if}
  {#if !isDm(group) && !app.chat.stage_view && !fullscreen}<LiveBanner />{/if}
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
        {#if !stageShown && app.sharing && !fullscreen && !app.mobile}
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
    height: 48px;
    flex-shrink: 0;
    padding: 0 16px;
    display: flex;
    align-items: center;
    gap: 10px;
    overflow: hidden;
  }
  .chips {
    flex: 1 1 0%;
    min-width: 0;
    overflow: hidden;
    display: flex;
    align-items: center;
    gap: 10px;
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
