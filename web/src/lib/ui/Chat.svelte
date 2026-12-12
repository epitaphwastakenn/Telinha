<!-- Messages plus composer for the open room (`chat::chat_view`): grouped by author,
     with days, edits, reactions, replies, mentions and GIFs. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { useClockWhen } from '../anim.svelte';
  import { FONT, motionMs, rad, rgb, rgba, ts } from '../theme';
  import { line } from '../icons';
  import LineIcon from './LineIcon.svelte';
  import { extras } from '../chatExtras.svelte';
  import { chatSearch } from '../chatSearch.svelte';
  import ChatSearch from './ChatSearch.svelte';
  import Composer from './chat/Composer.svelte';
  import MessageList from './chat/MessageList.svelte';
  import { provideChatScope } from './chat/scope.svelte';

  let { room, narrow = false }: { room: string; narrow?: boolean } = $props();
  useClockWhen(() => app.settings.motion !== 0 && (app.chat.flash != null || !app.settings.still_art || app.chat.hovered != null));
  const scope = provideChatScope(() => room, () => narrow);
  const p = $derived(scope.palette);
  const channel = $derived(scope.channel);
  let list = $state<MessageList>();

  $effect(() => {
    void room;
    return () => extras.stopVideos();
  });
</script>

<div class="chat-view" use:extras.dropzone style="--message-ms:{motionMs(app.settings, 170)}ms">
  {#if chatSearch.open && chatSearch.room === room}<ChatSearch />{/if}
  <MessageList bind:this={list} />
  {#if channel && !app.rooms.canTalk(channel)}
    <div class="noshrink" style="padding:0 16px 4px">
      <div
        style="min-height:46px;padding:0 14px;border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};display:flex;align-items:center;gap:8px;font-size:{ts(FONT + 1)}px;color:{rgb(p.muted)}"
      >
        <LineIcon name={line.LOCK} size={16} color={rgb(p.muted)} />
        Você não tem permissão para mandar mensagens em #{channel.name}. Só alguns cargos falam aqui.
      </div>
      <div style="height:20px"></div>
    </div>
  {:else}
    <Composer toPresent={() => list?.toPresent()} />
  {/if}
</div>

<style>
  .chat-view {
    --message-ms: 170ms;
    position: relative;
    flex: 1 1 0%;
    min-height: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
</style>
