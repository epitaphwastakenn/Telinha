<!-- The column between the group rail and the content (`sidebar.rs`): on Home, friends'
     private conversations; in a group, its text channels and its stream channels with who
     is live on each. -->
<script lang="ts">
  import { app, channelsOf, streamChannelOf } from '../state.svelte';
  import { clock, pulseValue, useClockWhen } from '../anim.svelte';
  import { active, channelSolid, dn, FONT, FONT_SM, hover, onAccent, rad, railBg, rgb, rgba, ts } from '../theme';
  import { nameStyle, splitFont } from '../fonts';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import Avatar from './Avatar.svelte';
  import Badge from './Badge.svelte';
  import Icon from './Icon.svelte';
  import LoadingDots from './LoadingDots.svelte';
  import LineIcon from './LineIcon.svelte';
  import Nameplate from './Nameplate.svelte';
  import ResizeHandle from './ResizeHandle.svelte';
  import StatusAvatar from './StatusAvatar.svelte';
  import type { Channel } from '../types';
  import { groupAdmin, restrictedTip } from '../groupAdmin.svelte';
  import { friends } from '../friends.svelte';
  import { stage } from '../stage.svelte';
  import { messagePreview } from '../alerts.svelte';
  import { quickSwitcher } from '../quickSwitcher.svelte';
  import { roomMenus } from '../roomMenu.svelte';
  import { shown } from '../shortcuts';

  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const manager = $derived((app.account.myRole() ?? 'member') !== 'member');
  const isManagerOfGroup = $derived(app.account.isManager());

  const homeFriends = $derived(app.friends.orderedDms());

  const openText = $derived(!app.rooms.stageView ? app.rooms.currentTextChannel()?.id ?? null : null);
  const openStage = $derived(app.rooms.stageView ? app.rooms.stageChannelId() : null);

  function streamsOn(channel: Channel) {
    const group = app.rooms.selected;
    if (!group) return [];
    return (app.rooms.streams[group.id] ?? []).filter((s) => streamChannelOf(group, s) === channel.id);
  }

  let artHover = $state<string | null>(null);
  const artT = (key: string) => app.motion.artT(artHover === key, t);
  const homeArt = $derived(app.rooms.home && homeFriends.some(({ friend }) => !!friend.user.decoration || !!friend.user.nameplate));
  const homeLive = $derived(app.rooms.home && homeFriends.some(({ presence }) => presence.kind === 'live' && presence.private));
  useClockWhen(() => app.settings.motion !== 0 && (homeLive || (homeArt && (!app.settings.still_art || artHover != null))));
</script>

