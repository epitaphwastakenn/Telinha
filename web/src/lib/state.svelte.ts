// The app's state and logic: a port of `SealScreenApp` (crates/app/src/main.rs and the
// `impl SealScreenApp` blocks across crates/app/src/ui). Views read it; methods change
// it the way the GPUI app's methods do.

import { Channel as IpcChannel } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { invoke } from './api';
import { declareGpuiFonts } from './gpuiFonts';
import { appFont } from './fonts';
import { draft } from './draft.svelte';
import { encodeMentions, type Person } from './chatText';
import { runSlash } from './slash';
import { takePickRequest } from './server';
import { emojisLoaded, ensureEmojis, replaceShortcodes } from './emoji';
import { animating, approach, onFrame, seconds, setCalm, setMotion, setWindowActive, spring } from './anim.svelte';
import {
  applyMetrics,
  MEMBERS_MAX,
  MEMBERS_MIN,
  motionSpeed,
  RAIL_W,
  readableName,
  readSettings,
  SERVER_RAIL_W,
  settingsPalette,
  SIDEBAR_MAX,
  SIDEBAR_MIN,
  type Palette,
  type Settings,
} from './theme';
import type {
  Channel,
  ChatMessage,
  Friend,
  FriendList,
  Group,
  GroupSummary,
  Member,
  MessagePage,
  PendingInvite,
  RoomEvent,
  StreamInfo,
  Usage,
  User,
} from './types';

export const HOME_ROOM = '@home';

/** What other areas plug into the app's logic (set once from App.svelte), so this module
 *  imports none of them. */
export const hooks: {
  messageAlert?: (room: string, message: ChatMessage) => void;
  markRead?: (room: string) => void;
  windowActivated?: (active: boolean) => void;
  /** A group was dropped (deleted, left or kicked): closes what was open on it. */
  groupForgotten?: (id: string) => void;
  announceFriends?: (old: FriendList, list: FriendList) => void;
  onLoggedOut?: () => void;
  toast?: (kind: 'info' | 'success' | 'error', text: string) => void;
  dmLive?: () => boolean;
  /** Pictures attached in the composer, sent with the text (chatExtras' `sendPictures`):
   * true when there were. */
  sendPictures?: (room: string, text: string) => boolean;
  /** Starts editing a message of the open chat (chatExtras' `startEdit`). */
  startEdit?: (id: string) => void;
  /** Forwards live stage annotations (pings, lasers, stream/member stops) to stage.svelte.ts. */
  stageRoomEvent?: (room: string, event: RoomEvent) => void;
  accountLoaded?: () => void;
  chatSeen?: (room: string, at: number) => void;
  roomReconnected?: (id: string) => void;
  roomVisited?: (room: string) => void;
  openGifSearch?: (query: string) => void;
  streamAlert?: (room: string, stream: StreamInfo) => void;
} = {};
/** Messages a chat keeps; the server deletes the oldest past this. */
export const MESSAGE_LIMIT = 1000;
const TYPING_SHOWN = 8000;
const FRIENDS_POLL = 15000;
const roomTrimFrom = 120;
const roomTrimTo = 60;
const friendsFreshFor = 2000;
export const FRIENDS_ALERT = '@friends';
const quietUpdateEvery = 6 * 3_600_000;
const quietUpdateCheck = 30 * 60_000;

export type FriendsTab = 'Online' | 'All' | 'Pending' | 'Add';
export type Presence = { kind: 'live'; room: string; private: boolean } | { kind: 'online' } | { kind: 'offline' };

export type RightPanel = 'Full' | 'Rail' | 'Hidden';

export interface Layout {
  sidebar: number;
  right: RightPanel;
  right_w: number;
  content: number;
}

const CONTENT_FOR_PANEL = 440;
const CONTENT_FOR_RAIL = 400;

/** How much of the content stays in sight beside a phone's side panel (Discord's peek). */
export const MOBILE_PEEK = 56;

/** The phone layout: each side panel is nearly the whole width, the content all of it. */
export function mobileLayout(viewport: number): Layout {
  return {
    sidebar: Math.max(viewport - SERVER_RAIL_W - MOBILE_PEEK, SIDEBAR_MIN),
    right: 'Full',
    right_w: Math.max(viewport - MOBILE_PEEK, MEMBERS_MIN),
    content: viewport,
  };
}

export function computeLayout(
  viewport: number, sidebarWidth: number, membersWidth: number, membersOpen: boolean, membersAnim: number,
): Layout {
  const sidebar = Math.min(Math.max(sidebarWidth, SIDEBAR_MIN), SIDEBAR_MAX, Math.max(viewport * 0.24, SIDEBAR_MIN));
  const free = viewport - SERVER_RAIL_W - sidebar;
  const panel = Math.min(Math.max(membersWidth, MEMBERS_MIN), MEMBERS_MAX, Math.max(viewport * 0.26, MEMBERS_MIN));
  const collapsed = !membersOpen && membersAnim <= 0.01;
  let right: RightPanel, right_w: number;
  if (!collapsed && free - panel >= CONTENT_FOR_PANEL) {
    right = 'Full';
    right_w = RAIL_W + (panel - RAIL_W) * membersAnim;
  } else if (free - RAIL_W >= CONTENT_FOR_RAIL) {
    right = 'Rail';
    right_w = RAIL_W;
  } else {
    right = 'Hidden';
    right_w = 0;
  }
  return { sidebar, right, right_w, content: free - right_w };
}

/** Channels of one kind, in sidebar order. */
export function channelsOf(group: Group, stream: boolean): Channel[] {
  return group.channels.filter((c) => (c.kind === 'stream') === stream).sort((a, b) => a.position - b.position);
}

/** Stream channel a stream is live in; old streams belong to the first one. */
export function streamChannelOf(group: Group, stream: StreamInfo): string | null {
  return stream.channel_id ?? channelsOf(group, true)[0]?.id ?? null;
}

export const isDm = (g: Group) => g.kind === 'dm';

export interface Pending {
  nonce: string;
  content: string;
  gif: ChatMessage['gif'];
  failed: string | null;
  reply_to: string | null;
  reply_ping?: boolean;
}

export interface RoomChat {
  messages: ChatMessage[];
  has_more: boolean;
  loading: boolean;
  loaded: boolean;
  pending: Pending[];
  total: number;
  limit: number;
}

