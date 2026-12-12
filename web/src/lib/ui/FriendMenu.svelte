<!-- "⋮" menu of a friend row (`friends::friend_menu_view`): open the conversation, see the
     profile, end the friendship (the first click arms it, the second removes). Drawn over
     everything (priority 1100). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { easeOutCubic } from '../anim.svelte';
  import { FONT, hover, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import { line } from '../icons';
  import { friends, hooks } from '../friends.svelte';
  import { roomMenus } from '../roomMenu.svelte';
  import LineIcon from './LineIcon.svelte';

  const p = $derived(app.palette);
  const friend = $derived(app.dialogs.friendMenu ? app.friends.friend(app.dialogs.friendMenu) : undefined);
  const anim = $derived(easeOutCubic(app.dialogs.friendMenuAnim));
  const confirm = $derived(friends.friend_remove_confirm);

  function remove() {
    if (!friend) return;
    // First click arms, second removes: it also closes your private room.
    if (friends.friend_remove_confirm) {
      friends.removeFriend(friend.user.id, `${friend.user.display_name} foi removido dos seus amigos.`);
    } else {
      friends.friend_remove_confirm = true;
    }
  }
</script>

{#snippet item(glyph: string, text: string, color: number, danger: boolean, armed: boolean, onclick: () => void)}
  <div
    class="item"
    class:armed
    role="presentation"
    {onclick}
    style="border-radius:{rad(8)}px;font-size:{ts(FONT)}px;color:{rgb(color)};--hover:{danger ? withAlpha(p.danger, 0.12) : hover(p)};--armed:{withAlpha(p.danger, 0.15)}"
  >
    <LineIcon name={glyph} size={16} color={rgb(color)} />
    {text}
  </div>
{/snippet}

{#if friend}
  <div
    class="backdrop"
    role="presentation"
    onpointerdown={() => (app.dialogs.friendMenu = null)}
  >
    <div
      class="menu"
      role="presentation"
      onpointerdown={(e) => e.button === 0 && e.stopPropagation()}
      style="left:{friends.friend_menu_x}px;top:{friends.friend_menu_y}px;transform:translate3d(0, {(1 - anim) * -6}px, 0) scale({0.96 + 0.04 * anim});transform-origin:top left;opacity:{app.dialogs.friendMenuAnim};border-radius:{rad(12)}px;background:{withAlpha(p.panel, 0.985)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)};will-change:transform,opacity"
    >
      {@render item(line.MESSAGE, 'Abrir conversa', p.text, false, false, () => {
        app.dialogs.friendMenu = null;
        friends.openDm(friend.user.id);
      })}
      {@render item(line.USER_CHECK, 'Ver perfil', p.text, false, false, () => {
        const [x, y] = [friends.friend_menu_x, friends.friend_menu_y];
        app.dialogs.friendMenu = null;
        hooks.openProfileCard(friend.user.id, x, y);
      })}
      {#if friend.dm_id}
        {@const room = friend.dm_id}
        {@const muted = app.account.isMuted(room)}
        {@const pinned = app.settings.pinned_dms.includes(room)}
        {@render item(pinned ? line.pinOff : line.pin, pinned ? 'Desafixar conversa' : 'Fixar no topo', p.text, false, false, () => {
          app.account.togglePinDm(room);
          app.dialogs.friendMenu = null;
        })}
        {@render item(muted ? line.bell : line.bellOff, muted ? 'Reativar avisos' : 'Silenciar conversa', p.text, false, false, () => {
          if (muted) {
            app.account.unmuteRoom(room);
            app.dialogs.friendMenu = null;
          } else roomMenus.openRoom(room, friend.user.display_name, friends.friend_menu_x, friends.friend_menu_y);
        })}
      {/if}
      <div style="margin:4px 0;height:1px;background:{rgba(p.glass_border)}"></div>
      {@render item(line.USER_MINUS, confirm ? 'Confirmar remoção' : 'Remover amizade', p.danger, true, confirm, remove)}
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: absolute;
    inset: 0;
    z-index: 1100;
  }
  .menu {
    position: absolute;
    width: 220px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .item {
    height: 34px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    transition: background-color 0.12s var(--ease);
  }
  .item.armed {
    background: var(--armed);
    font-weight: 600;
  }
  .item:hover {
    background: var(--hover);
  }
</style>
