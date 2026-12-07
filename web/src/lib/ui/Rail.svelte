<!-- The column of round icons on the far left, like Discord's server list (`rail.rs`):
     Home on top, friends streaming to you, your groups, and the button that creates or
     joins a group. -->
<script lang="ts">
  import { app, isDm } from '../state.svelte';
  import { clock, elapsed, pulseValue, useClock } from '../anim.svelte';
  import { channelBg, mix, motionSpeed, railBg, railSolid, rgb, rgba, SERVER_RAIL_W } from '../theme';
  import { glowCss, groupColor, gradient, railInitials } from '../style';
  import { iconUrl } from '../api';
  import { line } from '../icons';
  import Badge from './Badge.svelte';
  import LineIcon from './LineIcon.svelte';
  import DecoratedAvatar from './DecoratedAvatar.svelte';
  import { tip } from '../tooltip.svelte';
  import { friends } from '../friends.svelte';
  import { roomMenus } from '../roomMenu.svelte';

  const TILE = 48;
  useClock();
  const p = $derived(app.palette);
  const t = $derived(clock.t);

  /** Size of a rail tile relative to normal: the one just picked squashes and springs back. */
  function popScale(key: string): number {
    void clock.frame;
    const pop = app.rail_pop;
    if (!pop || pop.key !== key) return 1;
    const e = elapsed(pop.at, motionSpeed(app.settings));
    if (e == null || e >= 0.5) return 1;
    return 1 - 0.2 * Math.exp(-e * 9) * Math.cos(e * 26);
  }

  const selected = $derived(app.selected?.id ?? null);
  const homeOn = $derived(app.home);
  const alerts = $derived(app.friends.incoming.length + app.pending_invites.length);

  /** Friends streaming to you or with unread messages get a shortcut, like DMs on Discord. */
  const dmShortcuts = $derived.by(() => {
    const out = [];
    for (const friend of app.friends.friends) {
      const room = friend.dm_id;
      if (!room) continue;
      const presence = app.presence(friend);
      const live = presence.kind === 'live' && presence.private;
      const unread = app.isMuted(room) ? (app.chat.mentions[room] ?? 0) : app.dmUnread(room);
      if ((!live && unread === 0) || selected === room) continue;
      out.push({ friend, room, live, unread });
    }
    return out;
  });

  let list: HTMLDivElement;
  let dragged = $state<string | null>(null);
  let justDragged = false;

  function slotDown(e: PointerEvent, id: string) {
    if (e.button !== 0 || app.mobile) return;
    const startY = e.clientY;
    let moved = false;
    const move = (ev: PointerEvent) => {
      if (!moved && Math.abs(ev.clientY - startY) < 6) return;
      moved = true;
      dragged = id;
      const over = app.groups.findIndex((g) => {
        const box = slots[g.id]?.getBoundingClientRect();
        return !!box && ev.clientY >= box.top && ev.clientY < box.bottom;
      });
      if (over >= 0) app.moveGroup(id, over);
    };
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      dragged = null;
      if (!moved) return;
      app.saveGroupOrder();
      justDragged = true;
      setTimeout(() => (justDragged = false));
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
  }

  function openGroup(id: string) {
    if (!justDragged) app.selectGroup(id);
  }
  let homeSlot = $state<HTMLDivElement>();
  let slots: Record<string, HTMLDivElement> = $state({});

  // The tall pill follows the selected slot (`rail_slider`, sprung in `App`).
  $effect(() => {
    const on = homeOn ? homeSlot : selected && !isDmRoom(selected) ? slots[selected] : undefined;
    void app.groups.map((g) => g.id).join();
    void dmShortcuts.length;
    if (!on || !list) {
      app.setRailTarget(null);
      return;
    }
    const measure = () => app.setRailTarget({ top: on.offsetTop, bottom: on.offsetTop + on.offsetHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(list);
    return () => observer.disconnect();
  });

  function isDmRoom(id: string) {
    return app.dm_rooms.has(id) || (app.selected != null && isDm(app.selected) && app.selected.id === id);
  }

  function openCreate() {
    friends.openCreateGroup();
  }
</script>

{#snippet pill(on: boolean, unread: boolean)}
  <div class="pillbox">
    {#if !on}
      <div class="pill" style="height:{unread ? 8 : 0}px;background:{rgb(p.text)}"></div>
    {/if}
  </div>
{/snippet}

{#snippet liveDot()}
  <div
    class="abs center"
    style="right:-2px;bottom:-2px;width:16px;height:16px;border-radius:9999px;background:{rgb(p.danger)};border:3px solid {rgb(railSolid(p))};box-shadow:{glowCss(p.danger, 0.3 + pulseValue(t, 0.9) * 0.5, 8)}"
  ></div>
{/snippet}

{#snippet corner(count: number)}
  <div class="abs" style="right:-4px;bottom:-4px;padding:3px;border-radius:9999px;background:{railBg(p)}">
    <Badge {count} />
  </div>
{/snippet}

<div class="rail-col" style="width:{SERVER_RAIL_W}px">
  <div class="rail scroll-y" bind:this={list}>
    {#if app.rail_pill}
      <div
        class="abs"
        style="left:0;top:0;transform:translate3d(0, {app.rail_pill.top + 4}px, 0);height:{Math.max(app.rail_pill.bottom - app.rail_pill.top - 8, 0)}px;width:4px;border-radius:0 4px 4px 0;background:{rgb(p.text)};will-change:transform,height"
      ></div>
    {/if}
      <div use:tip={'Mensagens diretas e amigos'} class="slot home" bind:this={homeSlot} onclick={() => (app.mobile ? app.goHomeMobile() : app.goHome())} role="presentation" style="--accent:{rgb(p.accent)}">
        {@render pill(homeOn, false)}
        <div
          class="home-tile rel center"
          class:on={homeOn}
          style="width:{TILE}px;height:{TILE}px;transform:scale({popScale('home')});background:{homeOn ? rgb(p.accent) : channelBg(p)}"
        >
          <img src="/brand.png" alt="" width="30" height="30" style="object-fit:contain" />
          {#if alerts > 0}{@render corner(alerts)}{/if}
        </div>
      </div>
    {#each dmShortcuts as { friend, room, live, unread } (room)}
        <div use:tip={live ? `${friend.user.display_name} está transmitindo para você` : `${friend.user.display_name} · mensagens novas`} class="slot" onclick={() => app.selectGroup(room)} role="presentation">
          {@render pill(false, unread > 0)}
          <div class="rel">
            <DecoratedAvatar user={friend.user.id} version={friend.user.avatar_version} size={TILE} decoration={null} t={t} />
            {#if live}{@render liveDot()}{/if}
            {#if unread > 0}{@render corner(unread)}{/if}
          </div>
        </div>
    {/each}
    <div class="noshrink" style="width:32px;height:2px;border-radius:9999px;background:{rgba(p.glass_border)}"></div>
    {#each app.groups as group (group.id)}
      {@const on = !homeOn && selected === group.id}
      {@const online = app.room_online[group.id]?.length ?? 0}
      {@const live = app.room_streams[group.id]?.length ?? 0}
      {@const mentions = app.groupMentions(group.id)}
      {@const scale = popScale(group.id)}
      {@const color = groupColor(group.name)}
        <div use:tip={`${group.name} · ${online} online${live > 0 ? ` · ${live} ao vivo` : ''}`} class="slot" class:dragged={dragged === group.id} bind:this={slots[group.id]} onpointerdown={(e) => slotDown(e, group.id)} onclick={() => openGroup(group.id)} oncontextmenu={(e) => { e.preventDefault(); roomMenus.openRoom(group.id, group.name.toUpperCase(), e.clientX, e.clientY, true); }} role="presentation">
          {@render pill(on, app.groupUnread(group.id) > 0)}
          <div class="rel">
            <div class="tile center" class:on style="opacity:{app.isMuted(group.id) && !on ? 0.5 : 1};width:{TILE}px;height:{TILE}px;transform:scale({scale});--r:{on ? 16 : TILE / 2}px">
              {#if group.icon_version > 0}
                <img src={iconUrl(group.id, group.icon_version)} alt="" style="width:{TILE}px;height:{TILE}px;object-fit:cover" />
              {:else}
                <div
                  class="center"
                  style="width:100%;height:100%;background:{gradient(150, rgb(mix(color, 0xffffff, 0.18)), 0, rgb(mix(color, 0x000000, 0.12)), 1, TILE, TILE)};color:#ffffff;font-size:17px;font-weight:700"
                >
                  {railInitials(group.name)}
                </div>
              {/if}
            </div>
            {#if live > 0}{@render liveDot()}{/if}
            {#if mentions > 0}{@render corner(mentions)}{/if}
          </div>
        </div>
    {/each}
      <div use:tip={'Criar ou entrar em um grupo'} class="slot add" onclick={openCreate} role="presentation" style="--green:{rgb(p.green)}">
        <div
          class="add-tile center"
          class:on={app.create_group_open}
          style="width:{TILE}px;height:{TILE}px;background:{app.create_group_open ? rgb(p.green) : channelBg(p)}"
        >
          <div class="plus" style="color:{app.create_group_open ? '#ffffff' : rgb(p.green)}">
            <LineIcon name={line.PLUS} size={22} />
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
    gap: 8px;
    padding: 12px 0;
  }
  .slot {
    position: relative;
    width: 72px;
    height: 48px;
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
    width: 4px;
    border-radius: 0 4px 4px 0;
    transition: height 0.18s var(--ease);
  }
  .slot:hover .pill {
    height: 20px !important;
  }
  .home-tile {
    border-radius: 24px;
    will-change: transform, border-radius;
    transition:
      border-radius 0.22s var(--ease),
      background-color 0.18s var(--ease);
  }
  .home-tile.on,
  .slot.home:hover .home-tile {
    border-radius: 16px;
  }
  .slot.home:hover .home-tile {
    background: var(--accent) !important;
  }
  .tile {
    flex-shrink: 0;
    overflow: hidden;
    border-radius: var(--r);
    will-change: transform, border-radius;
    transition:
      border-radius 0.22s var(--ease),
      opacity 0.18s var(--ease);
  }
  .slot:hover .tile {
    border-radius: 16px;
  }
  .add-tile {
    border-radius: 24px;
    transition:
      border-radius 0.22s var(--ease),
      background-color 0.18s var(--ease),
      transform 0.15s var(--ease);
  }
  .slot.add:active .add-tile {
    transform: scale(0.95);
  }
  .add-tile.on,
  .slot.add:hover .add-tile {
    border-radius: 16px;
  }
  .slot.add:hover .add-tile {
    background: var(--green) !important;
  }
  .plus {
    transition: color 0.18s var(--ease);
  }
  .slot.add:hover .plus {
    color: #ffffff !important;
  }
</style>
