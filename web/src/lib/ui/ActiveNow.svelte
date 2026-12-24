<!-- Right column of the friends page (`friends::active_now_panel`): friends who are live
     right now; a thin rail when there is no room. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { clock, useClockWhen } from '../anim.svelte';
  import { channelSolid, FONT, FONT_SM, hover, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { nameStyle } from '../fonts';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { shown } from '../shortcuts';
  import { tip } from '../tooltip.svelte';
  import { friends, presenceIn, whereabouts } from '../friends.svelte';
  import Btn from './Btn.svelte';
  import Icon from './Icon.svelte';
  import LineIcon from './LineIcon.svelte';
  import SidePanel from './SidePanel.svelte';
  import SideRail from './SideRail.svelte';
  import StatusAvatar from './StatusAvatar.svelte';

  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const fade = $derived(app.layout.membersAnim);

  const live = $derived.by(() => {
    const groups = whereabouts();
    const list: { friend: (typeof app.friends.list.friends)[number]; room: string; private: boolean }[] = [];
    for (const friend of app.friends.list.friends) {
      const presence = presenceIn(friend, groups);
      if (presence.kind === 'live') list.push({ friend, room: presence.room, private: presence.private });
    }
    // A stable sort, like Rust's `sort_by_key`.
    return list.map((r, i) => [r, i] as const).sort((a, b) => Number(!a[0].private) - Number(!b[0].private) || a[1] - b[1]).map(([r]) => r);
  });

  useClockWhen(() => app.settings.motion !== 0 && live.some(({ friend }) => friend.user.decoration || friend.user.nameplate));

  let artHover = $state<string | null>(null);
  const artT = (key: string) => app.motion.artT(artHover === key, t);
</script>

{#if app.layout.columns.right === 'Rail'}
  <SideRail glyph={line.LIVE} label="Mostrar ativo agora" />
{:else}
  <SidePanel>
    <div style="height:32px;opacity:{fade};display:flex;align-items:center;gap:8px">
      <div class="grow" style="font-size:{ts(17)}px;font-weight:600;color:{rgb(p.text)}">Ativo agora</div>
      <div
        class="icon-btn"
        role="presentation"
        use:tip={{ text: 'Recolher', keys: shown(app.settings, 'pessoas') }}
        onclick={() => app.layout.toggleMembers()}
        style="width:32px;height:32px;border-radius:{rad(9)}px;color:{rgb(p.muted)};--hover:{hover(p)};--text:{rgb(p.text)}"
      >
        <Icon glyph={icons.FORWARD} size={14} />
      </div>
    </div>
    <div class="list scroll-y" style="opacity:{fade}">
      {#if live.length === 0}
        <div style="padding-top:20px;display:flex;flex-direction:column;align-items:center;gap:8px;text-align:center">
          <LineIcon name={line.LIVE} size={34} color={rgb(p.muted)} />
          <div style="font-size:{ts(FONT + 1)}px;font-weight:600;color:{rgb(p.text)}">Ninguém transmitindo agora</div>
          <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">Quando um amigo começar a transmitir, ele aparece aqui</div>
        </div>
      {/if}
      {#each live as { friend, room, private: isPrivate } (friend.user.id)}
        {@const user = friend.user}
        {@const stream = (app.rooms.streams[room] ?? []).find((s) => s.user_id === user.id)}
        {@const key = `active-${user.id}`}
        <div
          class="card"
          role="presentation"
          onpointerenter={() => (artHover = key)}
          onpointerleave={() => artHover === key && (artHover = null)}
          style="border-radius:{rad(12)}px;background:{withAlpha(p.text, 0.04)};border:1px solid {rgba(p.glass_border)}"
        >
          <div style="display:flex;align-items:center;gap:8px">
            <StatusAvatar user={user.id} version={user.avatar_version} size={32} decoration={user.decoration} t={artT(key)} status={p.danger} panel={channelSolid(p)} />
            <div class="grow" style="min-width:0">
              <div class="truncate" style="{nameStyle(user.name_font, FONT + 1)}font-weight:600;color:{rgb(app.account.nameColorFor(user.id, channelSolid(p), p.text))}">
                {user.display_name}
              </div>
              <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
                {isPrivate ? 'Só para você' : `Em ${app.account.groupName(room)}`}
              </div>
            </div>
            {#if isPrivate}<LineIcon name={line.LOCK} size={14} color={rgb(p.accent)} />{/if}
          </div>
          <div style="padding-top:12px;border-top:1px solid {rgba(p.glass_border)};display:flex;align-items:center;gap:8px">
            <div class="grow" style="min-width:0">
              <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.text)}">Tela ao vivo</div>
              <div class="truncate" style="font-size:{ts(FONT_SM - 1)}px;color:{rgb(p.muted)}">{stream ? `${Math.min(stream.width, stream.height)}p · ${stream.fps} FPS` : ''}</div>
            </div>
            <Btn
              tone="primary"
              glyph={icons.EYE}
              text="Assistir"
              style="height:30px;padding:0 12px;font-size:{ts(FONT_SM)}px"
              onclick={() => friends.watchFriend(user.id, room)}
            />
          </div>
        </div>
      {/each}
    </div>
  </SidePanel>
{/if}

<style>
  .list {
    flex: 1 1 0%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .card {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    flex-shrink: 0;
  }
  .icon-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    cursor: pointer;
  }
  .icon-btn:hover {
    background: var(--hover);
    color: var(--text) !important;
  }
  .icon-btn:active {
    opacity: 0.72;
  }
</style>
