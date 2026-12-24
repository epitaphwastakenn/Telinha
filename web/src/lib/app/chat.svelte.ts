import { animating, approach } from '../anim.svelte';
import { invoke } from '../api';
import { encodeMentions, type Person } from '../chatText';
import { emojisLoaded, ensureEmojis, replaceShortcodes } from '../emoji';
import { runSlash } from '../slash';
import type { ChatMessage, MessagePage, RoomEvent } from '../types';
import type { App } from './app.svelte';
import { lastOwnMessage, nonceOf, olderMerged, overLimit, withoutMessage } from './chatLogic';
import { flashMs, longRoom, maxMessage, messageLimit, openRoomKeeps, roomTrimFrom, roomTrimTo, typingShown } from './constants';
import { friendly } from './friendly';
import { inGroup, isDm } from './groups';
import { hooks } from './hooks';
import type { ChatPicker, RoomChat } from './types';

export class ChatStore {
  rooms = $state<Record<string, RoomChat>>({});
  draft = $state('');
  drafts = $state<Record<string, string>>({});
  divider = $state<{ room: string; after: number } | null>(null);
  keptUnread = $state<string | null>(null);
  draftRoom = $state<string | null>(null);
  stick = $state(true);
  editing = $state<string | null>(null);
  editBackup: string | null = null;
  hovered = $state<string | null>(null);
  deleteArmed = $state<string | null>(null);
  typing = $state<Record<string, Record<string, number>>>({});
  typingSent = 0;
  unread = $state<Record<string, number>>({});
  mentions = $state<Record<string, number>>({});
  picker = $state<ChatPicker>(null);
  pickerAnim = $state(0);
  dmHidden = $state(false);
  dmHiddenAnim = $state(0);
  seq = 0;
  replying = $state<{ room: string; message: string; ping: boolean } | null>(null);
  menuAnim = $state(0);
  flash = $state<{ id: string; at: number } | null>(null);
  /** A reply's original being looked for in older pages (`chat.jump`). */
  jump: { room: string; id: string } | null = null;
  /** The message the list should bring into view (`chat.scroll_to`), taken by the view. */
  scrollTo = $state<string | null>(null);
  /** Which `@name` / `:emoji` suggestion is chosen (`chat.suggest`). */
  suggest = $state(0);

  constructor(private app: App) {}

  groupUnread(groupId: string): number {
    let n = 0;
    for (const [key, v] of Object.entries(this.unread)) if (inGroup(key, groupId) && !this.app.account.isMuted(key)) n += v;
    return n;
  }

  groupMentions(groupId: string): number {
    let n = 0;
    for (const [key, v] of Object.entries(this.mentions)) if (key.startsWith(`${groupId}/`)) n += v;
    return n;
  }

  markReadNow(room: string) {
    if (this.keptUnread === room) this.keptUnread = null;
    this.markRead(room);
  }

  markGroupRead(groupId: string) {
    const rooms = Object.keys(this.unread).concat(Object.keys(this.mentions));
    for (const key of rooms) if (inGroup(key, groupId)) this.markReadNow(key);
  }

  markAllRead() {
    for (const key of Object.keys(this.unread).concat(Object.keys(this.mentions))) this.markReadNow(key);
  }

  hasDraft(room: string): boolean {
    return room !== this.draftRoom && !!this.drafts[room]?.trim();
  }

  dmUnread(room: string): number {
    return this.unread[room] ?? 0;
  }

  lastMessage(room: string): ChatMessage | undefined {
    const list = this.rooms[room]?.messages;
    return list?.[list.length - 1];
  }

  activeRoom(): string | null {
    const group = this.app.rooms.selected;
    if (!group) return null;
    if ((!isDm(group) && this.app.rooms.stageView && !this.stageChatOn()) || this.dmChatHidden()) return null;
    return this.draftRoom;
  }

  stageChatOn(): boolean {
    const { layout, settings } = this.app;
    return settings.stage_chat && !layout.mobile && !this.app.window.fullscreen && layout.columns.content + layout.columns.rightW >= 640;
  }

