import { animating } from '../anim.svelte';
import { invoke } from '../api';
import type { Channel, Group, RoomEvent, StreamInfo } from '../types';
import type { App } from './app.svelte';
import { friendsFreshFor, homeRoom } from './constants';
import { channelsOf, inGroup, isDm, streamChannelOf } from './groups';
import { hooks } from './hooks';
import { playSound } from './sounds';

export class RoomStore {
  selected = $state<Group | null>(null);
  groupCache: Record<string, Group> = {};
  home = $state(false);
  watched = new Set<string>();
  streams = $state<Record<string, StreamInfo[]>>({});
  online = $state<Record<string, string[]>>({});
  viewers = $state<Record<string, Record<string, string[]>>>({});
  selectedStreams = $state<StreamInfo[]>([]);
  watching = $state<Set<string>>(new Set());
  watchRooms = $state<Record<string, string>>({});
  sharing = $state(false);
  sharingGroup = $state<string | null>(null);
  sharingChannel = $state<string | null>(null);
  framesLive = $state(false);
  offline = $state<string[]>([]);
  stageView = $state(false);
  textChannel = $state<Record<string, string>>({});
  streamChannel = $state<Record<string, string>>({});
  private groupsRefreshing = new Set<string>();

  constructor(private app: App) {}

  railPlace(home: boolean, room: string | null): number {
    if (home) return 0;
    const i = room ? this.app.account.groups.findIndex((g) => g.id === room) : -1;
    return i < 0 ? 0 : i + 1;
  }

  openInitialRoom() {
    const last = this.app.settings.last_room;
    if (last === homeRoom) return this.app.layout.mobile ? this.goHomeMobile() : this.goHome();
    const known = (id: string) => this.app.account.groups.some((g) => g.id === id) || this.app.friends.dmRooms.has(id);
    const id = last && known(last) ? last : this.app.account.groups[0]?.id;
    if (id) this.selectGroup(id);
    else this.goHome();
  }

  goHome() {
    const { dialogs, motion, settings } = this.app;
    this.home = true;
    dialogs.friendMenu = null;
    dialogs.createGroupOpen = false;
    if (settings.last_room !== homeRoom) {
      settings.last_room = homeRoom;
      this.app.saveSettings();
    }
    if (this.selected) {
      this.selected = null;
      motion.groupDir = -1;
      motion.railPop = { key: 'home', at: performance.now() };
      dialogs.inviteMenuOpen = false;
      dialogs.memberMenu = null;
      dialogs.groupSettingsOpen = false;
      this.selectedStreams = [];
    }
    this.app.chat.roomChanged();
  }

  /** The phone's Home (the rail's button): the conversation last opened there, like
   * Discord's app, under the panel listing the others; the friends page if there is none. */
  goHomeMobile() {
    let last: string | null = null;
    try {
      last = localStorage.getItem('telinha.last_dm');
    } catch {
      /* none remembered */
    }
    if (last && this.app.friends.dmRooms.has(last)) this.selectGroup(last, false);
    else this.goHome();
  }

  /** The friends page, from the panel's links; on a phone the panel slides away to it. */
  showFriends() {
    this.goHome();
    if (this.app.layout.mobile) this.app.layout.mobilePanel = 'none';
  }

  selectGroup(id: string, close = true) {
    const { account, dialogs, friends, layout, motion, settings } = this.app;
    const same = this.selected?.id === id;
    const from = this.railPlace(this.home, this.selected?.id ?? null);
    this.home = friends.dmRooms.has(id);
    if (this.home && layout.mobile) {
      try {
        localStorage.setItem('telinha.last_dm', id);
      } catch {
        /* not remembered */
      }
    }
    // A conversation opens straight away; a group waits for its channel to be picked.
    if (layout.mobile && this.home && close) layout.mobilePanel = 'none';
    dialogs.friendMenu = null;
    if (settings.last_room !== id) {
      settings.last_room = id;
      this.app.saveSettings();
    }
    const cached = this.groupCache[id];
    if (cached) this.selected = cached;
    else {
      const dm = friends.dmPlaceholder(id);
      if (dm) this.selected = dm;
      else {
        const summary = account.groups.find((g) => g.id === id);
        if (summary) {
          const u = account.user;
          this.selected = {
            id: summary.id, name: summary.name, owner_id: '', icon_version: summary.icon_version, kind: 'group',
            members: u ? [{ ...u, role: summary.role, roles: [] }] : [], channels: [], roles: [],
          };
        }
      }
    }
    if (!same) {
      motion.groupDir = this.railPlace(this.home, id) < from ? -1 : 1;
      motion.railPop = { key: this.home ? 'home' : id, at: performance.now() };
      dialogs.inviteMenuOpen = false;
      dialogs.memberMenu = null;
      const live = (this.streams[id] ?? []).map((s) => s.channel_id ?? null);
      this.stageView = !this.home && live.length > 0;
      const remembered = this.streamChannel[id];
      if (!live.some((c) => c === remembered) && live[0]) this.streamChannel[id] = live[0];
      this.refreshStreams();
      void this.watchRoom(id);
    }
    this.app.chat.roomChanged();
    void invoke<Group>('api_group', { id }).then(
      (group) => this.groupLoaded(group),
      (e) => (account.error = String(e)),
    );
  }

