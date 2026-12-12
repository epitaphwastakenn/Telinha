// Friends and private conversations (crates/app/src/ui/friends.rs, the non-view part):
// the state of the friends page, the add-friend form, the friend menu and the create-group
// dialog, plus the methods that talk to the server. The pieces of `SealScreenApp` that live
// in `app` (`friends`, `friends_tab`, `friend_menu`, `create_group_open`...) are changed
// there; what has no field in `app` lives here.

import { app, friendly, friendsAlert, playSound, type Presence } from './state.svelte';
import { readInvite, serverHost } from './server';
import { invoke } from './api';
import { animating, easeOutCubic, progress, smoothstep } from './anim.svelte';
import { Slider } from './slider.svelte';
import type { Friend, FriendList, GroupSummary, User } from './types';
import { toast } from './toasts.svelte';
import { hooks as profileHooks, profile } from './profile.svelte';

/** What the rest of the app provides (watching a stream, the share button): the code that
 *  ports `watch_stream` and `toggle_share` replaces these. */
export const hooks = {
  /** `SealScreenApp::watch_stream` */
  watchStream: (userId: string): void => profileHooks.watchStream?.(userId),
  /** `SealScreenApp::toggle_share` */
  toggleShare: (): void => {},
  /** `SealScreenApp::open_profile_card` (the profile module's card). */
  openProfileCard: (userId: string, x: number, y: number): void => profile.openCard(userId, x, y),
};

/** Fields of this area that the keyboard can be sent to (`Field::Search`, `AddFriend`,
 *  `GroupName`, `JoinCode`). */
export type FriendField = 'search' | 'add_friend' | 'group_name' | 'join_code';

/** The order of the tabs, for the direction of the slide (`FriendsTab as usize`). */
export const TAB_ORDER = ['Online', 'All', 'Pending', 'Add'] as const;

/** How long a tab's content takes to change, at normal motion, in seconds. */
const TAB_SECONDS = 0.3;

/** An area whose content follows a row of tabs: the old content slides away and fades
 *  while the new one comes in from the side of the tab picked (`motion::TabSlide`). The
 *  old content is drawn again from the tab it had (the GPUI app lays its snapshot). */
class TabSlide {
  drawn: number | null = null;
  moving = $state<{ start: number; dir: number; old: number } | null>(null);

  /** Before the area is built, with the tab it shows now (null while it is not shown). */
  begin(now: number | null, allowed: boolean) {
    const was = this.drawn;
    this.drawn = now;
    if (was == null || now == null || !allowed || was === now) return;
    this.moving = { start: performance.now(), dir: now < was ? -1 : 1, old: was };
  }

  /** Horizontal offset and opacity of the new content coming in. */
  incoming(motion: number | null, width: number): [number, number] {
    const m = this.moving;
    if (!m) return [0, 1];
    const t = progress(m.start, TAB_SECONDS, motion);
    return [m.dir * (width || 400) * 0.12 * (1 - easeOutCubic(t)), smoothstep(0, 0.4, t)];
  }

  /** Lets go once the new content is in (`finish`). */
  finish(motion: number | null) {
    const m = this.moving;
    if (m && progress(m.start, TAB_SECONDS, motion) >= 1) this.moving = null;
  }
}

class FriendsState {
  /** `search_query`: the friends list's filter. */
  search = $state('');
  /** `add_friend`: the @username typed in the add-friend tab. */
  add_friend = $state('');
  /** `add_friend_status`: the answer to the last request (ok, text). */
  add_friend_status = $state<{ ok: boolean; text: string } | null>(null);
  /** `join_code`: the invite code typed in the create-group dialog. */
  join_code = $state('');
  /** `group_name`: the name typed in the create-group dialog. */
  group_name = $state('');
  friend_menu_x = $state(0);
  friend_menu_y = $state(0);
  /** First click on "Remover amizade" arms it, the second removes. */
  friend_remove_confirm = $state(false);
  /** `friends_tabs`: the selected tab's background springs from tab to tab. */
  tabs = new Slider();
  /** `friends_slide`: the tab content slide. */
  slide = new TabSlide();
  /** Which field the keyboard goes to now (`set_field`); `n` counts requests. */
  focus = $state<{ field: FriendField; n: number }>({ field: 'search', n: 0 });

  /** `set_field`: the keyboard goes to `field` (its input is focused). */
  focusField(field: FriendField) {
    this.focus = { field, n: this.focus.n + 1 };
  }

  /** A tab was clicked (or picked by the sidebar). */
  setTab(tab: typeof app.friends.tab) {
    app.friends.tab = tab;
    if (tab === 'Pending') void invoke('notify_clear', { room: friendsAlert }).catch(() => {});
    if (!app.layout.mobile) this.focusField(tab === 'Add' ? 'add_friend' : 'search');
    animating();
  }

  /** The rail's "+" (`ui/rail.rs`) and the "Criar um grupo" button. */
  openCreateGroup() {
    app.dialogs.createGroupOpen = true;
    app.dialogs.createGroupAnim = 0;
    this.focusField('group_name');
  }

  // ---------------------------------------------------------------- friends

