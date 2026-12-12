import { invoke } from './api';
import { mentionsUser } from './chatText';
import { animating } from './anim.svelte';
import { untrack } from 'svelte';
import { app, channelsOf, hooks } from './state.svelte';
import type { ChatMessage, Group, MessagePage } from './types';

const recentMax = 12;
const saveDelay = 1500;
const draftDelay = 350;
const concurrency = 3;

export function readStore<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}

export function writeStore(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    return;
  }
}

async function eachLimited<T>(items: T[], run: (item: T) => Promise<void>) {
  let next = 0;
  const worker = async () => {
    while (next < items.length) await run(items[next++]).catch(() => {});
  };
  await Promise.all(Array.from({ length: concurrency }, worker));
}

export function pingsMe(message: ChatMessage): boolean {
  const me = app.account.me();
  if (!me) return false;
  return mentionsUser(message.content, me) || (message.reply_ping && message.reply?.author_id === me);
}

class ChatMemory {
  recent = $state<string[]>([]);
  private seen: Record<string, number> = {};
  private seenAtBoot: Record<string, number> = {};
  private user: string | null = null;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private draftTimer: ReturnType<typeof setTimeout> | null = null;
  private draftRoom: string | null = null;
  private watching = false;
  private run = 0;

  private key(kind: string) {
    return `telinha.${kind}.${this.user}`;
  }

  begin() {
    const user = app.account.me();
    if (!user || user === this.user) return;
    this.user = user;
    this.seen = readStore(this.key('seen'), {});
    this.seenAtBoot = { ...this.seen };
    this.recent = readStore(this.key('recent'), []);
    const drafts = readStore<Record<string, string>>(this.key('drafts'), {});
    app.chat.drafts = { ...drafts, ...app.chat.drafts };
    if (this.watching) return;
    this.watching = true;
    addEventListener('pagehide', () => this.saveDrafts());
    $effect.root(() => {
      $effect(() => {
        const open = app.chat.draftRoom;
        void app.chat.draft;
        void app.chat.editing;
        for (const room in app.chat.drafts) void app.chat.drafts[room];
        untrack(() => {
          if (open === this.draftRoom) return this.queueDrafts();
          this.draftRoom = open;
          this.saveDrafts();
        });
      });
    });
  }

  private queueDrafts() {
    if (this.draftTimer) clearTimeout(this.draftTimer);
    this.draftTimer = setTimeout(() => this.saveDrafts(), draftDelay);
  }

  private saveDrafts() {
    if (this.draftTimer) clearTimeout(this.draftTimer);
    this.draftTimer = null;
    if (!this.user) return;
    const open = app.chat.draftRoom;
    const drafts = { ...$state.snapshot(app.chat.drafts) };
    if (open && app.chat.draft.trim() && !app.chat.editing) drafts[open] = app.chat.draft;
    writeStore(this.key('drafts'), drafts);
  }