  groupLoaded(group: Group) {
    this.groupCache[group.id] = group;
    if (this.selected?.id === group.id) {
      this.selected = group;
      this.refreshStreams();
      this.app.chat.syncRoom();
    }
    animating();
  }

  async watchRoom(id: string) {
    if (this.watched.has(id)) return;
    this.watched.add(id);
    try {
      await invoke('room_watch', { room: id });
    } catch (e) {
      this.watched.delete(id);
      this.app.account.error = String(e);
    }
  }

  /** Drops a group we no longer belong to (kicked or deleted) and its live connection
   * (`forget_group`). */
  forgetGroup(id: string) {
    const { account, chat, friends } = this.app;
    // Our own share in it ends; the streams we watch there end with its list of streams.
    if (this.sharingGroup === id) void invoke('share_stop').catch(() => {});
    hooks.stageRoomGone?.(id);
    const wasDm = friends.dmRooms.has(id);
    hooks.groupForgotten?.(id);
    this.watched.delete(id);
    void invoke('room_unwatch', { room: id });
    delete this.streams[id];
    delete this.online[id];
    delete this.viewers[id];
    delete this.groupCache[id];
    this.offline = this.offline.filter((room) => room !== id);
    account.groups = account.groups.filter((g) => g.id !== id);
    if (wasDm) {
      const next = new Set(friends.dmRooms);
      next.delete(id);
      friends.dmRooms = next;
    }
    // What the group's chats held: messages, unread counts (the taskbar badge and the
    // title follow them), the channels last open.
    const mine = (key: string) => inGroup(key, id);
    for (const key of Object.keys(chat.rooms)) if (mine(key)) delete chat.rooms[key];
    for (const key of Object.keys(chat.unread)) if (mine(key)) delete chat.unread[key];
    for (const key of Object.keys(chat.mentions)) if (mine(key)) delete chat.mentions[key];
    delete this.textChannel[id];
    delete this.streamChannel[id];
    if (this.selected?.id === id) {
      this.selected = null;
      this.app.dialogs.groupSettingsOpen = false;
      this.selectedStreams = [];
      if (wasDm) {
        if (this.app.layout.mobile) this.goHomeMobile();
        else this.goHome();
      } else {
        this.openInitialRoom();
      }
    }
    for (const key of Object.keys(chat.drafts)) if (mine(key)) delete chat.drafts[key];
  }

  putStream(room: string, stream: StreamInfo) {
    const list = this.streams[room] ?? [];
    const at = list.findIndex((s) => s.user_id === stream.user_id);
    this.streams[room] = at < 0 ? [...list, stream] : list.map((s, i) => (i === at ? stream : s));
    if (this.selected?.id === room) this.refreshStreams();
  }

  dropStream(room: string, user: string) {
    this.streams[room] = (this.streams[room] ?? []).filter((s) => s.user_id !== user);
    if (this.selected?.id === room) this.refreshStreams();
  }

  refreshStreams() {
    const group = this.selected;
    if (!group) {
      this.selectedStreams = [];
      return;
    }
    const all = this.streams[group.id] ?? [];
    const stage = this.stageChannelId();
    this.selectedStreams =
      stage && !isDm(group) ? all.filter((s) => {
        const c = streamChannelOf(group, s);
        return c == null || c === stage;
      }) : [...all];
  }

  currentTextChannel(): Channel | null {
    const group = this.selected;
    if (!group || isDm(group)) return null;
    const list = channelsOf(group, false);
    const remembered = this.textChannel[group.id];
    return list.find((c) => c.id === remembered) ?? list[0] ?? null;
  }

  stageChannelId(): string | null {
    const group = this.selected;
    if (!group || isDm(group)) return null;
    const remembered = this.streamChannel[group.id];
    const list = channelsOf(group, true);
    if (list.length === 0) return remembered ?? null;
    return (remembered && list.some((c) => c.id === remembered) ? remembered : null) ?? list[0]?.id ?? null;
  }

  currentStreamChannel(): Channel | null {
    const id = this.stageChannelId();
    return id ? this.selected?.channels.find((c) => c.id === id) ?? null : null;
  }