{#snippet navItem(icon: string, label: string, on: boolean, onclick: () => void, trailing?: import('svelte').Snippet)}
  <div
    class="nav-item"
    class:on
    role="presentation"
    {onclick}
    style="height:{dn(app.layout.mobile ? 40 : 30)}px;border-radius:{rad(8)}px;font-size:{ts(FONT + 1)}px;color:{rgb(on ? onAccent(p) : p.muted)};--hover:{hover(p)};--text:{rgb(p.text)};background:{on ? rgb(p.accent) : 'transparent'}"
  >
    <LineIcon name={icon} size={16} color={rgb(on ? onAccent(p) : p.muted)} />
    <div class="truncate grow">{label}</div>
    {@render trailing?.()}
  </div>
{/snippet}

{#snippet section(label: string, add?: { tip: string; onclick: () => void })}
  <div style="padding:16px 8px 4px;display:flex;align-items:center;font-size:{ts(12)}px;font-weight:600;color:{rgb(p.muted)}">
    <div class="grow">{label}</div>
    {#if add}
      <div class="pointer" use:tip={add.tip} onclick={add.onclick} role="presentation">
        <LineIcon name={line.PLUS} size={15} color={rgb(p.muted)} />
      </div>
    {/if}
  </div>
{/snippet}

<div class="col rel noshrink" style="height:100%;width:{app.layout.columns.sidebar}px;padding-left:1px">
  <ResizeHandle right={true} active={app.layout.resizingSidebar} kind="sidebar" />
  <div class="col grow" style="overflow:hidden">
    <div class="col grow rel">
      {#if app.rooms.home}
        <div class="header" style="border-bottom:1px solid {rgba(p.glass_border)};padding:0 10px">
          <div
            class="find truncate"
            role="presentation"
            use:tip={{ text: 'Busca rápida', keys: shown(app.settings, 'buscar') }}
            onclick={() => quickSwitcher.show()}
            style="border-radius:{rad(8)}px;border:1px solid {rgba(p.glass_border)};background:{railBg(p)};font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)};--text:{rgb(p.text)}"
          >
            <LineIcon name={line.SEARCH} size={14} color={rgb(p.muted)} />
            <div class="truncate">Encontrar ou começar uma conversa</div>
          </div>
        </div>
        <div class="body scroll-y">
          {@render navItem(line.USERS, 'Amigos', !app.rooms.selected && app.friends.tab !== 'Add', () => app.rooms.showFriends())}
          {@render navItem(line.USER_PLUS, 'Adicionar amigo', !app.rooms.selected && app.friends.tab === 'Add', () => {
            app.rooms.showFriends();
            friends.setTab('Add');
          })}
          {@render section('Mensagens diretas', {
            tip: 'Adicionar amigo',
            onclick: () => {
              app.rooms.showFriends();
              friends.setTab('Add');
            },
          })}
          {#if homeFriends.length === 0}
            <div style="padding:8px 8px 0;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
              Seus amigos aparecem aqui. Cada um tem uma conversa privada para vocês transmitirem só entre si.
            </div>
          {/if}
          {#each homeFriends as { friend, presence } (friend.user.id)}
            {@const user = friend.user}
            {@const room = friend.dm_id ?? ''}
            {@const on = app.rooms.selected?.id === room}
            {@const [label, color] = app.friends.presenceLabel(presence, p)}
            {@const liveHere = presence.kind === 'live' && presence.private}
            {@const offline = presence.kind === 'offline'}
            {@const unread = app.chat.dmUnread(room)}
            {@const key = `dm-row-${room}`}
            {@const muted = app.account.isMuted(room)}
            {@const last = app.chat.lastMessage(room)}
            {@const typing = Object.keys(app.chat.typing[room] ?? {}).length > 0}
            <div
              class="dm-row rel"
              role="presentation"
              onclick={() => app.rooms.selectGroup(room)}
              oncontextmenu={(e) => {
                // Right-click: the friend's menu, where the mouse is.
                e.preventDefault();
                friends.openFriendMenu(user.id, e.clientX, e.clientY);
              }}
              onpointerenter={() => (artHover = key)}
              onpointerleave={() => artHover === key && (artHover = null)}
              style="height:{dn(42)}px;border-radius:{rad(8)}px;background:{on ? active(p) : ''};--hover:{on ? active(p) : hover(p)}"
            >
              <Nameplate id={user.nameplate} radius={8} t={artT(key)} opacity={offline && !on ? 0.45 : 1} />
              <div style="opacity:{offline && !on ? 0.55 : 1}" class="rel">
                <StatusAvatar user={user.id} version={user.avatar_version} size={32} decoration={user.decoration} t={artT(key)} status={color} panel={channelSolid(p)} />
              </div>
              <div class="grow rel">
                <div
                  class="truncate"
                  style="{nameStyle(user.name_font, FONT + 1)}font-weight:{unread > 0 ? 700 : 500};color:{rgb(on || unread > 0 ? p.text : offline ? p.muted : app.account.nameColorFor(user.id, channelSolid(p), p.text))};{offline && !on && unread === 0 && splitFont(user.name_font)[1] ? 'opacity:0.55' : ''}"
                >
                  {user.display_name}
                </div>
                {#if typing}
                  <div class="truncate" style="font-size:{ts(11)}px;color:{rgb(p.accent)}">digitando…</div>
                {:else if liveHere || !last}
                  {#if !offline}<div class="truncate" style="font-size:{ts(11)}px;color:{rgb(liveHere ? p.danger : p.muted)}">{label}</div>{/if}
                {:else}
                  <div class="truncate" style="font-size:{ts(11)}px;color:{rgb(unread > 0 && !muted ? p.text : p.muted)}">{last.author_id === app.account.me() ? 'Você: ' : ''}{messagePreview(last)}</div>
                {/if}
              </div>
              {#if app.settings.pinned_dms.includes(room)}<div class="rel noshrink" use:tip={'Fixada no topo'}><LineIcon name={line.pin} size={13} color={rgb(p.muted)} /></div>{/if}
              {#if app.chat.hasDraft(room)}<div class="rel noshrink" use:tip={'Rascunho salvo'}><LineIcon name={line.PENCIL} size={13} color={rgb(p.muted)} /></div>{/if}
              {#if muted}<div class="rel noshrink" use:tip={'Silenciada'}><LineIcon name={line.bellOff} size={13} color={rgb(p.muted)} /></div>{/if}
              {#if unread > 0 && !muted}<div class="rel"><Badge count={unread} /></div>{/if}
              {#if liveHere}
                <div class="rel" style="opacity:{0.6 + pulseValue(t, 0.9) * 0.4}">
                  <LineIcon name={line.LIVE} size={16} color={rgb(p.danger)} />
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {:else}
        <div class="header" style="border-bottom:1px solid {rgba(p.glass_border)};padding:0 8px">
          <div
            class="group-title"
            class:manager
            role="presentation"
            use:tip={manager ? 'Configurações do grupo' : null}
            onclick={() => manager && groupAdmin.openGroupSettings()}
            style="border-radius:{rad(8)}px;--hover:{hover(p)}"
          >
            <div class="truncate grow" style="font-size:{ts(15)}px;font-weight:600;color:{rgb(p.text)}">{app.rooms.selected?.name ?? ''}</div>
            {#if manager}<Icon glyph={icons.SETTINGS} size={13} color={rgb(p.muted)} />{/if}
          </div>
        </div>
        <div class="body scroll-y">
          {#if app.rooms.selected}
            {@const group = app.rooms.selected}
            {@render section('Canais de texto', isManagerOfGroup ? { tip: 'Criar canal de texto', onclick: () => groupAdmin.openChannelEditor(false) } : undefined)}
            {#each channelsOf(group, false) as channel (channel.id)}
              {@const on = openText === channel.id}
              {@const room = `${group.id}/${channel.id}`}
              {@const muted = app.account.isMuted(room)}
              {@const unread = muted ? (app.chat.mentions[room] ?? 0) : (app.chat.unread[room] ?? 0)}
              {@render channelRow(channel, on, unread > 0 && !on, unread, room, muted)}
            {/each}
            {@render section('Transmissões', isManagerOfGroup ? { tip: 'Criar canal de transmissão', onclick: () => groupAdmin.openChannelEditor(true) } : undefined)}
            {#each channelsOf(group, true) as channel (channel.id)}
              {@const on = openStage === channel.id}
              {@const here = streamsOn(channel)}
              {@render channelRow(channel, on, false, 0)}
              {#each here as stream (stream.user_id)}
                {@const watching = app.rooms.watching.has(stream.user_id)}
                {@const isMe = app.account.me() === stream.user_id}
                <div
                  class="stream-row"
                  role="presentation"
                  onclick={() => (watching ? stage.watch.stop(stream.user_id) : stage.watch.start(stream.user_id))}
                  use:tip={watching ? 'Parar de assistir' : isMe ? 'Ver prévia da sua tela' : `Assistir ${stream.display_name}`}
                  style="height:{dn(app.layout.mobile ? 36 : 28)}px;border-radius:{rad(8)}px;background:{watching ? active(p) : ''};--hover:{hover(p)}"
                >
                  <Avatar user={stream.user_id} version={group.members.find((m) => m.id === stream.user_id)?.avatar_version ?? 0} size={18} />
                  <div class="truncate grow" style="font-size:{ts(FONT)}px;color:{rgb(watching ? p.text : p.muted)}">
                    {isMe ? 'Você' : stream.display_name}
                  </div>
                  <LineIcon name={watching ? line.EYE : line.LIVE} size={14} color={rgb(watching ? p.accent : p.danger)} />
                </div>
              {/each}
            {/each}
            {#if group.channels.length === 0}
              <div style="padding:8px 10px"><LoadingDots color={p.muted} /></div>
            {/if}
          {/if}
        </div>
      {/if}
    </div>
  </div>
</div>

{#snippet channelRow(channel: Channel, on: boolean, bold: boolean, unread: number, room = '', muted = false)}
  {@const stream = channel.kind === 'stream'}
  {@const ink = rgb(on ? onAccent(p) : p.muted)}
  <div
    class="nav-item channel"
    class:on
    role="presentation"
    onclick={() => app.rooms.openChannel(channel.id)}
    oncontextmenu={(e) => {
      if (!room) return;
      e.preventDefault();
      roomMenus.openRoom(room, `#${channel.name}`, e.clientX, e.clientY);
    }}
    style="opacity:{muted && !on ? 0.55 : 1};height:{dn(app.layout.mobile ? 40 : 30)}px;border-radius:{rad(8)}px;font-size:{ts(FONT + 1)}px;color:{on ? ink : rgb(bold ? p.text : p.muted)};font-weight:{bold || on ? 600 : 500};--hover:{hover(p)};--text:{rgb(p.text)};background:{on ? rgb(p.accent) : 'transparent'}"
  >
    <LineIcon name={stream ? line.STAGE : line.HASH} size={16} color={ink} />
    <div class="truncate grow">{channel.name}</div>
    {#if room && app.chat.hasDraft(room)}<div class="noshrink" use:tip={'Rascunho salvo'}><LineIcon name={line.PENCIL} size={13} color={ink} /></div>{/if}
    {#if muted}<LineIcon name={line.bellOff} size={13} color={ink} />{/if}
    {#if channel.restricted}
      <div class="noshrink" use:tip={restrictedTip(channel)}><LineIcon name={line.LOCK} size={13} color={ink} /></div>
    {/if}
    {#if isManagerOfGroup}
      <div class="gear center noshrink" role="presentation" onclick={(e) => { e.stopPropagation(); groupAdmin.openChannelEditor(stream, channel.id); }} use:tip={'Editar canal'} style="width:22px;height:22px;border-radius:{rad(5)}px;opacity:{on ? 1 : 0};{app.layout.mobile && !on ? 'display:none;' : ''}--hover:{on ? 'rgb(0 0 0 / 0.16)' : hover(p)}">
        <LineIcon name={line.GEAR} size={14} color={ink} />
      </div>
    {/if}
    {#if bold && unread > 0}<Badge count={unread} />{/if}
  </div>
{/snippet}

<style>
  .header {
    height: 44px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .find {
    flex: 1 1 0%;
    min-width: 0;
    height: 28px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    transition:
      color var(--hover-time) var(--ease),
      background-color var(--hover-time) var(--ease);
  }
  .find:hover {
    color: var(--text) !important;
  }
  .body {
    flex: 1 1 0%;
    min-height: 0;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .nav-item {
    flex-shrink: 0;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    font-weight: 500;
    transition:
      background-color var(--hover-time) var(--ease),
      color var(--hover-time) var(--ease);
  }
  .nav-item:not(.on):hover {
    background: var(--hover) !important;
    color: var(--text) !important;
  }
  .gear {
    transition:
      opacity var(--hover-time) var(--ease),
      background-color var(--hover-time) var(--ease);
  }
  .channel:hover .gear {
    opacity: 1 !important;
  }
  .gear:hover {
    background: var(--hover);
  }
  .dm-row {
    flex-shrink: 0;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
    transition: background-color var(--hover-time) var(--ease);
  }
  .dm-row:hover {
    background: var(--hover) !important;
  }
  .group-title {
    flex: 1 1 0%;
    min-width: 0;
    height: 30px;
    padding: 0 6px;
    display: flex;
    align-items: center;
    gap: 8px;
    transition: background-color var(--hover-time) var(--ease);
  }
  .group-title.manager {
    cursor: pointer;
  }
  .group-title.manager:hover {
    background: var(--hover);
  }
  .stream-row {
    margin-left: 24px;
    flex-shrink: 0;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    transition: background-color var(--hover-time) var(--ease);
  }
  .stream-row:hover {
    background: var(--hover) !important;
  }
</style>