  openDm(userId: string) {
    const room = app.friends.friend(userId)?.dm_id;
    if (room) app.rooms.selectGroup(room);
  }

  /** Sends the request typed in the add-friend tab. */
  sendFriendRequest() {
    const username = this.add_friend.trim().replace(/^@+/, '');
    if (username) {
      this.add_friend_status = null;
      void this.requestFriendship(username, false);
    }
  }

  /** Sends a friend request to `username`; `fromCard` answers with a toast. */
  async requestFriendship(username: string, fromCard: boolean) {
    let result: { status: string; user: User | null };
    try {
      result = await invoke('api_add_friend', { username });
    } catch (e) {
      this.friendAdded(fromCard, null, String(e));
      return;
    }
    this.friendAdded(fromCard, result, null);
  }

  friendAdded(fromCard: boolean, added: { status: string; user?: User | null } | null, error: string | null) {
    let outcome: { ok: boolean; text: string };
    if (added) {
      const name = added.user ? `@${added.user.username}` : 'essa pessoa';
      outcome = {
        ok: true,
        text: added.status === 'accepted'
          ? `Pronto! Agora você e ${name} são amigos.`
          : `Pedido de amizade enviado para ${name}.`,
      };
    } else {
      outcome = { ok: false, text: friendly(error ?? '') };
    }
    if (added?.status === 'pending' && added.user) app.friends.noteRequest(added.user);
    else app.friends.touched();
    if (fromCard) toast(outcome.ok ? 'success' : 'error', outcome.text);
    else {
      if (outcome.ok) {
        this.add_friend = '';
        this.focusField('add_friend');
      }
      this.add_friend_status = outcome;
    }
    void app.friends.load();
  }

  private async friendJob(done: string, job: () => Promise<unknown>) {
    let result: { ok: true; text: string } | { ok: false; text: string };
    try {
      await job();
      result = { ok: true, text: done };
    } catch (e) {
      result = { ok: false, text: friendly(String(e)) };
    }
    app.friends.touched();
    if (result.ok) {
      if (result.text) toast('success', result.text);
    } else toast('error', result.text);
    void app.friends.load();
  }

  acceptFriend(userId: string, name: string) {
    app.friends.touched();
    app.friends.list = { ...app.friends.list, incoming: app.friends.list.incoming.filter((r) => r.user.id !== userId) };
    void this.friendJob(`Você e ${name} agora são amigos`, () => invoke('api_accept_friend', { user: userId }));
  }

  /** Declines, cancels or ends a friendship; ending one closes the private room. */
  removeFriend(userId: string, done: string) {
    const room = app.friends.friend(userId)?.dm_id;
    if (room) app.rooms.forgetGroup(room);
    const list: FriendList = app.friends.list;
    app.friends.touched();
    app.friends.list = {
      friends: list.friends.filter((f) => f.user.id !== userId),
      incoming: list.incoming.filter((r) => r.user.id !== userId),
      outgoing: list.outgoing.filter((r) => r.user.id !== userId),
    };
    app.dialogs.friendMenu = null;
    this.friend_remove_confirm = false;
    void this.friendJob(done, () => invoke('api_remove_friend', { user: userId }));
  }

  joinWithCode() {
    const invite = readInvite(this.join_code);
    const code = invite.code;
    if (!code) return;
    if (invite.host && app.info.server && invite.host !== serverHost(app.info.server)) {
      toast('error', 'Esse convite é de outra comunidade. Troque de comunidade em Configurações → Conta.');
      return;
    }
    if (!/^[A-Za-z0-9_-]+$/.test(code)) {
      toast('error', 'Esse convite não é válido.');
      return;
    }
    void this.acceptInvite(code);
  }

  /** `SealScreenApp::accept_invite`: a code typed or a pending group invite. */
  async acceptInvite(value: string) {
    try {
      const accepted = await invoke<{ group_id: string }>('api_accept_invite', { code: value });
      app.account.pendingInvites = [];
      this.join_code = '';
      app.dialogs.createGroupOpen = false;
      void app.account.load();
      app.rooms.selectGroup(accepted.group_id);
    } catch (e) {
      app.account.error = String(e);
    }
  }

  /** `SealScreenApp::create_group` */
  async createGroup() {
    if (!this.group_name.trim() || app.account.loading) return;
    app.account.loading = true;
    try {
      const group = await invoke<GroupSummary>('api_create_group', { name: this.group_name });
      app.account.groups = [...app.account.groups, group];
      this.group_name = '';
      app.dialogs.createGroupOpen = false;
      app.rooms.selectGroup(group.id);
    } catch (e) {
      app.account.error = String(e);
    } finally {
      app.account.loading = false;
      animating();
    }
  }

  /** Opens (or switches to) the room where `userId` streams and starts watching. */
  watchFriend(userId: string, room: string) {
    if (app.rooms.selected?.id !== room) app.rooms.selectGroup(room);
    hooks.watchStream(userId);
  }

