import { invoke } from '../api';
import type { Palette } from '../theme';
import type { Friend, FriendList, Group, Member, User } from '../types';
import type { App } from './app.svelte';
import { friendsAlert } from './constants';
import { isDm } from './groups';
import { hooks } from './hooks';
import type { FriendsTab, Presence } from './types';

export class FriendStore {
  list = $state<FriendList>({ friends: [], incoming: [], outgoing: [] });
  loaded = false;
  loading = false;
  polled = 0;
  private epoch = 0;
  private stale = false;
  dmRooms = $state<Set<string>>(new Set());
  tab = $state<FriendsTab>('Online');

  constructor(private app: App) {}

  friend(userId: string): Friend | undefined {
    return this.list.friends.find((f) => f.user.id === userId);
  }

  friendByDm(dm: string): Friend | undefined {
    return this.list.friends.find((f) => f.dm_id === dm);
  }

  dmPartner(): Friend | undefined {
    const g = this.app.rooms.selected;
    return g && isDm(g) ? this.friendByDm(g.id) : undefined;
  }

  presence(friend: Friend): Presence {
    const rooms = this.app.rooms;
    const id = friend.user.id;
    const dm = friend.dm_id;
    if (dm && rooms.streams[dm]?.some((s) => s.user_id === id)) return { kind: 'live', room: dm, private: true };
    const live = this.app.account.groups.find((g) => rooms.streams[g.id]?.some((s) => s.user_id === id));
    if (live) return { kind: 'live', room: live.id, private: false };
    const inDm = !!dm && !!rooms.online[dm]?.includes(id);
    if (inDm || this.app.account.groups.some((g) => rooms.online[g.id]?.includes(id))) return { kind: 'online' };
    return { kind: 'offline' };
  }

  presenceLabel(presence: Presence, p: Palette): [string, number] {
    switch (presence.kind) {
      case 'live':
        return presence.private ? ['Transmitindo para você', p.danger] : [`Ao vivo em ${this.app.account.groupName(presence.room)}`, p.danger];
      case 'online':
        return ['Online', p.green];
      default:
        return ['Offline', p.muted];
    }
  }

  async load() {
    if (this.loading) {
      this.stale = true;
      return;
    }
    this.loading = true;
    this.polled = performance.now();
    try {
      let list: FriendList;
      let epoch: number;
      do {
        this.stale = false;
        epoch = this.epoch;
        list = await invoke<FriendList>('api_friends');
      } while (this.stale || epoch !== this.epoch);
      this.apply(list);
    } catch (e) {
      console.error('[Amigos]', e);
    } finally {
      this.loading = false;
      this.polled = performance.now();
    }
  }

  touched() {
    this.epoch += 1;
  }

  noteRequest(user: User) {
    this.touched();
    const list = this.list;
    if (list.friends.some((f) => f.user.id === user.id) || list.outgoing.some((r) => r.user.id === user.id)) return;
    this.list = { ...list, outgoing: [...list.outgoing, { user }] };
  }

  showRequests() {
    this.app.rooms.goHome();
    this.tab = 'Pending';
    if (this.app.layout.mobile) this.app.layout.mobilePanel = 'none';
    void invoke('notify_clear', { room: friendsAlert }).catch(() => {});
  }

  apply(list: FriendList) {
    if (this.loaded && JSON.stringify(list) === JSON.stringify($state.snapshot(this.list))) return;
    const rooms = new Set(list.friends.map((f) => f.dm_id).filter((r): r is string => !!r));
    for (const room of this.dmRooms) if (!rooms.has(room)) this.app.rooms.forgetGroup(room);
    if (this.loaded) hooks.announceFriends?.(this.list, list);
    this.list = list;
    this.loaded = true;
    const next = new Set(this.dmRooms);
    for (const room of rooms) {
      if (!next.has(room)) {
        next.add(room);
        void this.app.rooms.watchRoom(room);
      }
    }
    if (next.size !== this.dmRooms.size || [...next].some((room) => !this.dmRooms.has(room))) this.dmRooms = next;
  }

  dmPlaceholder(room: string): Group | null {
    const friend = this.friendByDm(room);
    const me = this.app.account.user;
    if (!friend || !me) return null;
    const member = (u: User): Member => ({ ...u, role: 'member', roles: [] });
    return {
      id: room, name: friend.user.display_name, owner_id: '', icon_version: 0, kind: 'dm',
      members: [member(me), member(friend.user)], channels: [], roles: [],
    };
  }

  orderedDms(): { friend: Friend; presence: Presence }[] {
    const ranked = this.list.friends.filter((f) => f.dm_id).map((friend) => ({ friend, presence: this.presence(friend), at: this.app.chat.lastMessage(friend.dm_id!)?.created_at ?? 0 }));
    const live = (pr: Presence) => (pr.kind === 'live' && pr.private ? 0 : 1);
    const pinned = (f: Friend) => (this.app.settings.pinned_dms.includes(f.dm_id!) ? 0 : 1);
    const online = (pr: Presence) => (pr.kind === 'offline' ? 1 : 0);
    ranked.sort((a, b) => pinned(a.friend) - pinned(b.friend) || live(a.presence) - live(b.presence) || b.at - a.at || online(a.presence) - online(b.presence) || a.friend.user.display_name.localeCompare(b.friend.user.display_name));
    return ranked;
  }
}
