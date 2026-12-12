import { messagePreview, openRoom, roomTitle } from './alerts.svelte';
import { memory, pingsMe, readStore, writeStore } from './chatMemory.svelte';
import { app, hooks, playSound } from './state.svelte';
import { invoke } from './api';
import { toast } from './toasts.svelte';
import type { ChatMessage } from './types';

export interface InboxEntry {
  room: string;
  id: string;
  author_id: string;
  author_name: string;
  avatar_version: number;
  text: string;
  created_at: number;
}

const mentionsShown = 60;
const savedMax = 200;
const jumpDelay = 150;
const reminderTick = 20_000;

export interface Reminder extends InboxEntry {
  at: number;
}

function entryOf(room: string, message: ChatMessage): InboxEntry {
  return { room, id: message.id, author_id: message.author_id, author_name: message.author?.display_name ?? app.account.displayName(message.author_id), avatar_version: message.author?.avatar_version ?? 0, text: messagePreview(message), created_at: message.created_at };
}

class Inbox {
  open = $state(false);
  tab = $state<'mentions' | 'saved' | 'reminders'>('mentions');
  saved = $state<InboxEntry[]>([]);
  reminders = $state<Reminder[]>([]);
  private user: string | null = null;

  mentions = $derived.by((): InboxEntry[] => {
    if (!this.open) return [];
    const me = app.account.me();
    const found: InboxEntry[] = [];
    for (const [room, chat] of Object.entries(app.chat.rooms)) {
      for (const message of chat.messages) if (message.author_id !== me && pingsMe(message)) found.push(entryOf(room, message));
    }
    return found.sort((a, b) => b.created_at - a.created_at).slice(0, mentionsShown);
  });

  unread = $derived(Object.values(app.chat.mentions).reduce((sum, count) => sum + count, 0));

  begin() {
    const user = app.account.me();
    if (!user || user === this.user) return;
    this.user = user;
    this.saved = readStore(`telinha.saved.${user}`, []);
    this.reminders = readStore(`telinha.reminders.${user}`, []);
    setInterval(() => this.fire(), reminderTick);
    setTimeout(() => this.fire(), 3000);
  }

  private storeReminders() {
    if (this.user) writeStore(`telinha.reminders.${this.user}`, $state.snapshot(this.reminders));
  }

  remind(room: string, id: string, at: number) {
    const message = app.chat.rooms[room]?.messages.find((m) => m.id === id);
    if (!message) return;
    this.reminders = [...this.reminders.filter((r) => r.id !== id), { ...entryOf(room, message), at }].sort((a, b) => a.at - b.at);
    this.storeReminders();
    const when = new Date(at);
    const clock = `${String(when.getHours()).padStart(2, '0')}:${String(when.getMinutes()).padStart(2, '0')}`;
    toast('success', `Vou lembrar você às ${clock}.`);
  }

  dropReminder(id: string) {
    this.reminders = this.reminders.filter((r) => r.id !== id);
    this.storeReminders();
  }

  private fire() {
    const now = Date.now();
    const due = this.reminders.filter((r) => r.at <= now);
    if (due.length === 0) return;
    this.reminders = this.reminders.filter((r) => r.at > now);
    this.storeReminders();
    for (const reminder of due) {
      playSound('RecebeuMensagem.mp3', app.settings);
      const hidden = app.rooms.sharing && app.settings.share_hide_previews;
      const body = hidden ? 'Você pediu para ser lembrado de uma mensagem.' : `${reminder.author_name}: ${reminder.text}`;
      if (app.window.active) toast('info', `Lembrete · ${body}`);
      else void invoke('notify_show', { room: reminder.room, title: 'Lembrete do Telinha', body, avatar: null }).catch(() => {});
    }
  }

  private store() {
    if (this.user) writeStore(`telinha.saved.${this.user}`, $state.snapshot(this.saved));
  }

  isSaved(id: string): boolean {
    return this.saved.some((entry) => entry.id === id);
  }

  toggleSaved(room: string, id: string) {
    if (this.isSaved(id)) {
      this.saved = this.saved.filter((entry) => entry.id !== id);
      this.store();
      return;
    }
    const message = app.chat.rooms[room]?.messages.find((m) => m.id === id);
    if (!message) return;
    this.saved = [entryOf(room, message), ...this.saved].slice(0, savedMax);
    this.store();
    toast('success', 'Mensagem salva. Ela fica na caixa de entrada.');
  }

  isNew(entry: InboxEntry): boolean {
    return !!app.chat.mentions[entry.room] && entry.created_at > (memory.seenAt(entry.room) ?? 0);
  }

  title(entry: InboxEntry): string {
    return roomTitle(entry.room);
  }

  toggle() {
    this.open = !this.open;
  }

  jump(entry: InboxEntry) {
    this.open = false;
    openRoom(entry.room);
    setTimeout(() => app.chat.jumpToMessage(entry.id), jumpDelay);
  }

  readAll() {
    for (const room of Object.keys(app.chat.mentions)) app.chat.markReadNow(room);
  }
}

export const inbox = new Inbox();

const started = hooks.accountLoaded;
hooks.accountLoaded = () => {
  started?.();
  inbox.begin();
};
