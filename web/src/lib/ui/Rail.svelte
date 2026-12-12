<!-- The column of round icons on the far left, like Discord's server list (`rail.rs`):
     Home on top, friends streaming to you, your groups, and the button that creates or
     joins a group. -->
<script lang="ts">
  import { app, isDm } from '../state.svelte';
  import { clock, elapsed } from '../anim.svelte';
  import { active, channelBg, hoverBorder, motionSpeed, rad, railBg, railSolid, rgb, rgba, SERVER_RAIL_W } from '../theme';
  import { groupColor, railInitials } from '../style';
  import { iconUrl } from '../api';
  import { line } from '../icons';
  import Badge from './Badge.svelte';
  import LineIcon from './LineIcon.svelte';
  import DecoratedAvatar from './DecoratedAvatar.svelte';
  import { tip } from '../tooltip.svelte';
  import { friends } from '../friends.svelte';
  import { roomMenus } from '../roomMenu.svelte';

  const TILE = $derived(app.layout.mobile ? 44 : 36);
  const p = $derived(app.palette);
  const t = $derived(clock.t);

  /** Size of a rail tile relative to normal: the one just picked squashes and springs back. */
  function popScale(key: string): number {
    const pop = app.motion.railPop;
    if (!pop || pop.key !== key) return 1;
    void clock.frame;
    const e = elapsed(pop.at, motionSpeed(app.settings));
    if (e == null || e >= 0.5) return 1;
    return 1 - 0.2 * Math.exp(-e * 9) * Math.cos(e * 26);
  }

  const selected = $derived(app.rooms.selected?.id ?? null);
  const homeOn = $derived(app.rooms.home);
  const alerts = $derived(app.friends.list.incoming.length + app.account.pendingInvites.length);

  /** Friends streaming to you or with unread messages get a shortcut, like DMs on Discord. */
  const dmShortcuts = $derived.by(() => {
    const out = [];
    for (const friend of app.friends.list.friends) {
      const room = friend.dm_id;
      if (!room) continue;
      const presence = app.friends.presence(friend);
      const live = presence.kind === 'live' && presence.private;
      const unread = app.account.isMuted(room) ? (app.chat.mentions[room] ?? 0) : app.chat.dmUnread(room);
      if ((!live && unread === 0) || selected === room) continue;
      out.push({ friend, room, live, unread });
    }
    return out;
  });

  let list: HTMLDivElement;
  let dragged = $state<string | null>(null);
  let justDragged = false;

  function slotDown(e: PointerEvent, id: string) {
    if (e.button !== 0 || app.layout.mobile) return;
    const startY = e.clientY;
    let moved = false;
    const move = (ev: PointerEvent) => {
      if (!moved && Math.abs(ev.clientY - startY) < 6) return;
      moved = true;
      dragged = id;
      const over = app.account.groups.findIndex((g) => {
        const box = slots[g.id]?.getBoundingClientRect();
        return !!box && ev.clientY >= box.top && ev.clientY < box.bottom;
      });
      if (over >= 0) app.account.moveGroup(id, over);
    };
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      dragged = null;
      if (!moved) return;
      app.account.saveGroupOrder();
      justDragged = true;
      setTimeout(() => (justDragged = false));
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
  }

  function openGroup(id: string) {
    if (!justDragged) app.rooms.selectGroup(id);
  }
  let homeSlot = $state<HTMLDivElement>();
  let slots: Record<string, HTMLDivElement> = $state({});

  // The tall pill follows the selected slot (`rail_slider`, sprung in `App`).
  $effect(() => {
    const on = homeOn ? homeSlot : selected && !isDmRoom(selected) ? slots[selected] : undefined;
    void app.account.groups.map((g) => g.id).join();
    void dmShortcuts.length;
    if (!on || !list) {
      app.motion.setRailTarget(null);
      return;
    }
    const measure = () => app.motion.setRailTarget({ top: on.offsetTop, bottom: on.offsetTop + on.offsetHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(list);
    return () => observer.disconnect();
  });

  function isDmRoom(id: string) {
    return app.friends.dmRooms.has(id) || (app.rooms.selected != null && isDm(app.rooms.selected) && app.rooms.selected.id === id);
  }

  function openCreate() {
    friends.openCreateGroup();
  }
</script>

{#snippet pill(on: boolean, unread: boolean)}
  <div class="pillbox">
    {#if !on}
      <div class="pill" style="height:{unread ? 6 : 0}px;background:{rgb(p.text)}"></div>
    {/if}
  </div>
{/snippet}

{#snippet liveDot()}
  <div class="abs" style="right:-4px;bottom:-4px;width:12px;height:12px;border-radius:4px;border:2px solid {rgb(railSolid(p))};background:{rgb(p.danger)}"></div>
{/snippet}

{#snippet corner(count: number)}
  <div class="abs" style="right:-6px;bottom:-6px;padding:2px;border-radius:calc(var(--ctl-sm) + 2px);background:{railBg(p)}">
    <Badge {count} />
  </div>
{/snippet}

<div class="rail-col" style="width:{SERVER_RAIL_W}px">
  <div class="rail scroll-y" bind:this={list} style="--tile:{TILE}px">
    {#if app.motion.railPill}
      <div
        class="abs"
        style="left:0;top:0;transform:translate3d(0, {app.motion.railPill.top}px, 0);height:{Math.max(app.motion.railPill.bottom - app.motion.railPill.top, 0)}px;width:3px;border-radius:0 2px 2px 0;background:{rgb(p.accent)}"
      ></div>
    {/if}
      <div use:tip={'Mensagens diretas e amigos'} class="slot home" bind:this={homeSlot} onclick={() => (app.layout.mobile ? app.rooms.goHomeMobile() : app.rooms.goHome())} role="presentation" style="--hover-border:{hoverBorder(p)}">
        {@render pill(homeOn, false)}
        <div
          class="home-tile rel center"
          class:on={homeOn}
          style="width:{TILE}px;height:{TILE}px;border-radius:{rad(8)}px;transform:scale({popScale('home')});background:{homeOn ? rgb(p.accent) : channelBg(p)};border:1px solid {homeOn ? 'transparent' : rgba(p.glass_border)}"
        >
          <img src="/brand.png" alt="" width="22" height="22" style="object-fit:contain" />
          {#if alerts > 0}{@render corner(alerts)}{/if}
        </div>
      </div>
    {#each dmShortcuts as { friend, room, live, unread } (room)}
        <div use:tip={live ? `${friend.user.display_name} está transmitindo para você` : `${friend.user.display_name} · mensagens novas`} class="slot" onclick={() => app.rooms.selectGroup(room)} role="presentation">
          {@render pill(false, unread > 0)}
          <div class="rel">
            <DecoratedAvatar user={friend.user.id} version={friend.user.avatar_version} size={TILE} decoration={null} t={t} />
            {#if live}{@render liveDot()}{/if}
            {#if unread > 0}{@render corner(unread)}{/if}
          </div>
        </div>
    {/each}
    <div class="noshrink" style="width:20px;height:1px;background:{rgba(p.glass_border)}"></div>
    {#each app.account.groups as group (group.id)}
      {@const on = !homeOn && selected === group.id}
      {@const online = app.rooms.online[group.id]?.length ?? 0}
      {@const live = app.rooms.streams[group.id]?.length ?? 0}
      {@const mentions = app.chat.groupMentions(group.id)}
      {@const scale = popScale(group.id)}
      {@const color = groupColor(group.name)}
        <div use:tip={`${group.name} · ${online} online${live > 0 ? ` · ${live} ao vivo` : ''}`} class="slot" class:dragged={dragged === group.id} bind:this={slots[group.id]} onpointerdown={(e) => slotDown(e, group.id)} onclick={() => openGroup(group.id)} oncontextmenu={(e) => { e.preventDefault(); roomMenus.openRoom(group.id, group.name, e.clientX, e.clientY, true); }} role="presentation">
          {@render pill(on, app.chat.groupUnread(group.id) > 0)}
          <div class="rel">
            <div class="tile center" class:dim={!on && live === 0} style="--dim:{app.account.isMuted(group.id) && !on ? 0.45 : on || live > 0 ? 1 : 0.75};width:{TILE}px;height:{TILE}px;border-radius:{rad(8)}px;transform:scale({scale})">
              {#if group.icon_version > 0}
                <img src={iconUrl(group.id, group.icon_version)} alt="" style="width:{TILE}px;height:{TILE}px;object-fit:cover" />
              {:else}
                <div class="center" style="width:100%;height:100%;background:{rgb(color)};color:#ffffff;font-size:13px;font-weight:600">{railInitials(group.name)}</div>
              {/if}
            </div>
            {#if live > 0}{@render liveDot()}{/if}
            {#if mentions > 0}{@render corner(mentions)}{/if}
          </div>
        </div>
    {/each}
      <div use:tip={'Criar ou entrar em um grupo'} class="slot add" onclick={openCreate} role="presentation" style="--hover-border:{hoverBorder(p)};--text:{rgb(p.text)}">
        <div
          class="add-tile center"
          class:on={app.dialogs.createGroupOpen}
          style="width:{TILE}px;height:{TILE}px;border-radius:{rad(8)}px;border:1px dashed {app.dialogs.createGroupOpen ? hoverBorder(p) : rgba(p.glass_border)};background:{app.dialogs.createGroupOpen ? active(p) : 'transparent'}"
        >
          <div class="plus" style="color:{rgb(app.dialogs.createGroupOpen ? p.text : p.muted)}">
            <LineIcon name={line.PLUS} size={16} />
          </div>
        </div>
      </div>
  </div>
</div>

<style>
  .rail-col {
    height: 100%;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .rail {
    position: relative;
    width: 100%;
    flex: 1 1 0%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 10px 0;
  }
  .slot {
    position: relative;
    width: 100%;
    height: var(--tile);
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .slot.dragged {
    opacity: 0.55;
    scale: 1.08;
    cursor: grabbing;
  }
  .pillbox {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    display: flex;
    align-items: center;
  }
  .pill {
    width: 3px;
    border-radius: 0 2px 2px 0;
    transition: height 0.18s var(--ease);
  }
  .slot:hover .pill {
    height: 16px !important;
  }
  .home-tile {
    transition:
      border-color var(--hover-time) var(--ease),
      background-color 0.18s var(--ease);
  }
  .slot.home:hover .home-tile:not(.on) {
    border-color: var(--hover-border) !important;
  }
  .tile {
    flex-shrink: 0;
    overflow: hidden;
    opacity: var(--dim);
    transition:
      filter 0.18s var(--ease),
      opacity 0.18s var(--ease);
  }
  .tile.dim {
    filter: saturate(0.2);
  }
  .slot:hover .tile {
    filter: none;
    opacity: 1;
  }
  .add-tile {
    transition:
      border-color var(--hover-time) var(--ease),
      background-color 0.18s var(--ease),
      transform 0.15s var(--ease);
  }
  .slot.add:active .add-tile {
    transform: scale(0.95);
  }
  .slot.add:hover .add-tile {
    border-color: var(--hover-border) !important;
  }
  .plus {
    transition: color 0.18s var(--ease);
  }
  .slot.add:hover .plus {
    color: var(--text) !important;
  }
</style>