  private schedule(save: () => void) {
    if (this.timer) clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.timer = null;
      save();
      this.saveSeen();
    }, saveDelay);
  }

  private saveSeen() {
    if (this.user) writeStore(this.key('seen'), this.seen);
  }

  seenAt(room: string): number | undefined {
    return this.seen[room];
  }

  note(room: string, at: number) {
    if (at <= (this.seen[room] ?? 0)) return;
    this.seen[room] = at;
    if (!this.timer) this.schedule(() => {});
  }

  noteLatest(room: string) {
    const chat = app.chat.rooms[room];
    const latest = chat?.messages[chat.messages.length - 1]?.created_at;
    if (latest != null) this.note(room, latest);
    else if (!chat?.loaded && app.chat.activeRoom() !== room) this.note(room, Date.now());
  }

  markUnread(room: string, id: string) {
    const messages = app.chat.rooms[room]?.messages ?? [];
    const at = messages.findIndex((m) => m.id === id);
    if (at < 0) return;
    const me = app.account.me();
    const after = messages.slice(at).filter((m) => m.author_id !== me);
    const since = messages[at].created_at - 1;
    this.seen[room] = since;
    this.saveSeen();
    app.chat.keptUnread = room;
    app.chat.unread[room] = Math.max(after.length, 1);
    const pings = after.filter(pingsMe).length;
    if (pings > 0) app.chat.mentions[room] = pings;
    app.chat.divider = { room, after: since };
  }

  visited(room: string) {
    this.recent = [room, ...this.recent.filter((r) => r !== room)].slice(0, recentMax);
    if (this.user) writeStore(this.key('recent'), this.recent);
  }

  async catchUpRoom(room: string, boot = false) {
    const me = app.account.me();
    if (!me) return;
    const page = await invoke<MessagePage>('api_messages', { room, before: null });
    const chat = app.chat.roomChat(room);
    if (app.account.me() !== me) return;
    const known = new Set(boot ? [] : chat.messages.map((m) => m.id));
    if (!chat.loading) {
      const current = new Set(chat.messages.map((m) => m.id));
      const oldest = page.messages[0]?.created_at ?? Infinity;
      const touches = page.messages.some((m) => current.has(m.id));
      const older = touches ? chat.messages.filter((m) => m.created_at < oldest) : [];
      chat.messages = [...older, ...page.messages];
      chat.hasMore = older.length > 0 ? chat.hasMore : page.has_more;
      chat.loaded = true;
      chat.total = page.total;
      chat.limit = page.limit;
      animating();
    }
    const latest = page.messages[page.messages.length - 1]?.created_at;
    if (latest == null) return;
    const seen = boot ? this.seenAtBoot[room] : this.seen[room];
    if (seen === undefined) return this.note(room, latest);
    const mine = page.messages.reduce((last, m) => (m.author_id === me ? Math.max(last, m.created_at) : last), 0);
    const since = Math.max(seen, mine);
    if (mine > seen) this.note(room, mine);
    const fresh = page.messages.filter((m) => m.author_id !== me && m.created_at > since && !known.has(m.id));
    if (fresh.length === 0) return;
    if (app.chat.activeRoom() === room && app.window.active) {
      app.chat.divider = { room, after: since };
      this.note(room, latest);
      return;
    }
    app.chat.unread[room] = (app.chat.unread[room] ?? 0) + fresh.length;
    const pings = fresh.filter(pingsMe).length;
    if (pings > 0) app.chat.mentions[room] = (app.chat.mentions[room] ?? 0) + pings;
  }

  async catchUpAll() {
    const run = ++this.run;
    const groups: Group[] = [];
    await eachLimited(app.account.groups.map((g) => g.id), async (id) => {
      const group = app.rooms.groupCache[id] ?? (await invoke<Group>('api_group', { id }));
      app.rooms.groupLoaded(group);
      groups.push(group);
    });
    if (run !== this.run) return;
    const rooms = [...app.friends.dmRooms, ...groups.flatMap((g) => channelsOf(g, false).map((c) => `${g.id}/${c.id}`))];
    await eachLimited(rooms, (room) => this.catchUpRoom(room, true));
  }

  async reconnected(id: string) {
    const group = app.rooms.groupCache[id];
    const rooms = group && group.kind !== 'dm' ? channelsOf(group, false).map((c) => `${id}/${c.id}`) : [id];
    await eachLimited(rooms.filter((room) => app.chat.rooms[room]?.loaded), (room) => this.catchUpRoom(room));
    if (group) void invoke<Group>('api_group', { id }).then((fresh) => app.rooms.groupLoaded(fresh)).catch(() => {});
  }
}

export const memory = new ChatMemory();

hooks.accountLoaded = () => {
  memory.begin();
  setTimeout(() => void memory.catchUpAll(), 500);
};
hooks.chatSeen = (room, at) => memory.note(room, at);
hooks.roomReconnected = (id) => void memory.reconnected(id);
hooks.roomVisited = (room) => memory.visited(room);
