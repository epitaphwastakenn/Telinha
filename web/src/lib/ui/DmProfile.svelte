<!-- Right column of a private conversation (`friends::dm_profile_panel`): the friend's full
     profile, with their groups in common and the way to end the friendship; a thin rail with
     their avatar when there is no room. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { clock, useClockWhen } from '../anim.svelte';
  import { channelSolid, FONT, FONT_SM, hover, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { nameStyle } from '../fonts';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { shown } from '../shortcuts';
  import { tip } from '../tooltip.svelte';
  import { formatDate, friends, hooks } from '../friends.svelte';
  import type { Friend } from '../types';
  import DmBanner from './DmBanner.svelte';
  import GroupAvatar from './GroupAvatar.svelte';
  import Icon from './Icon.svelte';
  import LineIcon from './LineIcon.svelte';
  import SidePanel from './SidePanel.svelte';
  import SideRail from './SideRail.svelte';
  import StatusAvatar from './StatusAvatar.svelte';

  let { friend }: { friend: Friend } = $props();

  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const user = $derived(friend.user);
  useClockWhen(() => app.settings.motion !== 0 && (!!user.decoration || !!user.profile_theme || !!user.nameplate));
  const presence = $derived(app.friends.presence(friend));
  const status = $derived(app.friends.presenceLabel(presence, p));
  const fade = $derived(app.layout.membersAnim);
  const confirm = $derived(friends.friend_remove_confirm);
  const avatarSize = 80;
  const bannerH = 110;

  let railHover = $state(false);
  let scrollHover = $state(false);
  const artT = (hovered: boolean) => app.motion.artT(hovered, t);

  function remove() {
    if (friends.friend_remove_confirm) {
      friends.removeFriend(user.id, `${user.display_name} foi removido dos seus amigos.`);
    } else {
      friends.friend_remove_confirm = true;
    }
  }
</script>

{#snippet label(text: string, count?: number)}
  <div style="font-size:{ts(11)}px;font-weight:600;color:{rgb(p.muted)}">{text}{#if count !== undefined}<span style="margin-left:6px;opacity:0.7">{count}</span>{/if}</div>
{/snippet}

{#if app.layout.columns.right === 'Rail'}
  <SideRail glyph={line.USERS} label="Mostrar perfil">
    <div
      class="pointer"
      role="presentation"
      style="margin-top:4px"
      use:tip={`${user.display_name} · ${status[0]}`}
      onpointerenter={() => (railHover = true)}
      onpointerleave={() => (railHover = false)}
      onclick={(e) => hooks.openProfileCard(user.id, e.clientX, e.clientY)}
    >
      <StatusAvatar user={user.id} version={user.avatar_version} size={32} decoration={user.decoration} t={artT(railHover)} status={status[1]} panel={channelSolid(p)} />
    </div>
  </SideRail>
{:else}
  <SidePanel bare>
    <div
      class="scroll scroll-y"
      role="presentation"
      style="opacity:{fade}"
      onpointerenter={() => (scrollHover = true)}
      onpointerleave={() => (scrollHover = false)}
    >
      <div class="rel">
        <DmBanner {user} height={bannerH} t={artT(scrollHover)} />
        <div
          class="abs"
          style="top:{bannerH - avatarSize / 2 - 6}px;left:14px;padding:6px;border-radius:9999px;background:{rgb(channelSolid(p))}"
        >
          <StatusAvatar user={user.id} version={user.avatar_version} size={avatarSize} decoration={user.decoration} t={artT(scrollHover)} status={status[1]} panel={channelSolid(p)} />
        </div>
      </div>
      <div class="info" style="padding-top:{avatarSize / 2 + 16}px">
        <div>
          <div style="{nameStyle(user.name_font, 20)}font-weight:600;color:{rgb(app.account.nameColorFor(user.id, channelSolid(p), p.text))}">
            {user.display_name}
          </div>
          <div style="font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">@{user.username}</div>
        </div>
        <div style="display:flex">
          <div
            style="padding:0 8px;height:22px;display:flex;align-items:center;gap:5px;border-radius:var(--ctl-sm);background:{rgba(p.glass_elevated)};font-size:{ts(11)}px;color:{rgb(p.text)}"
          >
            <div style="width:7px;height:7px;border-radius:9999px;background:{rgb(status[1])}"></div>
            {status[0]}
          </div>
        </div>
        <div class="card" style="gap:12px;border-radius:{rad(10)}px;background:{withAlpha(p.base, 0.45)}">
          <div style="display:flex;flex-direction:column;gap:4px">
            {@render label('Sobre mim')}
            <div style="font-size:{ts(FONT)}px;color:{rgb(user.bio ? p.text : p.muted)}">
              {user.bio ? user.bio : 'Nenhuma descrição ainda.'}
            </div>
          </div>
          <div style="display:flex;flex-direction:column;gap:4px">
            {@render label('Amigos desde')}
            <div style="font-size:{ts(FONT)}px;color:{rgb(p.text)}">{formatDate(friend.since)}</div>
          </div>
        </div>
        {#if friend.mutual_groups.length > 0}
          <div class="card" style="gap:8px;border-radius:{rad(10)}px;background:{withAlpha(p.base, 0.45)}">
            {@render label('Grupos em comum', friend.mutual_groups.length)}
            <div style="display:flex;flex-direction:column;gap:2px">
              {#each friend.mutual_groups as group (group.id)}
                <div
                  class="mutual"
                  role="presentation"
                  style="border-radius:{rad(8)}px;--hover:{hover(p)}"
                  onclick={() => {
                    if (app.account.groups.some((g) => g.id === group.id)) app.rooms.selectGroup(group.id);
                  }}
                >
                  <GroupAvatar name={group.name} group={group.id} version={app.account.groups.find((g) => g.id === group.id)?.icon_version ?? 0} size={24} />
                  <div class="truncate grow" style="min-width:0;font-size:{ts(FONT)}px;color:{rgb(p.text)}">{group.name}</div>
                </div>
              {/each}
            </div>
          </div>
        {/if}
        <div
          class="remove"
          class:confirm
          role="presentation"
          onclick={remove}
          style="border-radius:{rad(8)}px;font-size:{ts(FONT)}px;color:{rgb(p.danger)};--soft:{withAlpha(p.danger, 0.12)};--armed:{withAlpha(p.danger, 0.15)}"
        >
          <LineIcon name={line.USER_MINUS} size={16} color={rgb(p.danger)} />
          {confirm ? 'Confirmar: remover amizade e fechar esta conversa' : 'Remover amizade'}
        </div>
      </div>
    </div>
    <div class="abs" style="top:8px;right:8px;opacity:{fade}">
      <div
        class="collapse center"
        role="presentation"
        use:tip={{ text: 'Ocultar perfil', keys: shown(app.settings, 'pessoas') }}
        onclick={() => app.layout.toggleMembers()}
      >
        <Icon glyph={icons.FORWARD} size={11} color="#ffffff" />
      </div>
    </div>
  </SidePanel>
{/if}

<style>
  .scroll {
    flex: 1 1 0%;
    min-height: 0;
  }
  .info {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .card {
    padding: 12px;
    display: flex;
    flex-direction: column;
  }
  .mutual {
    height: 36px;
    padding: 0 8px;
    margin: 0 -8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  .mutual:hover {
    background: var(--hover);
  }
  .remove {
    height: 34px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  .remove.confirm {
    background: var(--armed);
    font-weight: 600;
  }
  .remove:hover {
    background: var(--soft);
  }
  .collapse {
    width: 28px;
    height: 28px;
    border-radius: var(--ctl);
    cursor: pointer;
    background: rgba(0, 0, 0, 0.45);
  }
  .collapse:hover {
    background: rgba(0, 0, 0, 0.7);
  }
</style>
