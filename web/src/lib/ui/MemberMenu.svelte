<!-- The menu of a right click on a member (`member_role_menu`): custom roles as checkboxes,
     promote or demote an admin (the owner), and kick with a confirmation. Render it in the
     overlay layer of the window root while `app.dialogs.memberMenu` is set; open it with
     `groupAdmin.openMemberMenu(event, userId)`. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { easeOutCubic } from '../anim.svelte';
  import { groupAdmin, rolesOf } from '../groupAdmin.svelte';
  import { FONT, FONT_SM, hover, rad, readableName, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import * as icons from '../icons';
  import { line } from '../icons';
  import Avatar from './Avatar.svelte';
  import Icon from './Icon.svelte';
  import LineIcon from './LineIcon.svelte';
  import RoleDot from './group/RoleDot.svelte';

  const p = $derived(app.palette);
  const userId = $derived(app.dialogs.memberMenu);
  const group = $derived(app.rooms.selected);
  const member = $derived(group && userId ? group.members.find((m) => m.id === userId) ?? null : null);
  const anim = $derived(easeOutCubic(app.dialogs.memberMenuAnim));
  const myRole = $derived(app.account.myRole() ?? 'member');
  const isMe = $derived(!!member && app.account.me() === member.id);
  // Owners manage everyone but themselves; admins can only remove members.
  const manageable = $derived(
    !!member && !isMe && member.role !== 'owner' && (myRole === 'owner' || (myRole === 'admin' && member.role === 'member')),
  );
  const roles = $derived(group ? rolesOf(group) : []);
  const givesRoles = $derived(myRole !== 'member' && roles.length > 0);
  const promote = $derived(member?.role === 'member');
  const confirm = $derived(groupAdmin.member_kick_confirm);
  const isOwner = $derived(!!group && group.owner_id === app.account.me() && manageable);

  function close() {
    app.dialogs.memberMenu = null;
  }
</script>

{#if userId}
  <div
    class="abs"
    role="presentation"
    data-group-dialog
    style="inset:0;z-index:1099"
    onmousedown={(e) => {
      if (e.button === 0 || e.button === 2) close();
    }}
    oncontextmenu={(e) => e.preventDefault()}
  ></div>
  {#if member && group}
    <div
      class="menu"
      role="presentation"
      data-group-dialog
      onmousedown={(e) => e.stopPropagation()}
      oncontextmenu={(e) => e.preventDefault()}
      style="left:{groupAdmin.member_menu_x}px;top:{groupAdmin.member_menu_y}px;transform:translate3d(0, {(1 - anim) * -6}px, 0) scale({0.96 + 0.04 * anim});transform-origin:top left;opacity:{app.dialogs.memberMenuAnim};padding:6px;border-radius:{rad(12)}px;background:{withAlpha(p.panel, 0.985)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)};color:{rgb(p.text)};will-change:transform,opacity"
    >
      <div style="padding:4px 8px 6px;display:flex;align-items:center;gap:8px;border-bottom:1px solid {rgba(p.glass_border)}">
        <Avatar user={member.id} version={member.avatar_version} size={22} />
        <div
          class="grow truncate"
          style="min-width:0;font-size:{ts(FONT_SM)}px;font-weight:600;color:{rgb(app.account.nameColorFor(member.id, p.panel, p.text))}"
        >
          {member.display_name}
        </div>
      </div>
      <div style="display:flex;flex-direction:column">
        {#if givesRoles}
          <div style="padding:4px 8px 2px;font-size:{ts(10)}px;font-weight:600;color:{rgb(p.muted)}">Cargos</div>
          {#each roles as role (role.id)}
            {@const on = member.roles.includes(role.id)}
            <div
              class="row"
              role="presentation"
              onclick={() => groupAdmin.toggleMemberRole(member.id, role.id)}
              style="height:32px;border-radius:{rad(8)}px;font-size:{ts(FONT)}px;--hover:{hover(p)}"
            >
              <RoleDot color={role.color} size={10} />
              <div class="grow truncate" style="min-width:0">{role.name}</div>
              <div
                class="center noshrink"
                style="width:16px;height:16px;border-radius:{rad(4)}px;border:2px solid {rgb(on ? p.accent : p.muted)};{on ? `background:${rgb(p.accent)};` : ''}"
              >
                {#if on}<LineIcon name={line.CHECK} size={11} color={rgb(readableName(0xffffff, p.accent))} />{/if}
              </div>
            </div>
          {/each}
        {/if}
      </div>
      {#if isOwner}
        <div
          class="row"
          role="presentation"
          onclick={() => groupAdmin.setMemberRole(member.id, promote ? 'admin' : 'member')}
          style="height:34px;border-radius:{rad(8)}px;font-size:{ts(FONT)}px;--hover:{hover(p)}"
        >
          <div style="color:{rgb(p.accent)}"><Icon glyph={promote ? '\u{E734}' : '\u{E8F8}'} size={13} /></div>
          {promote ? 'Tornar administrador' : 'Remover administrador'}
        </div>
      {/if}
      {#if manageable}
        <div
          class="row kick"
          role="presentation"
          onclick={() => {
            // First click arms, second click kicks: removing someone is disruptive.
            if (!groupAdmin.member_kick_confirm) groupAdmin.member_kick_confirm = true;
            else groupAdmin.kickMember(member.id, member.display_name);
          }}
          style="height:34px;border-radius:{rad(8)}px;font-size:{ts(FONT)}px;color:{rgb(p.danger)};--hover:{withAlpha(p.danger, 0.12)};{confirm ? `background:${withAlpha(p.danger, 0.15)};font-weight:600;` : ''}"
        >
          <Icon glyph={icons.SIGN_OUT} size={13} />
          {confirm ? 'Confirmar expulsão' : 'Expulsar do grupo'}
        </div>
      {/if}
    </div>
  {/if}
{/if}

<style>
  .menu {
    position: absolute;
    z-index: 1100;
    width: 230px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .row {
    flex-shrink: 0;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    transition: background-color 0.12s var(--ease);
  }
  .row:hover {
    background: var(--hover) !important;
  }
</style>