/** Server errors read "message (HTTP 404)"; show just the message, capitalized. */
export function friendly(error: string): string {
  if (/^https?:\/\//i.test(error.trim()) || /connection|dns|timed? ?out|network/i.test(error)) return 'Sem conexão com o servidor.';
  const cut = error.lastIndexOf(' (HTTP ');
  const text = (cut >= 0 ? error.slice(0, cut) : error).trim();
  return text ? text[0].toUpperCase() + text.slice(1) + '.' : 'Algo deu errado.';
}

class ChatState {
  rooms = $state<Record<string, RoomChat>>({});
  draft = $state('');
  drafts = $state<Record<string, string>>({});
  divider = $state<{ room: string; after: number } | null>(null);
  kept_unread = $state<string | null>(null);
  draft_room = $state<string | null>(null);
  stick = $state(true);
  editing = $state<string | null>(null);
  edit_backup: string | null = null;
  hovered = $state<string | null>(null);
  delete_armed = $state<string | null>(null);
  typing = $state<Record<string, Record<string, number>>>({});
  typing_sent = 0;
  unread = $state<Record<string, number>>({});
  mentions = $state<Record<string, number>>({});
  picker = $state<null | { kind: 'emoji' } | { kind: 'gif' } | { kind: 'reaction'; id: string }>(null);
  picker_anim = $state(0);
  stage_view = $state(false);
  dm_hidden = $state(false);
  dm_hidden_anim = $state(0);
  text_channel = $state<Record<string, string>>({});
  stream_channel = $state<Record<string, string>>({});
  seq = 0;
  replying = $state<{ room: string; message: string; ping: boolean } | null>(null);
  menu_anim = $state(0);
  flash = $state<{ id: string; at: number } | null>(null);
  /** A reply's original being looked for in older pages (`chat.jump`). */
  jump: { room: string; id: string } | null = null;
  /** The message the list should bring into view (`chat.scroll_to`), taken by the view. */
  scroll_to = $state<string | null>(null);
  /** Which `@name` / `:emoji` suggestion is chosen (`chat.suggest`). */
  suggest = $state(0);
}

/** How long a jumped-to message glows (`FLASH`), ms. */
export const FLASH_MS = 1800;
/** Characters a message can have at most (`MAX_MESSAGE`). */
export const MAX_MESSAGE = 2000;

export class App {
  // ---- settings and look
  settings = $state<Settings>(readSettings(null));
  version = $state('');
  configured = $state(true);
  server = $state<string | null>(null);
  servers = $state<string[]>([]);
  picking = $state(false);
  features = $state({ images: true, gifs: true, streams: true });
  palette: Palette = $derived(draft.palette ?? settingsPalette(this.settings));

  // ---- account
  user = $state<User | null>(null);
  groups = $state<GroupSummary[]>([]);
  pending_invites = $state<PendingInvite[]>([]);
  selected = $state<Group | null>(null);
  group_cache: Record<string, Group> = {};
  usage = $state<Usage | null>(null);
  friends = $state<FriendList>({ friends: [], incoming: [], outgoing: [] });
  friends_loaded = false;
  friends_loading = false;
  friends_polled = 0;
  private friendsEpoch = 0;
  private friendsStale = false;
  private groupsRefreshing = new Set<string>();
  dm_rooms = $state<Set<string>>(new Set());
  home = $state(false);
  friends_tab = $state<FriendsTab>('Online');

  // ---- rooms
  rooms = new Set<string>();
  room_streams = $state<Record<string, StreamInfo[]>>({});
  room_online = $state<Record<string, string[]>>({});
  room_viewers = $state<Record<string, Record<string, string[]>>>({});
  streams = $state<StreamInfo[]>([]);
  watching = $state<Set<string>>(new Set());
  watch_rooms = $state<Record<string, string>>({});
  sharing = $state(false);
  sharing_group = $state<string | null>(null);
  sharing_channel = $state<string | null>(null);
  frames_live = $state(false);

  offline_rooms = $state<string[]>([]);
  minute = $state(0);

  // ---- layout
  viewport_w = $state(1180);
  viewport_h = $state(720);
  sidebar_width = $state(260);
  members_width = $state(280);
  members_open = $state(true);
  members_anim = $state(1);
  resizing_sidebar = $state(false);
  resizing_members = $state(false);
  maximized = $state(false);
  fullscreen = $state(false);
  fullscreenPending = false;
  window_active = $state(true);
  /** The phone layout (`app_info.mobile`): one panel at a time, see MobileRoom. */
  mobile = $state(false);
  /** Which side panel the phone layout has slid the content off (`left`: groups and
   * channels; `right`: the members). */
  mobile_panel = $state<'none' | 'left' | 'right'>('none');
  layout: Layout = $derived(
    this.mobile
      ? mobileLayout(this.viewport_w)
      : computeLayout(this.viewport_w, this.sidebar_width, this.members_width, this.members_open, this.members_anim),
  );

  // ---- boot
  booting = $state(true);
  boot_done = false;
  /** The update check, as the splash shows it (`updater::Status`). */
  update_status = $state<
    { kind: 'checking' } | { kind: 'downloading'; version: string; fraction: number } | { kind: 'installing'; version: string } | { kind: 'settled' }
  >({ kind: 'checking' });
  update_offer = $state<{ version: string; notes: string } | null>(null);
  update_install = $state<{ kind: 'idle' } | { kind: 'downloading'; fraction: number } | { kind: 'opened' } | { kind: 'failed'; error: string }>({ kind: 'idle' });
  /** The version the updater came from, when it just installed this one. */
  updated_from: string | null = null;
  splash_anim = $state(1);
  boot_started = performance.now();
  fonts_ready: Promise<void> = Promise.resolve();
  loading = $state(false);
  error = $state<string | null>(null);

  // ---- dialogs
  settings_open = $state(false);
  settings_anim = $state(0);
  settings_peek_anim = $state(0);
  profile_open = $state(false);
  profile_anim = $state(0);
  share_open = $state(false);
  share_modal_anim = $state(0);
  invite_menu_open = $state(false);
  invite_anim = $state(0);
  group_settings_open = $state(false);
  group_settings_anim = $state(0);
  create_group_open = $state(false);
  create_group_anim = $state(0);
  member_menu = $state<string | null>(null);
  member_menu_anim = $state(0);
  friend_menu = $state<string | null>(null);
  friend_menu_anim = $state(0);
  changelog_anim = $state(0);
  photo_fade = $state(1);
  parallax = $state<[number, number]>([0, 0]);
  parallax_target: [number, number] = [0, 0];

  /** Follows the mouse for the photo's drift (`track_parallax`). */
  trackParallax(x: number, y: number) {
    const b = this.settings.backdrop;
    if (!b || !b.parallax) return;
    // Where the mouse is, -1 to 1 across the window.
    const target: [number, number] = [
      Math.min(1, Math.max(-1, (x / Math.max(this.viewport_w, 1)) * 2 - 1)),
      Math.min(1, Math.max(-1, (y / Math.max(this.viewport_h, 1)) * 2 - 1)),
    ];
    if (Math.abs(target[0] - this.parallax_target[0]) + Math.abs(target[1] - this.parallax_target[1]) > 0.004) {
      this.parallax_target = target;
      animating();
    }
  }

  // ---- motion
  rail_pop = $state<{ key: string; at: number } | null>(null);
  group_dir = 1;
  art_hover = $state<string | null>(null);
  /** The rail's tall pill: where its edges have got to, relative to the rail list. */
  rail_pill = $state<{ top: number; bottom: number; vtop: number; vbottom: number } | null>(null);
  rail_target: { top: number; bottom: number } | null = null;

  chat = new ChatState();

  // ------------------------------------------------------------------ boot

  async start() {
    // Which layout, before anything is drawn (the phone has no title bar).
    const [info, raw] = await Promise.all([
      invoke<{ version: string; configured: boolean; mobile: boolean; server: string | null; servers: string[] }>('app_info'),
      invoke<unknown>('settings_load'),
    ]);
    this.mobile = info.mobile;
    this.checkUpdate();
    this.version = info.version;
    this.configured = info.configured;
    this.server = info.server;
    this.servers = info.servers;
    this.picking = info.configured && takePickRequest();
    this.settings = readSettings(raw);
    this.fonts_ready = declareGpuiFonts(appFont(this.settings.app_font)).catch((e) => console.error('fonts', e));
    const s = this.settings;
    this.sidebar_width = Math.min(Math.max(s.sidebar_width, SIDEBAR_MIN), SIDEBAR_MAX);
    this.members_open = s.members_width >= 100;
    this.members_width = this.members_open ? s.members_width : 280;
    this.members_anim = this.members_open ? 1 : 0;
    this.applySettings();
    onFrame((dt) => this.updateAnimations(dt));
    $effect.root(() => {
      $effect(() => {
        void [this.share_open, this.settings_open, this.profile_open, this.members_open, this.invite_menu_open];
        void [this.member_menu, this.group_settings_open, this.create_group_open, this.friend_menu, this.booting];
        animating();
      });
    });
    listen<{ room: string; event?: RoomEvent; error?: string }>('room', ({ payload }) => {
      if (payload.event) this.roomEvent(payload.room, payload.event);
      else if (payload.error) this.error = payload.error;
      animating();
    });
    const activated = (active: boolean) => {
      this.window_active = active;
      setWindowActive(active);
      hooks.windowActivated?.(active);
      if (active) {
        this.syncChatRoom();
        if (this.user && performance.now() - this.friends_polled >= friendsFreshFor) void this.loadFriends();
      }
    };
    if (this.mobile) {
      // A phone has no window to maximize or focus: the app is active while it is on screen.
      this.window_active = document.visibilityState === 'visible';
      setWindowActive(this.window_active);
      document.addEventListener('visibilitychange', () => activated(document.visibilityState === 'visible'));
    } else {
      const win = getCurrentWindow();
      const sync = async () => {
        this.maximized = await win.isMaximized();
        const full = await win.isFullscreen();
        if (!this.fullscreenPending) this.fullscreen = full;
      };
      win.onResized(() => void sync());
      void sync();
      void win.isFocused().then((focused) => {
        this.window_active = focused;
        setWindowActive(focused);
      });
      win.onFocusChanged(({ payload }) => activated(payload));
      // The photo drifts against the mouse anywhere in the window, dialogs too
      // (`track_parallax`; a phone has no mouse).
      window.addEventListener('pointermove', (e) => this.trackParallax(e.clientX, e.clientY), { passive: true });
    }
    setInterval(() => {
      if (this.user && this.window_active && !this.friends_loading && performance.now() - this.friends_polled >= FRIENDS_POLL) {
        void this.loadFriends();
      }
    }, 1000);
    setInterval(() => (this.minute += 1), 60_000);
    if (!this.mobile) {
      setInterval(() => void this.quietUpdate(), quietUpdateCheck);
      listen('tray-dnd', () => this.setDnd(this.dndOn() ? false : 60));
      listen('hidden-to-tray', () => {
        if (this.settings.tray_hint_shown) return;
        this.settings.tray_hint_shown = true;
        this.saveSettings();
        const body = 'O Telinha continua aqui na bandeja para avisar das suas mensagens. Para sair de vez, clique com o botão direito no ícone.';
        void invoke('notify_show', { room: '', title: 'Telinha', body, avatar: null }).catch(() => {});
      });
    }
    if (this.configured && !this.picking && (await invoke<boolean>('session_load'))) {
      void this.load();
    } else {
      await this.fonts_ready;
      this.boot_done = true;
    }
  }

  /** Publishes what the settings change everywhere (`render`'s first lines). */
  applySettings() {
    applyMetrics(this.settings);
    void invoke('shell_prefs', { closeToTray: this.settings.close_to_tray }).catch(() => {});
    setCalm(this.settings.calm_motion);
    setMotion(motionSpeed(this.settings));
  }

  saveSettings() {
    this.applySettings();
    void invoke('settings_save', { settings: $state.snapshot(this.settings) });
  }

  // ------------------------------------------------------------------ frames

  updateAnimations(dt: number) {
    const m = motionSpeed(this.settings);
    const on = (b: boolean) => (b ? 1 : 0);
    this.share_modal_anim = approach(this.share_modal_anim, on(this.share_open), this.share_open ? 16 : 20, dt, m);
    this.settings_anim = approach(this.settings_anim, on(this.settings_open), 16, dt, m);
    this.profile_anim = approach(this.profile_anim, on(this.profile_open), 16, dt, m);
    this.members_anim = approach(this.members_anim, on(this.members_open), this.resizing_members ? 60 : 15, dt, m);
    this.invite_anim = approach(this.invite_anim, on(this.invite_menu_open), 18, dt, m);
    this.member_menu_anim = approach(this.member_menu_anim, on(this.member_menu != null), 20, dt, m);
    if (this.group_settings_open) this.group_settings_anim = approach(this.group_settings_anim, 1, 14, dt, m);
    this.create_group_anim = approach(this.create_group_anim, on(this.create_group_open), 16, dt, m);
    this.friend_menu_anim = approach(this.friend_menu_anim, on(this.friend_menu != null), 20, dt, m);
    this.tickChat(dt, m);
    this.stepRailPill(dt, m);
    const elapsed = (performance.now() - this.boot_started) / 1000;
    // The splash stays while an update downloads (it restarts the app when done).
    const downloading = this.updateDownloading();
    if (this.booting && !downloading && (this.boot_done || elapsed > 30)) this.booting = false;
    this.splash_anim = approach(this.splash_anim, on(this.booting || downloading), 8, dt, m);
    this.photo_fade = approach(this.photo_fade, 1, 5, dt, m);
    if (this.booting) animating();
    const nx = approach(this.parallax[0], this.parallax_target[0], 4, dt, m);
    const ny = approach(this.parallax[1], this.parallax_target[1], 4, dt, m);
    if (nx !== this.parallax[0] || ny !== this.parallax[1]) this.parallax = [nx, ny];
    if (this.rail_pop && (performance.now() - this.rail_pop.at) / 1000 * (m ?? 1) < 0.5) animating();
  }

  updateDownloading(): boolean {
    return this.update_status.kind === 'downloading' || this.update_status.kind === 'installing';
  }

  /** The rail's pill springs to the selected tile (`Slider::step` at 900/300). */
  private stepRailPill(dt: number, m: number | null) {
    const to = this.rail_target;
    if (!to) {
      if (this.rail_pill) this.rail_pill = null;
      return;
    }
    const p = this.rail_pill;
    if (!p) {
      this.rail_pill = { top: to.top, bottom: to.bottom, vtop: 0, vbottom: 0 };
      return;
    }
    const forward = to.top + to.bottom > p.top + p.bottom;
    const [lowK, highK] = forward ? [300, 900] : [900, 300];
    const [top, vtop] = spring(p.top, p.vtop, to.top, lowK, 1, dt, m);
    const [bottom, vbottom] = spring(p.bottom, p.vbottom, to.bottom, highK, 1, dt, m);
    if (top !== p.top || bottom !== p.bottom || vtop !== p.vtop || vbottom !== p.vbottom) {
      this.rail_pill = { top, bottom, vtop, vbottom };
    }
  }

  setRailTarget(target: { top: number; bottom: number } | null) {
    const was = this.rail_target;
    if (was?.top === target?.top && was?.bottom === target?.bottom) return;
    this.rail_target = target;
    animating();
  }

  // ------------------------------------------------------------------ account

  async load() {
    this.loading = true;
    try {
      const [account] = await Promise.all([
        invoke<{ user: User; groups: { groups: GroupSummary[]; invites: PendingInvite[] }; usage?: Usage | null; friends: FriendList | null; features: { images: boolean; gifs: boolean; streams: boolean } | null }>('account_load'),
        this.fonts_ready,
      ]);
      if (account.features) this.features = account.features;
      this.user = account.user;
      this.groups = this.sortedGroups(account.groups.groups);
      this.pending_invites = account.groups.invites;
      if (account.usage) this.usage = account.usage;
      else setTimeout(() => void this.loadUsage(), 1200);
      for (const g of this.groups) void this.watchRoom(g.id);
      if (account.friends) this.applyFriends(account.friends);
      hooks.accountLoaded?.();
      this.openInitialRoom();
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loading = false;
      this.boot_done = true;
      animating();
    }
  }

  private usage_loading: Promise<void> | null = null;

  loadUsage(): Promise<void> {
    if (!this.user) return Promise.resolve();
    this.usage_loading ??= invoke<Usage>('api_usage')
      .then((usage) => void (this.usage = usage))
      .catch((e) => console.error('usage', e))
      .finally(() => (this.usage_loading = null));
    return this.usage_loading;
  }

  me(): string | null {
    return this.user?.id ?? null;
  }

  myRole(): string | null {
    const me = this.me();
    const group = this.selected;
    if (!group || !me) return null;
    return group.members.find((m) => m.id === me)?.role ?? this.groups.find((g) => g.id === group.id)?.role ?? null;
  }

  isManager(): boolean {
    return !!this.selected && !isDm(this.selected) && (this.myRole() ?? 'member') !== 'member';
  }

  isMuted(room: string): boolean {
    void this.minute;
    const now = Date.now();
    const on = (key: string) => {
      const until = this.settings.muted_rooms[key];
      return until === 0 || (until != null && until > now);
    };
    const cut = room.indexOf('/');
    return on(room) || (cut >= 0 && on(room.slice(0, cut)));
  }

  muteRoom(room: string, minutes: number | null) {
    this.settings.muted_rooms = { ...this.settings.muted_rooms, [room]: minutes == null ? 0 : Date.now() + minutes * 60_000 };
    this.saveSettings();
  }

  unmuteRoom(room: string) {
    const rest = { ...this.settings.muted_rooms };
    delete rest[room];
    const cut = room.indexOf('/');
    if (cut >= 0) delete rest[room.slice(0, cut)];
    this.settings.muted_rooms = rest;
    this.saveSettings();
  }

  dndOn(): boolean {
    void this.minute;
    const until = this.settings.dnd_until;
    return until === 0 || (until != null && until > Date.now());
  }

  setDnd(minutes: number | null | false) {
    this.settings.dnd_until = minutes === false ? null : minutes == null ? 0 : Date.now() + minutes * 60_000;
    this.saveSettings();
  }

  private sortedGroups(groups: GroupSummary[]): GroupSummary[] {
    const order = this.settings.group_order;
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
    this.settings.group_order = this.groups.map((g) => g.id);
    this.saveSettings();
  }

  togglePinDm(room: string) {
    const pinned = this.settings.pinned_dms;
    this.settings.pinned_dms = pinned.includes(room) ? pinned.filter((r) => r !== room) : [...pinned, room];
    this.saveSettings();
  }

  groupName(id: string): string {
    return this.groups.find((g) => g.id === id)?.name ?? 'grupo';
  }

  nameColorFor(userId: string, background: number, fallback: number): number {
    let color: number | null | undefined;
    if (this.me() === userId) color = this.user?.name_color;
    else {
      const member = this.selected?.members.find((m) => m.id === userId);
      color = member ? member.name_color : this.friend(userId)?.user.name_color;
    }
    return color != null ? readableName(color, background) : fallback;
  }

  /** Time for the borders and nameplates of an area: the clock, or still (-1). */
  artT(hovered: boolean, t: number): number {
    return hovered || !this.settings.still_art ? t : -1;
  }

  // ------------------------------------------------------------------ friends

  friend(userId: string): Friend | undefined {
    return this.friends.friends.find((f) => f.user.id === userId);
  }

  friendByDm(dm: string): Friend | undefined {
    return this.friends.friends.find((f) => f.dm_id === dm);
  }

  dmPartner(): Friend | undefined {
    const g = this.selected;
    return g && isDm(g) ? this.friendByDm(g.id) : undefined;
  }

  presence(friend: Friend): Presence {
    const id = friend.user.id;
    const dm = friend.dm_id;
    if (dm && this.room_streams[dm]?.some((s) => s.user_id === id)) return { kind: 'live', room: dm, private: true };
    const live = this.groups.find((g) => this.room_streams[g.id]?.some((s) => s.user_id === id));
    if (live) return { kind: 'live', room: live.id, private: false };
    const inDm = !!dm && !!this.room_online[dm]?.includes(id);
    if (inDm || this.groups.some((g) => this.room_online[g.id]?.includes(id))) return { kind: 'online' };
    return { kind: 'offline' };
  }

  presenceLabel(presence: Presence, p: Palette): [string, number] {
    switch (presence.kind) {
      case 'live':
        return presence.private ? ['Transmitindo para você', p.danger] : [`Ao vivo em ${this.groupName(presence.room)}`, p.danger];
      case 'online':
        return ['Online', p.green];
      default:
        return ['Offline', p.muted];
    }
  }

  async loadFriends() {
    if (this.friends_loading) {
      this.friendsStale = true;
      return;
    }
    this.friends_loading = true;
    this.friends_polled = performance.now();
    try {
      let list: FriendList;
      let epoch: number;
      do {
        this.friendsStale = false;
        epoch = this.friendsEpoch;
        list = await invoke<FriendList>('api_friends');
      } while (this.friendsStale || epoch !== this.friendsEpoch);
      this.applyFriends(list);
    } catch (e) {
      console.error('[Amigos]', e);
    } finally {
      this.friends_loading = false;
      this.friends_polled = performance.now();
    }
  }

  friendsTouched() {
    this.friendsEpoch += 1;
  }

  noteFriendRequest(user: User) {
    this.friendsTouched();
    const list = this.friends;
    if (list.friends.some((f) => f.user.id === user.id) || list.outgoing.some((r) => r.user.id === user.id)) return;
    this.friends = { ...list, outgoing: [...list.outgoing, { user }] };
  }

  showFriendRequests() {
    this.goHome();
    this.friends_tab = 'Pending';
    if (this.mobile) this.mobile_panel = 'none';
    void invoke('notify_clear', { room: FRIENDS_ALERT }).catch(() => {});
  }

  private knowsMember(id: string, userId: string): boolean {
    const group = this.selected?.id === id ? this.selected : this.group_cache[id];
    return !group || group.members.some((m) => m.id === userId);
  }

  private refreshGroup(id: string) {
    if (this.dm_rooms.has(id) || this.groupsRefreshing.has(id)) return;
    if (this.selected?.id !== id && !this.group_cache[id]) return;
    this.groupsRefreshing.add(id);
    void invoke<Group>('api_group', { id })
      .then((group) => this.groupLoaded(group), (e) => console.error('[Grupo]', e))
      .finally(() => this.groupsRefreshing.delete(id));
  }

  applyFriends(list: FriendList) {
    if (this.friends_loaded && JSON.stringify(list) === JSON.stringify($state.snapshot(this.friends))) return;
    const rooms = new Set(list.friends.map((f) => f.dm_id).filter((r): r is string => !!r));
    for (const room of this.dm_rooms) if (!rooms.has(room)) this.forgetGroup(room);
    if (this.friends_loaded) hooks.announceFriends?.(this.friends, list);
    this.friends = list;
    this.friends_loaded = true;
    const next = new Set(this.dm_rooms);
    for (const room of rooms) {
      if (!next.has(room)) {
        next.add(room);
        void this.watchRoom(room);
      }
    }
    if (next.size !== this.dm_rooms.size || [...next].some((room) => !this.dm_rooms.has(room))) this.dm_rooms = next;
  }

  dmPlaceholder(room: string): Group | null {
    const friend = this.friendByDm(room);
    const me = this.user;
    if (!friend || !me) return null;
    const member = (u: User): Member => ({ ...u, role: 'member', roles: [] });
    return {
      id: room, name: friend.user.display_name, owner_id: '', icon_version: 0, kind: 'dm',
      members: [member(me), member(friend.user)], channels: [], roles: [],
    };
  }

  // ------------------------------------------------------------------ rooms

  railPlace(home: boolean, room: string | null): number {
    if (home) return 0;
    const i = room ? this.groups.findIndex((g) => g.id === room) : -1;
    return i < 0 ? 0 : i + 1;
  }

  openInitialRoom() {
    const last = this.settings.last_room;
    if (last === HOME_ROOM) return this.mobile ? this.goHomeMobile() : this.goHome();
    const known = (id: string) => this.groups.some((g) => g.id === id) || this.dm_rooms.has(id);
    const id = last && known(last) ? last : this.groups[0]?.id;
    if (id) this.selectGroup(id);
    else this.goHome();
  }

  private lastUpdateCheck = Date.now();

  private async quietUpdate() {
    if (Date.now() - this.lastUpdateCheck < quietUpdateEvery || this.sharing || this.watching.size > 0) return;
    if (await getCurrentWindow().isVisible().catch(() => true)) return;
    this.lastUpdateCheck = Date.now();
    const events = new IpcChannel<{ kind: string }>();
    void invoke('update_check', { onEvent: events }).catch(() => {});
  }

  /** Starts the update check (`updater::start`): a newer release downloads under the
   * splash, then the app restarts into it. */
  checkUpdate() {
    void invoke<string | null>('updated_from').then((from) => (this.updated_from = from));
    const events = new IpcChannel<
      { kind: 'idle' } | { kind: 'available'; version: string; notes: string } | { kind: 'downloading'; version: string; fraction: number } | { kind: 'installing'; version: string } | { kind: 'failed'; error: string }
    >();
    events.onmessage = (event) => {
      if (event.kind === 'available') {
        this.update_offer = { version: event.version, notes: event.notes };
        this.update_status = { kind: 'settled' };
      } else if (event.kind === 'downloading') this.update_status = { kind: 'downloading', version: event.version, fraction: event.fraction };
      else if (event.kind === 'installing') this.update_status = { kind: 'installing', version: event.version };
      else {
        if (event.kind === 'failed') console.error('[Atualização]', event.error);
        this.update_status = { kind: 'settled' };
      }
      animating();
    };
    void invoke('update_check', { onEvent: events }).catch(() => (this.update_status = { kind: 'settled' }));
  }

  installUpdate() {
    if (this.update_install.kind === 'downloading') return;
    this.update_install = { kind: 'downloading', fraction: 0 };
    const events = new IpcChannel<{ kind: 'idle' } | { kind: 'downloading'; fraction: number } | { kind: 'installing' } | { kind: 'failed'; error: string }>();
    events.onmessage = (event) => {
      if (event.kind === 'downloading') this.update_install = { kind: 'downloading', fraction: event.fraction };
      else if (event.kind === 'installing') this.update_install = { kind: 'opened' };
      else if (event.kind === 'failed') this.update_install = { kind: 'failed', error: event.error };
      else this.update_offer = null;
    };
    void invoke('update_install', { onEvent: events }).catch((e) => (this.update_install = { kind: 'failed', error: String(e) }));
  }

  dismissUpdate() {
    if (this.update_install.kind === 'downloading') return;
    this.update_offer = null;
    this.update_install = { kind: 'idle' };
  }

  goHome() {
    this.home = true;
    this.friend_menu = null;
    this.create_group_open = false;
    if (this.settings.last_room !== HOME_ROOM) {
      this.settings.last_room = HOME_ROOM;
      this.saveSettings();
    }
    if (this.selected) {
      this.selected = null;
      this.group_dir = -1;
      this.rail_pop = { key: 'home', at: performance.now() };
      this.invite_menu_open = false;
      this.member_menu = null;
      this.group_settings_open = false;
      this.streams = [];
    }
    this.chatRoomChanged();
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
    if (last && this.dm_rooms.has(last)) this.selectGroup(last, false);
    else this.goHome();
  }

  /** The friends page, from the panel's links; on a phone the panel slides away to it. */
  showFriends() {
    this.goHome();
    if (this.mobile) this.mobile_panel = 'none';
  }

  selectGroup(id: string, close = true) {
    const same = this.selected?.id === id;
    const from = this.railPlace(this.home, this.selected?.id ?? null);
    this.home = this.dm_rooms.has(id);
    if (this.home && this.mobile) {
      try {
        localStorage.setItem('telinha.last_dm', id);
      } catch {
        /* not remembered */
      }
    }
    // A conversation opens straight away; a group waits for its channel to be picked.
    if (this.mobile && this.home && close) this.mobile_panel = 'none';
    this.friend_menu = null;
    if (this.settings.last_room !== id) {
      this.settings.last_room = id;
      this.saveSettings();
    }
    const cached = this.group_cache[id];
    if (cached) this.selected = cached;
    else {
      const dm = this.dmPlaceholder(id);
      if (dm) this.selected = dm;
      else {
        const summary = this.groups.find((g) => g.id === id);
        if (summary) {
          const u = this.user;
          this.selected = {
            id: summary.id, name: summary.name, owner_id: '', icon_version: summary.icon_version, kind: 'group',
            members: u ? [{ ...u, role: summary.role, roles: [] }] : [], channels: [], roles: [],
          };
        }
      }
    }
    if (!same) {
      this.group_dir = this.railPlace(this.home, id) < from ? -1 : 1;
      this.rail_pop = { key: this.home ? 'home' : id, at: performance.now() };
      this.invite_menu_open = false;
      this.member_menu = null;
      const live = (this.room_streams[id] ?? []).map((s) => s.channel_id ?? null);
      this.chat.stage_view = !this.home && live.length > 0;
      const remembered = this.chat.stream_channel[id];
      if (!live.some((c) => c === remembered) && live[0]) this.chat.stream_channel[id] = live[0];
      this.refreshStreams();
      void this.watchRoom(id);
    }
    this.chatRoomChanged();
    void invoke<Group>('api_group', { id }).then(
      (group) => this.groupLoaded(group),
      (e) => (this.error = String(e)),
    );
  }

  groupLoaded(group: Group) {
    this.group_cache[group.id] = group;
    if (this.selected?.id === group.id) {
      this.selected = group;
      this.refreshStreams();
      this.syncChatRoom();
    }
    animating();
  }

  async watchRoom(id: string) {
    if (this.rooms.has(id)) return;
    this.rooms.add(id);
    try {
      await invoke('room_watch', { room: id });
    } catch (e) {
      this.rooms.delete(id);
      this.error = String(e);
    }
  }

  /** Drops a group we no longer belong to (kicked or deleted) and its live connection
   * (`forget_group`). */
  forgetGroup(id: string) {
    // Our own share in it ends; the streams we watch there end with its list of streams.
    if (this.sharing_group === id) void invoke('share_stop').catch(() => {});
    const wasDm = this.dm_rooms.has(id);
    hooks.groupForgotten?.(id);
    this.rooms.delete(id);
    void invoke('room_unwatch', { room: id });
    delete this.room_streams[id];
    delete this.room_online[id];
    delete this.room_viewers[id];
    delete this.group_cache[id];
    this.offline_rooms = this.offline_rooms.filter((room) => room !== id);
    this.groups = this.groups.filter((g) => g.id !== id);
    if (wasDm) {
      const next = new Set(this.dm_rooms);
      next.delete(id);
      this.dm_rooms = next;
    }
    // What the group's chats held: messages, unread counts (the taskbar badge and the
    // title follow them), the channels last open.
    const mine = (key: string) => key === id || key.startsWith(`${id}/`);
    for (const key of Object.keys(this.chat.rooms)) if (mine(key)) delete this.chat.rooms[key];
    for (const key of Object.keys(this.chat.unread)) if (mine(key)) delete this.chat.unread[key];
    for (const key of Object.keys(this.chat.mentions)) if (mine(key)) delete this.chat.mentions[key];
    delete this.chat.text_channel[id];
    delete this.chat.stream_channel[id];
    if (this.selected?.id === id) {
      this.selected = null;
      this.group_settings_open = false;
      this.streams = [];
      if (wasDm) {
        if (this.mobile) this.goHomeMobile();
        else this.goHome();
      } else {
        this.openInitialRoom();
      }
    }
    for (const key of Object.keys(this.chat.drafts)) if (mine(key)) delete this.chat.drafts[key];
  }

  refreshStreams() {
    const group = this.selected;
    if (!group) {
      this.streams = [];
      return;
    }
    const all = this.room_streams[group.id] ?? [];
    const stage = this.stageChannelId();
    this.streams =
      stage && !isDm(group) ? all.filter((s) => {
        const c = streamChannelOf(group, s);
        return c == null || c === stage;
      }) : [...all];
  }

  currentTextChannel(): Channel | null {
    const group = this.selected;
    if (!group || isDm(group)) return null;
    const list = channelsOf(group, false);
    const remembered = this.chat.text_channel[group.id];
    return list.find((c) => c.id === remembered) ?? list[0] ?? null;
  }

  stageChannelId(): string | null {
    const group = this.selected;
    if (!group || isDm(group)) return null;
    const remembered = this.chat.stream_channel[group.id];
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
    const me = this.selected?.members.find((m) => m.id === this.me());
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

  groupUnread(groupId: string): number {
    let n = 0;
    for (const [key, v] of Object.entries(this.chat.unread)) if ((key === groupId || key.startsWith(`${groupId}/`)) && !this.isMuted(key)) n += v;
    return n;
  }

  groupMentions(groupId: string): number {
    let n = 0;
    for (const [key, v] of Object.entries(this.chat.mentions)) if (key.startsWith(`${groupId}/`)) n += v;
    return n;
  }

  markReadNow(room: string) {
    if (this.chat.kept_unread === room) this.chat.kept_unread = null;
    this.markRead(room);
  }

  markGroupRead(groupId: string) {
    const rooms = Object.keys(this.chat.unread).concat(Object.keys(this.chat.mentions));
    for (const key of rooms) if (key === groupId || key.startsWith(`${groupId}/`)) this.markReadNow(key);
  }

  markAllRead() {
    for (const key of Object.keys(this.chat.unread).concat(Object.keys(this.chat.mentions))) this.markReadNow(key);
  }

  hasDraft(room: string): boolean {
    return room !== this.chat.draft_room && !!this.chat.drafts[room]?.trim();
  }

  dmUnread(room: string): number {
    return this.chat.unread[room] ?? 0;
  }

  openChannel(channelId: string) {
    const group = this.selected;
    const channel = group?.channels.find((c) => c.id === channelId);
    if (!group || !channel) return;
    if (channel.kind === 'stream') {
      this.chat.stream_channel[group.id] = channel.id;
      this.refreshStreams();
      this.showStage(true);
      if (this.mobile) this.mobile_panel = 'none';
    } else {
      this.chat.text_channel[group.id] = channel.id;
      this.chat.stage_view = false;
      if (this.mobile) this.mobile_panel = 'none';
      this.chat.stick = true;
      this.chatRoomChanged();
    }
  }

  showStage(stage: boolean) {
    if (this.chat.stage_view !== stage) {
      this.chat.stage_view = stage;
      this.chat.picker = null;
      this.chat.stick = true;
      this.chatRoomChanged();
    }
  }

  locationTitle(): string | null {
    const friend = this.dmPartner();
    if (friend) return friend.user.display_name;
    if (this.home) return 'Amigos';
    return this.selected?.name ?? null;
  }

  roomEvent(id: string, event: RoomEvent) {
    if (!this.rooms.has(id)) return;
    if (this.chatEvent(id, event)) return;
    const me = this.me();
    switch (event.type) {
      case 'room.snapshot':
        this.room_streams[id] = event.streams;
        this.room_online[id] = [...new Set(event.online)];
        this.room_viewers[id] = event.watching ?? Object.fromEntries(Object.entries(event.viewers).map(([viewer, target]) => [viewer, [target]]));
        if (event.online.some((user) => !this.knowsMember(id, user))) this.refreshGroup(id);
        this.roomBack(id);
        hooks.stageRoomEvent?.(id, event);
        break;
      case 'member.online':
        if (event.user_id) {
          const set = new Set(this.room_online[id] ?? []);
          set.add(event.user_id);
          this.room_online[id] = [...set];
          if (!this.knowsMember(id, event.user_id)) this.refreshGroup(id);
        }
        break;
      case 'member.joined':
        if (event.user_id && event.user_id !== me) this.refreshGroup(id);
        break;
      case 'friends.updated':
        void this.loadFriends();
        return;
      case 'member.offline':
        if (event.user_id) this.room_online[id] = (this.room_online[id] ?? []).filter((u) => u !== event.user_id);
        hooks.stageRoomEvent?.(id, event);
        break;
      case 'stream.started':
        if (event.stream) {
          const stream = event.stream;
          const alreadyLive = (this.room_streams[id] ?? []).some((s) => s.user_id === stream.user_id);
          const set = new Set(this.room_online[id] ?? []);
          set.add(stream.user_id);
          this.room_online[id] = [...set];
          this.room_streams[id] = [...(this.room_streams[id] ?? []).filter((s) => s.user_id !== stream.user_id), stream];
          if (!alreadyLive && me !== stream.user_id) {
            playSound('ScreenShareStarted.mp3', this.settings);
            hooks.streamAlert?.(id, stream);
          }
        }
        break;
      case 'stream.stopped':
        if (event.user_id) {
          const uid = event.user_id;
          this.room_streams[id] = (this.room_streams[id] ?? []).filter((s) => s.user_id !== uid);
          const viewers: Record<string, string[]> = {};
          for (const [viewer, targets] of Object.entries(this.room_viewers[id] ?? {})) {
            const rest = targets.filter((target) => target !== uid);
            if (rest.length) viewers[viewer] = rest;
          }
          this.room_viewers[id] = viewers;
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
        if (event.target === me && event.user_id !== me) playSound('SomeoneStartedWatchingYourStream.mp3', this.settings);
        break;
      case 'stream.watched':
        if (event.user_id && event.target) {
          const set = new Set(this.room_online[id] ?? []);
          set.add(event.user_id);
          this.room_online[id] = [...set];
          const target = event.target;
          const targets = [...(this.room_viewers[id]?.[event.user_id] ?? []).filter((t) => t !== target), target];
          this.room_viewers[id] = { ...(this.room_viewers[id] ?? {}), [event.user_id]: targets };
        }
        break;
      case 'stream.unwatched': {
        const viewer = event.user_id;
        const before = viewer ? (this.room_viewers[id]?.[viewer] ?? []) : [];
        const ended = event.target ? [event.target] : before;
        if (viewer === me || (me && ended.includes(me))) playSound('SomeoneStoppedWatchingYourStream.mp3', this.settings);
        if (viewer) {
          const viewers = { ...(this.room_viewers[id] ?? {}) };
          const rest = before.filter((target) => !ended.includes(target));
          if (rest.length) viewers[viewer] = rest;
          else delete viewers[viewer];
          this.room_viewers[id] = viewers;
        }
        break;
      }
      case 'live.reconnecting':
        this.room_online[id] = [];
        if (!this.offline_rooms.includes(id)) this.offline_rooms = [...this.offline_rooms, id];
        break;
      case 'profile.updated':
        if (event.user_id && event.display_name) this.applyProfileUpdate(event);
        break;
      case 'group.updated':
        if (event.name) {
          const name = event.name;
          this.groups = this.groups.map((g) => (g.id === id ? { ...g, name, icon_version: event.icon_version || g.icon_version } : g));
          if (this.selected?.id === id) this.selected = { ...this.selected, name, icon_version: event.icon_version || this.selected.icon_version };
        }
        break;
      case 'group.deleted': {
        // A private conversation's room goes when the friendship ends.
        const friend = this.friendByDm(id);
        if (friend) {
          const name = friend.user.display_name;
          this.forgetGroup(id);
          hooks.toast?.('info', `Você e ${name} não são mais amigos.`);
          void this.loadFriends();
          break;
        }
        const name = this.groupName(id);
        this.forgetGroup(id);
        hooks.toast?.('info', `O grupo "${name}" foi excluído pelo dono.`);
        break;
      }
      case 'member.removed':
        if (event.user_id) {
          if (event.user_id === me) {
            const name = this.groupName(id);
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
    if (!this.offline_rooms.includes(id)) return;
    this.offline_rooms = this.offline_rooms.filter((room) => room !== id);
    hooks.roomReconnected?.(id);
    this.refreshGroup(id);
    if (this.user && performance.now() - this.friends_polled >= friendsFreshFor) void this.loadFriends();
  }

  editGroup(id: string, edit: (g: Group) => void) {
    const cached = this.group_cache[id];
    if (cached) {
      const copy = { ...cached };
      edit(copy);
      this.group_cache[id] = copy;
    }
    if (this.selected?.id === id) {
      const copy = { ...this.selected };
      edit(copy);
      this.selected = copy;
    }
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
    for (const gid of Object.keys(this.group_cache)) this.editGroup(gid, fix);
    this.friends = {
      ...this.friends,
      friends: this.friends.friends.map((f) => (f.user.id === id ? { ...f, user: { ...f.user, ...patch } } : f)),
    };
  }

  lastMessage(room: string): ChatMessage | undefined {
    const list = this.chat.rooms[room]?.messages;
    return list?.[list.length - 1];
  }

  orderedDms(): { friend: Friend; presence: Presence }[] {
    const ranked = this.friends.friends.filter((f) => f.dm_id).map((friend) => ({ friend, presence: this.presence(friend), at: this.lastMessage(friend.dm_id!)?.created_at ?? 0 }));
    const live = (pr: Presence) => (pr.kind === 'live' && pr.private ? 0 : 1);
    const pinned = (f: Friend) => (this.settings.pinned_dms.includes(f.dm_id!) ? 0 : 1);
    const online = (pr: Presence) => (pr.kind === 'offline' ? 1 : 0);
    ranked.sort((a, b) => pinned(a.friend) - pinned(b.friend) || live(a.presence) - live(b.presence) || b.at - a.at || online(a.presence) - online(b.presence) || a.friend.user.display_name.localeCompare(b.friend.user.display_name));
    return ranked;
  }

  toggleMembers() {
    if (this.mobile) {
      this.mobile_panel = this.mobile_panel === 'right' ? 'none' : 'right';
      return;
    }
    this.members_open = !this.members_open;
    this.settings.members_width = this.members_open ? this.members_width : 0;
    this.saveSettings();
  }

  // ------------------------------------------------------------------ chat

  chatRoom(): string | null {
    const group = this.selected;
    if (!group) return null;
    if ((!isDm(group) && this.chat.stage_view && !this.stageChatOn()) || this.dmChatHidden()) return null;
    return this.chat.draft_room;
  }

  stageChatOn(): boolean {
    return this.settings.stage_chat && !this.mobile && !this.fullscreen && this.layout.content + this.layout.right_w >= 640;
  }

  toggleStageChat() {
    this.settings.stage_chat = !this.settings.stage_chat;
    this.saveSettings();
    this.chat.stick = true;
    this.chatRoomChanged();
  }

  dmLive(): boolean {
    if (hooks.dmLive) return hooks.dmLive();
    const g = this.selected;
    return !!g && isDm(g) && this.streams.length > 0;
  }

  dmChatHidden(): boolean {
    return this.chat.dm_hidden && this.dmLive();
  }

  chatRoomChanged() {
    this.syncChatRoom();
  }

  syncChatRoom(): boolean {
    const room = this.openChatKey();
    const changed = this.chat.draft_room !== room;
    if (changed) {
      const old = this.chat.draft_room;
      if (old && this.chat.draft.trim()) this.chat.drafts[old] = this.chat.draft;
      this.chat.draft = (room && this.chat.drafts[room]) || '';
      if (room) delete this.chat.drafts[room];
      this.chat.draft_room = room;
      this.chat.editing = null;
      this.chat.picker = null;
      this.chat.hovered = null;
      this.chat.delete_armed = null;
      this.chat.stick = true;
      this.chat.replying = null;
      this.chat.jump = null;
      this.chat.scroll_to = null;
      this.chat.flash = null;
      this.chat.divider = null;
      this.chat.kept_unread = null;
      if (room) hooks.roomVisited?.(room);
    }
    const open = this.chatRoom();
    if (changed) this.trimRooms(open);
    if (open) {
      if (this.window_active) this.markRead(open);
      const c = this.chat.rooms[open];
      if (!c || !(c.loaded || c.loading)) void this.loadChat(open, false);
    }
    return changed;
  }

  trimRooms(keep: string | null) {
    for (const [room, chat] of Object.entries(this.chat.rooms)) {
      if (room === keep || chat.loading || chat.messages.length <= roomTrimFrom) continue;
      chat.messages = chat.messages.slice(-roomTrimTo);
      chat.has_more = true;
    }
  }

  markRead(room: string) {
    if (hooks.markRead) return hooks.markRead(room);
    if (this.chat.unread[room]) delete this.chat.unread[room];
    if (this.chat.mentions[room]) delete this.chat.mentions[room];
  }

  /** The chat of `room`, made empty the first time (read back through the state proxy). */
  roomChat(room: string): RoomChat {
    if (!this.chat.rooms[room]) {
      this.chat.rooms[room] = { messages: [], has_more: false, loading: false, loaded: false, pending: [], total: 0, limit: 0 };
    }
    return this.chat.rooms[room];
  }

  async loadChat(room: string, older: boolean) {
    const chat = this.roomChat(room);
    if (chat.loading) return;
    const first = chat.messages[0];
    if (older && !first) return;
    chat.loading = true;
    let loaded = false;
    try {
      const page = await invoke<MessagePage>('api_messages', { room, before: older ? [first.created_at, first.id] : null });
      chat.has_more = page.has_more;
      chat.loaded = true;
      chat.total = page.total;
      chat.limit = page.limit > 0 ? page.limit : MESSAGE_LIMIT;
      if (older) {
        const known = new Set(chat.messages.map((m) => m.id));
        chat.messages = [...page.messages.filter((m) => !known.has(m.id)), ...chat.messages];
      } else chat.messages = page.messages;
      loaded = true;
    } catch (e) {
      console.error('loadChat', room, e);
      this.chat.jump = null;
      if (this.chatRoom() === room) this.error = `Não foi possível carregar as mensagens: ${e}`;
    } finally {
      chat.loading = false;
      animating();
    }
    // Still looking for a reply's original: it came in this page, or the next older one may have it.
    const jump = this.chat.jump;
    if (loaded && jump && jump.room === room) {
      if (chat.messages.some((m) => m.id === jump.id)) {
        this.chat.jump = null;
        this.jumpToMessage(jump.id);
      } else if (chat.has_more) void this.loadChat(room, true);
      else {
        this.chat.jump = null;
        hooks.toast?.('info', 'A mensagem original não está mais no histórico.');
      }
    }
  }

  /** Brings `id` into view and lights it up; older pages are loaded until it shows up (`jump_to_message`). */
  jumpToMessage(id: string) {
    const room = this.chatRoom();
    if (!room) return;
    const chat = this.chat.rooms[room];
    if (!chat) return;
    if (chat.messages.some((m) => m.id === id)) {
      this.chat.stick = false;
      this.chat.flash = { id, at: performance.now() };
      this.chat.scroll_to = id;
      animating();
    } else if (chat.has_more) {
      this.chat.jump = { room, id };
      void this.loadChat(room, true);
    } else hooks.toast?.('info', 'A mensagem original não está mais no histórico.');
  }

  /** The chat part of a room event; true when it was one. */
  chatEvent(groupId: string, event: RoomEvent): boolean {
    const me = this.me() ?? '';
    const room = event.channel_id ? `${groupId}/${event.channel_id}` : groupId;
    const chat = this.chat.rooms[room];
    switch (event.type) {
      case 'message.created': {
        const message = event.message;
        if (!message) return true;
        const typing = this.chat.typing[room];
        if (typing) delete typing[message.author_id];
        if (message.author_id !== me) {
          if (hooks.messageAlert) hooks.messageAlert(room, message);
          else if (!(this.chatRoom() === room && this.window_active)) this.chat.unread[room] = (this.chat.unread[room] ?? 0) + 1;
        } else hooks.chatSeen?.(room, message.created_at);
        if (chat?.loaded) {
          if (message.nonce) chat.pending = chat.pending.filter((p) => p.nonce !== message.nonce);
          if (event.trimmed.length) chat.messages = chat.messages.filter((m) => !event.trimmed.includes(m.id));
          chat.total = event.total ?? chat.total + 1;
          if (!chat.messages.some((m) => m.id === message.id)) chat.messages.push(message);
        }
        return true;
      }
      case 'message.updated':
        if (event.message && chat) {
          const i = chat.messages.findIndex((m) => m.id === event.message!.id);
          if (i >= 0) chat.messages[i] = event.message;
        }
        return true;
      case 'message.deleted':
        if (event.message_id && chat) {
          const id = event.message_id;
          chat.messages = chat.messages.filter((m) => m.id !== id).map((m) => (m.reply_to === id ? { ...m, reply: null } : m));
          chat.total = event.total ?? Math.max(0, chat.total - 1);
        }
        // An edit or reply aimed at it has nothing left to aim at.
        if (event.message_id && this.chat.editing === event.message_id) this.cancelEdit();
        if (event.message_id && this.chat.replying?.message === event.message_id) this.chat.replying = null;
        return true;
      case 'reactions.updated':
        if (event.message_id && chat) {
          const m = chat.messages.find((m) => m.id === event.message_id);
          if (m) m.reactions = event.reactions ?? [];
        }
        return true;
      case 'typing':
        if (event.user_id && event.user_id !== me) {
          if (!this.chat.typing[room]) this.chat.typing[room] = {};
          this.chat.typing[room][event.user_id] = performance.now();
        }
        return true;
    }
    return false;
  }

  tickChat(dt: number, m: number | null) {
    this.chat.picker_anim = approach(this.chat.picker_anim, this.chat.picker ? 1 : 0, 18, dt, m);
    const now = performance.now();
    const flash = this.chat.flash;
    if (flash) {
      if (now - flash.at < FLASH_MS) animating();
      else this.chat.flash = null;
    }
    for (const typing of Object.values(this.chat.typing)) {
      for (const [user, at] of Object.entries(typing)) if (now - at >= TYPING_SHOWN) delete typing[user];
    }
  }

  nextNonce(): string {
    this.chat.seq += 1;
    return `${Date.now()}-${this.chat.seq}`;
  }

  /** Who can be mentioned in the open chat: the group's members (or the friend of a
   * private conversation), you aside (`chat_people`). */
  chatPeople(): Person[] {
    const me = this.me() ?? '';
    return (this.selected?.members ?? [])
      .filter((m) => m.id !== me)
      .map((m) => ({ id: m.id, name: m.display_name, username: m.username }));
  }

  /** The draft as it goes out: shortcodes as emojis and "@Name" as ids; null (with a toast)
   * when it is over the limit. */
  encodedDraft(): string | null {
    const text = encodeMentions(replaceShortcodes(this.chat.draft.trim()), this.chatPeople());
    if ([...text].length > MAX_MESSAGE) {
      hooks.toast?.('error', `A mensagem pode ter até ${MAX_MESSAGE} caracteres.`);
      return null;
    }
    return text;
  }

  /** Leaves the edit without saving, giving back the draft it replaced (`cancel_edit`). */
  cancelEdit() {
    if (this.chat.editing == null) return;
    this.chat.editing = null;
    this.chat.draft = this.chat.edit_backup ?? '';
    this.chat.edit_backup = null;
  }

  /** Up arrow in an empty composer edits your last message (`edit_last_message`); false when
   * there is none. */
  editLastMessage(): boolean {
    const room = this.chatRoom();
    if (!room) return false;
    const me = this.me() ?? '';
    const last = [...(this.chat.rooms[room]?.messages ?? [])].reverse().find((m) => m.author_id === me && m.content !== '');
    if (!last) return false;
    hooks.startEdit?.(last.id);
    return true;
  }

  /** Saves the edit of `id`; an emptied message is deleted, like on Discord (`send_chat`). */
  private saveEdit(room: string, id: string, text: string) {
    const chat = this.chat.rooms[room];
    const original = chat?.messages.find((m) => m.id === id);
    const fail = (e: unknown) => hooks.toast?.('error', friendly(String(e)));
    if (text === '' && !original?.gif) {
      if (chat) chat.messages = chat.messages.filter((m) => m.id !== id);
      this.chat.delete_armed = null;
      invoke('api_delete_message', { room, id }).catch(fail);
    } else if (original && original.content !== text) {
      original.content = text;
      original.edited_at = Date.now();
      invoke('api_edit_message', { room, id, content: text }).catch(fail);
    }
    this.chat.draft = this.chat.edit_backup ?? '';
    this.chat.edit_backup = null;
  }

  private slash(room: string): boolean {
    if (this.chat.editing) return false;
    const result = runSlash(this.chat.draft);
    if (!result) return false;
    if (result.kind === 'send') {
      this.chat.draft = result.text;
      return false;
    }
    this.chat.draft = '';
    if (result.kind === 'gif') hooks.openGifSearch?.(result.query);
    else if (result.kind === 'dnd') {
      this.setDnd(60);
      hooks.toast?.('info', 'Não perturbe ligado por 1 hora.');
    } else {
      this.muteRoom(room, null);
      hooks.toast?.('info', 'Conversa silenciada.');
    }
    return true;
  }

  async sendChat() {
    const room = this.chatRoom();
    if (!room || !this.chatWritable()) return;
    if (this.slash(room)) return;
    if (!emojisLoaded() && this.chat.draft.includes(':')) await ensureEmojis().catch(() => []);
    const text = this.encodedDraft();
    if (text == null) return;
    const editing = this.chat.editing;
    if (editing) {
      this.chat.editing = null;
      this.saveEdit(room, editing, text);
      return;
    }
    // Attached pictures go out with the text (the first one carries it).
    if (hooks.sendPictures?.(room, text)) return;
    if (!text) return;
    const reply = this.chat.replying?.room === room ? this.chat.replying : null;
    this.chat.replying = null;
    const nonce = this.nextNonce();
    const chat = this.roomChat(room);
    chat.pending.push({ nonce, content: text, gif: null, failed: null, reply_to: reply?.message ?? null, reply_ping: reply?.ping });
    this.chat.draft = '';
    this.chat.stick = true;
    this.chat.typing_sent = 0;
    this.chat.divider = null;
    this.markReadNow(room);
    await this.deliver(room, nonce);
  }

  private async deliver(room: string, nonce: string) {
    const chat = this.roomChat(room);
    const pending = chat.pending.find((p) => p.nonce === nonce);
    if (!pending) return;
    const reply = pending.reply_to ? [pending.reply_to, pending.reply_ping ?? true] : null;
    try {
      const message = await invoke<ChatMessage>('api_send_message', { room, content: pending.content, gif: null, nonce, reply });
      chat.pending = chat.pending.filter((p) => p.nonce !== nonce);
      if (!chat.messages.some((m) => m.id === message.id)) chat.messages.push(message);
    } catch (e) {
      const p = chat.pending.find((p) => p.nonce === nonce);
      if (p) p.failed = friendly(String(e));
    }
  }

  retrySend(room: string, nonce: string) {
    const pending = this.chat.rooms[room]?.pending.find((p) => p.nonce === nonce);
    if (!pending) return;
    pending.failed = null;
    this.chat.stick = true;
    void this.deliver(room, nonce);
  }

  noteTyping() {
    const room = this.chatRoom();
    if (!room || !this.chatWritable() || !this.chat.draft.trim() || this.chat.editing) return;
    if (performance.now() - this.chat.typing_sent < 6000) return;
    this.chat.typing_sent = performance.now();
    void invoke('api_typing', { room }).catch(() => {});
  }

  displayName(userId: string): string {
    if (this.me() === userId) return 'Você';
    return (
      this.selected?.members.find((m) => m.id === userId)?.display_name ??
      this.friend(userId)?.user.display_name ??
      'Alguém'
    );
  }
}

// ---- sounds ------------------------------------------------------------------------

const SOUND_EVENTS: Record<string, number> = {
  'ScreenShareStarted.mp3': 0,
  'SomeoneStartedWatchingYourStream.mp3': 1,
  'SomeoneStoppedWatchingYourStream.mp3': 2,
  'FixedAStream.mp3': 3,
  'RecebeuMensagem.mp3': 4,
};

const sounds = new Map<string, HTMLAudioElement>();

export function playSound(name: string, settings: Settings) {
  if (!settings.sounds) return;
  const bit = SOUND_EVENTS[name];
  if (bit != null && !(settings.sound_events & (1 << bit))) return;
  const volume = name === 'RecebeuMensagem.mp3' ? settings.message_volume ?? settings.sound_volume : settings.sound_volume;
  let audio = sounds.get(name);
  if (!audio) sounds.set(name, (audio = new Audio(`/sfx/${name}`)));
  audio.volume = Math.min(1, Math.max(0, volume / 100));
  audio.currentTime = 0;
  void audio.play().catch(() => {});
}


let pingAudioCtx: AudioContext | null = null;

/** Plays a soft two-tone harmonic sonar chime when a viewer pings a stream. */
export function playPingSound(settings: Settings) {
  if (!settings.sounds) return;
  const vol = Math.min(1, Math.max(0, (settings.sound_volume ?? 80) / 100)) * 0.22;
  if (vol <= 0.001) return;
  try {
    const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!Ctx) return;
    if (!pingAudioCtx) pingAudioCtx = new Ctx();
    if (pingAudioCtx.state === 'suspended') void pingAudioCtx.resume();
    const now = pingAudioCtx.currentTime;
    const osc1 = pingAudioCtx.createOscillator();
    const osc2 = pingAudioCtx.createOscillator();
    const gain = pingAudioCtx.createGain();
    osc1.type = 'sine';
    osc2.type = 'sine';
    osc1.frequency.setValueAtTime(880, now);
    osc2.frequency.setValueAtTime(1318.5, now + 0.045);
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.linearRampToValueAtTime(vol, now + 0.012);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.24);
    osc1.connect(gain);
    osc2.connect(gain);
    gain.connect(pingAudioCtx.destination);
    osc1.start(now);
    osc2.start(now + 0.045);
    osc1.stop(now + 0.25);
    osc2.stop(now + 0.25);
  } catch {
    // Ignore audio context errors on restricted autoplay
  }
}

export const app = new App();
export { seconds };