  canTalk(channel: Channel): boolean {
    if (!channel.restricted) return true;
    const me = this.selected?.members.find((m) => m.id === this.app.account.me());
    return !!me && (me.role !== 'member' || me.roles.some((r) => channel.roles.includes(r)));
  }

  chatWritable(): boolean {
    const c = this.currentTextChannel();
    return !c || this.canTalk(c);
  }

  openChatKey(): string | null {
    const group = this.selected;
    if (!group) return null;
    if (isDm(group)) return group.id;
    const c = this.currentTextChannel();
    return c ? `${group.id}/${c.id}` : null;
  }

  openChannel(channelId: string) {
    const group = this.selected;
    const channel = group?.channels.find((c) => c.id === channelId);
    if (!group || !channel) return;
    if (channel.kind === 'stream') {
      this.streamChannel[group.id] = channel.id;
      this.refreshStreams();
      this.showStage(true);
      if (this.app.layout.mobile) this.app.layout.mobilePanel = 'none';
    } else {
      this.textChannel[group.id] = channel.id;
      this.stageView = false;
      if (this.app.layout.mobile) this.app.layout.mobilePanel = 'none';
      this.app.chat.stick = true;
      this.app.chat.roomChanged();
    }
  }

  showStage(stage: boolean) {
    if (this.stageView !== stage) {
      this.stageView = stage;
      this.app.chat.picker = null;
      this.app.chat.stick = true;
      this.app.chat.roomChanged();
    }
  }

  locationTitle(): string | null {
    const friend = this.app.friends.dmPartner();
    if (friend) return friend.user.display_name;
    if (this.home) return 'Amigos';
    return this.selected?.name ?? null;
  }

