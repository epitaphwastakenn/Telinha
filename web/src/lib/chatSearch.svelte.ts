import { invoke } from './api';
import { mentionName } from './alerts.svelte';
import { findLinks, fold, mentionsUser, renderMentions } from './chatText';
import { plainPreview } from './markup';
import { app } from './state.svelte';
import { toast } from './toasts.svelte';
import type { ChatMessage, MessagePage } from './types';

export type SearchFilter = 'image' | 'link' | 'mention' | null;

export interface SearchHit {
  message: ChatMessage;
  pieces: { text: string; lit: boolean }[];
}

const shownMax = 120;
const lead = 40;
const snippetMax = 170;
const cacheFor = 300_000;
const cachesKept = 4;
const publishEvery = 250;

const plainCache = new WeakMap<ChatMessage, { text: string; folded: string }>();

function plainText(message: ChatMessage): { text: string; folded: string } {
  const known = plainCache.get(message);
  if (known) return known;
  const rendered = renderMentions(message.content, mentionName)[0];
  const text = plainPreview(rendered, findLinks(rendered)).replace(/\s+/g, ' ').trim();
  const entry = { text, folded: fold(text) };
  plainCache.set(message, entry);
  return entry;
}

function parseQuery(query: string) {
  const terms: string[] = [];
  let author: string | null = null;
  for (const word of query.trim().split(/\s+/)) {
    if (!word) continue;
    if (word.toLowerCase().startsWith('de:') && word.length > 3) author = fold(word.slice(3));
    else terms.push(fold(word));
  }
  return { terms, author };
}

function matchedBy(message: ChatMessage, author: string): boolean {
  const name = fold(message.author?.display_name ?? mentionName(message.author_id) ?? '');
  return name.includes(author) || fold(message.author?.username ?? '').includes(author);
}

function piecesOf(text: string, whole: string, terms: string[]): { text: string; lit: boolean }[] {
  const chars = [...text];
  let folded = whole;
  let place: number[] | null = null;
  if (whole.length !== text.length || chars.length !== text.length) {
    folded = '';
    place = [];
    for (let i = 0; i < chars.length; i++) {
      const unit = fold(chars[i]);
      folded += unit;
      for (let k = 0; k < unit.length; k++) place.push(i);
    }
  }
  const lit = new Array<boolean>(chars.length).fill(false);
  let first = -1;
  for (const term of terms) {
    for (let at = folded.indexOf(term); at >= 0; at = folded.indexOf(term, at + term.length)) {
      const start = place ? place[at] : at;
      const end = place ? place[at + term.length - 1] : at + term.length - 1;
      for (let i = start; i <= end; i++) lit[i] = true;
      if (first < 0 || start < first) first = start;
    }
  }
  const from = Math.max(first - lead, 0);
  const to = Math.min(from + snippetMax, chars.length);
  const pieces: { text: string; lit: boolean }[] = [];
  for (let i = from; i < to; i++) {
    const last = pieces[pieces.length - 1];
    if (last && last.lit === lit[i]) last.text += chars[i];
    else pieces.push({ text: chars[i], lit: lit[i] });
  }
  if (from > 0) pieces.unshift({ text: '…', lit: false });
  if (to < chars.length) pieces.push({ text: '…', lit: false });
  return pieces;
}

class ChatSearch {
  open = $state(false);
  room = $state<string | null>(null);
  query = $state('');
  filter = $state<SearchFilter>(null);
  chosen = $state(0);
  loading = $state(false);
  archive = $state.raw<ChatMessage[]>([]);
  focusCount = $state(0);
  private caches = new Map<string, { messages: ChatMessage[]; at: number }>();
  private run = 0;

  active = $derived(this.query.trim().length > 0 || this.filter != null);

  hits = $derived.by((): { list: SearchHit[]; total: number } => {
    const room = this.room;
    if (!this.open || !room || !this.active) return { list: [], total: 0 };
    const { terms, author } = parseQuery(this.query);
    const me = app.account.me() ?? '';
    const live = app.chat.rooms[room]?.messages ?? [];
    const byId = new Map<string, ChatMessage>();
    for (const message of this.archive) byId.set(message.id, message);
    for (const message of live) byId.set(message.id, message);
    const sorted = [...byId.values()].sort((a, b) => b.created_at - a.created_at);
    const list: SearchHit[] = [];
    let total = 0;
    for (const message of sorted) {
      if (this.filter === 'image' && !message.image && !message.gif) continue;
      if (this.filter === 'link' && findLinks(message.content).length === 0) continue;
      if (this.filter === 'mention' && !mentionsUser(message.content, me) && message.reply?.author_id !== me) continue;
      if (author && !matchedBy(message, author)) continue;
      const { text, folded } = plainText(message);
      if (!terms.every((term) => folded.includes(term))) continue;
      total += 1;
      if (list.length < shownMax) list.push({ message, pieces: piecesOf(text, folded, terms) });
    }
    return { list, total };
  });

  show(room: string) {
    if (this.room !== room) {
      this.query = '';
      this.filter = null;
      this.archive = this.caches.get(room)?.messages ?? [];
    }
    this.room = room;
    this.open = true;
    this.chosen = 0;
    this.focusCount += 1;
  }

  close() {
    this.open = false;
    this.run += 1;
    this.loading = false;
  }

  changed() {
    this.chosen = 0;
    if (this.active && this.room) void this.load(this.room);
  }

  private async load(room: string) {
    const cached = this.caches.get(room);
    if (cached && Date.now() - cached.at < cacheFor) {
      this.caches.delete(room);
      this.caches.set(room, cached);
      this.archive = cached.messages;
      return;
    }
    if (this.loading) return;
    const run = ++this.run;
    this.loading = true;
    const pages: ChatMessage[][] = [];
    let before: [number, string] | null = null;
    let shown = 0;
    try {
      while (true) {
        const page: MessagePage = await invoke<MessagePage>('api_messages', { room, before });
        if (run !== this.run) return;
        pages.unshift(page.messages);
        const first = page.messages[0];
        if (!page.has_more || !first) break;
        if (Date.now() - shown >= publishEvery) {
          shown = Date.now();
          this.archive = pages.flat();
        }
        before = [first.created_at, first.id];
      }
      const found = pages.flat();
      this.archive = found;
      this.caches.delete(room);
      this.caches.set(room, { messages: found, at: Date.now() });
      while (this.caches.size > cachesKept) this.caches.delete(this.caches.keys().next().value as string);
    } catch (e) {
      if (run === this.run) toast('error', `Não foi possível buscar: ${e}`);
    } finally {
      if (run === this.run) this.loading = false;
    }
  }

  move(by: number) {
    const count = this.hits.list.length;
    if (count > 0) this.chosen = (this.chosen + by + count) % count;
  }

  pick(index: number) {
    const hit = this.hits.list[index];
    if (!hit) return;
    this.chosen = index;
    app.chat.jumpToMessage(hit.message.id);
  }
}

export const chatSearch = new ChatSearch();