  toggleStageChat() {
    this.app.settings.stage_chat = !this.app.settings.stage_chat;
    this.app.saveSettings();
    this.stick = true;
    this.roomChanged();
  }

  dmLive(): boolean {
    if (hooks.dmLive) return hooks.dmLive();
    const g = this.app.rooms.selected;
    return !!g && isDm(g) && this.app.rooms.selectedStreams.length > 0;
  }

  dmChatHidden(): boolean {
    return this.dmHidden && this.dmLive();
  }

  roomChanged() {
    this.syncRoom();
  }

  syncRoom(): boolean {
    const room = this.app.rooms.openChatKey();
    const changed = this.draftRoom !== room;
    if (changed) {
      const old = this.draftRoom;
      if (old && this.draft.trim()) this.drafts[old] = this.draft;
      this.draft = (room && this.drafts[room]) || '';
      if (room) delete this.drafts[room];
      this.draftRoom = room;
      this.editing = null;
      this.picker = null;
      this.hovered = null;
      this.deleteArmed = null;
      this.stick = true;
      this.replying = null;
      this.jump = null;
      this.scrollTo = null;
      this.flash = null;
      this.divider = null;
      this.keptUnread = null;
      if (room) hooks.roomVisited?.(room);
    }
    const open = this.activeRoom();
    if (changed) this.trimRooms(open);
    if (open) {
      if (this.app.window.active) this.markRead(open);
      const c = this.rooms[open];
      if (!c || !(c.loaded || c.loading)) void this.load(open, false);
    }
    return changed;
  }

  trimRooms(keep: string | null) {
    for (const [room, chat] of Object.entries(this.rooms)) {
      if (room === keep || chat.loading || chat.messages.length <= roomTrimFrom) continue;
      chat.messages = chat.messages.slice(-roomTrimTo);
      chat.hasMore = true;
    }
  }

  private keepShort(room: string, chat: RoomChat) {
    const open = this.activeRoom() === room;
    if (chat.loading || chat.messages.length <= longRoom || this.mentions[room] || this.replying?.room === room) return;
    if (open && (!this.stick || this.editing)) return;
    chat.messages = chat.messages.slice(open ? -openRoomKeeps : -roomTrimTo);
    chat.hasMore = true;
  }

  markRead(room: string) {
    if (hooks.markRead) return hooks.markRead(room);
    if (this.unread[room]) delete this.unread[room];
    if (this.mentions[room]) delete this.mentions[room];
  }

  /** The chat of `room`, made empty the first time (read back through the state proxy). */
  roomChat(room: string): RoomChat {
    if (!this.rooms[room]) {
      this.rooms[room] = { messages: [], hasMore: false, loading: false, loaded: false, pending: [], total: 0, limit: 0 };
    }
    return this.rooms[room];
  }

  async load(room: string, older: boolean) {
    const chat = this.roomChat(room);
    if (chat.loading) return;
    const first = chat.messages[0];
    if (older && !first) return;
    chat.loading = true;
    let loaded = false;
    try {
      const page = await invoke<MessagePage>('api_messages', { room, before: older ? [first.created_at, first.id] : null });
      chat.hasMore = page.has_more;
      chat.loaded = true;
      chat.total = page.total;
      chat.limit = page.limit > 0 ? page.limit : messageLimit;
      if (older) chat.messages = olderMerged(chat.messages, page.messages);
      else chat.messages = page.messages;
      loaded = true;
    } catch (e) {
      console.error('loadChat', room, e);
      this.jump = null;
      if (this.activeRoom() === room) this.app.account.error = `Não foi possível carregar as mensagens: ${e}`;
    } finally {
      chat.loading = false;
      animating();
    }
    // Still looking for a reply's original: it came in this page, or the next older one may have it.
    const jump = this.jump;
    if (loaded && jump && jump.room === room) {
      if (chat.messages.some((m) => m.id === jump.id)) {
        this.jump = null;
        this.jumpToMessage(jump.id);
      } else if (chat.hasMore) void this.load(room, true);
      else {
        this.jump = null;
        hooks.toast?.('info', 'A mensagem original não está mais no histórico.');
      }
    }
  }