  openFriendMenu(userId: string, x: number, y: number) {
    const [width, height, edge] = [220, 240, 8];
    this.friend_menu_x = Math.min(Math.max(x, edge), Math.max(app.layout.viewportW - width - edge, edge));
    this.friend_menu_y = Math.min(Math.max(y, edge), Math.max(app.layout.viewportH - height - edge, edge));
    app.dialogs.friendMenu = userId;
    app.dialogs.friendMenuAnim = 0;
    this.friend_remove_confirm = false;
    profile.card = null;
  }

  /** Lets the stage of a private conversation cover its chat, or gives the chat back. The
   *  choice sticks for the next streams, until it is switched back (`toggle_dm_chat`). */
  toggleDmChat() {
    app.chat.dmHidden = !app.chat.dmHidden;
    app.chat.picker = null;
    app.chat.stick = true;
    app.chat.syncRoom();
  }
}

export const friends = new FriendsState();

// ------------------------------------------------------------------ presence of lists

/** Who is live in our groups (the first group, in the rail's order, for someone live in
 *  several) and who is online in them, gathered once for a list of friends. */
export interface Whereabouts {
  live: Map<string, string>;
  online: Set<string>;
}

export function whereabouts(): Whereabouts {
  const found: Whereabouts = { live: new Map(), online: new Set() };
  for (const group of app.account.groups) {
    for (const stream of app.rooms.streams[group.id] ?? []) {
      if (!found.live.has(stream.user_id)) found.live.set(stream.user_id, group.id);
    }
    for (const id of app.rooms.online[group.id] ?? []) found.online.add(id);
  }
  return found;
}

/** `presence` of `friend`, looked up in the groups' `whereabouts` (for lists, which would
 *  otherwise search every group for each friend). Streaming in your private conversation
 *  comes first. */
export function presenceIn(friend: Friend, groups: Whereabouts): Presence {
  const id = friend.user.id;
  const dm = friend.dm_id;
  if (dm && app.rooms.streams[dm]?.some((s) => s.user_id === id)) return { kind: 'live', room: dm, private: true };
  const live = groups.live.get(id);
  if (live) return { kind: 'live', room: live, private: false };
  const inDm = !!dm && !!app.rooms.online[dm]?.includes(id);
  if (inDm || groups.online.has(id)) return { kind: 'online' };
  return { kind: 'offline' };
}

export const presenceRank = (p: Presence) => (p.kind === 'live' ? 0 : p.kind === 'online' ? 1 : 2);

/** Anyone we know from the friends list or a pending request (`known_user`). */
export function knownUser(userId: string): User | undefined {
  return (
    app.friends.friend(userId)?.user ??
    [...app.friends.list.incoming, ...app.friends.list.outgoing].find((r) => r.user.id === userId)?.user
  );
}

/** What `apply_friends` announces: new requests and accepted ones, as toasts. Call it
 *  with the old and the new list before replacing `app.friends.list`, once `friends_loaded`. */
export function announceFriends(old: FriendList, list: FriendList) {
  for (const request of list.incoming) {
    if (!old.incoming.some((r) => r.user.id === request.user.id)) {
      friendAlert('info', 'Pedido de amizade', `${request.user.display_name} (@${request.user.username}) quer ser seu amigo.`, request.user);
    }
  }
  for (const friend of list.friends) {
    if (old.outgoing.some((r) => r.user.id === friend.user.id)) {
      friendAlert('success', 'Pedido aceito', `${friend.user.display_name} aceitou seu pedido de amizade.`, friend.user);
    }
  }
}

function friendAlert(kind: 'info' | 'success', title: string, text: string, user: User) {
  if (app.window.active) toast(kind, text);
  if (app.account.dndOn()) return;
  playSound('RecebeuMensagem.mp3', app.settings);
  if (app.window.active) return;
  if (app.settings.taskbar_flash) void invoke('notify_flash').catch(() => {});
  if (app.settings.desktop_alerts) {
    const avatar = user.avatar_version > 0 ? [user.id, user.avatar_version] : null;
    void invoke('notify_show', { room: friendsAlert, title, body: text, avatar }).catch(() => {});
  }
}

const MONTHS = ['jan.', 'fev.', 'mar.', 'abr.', 'mai.', 'jun.', 'jul.', 'ago.', 'set.', 'out.', 'nov.', 'dez.'];

/** "28 de set. de 2026" for a Unix time in milliseconds (UTC). */
export function formatDate(ms: number): string {
  // Days to civil date (Howard Hinnant's algorithm).
  const z = Math.floor(ms / 86_400_000) + 719_468;
  const era = Math.floor(z / 146_097);
  const doe = z - era * 146_097;
  const yoe = Math.floor((doe - Math.floor(doe / 1460) + Math.floor(doe / 36_524) - Math.floor(doe / 146_096)) / 365);
  const doy = doe - (365 * yoe + Math.floor(yoe / 4) - Math.floor(yoe / 100));
  const mp = Math.floor((5 * doy + 2) / 153);
  const day = doy - Math.floor((153 * mp + 2) / 5) + 1;
  const month = mp < 10 ? mp + 3 : mp - 9;
  const year = yoe + era * 400 + (month <= 2 ? 1 : 0);
  return `${day} de ${MONTHS[month - 1]} de ${year}`;
}