  roomEvent(id: string, event: RoomEvent) {
    if (!this.watched.has(id)) return;
    if (this.app.chat.roomEvent(id, event)) return;
    const { account, friends, settings } = this.app;
    const me = account.me();
    switch (event.type) {
      case 'room.snapshot': {
        const known = this.streams[id] ?? [];
        this.streams[id] = event.streams;
        this.online[id] = [...new Set(event.online)];
        this.viewers[id] = event.watching ?? Object.fromEntries(Object.entries(event.viewers).map(([viewer, target]) => [viewer, [target]]));
        if (event.online.some((user) => !this.knowsMember(id, user))) this.refreshGroup(id);
        this.roomBack(id);
        hooks.stageRoomEvent?.(id, event);
        for (const stream of event.streams) {
          const before = known.find((s) => s.user_id === stream.user_id);
          if (before) hooks.streamChanged?.(id, before, stream);
        }
        break;
      }
      case 'member.online':
        if (event.user_id) {
          const set = new Set(this.online[id] ?? []);
          set.add(event.user_id);
          this.online[id] = [...set];
          if (!this.knowsMember(id, event.user_id)) this.refreshGroup(id);
        }
        break;
      case 'member.joined':
        if (event.user_id && event.user_id !== me) this.refreshGroup(id);
        break;
      case 'friends.updated':
        void friends.load();
        return;
      case 'member.offline':
        if (event.user_id) this.online[id] = (this.online[id] ?? []).filter((u) => u !== event.user_id);
        hooks.stageRoomEvent?.(id, event);
        break;
      case 'stream.started':
      case 'stream.updated':
        if (event.stream) {
          const stream = event.stream;
          const before = (this.streams[id] ?? []).find((s) => s.user_id === stream.user_id);
          if (!before && event.type === 'stream.updated') break;
          const set = new Set(this.online[id] ?? []);
          set.add(stream.user_id);
          this.online[id] = [...set];
          this.putStream(id, stream);
          if (before) hooks.streamChanged?.(id, before, stream);
          else if (me !== stream.user_id) {
            playSound('ScreenShareStarted.mp3', settings);
            hooks.streamAlert?.(id, stream);
          }
        }
        break;
      case 'stream.stopped':
        if (event.user_id) {
          const uid = event.user_id;
          this.streams[id] = (this.streams[id] ?? []).filter((s) => s.user_id !== uid);
          const viewers: Record<string, string[]> = {};
          for (const [viewer, targets] of Object.entries(this.viewers[id] ?? {})) {
            const rest = targets.filter((target) => target !== uid);
            if (rest.length) viewers[viewer] = rest;
          }
          this.viewers[id] = viewers;
        }
        hooks.stageRoomEvent?.(id, event);
        break;
      case 'stage.ping':
      case 'stage.laser':
      case 'stage.draw':
      case 'stage.draw.clear':
      case 'stage.draw.lock':
      case 'stage.react':
      case 'stage.gif':
        hooks.stageRoomEvent?.(id, event);
        return;
      case 'stream.ready':
        // The viewer plays its own sound when its first frame decodes.
        if (event.target === me && event.user_id !== me) playSound('SomeoneStartedWatchingYourStream.mp3', settings);
        break;
      case 'stream.watched':
        if (event.user_id && event.target) {
          const set = new Set(this.online[id] ?? []);
          set.add(event.user_id);
          this.online[id] = [...set];
          const target = event.target;
          const targets = [...(this.viewers[id]?.[event.user_id] ?? []).filter((t) => t !== target), target];
          this.viewers[id] = { ...(this.viewers[id] ?? {}), [event.user_id]: targets };
        }
        break;
      case 'stream.unwatched': {
        const viewer = event.user_id;
        const before = viewer ? (this.viewers[id]?.[viewer] ?? []) : [];
        const ended = event.target ? [event.target] : before;
        if (viewer === me || (me && ended.includes(me))) playSound('SomeoneStoppedWatchingYourStream.mp3', settings);
        if (viewer) {
          const viewers = { ...(this.viewers[id] ?? {}) };
          const rest = before.filter((target) => !ended.includes(target));
          if (rest.length) viewers[viewer] = rest;
          else delete viewers[viewer];
          this.viewers[id] = viewers;
        }
        break;
      }
      case 'live.reconnecting':
        this.online[id] = [];
        if (!this.offline.includes(id)) this.offline = [...this.offline, id];
        break;
      case 'profile.updated':
        if (event.user_id && event.display_name) account.applyProfileUpdate(event);
        break;
      case 'group.updated':
        if (event.name) {
          const name = event.name;
          account.groups = account.groups.map((g) => (g.id === id ? { ...g, name, icon_version: event.icon_version || g.icon_version } : g));
          if (this.selected?.id === id) this.selected = { ...this.selected, name, icon_version: event.icon_version || this.selected.icon_version };
        }
        break;
      case 'group.deleted': {
        // A private conversation's room goes when the friendship ends.
        const friend = friends.friendByDm(id);
        if (friend) {
          const name = friend.user.display_name;
          this.forgetGroup(id);
          hooks.toast?.('info', `Você e ${name} não são mais amigos.`);
          void friends.load();
          break;
        }
        const name = account.groupName(id);
        this.forgetGroup(id);
        hooks.toast?.('info', `O grupo "${name}" foi excluído pelo dono.`);
        break;
      }
      case 'member.removed':
        if (event.user_id) {
          if (event.user_id === me) {
            const name = account.groupName(id);
            this.forgetGroup(id);
            hooks.toast?.('info', `Você foi removido do grupo "${name}".`);
          } else this.editGroup(id, (g) => (g.members = g.members.filter((m) => m.id !== event.user_id)));
        }
        break;
      case 'member.updated':
        if (event.user_id && event.role) {
          const role = event.role;
          this.editGroup(id, (g) => (g.members = g.members.map((m) => (m.id === event.user_id ? { ...m, role } : m))));
        }
        break;
      case 'channels.updated':
        if (event.channels) {
          const channels = event.channels;
          this.editGroup(id, (g) => (g.channels = channels));
        }
        break;
      case 'roles.updated':
        this.editGroup(id, (g) => {
          if (event.roles) g.roles = event.roles;
          if (event.channels) g.channels = event.channels;
          if (event.member_roles) {
            const roles = event.member_roles;
            g.members = g.members.map((m) => ({ ...m, roles: roles[m.id] ?? [] }));
          }
        });
        break;
    }
    this.refreshStreams();
  }

  private roomBack(id: string) {
    if (!this.offline.includes(id)) return;
    this.offline = this.offline.filter((room) => room !== id);
    hooks.roomReconnected?.(id);
    this.refreshGroup(id);
    if (this.app.account.user && performance.now() - this.app.friends.polled >= friendsFreshFor) void this.app.friends.load();
  }

  private knowsMember(id: string, userId: string): boolean {
    const group = this.selected?.id === id ? this.selected : this.groupCache[id];
    return !group || group.members.some((m) => m.id === userId);
  }

  private refreshGroup(id: string) {
    if (this.app.friends.dmRooms.has(id) || this.groupsRefreshing.has(id)) return;
    if (this.selected?.id !== id && !this.groupCache[id]) return;
    this.groupsRefreshing.add(id);
    void invoke<Group>('api_group', { id })
      .then((group) => this.groupLoaded(group), (e) => console.error('[Grupo]', e))
      .finally(() => this.groupsRefreshing.delete(id));
  }

  editGroup(id: string, edit: (g: Group) => void) {
    const cached = this.groupCache[id];
    if (cached) {
      const copy = { ...cached };
      edit(copy);
      this.groupCache[id] = copy;
    }
    if (this.selected?.id === id) {
      const copy = { ...this.selected };
      edit(copy);
      this.selected = copy;
    }
  }
}