  /** Brings `id` into view and lights it up; older pages are loaded until it shows up (`jump_to_message`). */
  jumpToMessage(id: string) {
    const room = this.activeRoom();
    if (!room) return;
    const chat = this.rooms[room];
    if (!chat) return;
    if (chat.messages.some((m) => m.id === id)) {
      this.stick = false;
      this.flash = { id, at: performance.now() };
      this.scrollTo = id;
      animating();
    } else if (chat.hasMore) {
      this.jump = { room, id };
      void this.load(room, true);
    } else hooks.toast?.('info', 'A mensagem original não está mais no histórico.');
  }

  /** The chat part of a room event; true when it was one. */
  roomEvent(groupId: string, event: RoomEvent): boolean {
    const me = this.app.account.me() ?? '';
    const room = event.channel_id ? `${groupId}/${event.channel_id}` : groupId;
    const chat = this.rooms[room];
    switch (event.type) {
      case 'message.created': {
        const message = event.message;
        if (!message) return true;
        const typing = this.typing[room];
        if (typing) delete typing[message.author_id];
        if (message.author_id !== me) {
          if (hooks.messageAlert) hooks.messageAlert(room, message);
          else if (!(this.activeRoom() === room && this.app.window.active)) this.unread[room] = (this.unread[room] ?? 0) + 1;
        } else hooks.chatSeen?.(room, message.created_at);
        if (chat?.loaded) {
          if (message.nonce) chat.pending = chat.pending.filter((p) => p.nonce !== message.nonce);
          if (event.trimmed.length) chat.messages = chat.messages.filter((m) => !event.trimmed.includes(m.id));
          chat.total = event.total ?? chat.total + 1;
          if (!chat.messages.some((m) => m.id === message.id)) chat.messages.push(message);
          this.keepShort(room, chat);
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
          chat.messages = withoutMessage(chat.messages, event.message_id);
          chat.total = event.total ?? Math.max(0, chat.total - 1);
        }
        // An edit or reply aimed at it has nothing left to aim at.
        if (event.message_id && this.editing === event.message_id) this.cancelEdit();
        if (event.message_id && this.replying?.message === event.message_id) this.replying = null;
        return true;
      case 'reactions.updated':
        if (event.message_id && chat) {
          const m = chat.messages.find((m) => m.id === event.message_id);
          if (m) m.reactions = event.reactions ?? [];
        }
        return true;
      case 'typing':
        if (event.user_id && event.user_id !== me) {
          if (!this.typing[room]) this.typing[room] = {};
          this.typing[room][event.user_id] = performance.now();
          setTimeout(animating, typingShown + 20);
        }
        return true;
    }
    return false;
  }

  step(dt: number, m: number | null) {
    this.pickerAnim = approach(this.pickerAnim, this.picker ? 1 : 0, 18, dt, m);
    const now = performance.now();
    const flash = this.flash;
    if (flash) {
      if (now - flash.at < flashMs) animating();
      else this.flash = null;
    }
    for (const typing of Object.values(this.typing)) {
      for (const [user, at] of Object.entries(typing)) if (now - at >= typingShown) delete typing[user];
    }
  }

  nextNonce(): string {
    this.seq += 1;
    return nonceOf(Date.now(), this.seq);
  }

  /** Who can be mentioned in the open chat: the group's members (or the friend of a
   * private conversation), you aside (`chat_people`). */
  people(): Person[] {
    const me = this.app.account.me() ?? '';
    return (this.app.rooms.selected?.members ?? [])
      .filter((m) => m.id !== me)
      .map((m) => ({ id: m.id, name: m.display_name, username: m.username }));
  }

  /** The draft as it goes out: shortcodes as emojis and "@Name" as ids; null (with a toast)
   * when it is over the limit. */
  encodedDraft(): string | null {
    const text = encodeMentions(replaceShortcodes(this.draft.trim()), this.people());
    if (overLimit(text, maxMessage)) {
      hooks.toast?.('error', `A mensagem pode ter até ${maxMessage} caracteres.`);
      return null;
    }
    return text;
  }

  /** Leaves the edit without saving, giving back the draft it replaced (`cancel_edit`). */
  cancelEdit() {
    if (this.editing == null) return;
    this.editing = null;
    this.draft = this.editBackup ?? '';
    this.editBackup = null;
  }

  /** Up arrow in an empty composer edits your last message (`edit_last_message`); false when
   * there is none. */
  editLastMessage(): boolean {
    const room = this.activeRoom();
    if (!room) return false;
    const me = this.app.account.me() ?? '';
    const last = lastOwnMessage(this.rooms[room]?.messages ?? [], me);
    if (!last) return false;
    hooks.startEdit?.(last.id);
    return true;
  }

  /** Saves the edit of `id`; an emptied message is deleted, like on Discord (`send_chat`). */
  private saveEdit(room: string, id: string, text: string) {
    const chat = this.rooms[room];
    const original = chat?.messages.find((m) => m.id === id);
    const fail = (e: unknown) => hooks.toast?.('error', friendly(String(e)));
    if (text === '' && !original?.gif) {
      if (chat) chat.messages = chat.messages.filter((m) => m.id !== id);
      this.deleteArmed = null;
      invoke('api_delete_message', { room, id }).catch(fail);
    } else if (original && original.content !== text) {
      original.content = text;
      original.edited_at = Date.now();
      invoke('api_edit_message', { room, id, content: text }).catch(fail);
    }
    this.draft = this.editBackup ?? '';
    this.editBackup = null;
  }

  private slash(room: string): boolean {
    if (this.editing) return false;
    const result = runSlash(this.draft);
    if (!result) return false;
    if (result.kind === 'send') {
      this.draft = result.text;
      return false;
    }
    this.draft = '';
    if (result.kind === 'gif') hooks.openGifSearch?.(result.query);
    else if (result.kind === 'dnd') {
      this.app.account.setDnd(60);
      hooks.toast?.('info', 'Não perturbe ligado por 1 hora.');
    } else {
      this.app.account.muteRoom(room, null);
      hooks.toast?.('info', 'Conversa silenciada.');
    }
    return true;
  }

  async send() {
    const room = this.activeRoom();
    if (!room || !this.app.rooms.chatWritable()) return;
    if (this.slash(room)) return;
    if (!emojisLoaded() && this.draft.includes(':')) await ensureEmojis().catch(() => []);
    const text = this.encodedDraft();
    if (text == null) return;
    const editing = this.editing;
    if (editing) {
      this.editing = null;
      this.saveEdit(room, editing, text);
      return;
    }
    // Attached pictures go out with the text (the first one carries it).
    if (hooks.sendPictures?.(room, text)) return;
    if (!text) return;
    const reply = this.replying?.room === room ? this.replying : null;
    this.replying = null;
    const nonce = this.nextNonce();
    const chat = this.roomChat(room);
    chat.pending.push({ nonce, content: text, gif: null, failed: null, replyTo: reply?.message ?? null, replyPing: reply?.ping });
    this.draft = '';
    this.stick = true;
    this.typingSent = 0;
    this.divider = null;
    this.markReadNow(room);
    await this.deliver(room, nonce);
  }

  private async deliver(room: string, nonce: string) {
    const chat = this.roomChat(room);
    const pending = chat.pending.find((p) => p.nonce === nonce);
    if (!pending) return;
    const reply = pending.replyTo ? [pending.replyTo, pending.replyPing ?? true] : null;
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
    const pending = this.rooms[room]?.pending.find((p) => p.nonce === nonce);
    if (!pending) return;
    pending.failed = null;
    this.stick = true;
    void this.deliver(room, nonce);
  }

  noteTyping() {
    const room = this.activeRoom();
    if (!room || !this.app.rooms.chatWritable() || !this.draft.trim() || this.editing) return;
    if (performance.now() - this.typingSent < 6000) return;
    this.typingSent = performance.now();
    void invoke('api_typing', { room }).catch(() => {});
  }
}
