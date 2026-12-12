import { animating } from '../anim.svelte';
import { invoke } from '../api';
import { readableName } from '../theme';
import type { FriendList, Group, GroupSummary, PendingInvite, RoomEvent, Usage, User } from '../types';
import type { App } from './app.svelte';
import { isDm } from './groups';
import { hooks } from './hooks';
import type { Features } from './types';

export class AccountStore {
  user = $state<User | null>(null);
  groups = $state<GroupSummary[]>([]);
  pendingInvites = $state<PendingInvite[]>([]);
  usage = $state<Usage | null>(null);
  minute = $state(0);
  loading = $state(false);
  error = $state<string | null>(null);
  private usageLoading: Promise<void> | null = null;

  constructor(private app: App) {}

  async load() {
    this.loading = true;
    try {
      const [account] = await Promise.all([
        invoke<{ user: User; groups: { groups: GroupSummary[]; invites: PendingInvite[] }; usage?: Usage | null; friends: FriendList | null; features: Features | null }>('account_load'),
        this.app.boot.fontsReady,
      ]);
      if (account.features) this.app.info.features = account.features;
      this.user = account.user;
      this.groups = this.sortedGroups(account.groups.groups);
      this.pendingInvites = account.groups.invites;
      if (account.usage) this.usage = account.usage;
      else setTimeout(() => void this.loadUsage(), 1200);
      for (const g of this.groups) void this.app.rooms.watchRoom(g.id);
      if (account.friends) this.app.friends.apply(account.friends);
      hooks.accountLoaded?.();
      this.app.rooms.openInitialRoom();
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loading = false;
      this.app.boot.done = true;
      animating();
    }
  }

  loadUsage(): Promise<void> {
    if (!this.user) return Promise.resolve();
    this.usageLoading ??= invoke<Usage>('api_usage')
      .then((usage) => void (this.usage = usage))
      .catch((e) => console.error('usage', e))
      .finally(() => (this.usageLoading = null));
    return this.usageLoading;
  }

  me(): string | null {
    return this.user?.id ?? null;
  }

  myRole(): string | null {
    const me = this.me();
    const group = this.app.rooms.selected;
    if (!group || !me) return null;
    return group.members.find((m) => m.id === me)?.role ?? this.groups.find((g) => g.id === group.id)?.role ?? null;
  }

  isManager(): boolean {
    const selected = this.app.rooms.selected;
    return !!selected && !isDm(selected) && (this.myRole() ?? 'member') !== 'member';
  }

  isMuted(room: string): boolean {
    void this.minute;
    const now = Date.now();
    const on = (key: string) => {
      const until = this.app.settings.muted_rooms[key];
      return until === 0 || (until != null && until > now);
    };
    const cut = room.indexOf('/');
    return on(room) || (cut >= 0 && on(room.slice(0, cut)));
  }

  muteRoom(room: string, minutes: number | null) {
    this.app.settings.muted_rooms = { ...this.app.settings.muted_rooms, [room]: minutes == null ? 0 : Date.now() + minutes * 60_000 };
    this.app.saveSettings();
  }

  unmuteRoom(room: string) {
    const rest = { ...this.app.settings.muted_rooms };
    delete rest[room];
    const cut = room.indexOf('/');
    if (cut >= 0) delete rest[room.slice(0, cut)];
    this.app.settings.muted_rooms = rest;
    this.app.saveSettings();
  }

  dndOn(): boolean {
    void this.minute;
    const until = this.app.settings.dnd_until;
    return until === 0 || (until != null && until > Date.now());
  }

  setDnd(minutes: number | null | false) {
    this.app.settings.dnd_until = minutes === false ? null : minutes == null ? 0 : Date.now() + minutes * 60_000;
    this.app.saveSettings();
  }

  private sortedGroups(groups: GroupSummary[]): GroupSummary[] {
    const order = this.app.settings.group_order;
    const place = (id: string) => {
      const at = order.indexOf(id);
      return at < 0 ? order.length : at;
    };
    return [...groups].sort((a, b) => place(a.id) - place(b.id));
  }

  moveGroup(id: string, to: number) {
    const from = this.groups.findIndex((g) => g.id === id);
    if (from < 0 || from === to) return;
    const next = [...this.groups];
    const [moved] = next.splice(from, 1);
    next.splice(to, 0, moved);
    this.groups = next;
  }

  saveGroupOrder() {
    this.app.settings.group_order = this.groups.map((g) => g.id);
    this.app.saveSettings();
  }

  togglePinDm(room: string) {
    const pinned = this.app.settings.pinned_dms;
    this.app.settings.pinned_dms = pinned.includes(room) ? pinned.filter((r) => r !== room) : [...pinned, room];
    this.app.saveSettings();
  }

  groupName(id: string): string {
    return this.groups.find((g) => g.id === id)?.name ?? 'grupo';
  }

  nameColorFor(userId: string, background: number, fallback: number): number {
    let color: number | null | undefined;
    if (this.me() === userId) color = this.user?.name_color;
    else {
      const member = this.app.rooms.selected?.members.find((m) => m.id === userId);
      color = member ? member.name_color : this.app.friends.friend(userId)?.user.name_color;
    }
    return color != null ? readableName(color, background) : fallback;
  }

  displayName(userId: string): string {
    if (this.me() === userId) return 'Você';
    return (
      this.app.rooms.selected?.members.find((m) => m.id === userId)?.display_name ??
      this.app.friends.friend(userId)?.user.display_name ??
      'Alguém'
    );
  }

  applyProfileUpdate(e: RoomEvent) {
    const patch = {
      display_name: e.display_name!, avatar_version: e.avatar_version, name_color: e.name_color, bio: e.bio ?? '',
      decoration: e.decoration, nameplate: e.nameplate, profile_theme: e.profile_theme, name_font: e.name_font,
      avatar_animated: e.avatar_animated, banner_version: e.banner_version, banner_color: e.banner_color,
      banner_animated: e.banner_animated,
    };
    const id = e.user_id!;
    if (this.user?.id === id) this.user = { ...this.user, ...patch };
    const fix = (g: Group) => (g.members = g.members.map((m) => (m.id === id ? { ...m, ...patch } : m)));
    for (const gid of Object.keys(this.app.rooms.groupCache)) this.app.rooms.editGroup(gid, fix);
    const friends = this.app.friends;
    friends.list = {
      ...friends.list,
      friends: friends.list.friends.map((f) => (f.user.id === id ? { ...f, user: { ...f.user, ...patch } } : f)),
    };
  }
}
