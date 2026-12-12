import { getContext, setContext, untrack } from 'svelte';
import { app, flashMs } from '../../state.svelte';
import { clock } from '../../anim.svelte';
import { contentSolid, readableName } from '../../theme';
import { appFont } from '../../fonts';
import { findLinks, isJumbo, renderMentions } from '../../chatText';
import { parseMarkup, plainPreview } from '../../markup';
import type { User } from '../../types';
import { dayKey, stampsOf } from '../../chat/dates';
import { flashAmount } from '../../chat/layout';
import { createLooks, previewText, shown, type LookTools, type Shown } from '../../chat/look';
import { buildRows, firstNewId, type Row } from '../../chat/rows';

export const mentionGold = 0xf0b232;
const defaultReactions = ['👍', '❤️', '😂'];
const tools: LookTools = { renderMentions, findLinks, isJumbo, parseMarkup, plainPreview, stampsOf };
const scopeKey = Symbol('chatScope');

export class ChatScope {
  #room: () => string;
  #narrow: () => boolean;
  #looks = createLooks(tools);
  #rowCache = new Map<string, Row>();
  #readableCache = new Map<string, number>();
  #hoverFlagged: string | null = null;

  palette = $derived(app.palette);
  bodyFont = $derived(appFont(app.settings.app_font));
  style = $derived(Math.min(app.settings.chat_style, 2));
  chat = $derived(app.chat.rooms[this.room]);
  me = $derived(app.account.me() ?? '');
  canModerate = $derived(!!app.rooms.selected && app.rooms.selected.kind !== 'dm' && (app.account.myRole() ?? 'member') !== 'member');
  writable = $derived(app.rooms.chatWritable());
  channel = $derived(app.rooms.currentTextChannel());
  quickReactions = $derived([...new Set([...app.settings.recent_emojis, ...defaultReactions])].slice(0, 3));
  memberMap = $derived(new Map((app.rooms.selected?.members ?? []).map((m) => [m.id, m])));
  byId = $derived(new Map((this.chat?.messages ?? []).map((m) => [m.id, m])));

  dividerId = $derived.by(() => {
    const divider = app.chat.divider;
    const chat = this.chat;
    if (!divider || divider.room !== this.room || !chat) return null;
    return firstNewId(chat.messages, divider.after, this.me);
  });

  rows = $derived.by((): Row[] => {
    const chat = this.chat;
    if (!chat) return [];
    const today = dayKey(new Date());
    const { list, next } = buildRows(chat.messages, (message) => this.#looks.lookOf(message, today, this.mentionName), this.dividerId, this.#rowCache);
    this.#rowCache = next;
    this.#looks.prune(next);
    return list;
  });

  hoverFlags = $state<Record<string, boolean>>({});
  revealed = $state(new Set<string>());
  copiedCode = $state<string | null>(null);

  constructor(room: () => string, narrow: () => boolean) {
    this.#room = room;
    this.#narrow = narrow;
    $effect.pre(() => {
      const id = app.chat.hovered;
      untrack(() => {
        if (this.#hoverFlagged && this.#hoverFlagged !== id) delete this.hoverFlags[this.#hoverFlagged];
        if (id) this.hoverFlags[id] = true;
        this.#hoverFlagged = id;
      });
    });
  }

  get room(): string {
    return this.#room();
  }

  get narrow(): boolean {
    return this.#narrow();
  }

  readableCached(color: number, background: number): number {
    const key = `${color}|${background}`;
    let value = this.#readableCache.get(key);
    if (value === undefined) {
      if (this.#readableCache.size > 500) this.#readableCache.clear();
      this.#readableCache.set(key, (value = readableName(color, background)));
    }
    return value;
  }

  mentionName = (user: string): string | null => {
    if (app.account.me() === user) return app.account.user?.display_name ?? null;
    const member = this.memberMap.get(user);
    if (member) return member.display_name;
    for (const g of Object.values(app.rooms.groupCache)) {
      const m = g.members.find((m) => m.id === user);
      if (m) return m.display_name;
    }
    const known =
      app.friends.friend(user)?.user ??
      [...app.friends.list.incoming, ...app.friends.list.outgoing].find((r) => r.user.id === user)?.user;
    return known?.display_name ?? null;
  };

  shown(content: string): Shown {
    return shown(content, this.mentionName, tools);
  }

  previewText(content: string): string {
    return previewText(content, this.mentionName, tools);
  }

  /** Name, font, color and avatar decoration of anyone (`person_look`). */
  personLook(userId: string, profile: User | null | undefined) {
    const p = this.palette;
    const member = this.memberMap.get(userId);
    const source = member ?? profile;
    const name = source?.display_name ?? 'Alguém';
    const font = source?.name_font ?? null;
    const decoration = source?.decoration ?? null;
    const isMe = app.account.me() === userId;
    const raw = isMe ? app.account.user?.name_color : member ? member.name_color : profile?.name_color;
    const color = raw != null ? this.readableCached(raw, contentSolid(p)) : p.text;
    return { name, font, color, decoration, version: source?.avatar_version ?? 0 };
  }

  /** The name of who wrote the message a pending one answers, for "Respondendo a" (`replied_name`). */
  repliedName(id: string | null): string | null {
    const message = id ? this.byId.get(id) : undefined;
    return message ? (this.mentionName(message.author_id) ?? message.author?.display_name ?? null) : null;
  }

  /** How lit a jumped-to message is, 1 to 0, or null when it is not the one (`message_row`'s `flash`). */
  flashGlow(id: string): number | null {
    const flash = app.chat.flash;
    if (!flash || flash.id !== id) return null;
    void clock.t;
    return flashAmount(performance.now() - flash.at, flashMs);
  }

  artClock(hovered: boolean): number {
    return app.motion.artT(hovered, hovered || !app.settings.still_art ? clock.t : -1);
  }

  reveal(key: string) {
    this.revealed = new Set(this.revealed).add(key);
  }

  copyCode(key: string, text: string) {
    void navigator.clipboard.writeText(text).catch(() => {});
    this.copiedCode = key;
    setTimeout(() => this.copiedCode === key && (this.copiedCode = null), 1500);
  }
}

export function provideChatScope(room: () => string, narrow: () => boolean): ChatScope {
  return setContext(scopeKey, new ChatScope(room, narrow));
}

export function chatScope(): ChatScope {
  return getContext<ChatScope>(scopeKey);
}
