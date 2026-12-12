<script lang="ts">
  import { app, type RoomChat } from '../../state.svelte';
  import { FONT, FONT_SM, hover, rgb, rgba, ts } from '../../theme';
  import { nameStyle } from '../../fonts';
  import DecoratedAvatar from '../DecoratedAvatar.svelte';
  import { chatScope } from './scope.svelte';

  let { chat }: { chat: RoomChat } = $props();
  const scope = chatScope();
  const p = $derived(scope.palette);
  const channel = $derived(scope.channel);
</script>

{#if chat.hasMore}
  <div style="display:flex;justify-content:center;padding:12px 0">
    <div
      class="older"
      role="presentation"
      onclick={() => app.chat.load(scope.room, true)}
      style="background:{rgba(p.glass_elevated)};font-size:{ts(FONT_SM)}px;color:{rgb(p.text)};--hover:{hover(p)}"
    >
      {chat.loading ? 'Carregando…' : 'Carregar mensagens anteriores'}
    </div>
  </div>
{:else}
  {@const friend = app.friends.dmPartner()}
  <div style="padding:24px 16px 8px;display:flex;flex-direction:column;gap:8px">
    {#if friend}
      <DecoratedAvatar user={friend.user.id} version={friend.user.avatar_version} size={64} decoration={friend.user.decoration} t={scope.artClock(false)} />
      <div style="{nameStyle(friend.user.name_font, 22)}font-weight:600;color:{rgb(p.text)}">{friend.user.display_name}</div>
      <div style="font-size:{ts(FONT)}px;color:{rgb(p.muted)}">@{friend.user.username}</div>
      <div style="font-size:{ts(FONT)}px;color:{rgb(p.muted)}">Começo da conversa. Só vocês dois veem estas mensagens.</div>
    {:else}
      {@const name = app.rooms.selected?.name ?? ''}
      {@const channelName = channel?.name ?? 'chat'}
      <div style="font-size:{ts(22)}px;font-weight:600;color:{rgb(p.text)}">#{channelName}</div>
      <div style="font-size:{ts(FONT)}px;color:{rgb(p.muted)}">Começo do canal em {name}</div>
    {/if}
  </div>
{/if}

<style>
  .older {
    padding: 0 12px;
    height: 28px;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    cursor: pointer;
  }
  .older:hover {
    background: var(--hover) !important;
  }
</style>
