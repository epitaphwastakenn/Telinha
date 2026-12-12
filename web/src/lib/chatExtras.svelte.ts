// The chat's floating pieces and media: the emoji and GIF pickers (chat.rs `chat_picker_view`
// and friends), the message right-click menu (message_text.rs), link previews (embeds.rs),
// pictures in chat (chat_pictures.rs), the picture viewer (image_viewer.rs) and the
// attachments of the composer (attach.rs). State and the ported methods of those
// `impl SealScreenApp` blocks; the views are web/src/lib/ui/{ChatPicker,EmojiPicker,
// GifPicker,MessageMenu,Embeds,ChatPicture,ImageViewer,Attachments}.svelte.
//
// The picker's open/close flag and animation (`picker`, `picker_anim`) and the menu's
// animation (`menu_anim`) stay where `SealScreenApp` has them: on `app.chat`.

import { bytesOf, encodeBinaryBody, pickFiles, type BinaryBody } from './filePick';
import { tick } from 'svelte';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { animating, approach, onFrame } from './anim.svelte';
import { invoke, media } from './api';
import { findLinks, renderMentions } from './chatText';
import { app, friendly, hooks } from './state.svelte';
import { motionSpeed } from './theme';
import { toast } from './toasts.svelte';
import type { ChatGif, ChatMessage, GifResult } from './types';

// ------------------------------------------------------------------ constants

/** GIF search waits for this pause in typing (ms). */
const GIF_SEARCH_PAUSE = 350;
const RECENT_EMOJIS = 27;
/** Starred GIFs kept in the settings file. */
const MAX_FAVORITE_GIFS = 500;
/** The filled star of a favorite GIF. */
export const FAVORITE_GOLD = 0xfacc15;
/** Messages that mention you (or reply to you) are lit in this, like on Discord. */
export const MENTION_GOLD = 0xf0b232;
/** Pictures attached to one message at most. */
export const MAX_ATTACHMENTS = 4;
/** Previews under one message, at most. */
const PER_MESSAGE = 3;
/** Pages fetched at once. */
const LOADING_MAX = 4;
const embedsKept = 300;
/** Messages from the bottom of the chat whose links are previewed. */
export const RECENT = 60;
/** Width of the message menu. */
export const MENU_W = 244;

// ------------------------------------------------------------------ types

/** Which picker is open. `into` is the emoji picker of another text field (its button). */
export type Picker =
  | { kind: 'emoji' }
  | { kind: 'gif' }
  | { kind: 'reaction'; id: string }
  | { kind: 'into'; id: string };

/** The text field an `into` picker types into: `insert` puts the emoji where its caret was. */
export interface IntoTarget {
  id: string;
  insert(glyph: string): void;
  /** Back to the field, where its caret was (`return_to_field`). */
  restore(): void;
}

/** Where a GIF picked in the GIF picker goes, when it is not the chat. */
export interface GifFor {
  target: 'avatar' | 'banner' | 'backdrop' | 'screen';
  /** `use_profile_gif(url, target)` of the profile editor or settings backdrop. */
  pick(url: string, gif: GifResult): void;
}

export type GifOutcome = { ok: GifResult[] } | { error: string };

/** The menu opened by a right click on a message. */
export interface MessageMenu {
  room: string;
  message: string;
  /** The link under the click, if any. */
  link: string | null;
  /** The text selected in the message when it was opened, or all of it. */
  text: string;
  selected: boolean;
  can_reply: boolean;
  can_edit: boolean;
  can_delete: boolean;
  delete_armed: boolean;
  x: number;
  y: number;
}

export interface Viewer {
  /** The picture's address (or chat picture key). */
  image: string;
  /** The page it belongs to, when it is not the picture itself. */
  link: string | null;
  /** The picture at full size, once loaded (its natural size). */
  full: { w: number; h: number } | null;
  /** The preview the chat already shows, while the full picture comes. */
  preview: { w: number; h: number } | null;
  failed: boolean;
}

export interface EmbedMedia {
  url: string;
  width: number;
  height: number;
}

/** `sealscreen_cloud::embed::Embed` as the `embed_fetch` command returns it. */
export interface Embed {
  url: string;
  kind: 'page' | 'image' | 'video' | 'youtube';
  provider: string | null;
  author: string | null;
  title: string | null;
  description: string | null;
  color: number | null;
  image: EmbedMedia | null;
  thumbnail: boolean;
  video: EmbedMedia | null;
}

/** A picture compressed by Rust and ready to go (`attach::Prepared`). */
export interface Prepared {
  id: number;
  /** The preview, as a `data:` URL. */
  thumb: string;
  thumb_width: number;
  thumb_height: number;
  /** Size of the compressed picture that will be uploaded. */
  bytes: number;
}

/** A picture attached in the composer: still being compressed (`ready` null) or ready. */
export interface Attachment {
  id: number;
  name: string;
  ready: Prepared | null;
}

// ------------------------------------------------------------------ chat pictures' keys (attach.rs)

const KEY = 'telinha:';

/** The key of a chat picture (`preview` or the full one). */
export const pictureKey = (room: string, id: string, preview: boolean) => `${KEY}${room}|${id}|${preview ? 'p' : 'f'}`;
/** Whether `url` names a chat picture rather than an address. */
export const isKey = (url: string) => url.startsWith(KEY);
/** The preview's key for a full picture's key. */
export const keyRoom = (key: string) => key.slice(KEY.length).split('|')[0] ?? '';
export const previewKey = (full: string) => (full.endsWith('|f') ? `${full.slice(0, -2)}|p` : full);

function parseKey(key: string): [string, string, boolean] | null {
  if (!isKey(key)) return null;
  const parts = key.slice(KEY.length).split('|');
  return parts.length >= 3 ? [parts[0], parts[1], parts[2] === 'p'] : null;
}

/** The id inside a chat picture's key. */
export const keyId = (key: string) => parseKey(key)?.[1] ?? null;

/** What an `<img>` loads for `src`: a chat picture key becomes a `telinha://chat/<room>/<id>/<p|f>` address. */
export function imageUrl(src: string): string {
  const key = parseKey(src);
  return key ? media(`chat/${encodeURIComponent(key[0])}/${key[1]}/${key[2] ? 'p' : 'f'}`) : src;
}

/** The largest a picture shows in the chat. */
const SHOWN: [number, number] = [400, 300];

/** `width`×`height` fitted into `SHOWN`, never under a small minimum. */
export function shownSize(width: number, height: number): [number, number] {
  const [w, h] = [Math.max(width, 1), Math.max(height, 1)];
  const scale = Math.min(SHOWN[0] / w, SHOWN[1] / h, 1);
  return [Math.max(w * scale, 80), Math.max(h * scale, 60)];
}

export function kilobytes(bytes: number): string {
  return bytes >= 1_000_000 ? `${(bytes / 1_000_000).toFixed(1)} MB` : `${Math.max(Math.floor(bytes / 1000), 1)} KB`;
}

/** Whether a dropped or chosen file looks like a picture, by its name. */
export function isPicture(path: string): boolean {
  const ext = path.split('.').pop()?.toLowerCase() ?? '';
  return ['png', 'jpg', 'jpeg', 'jfif', 'webp', 'gif', 'bmp', 'tif', 'tiff', 'ico'].includes(ext);
}

// ------------------------------------------------------------------ text helpers

/** The name a mention of `user` shows (`mention_name`). */
export function mentionName(user: string): string | null {
  if (app.account.me() === user) return app.account.user?.display_name ?? null;
  for (const g of [app.rooms.selected, ...Object.values(app.rooms.groupCache)]) {
    const m = g?.members.find((m) => m.id === user);
    if (m) return m.display_name;
  }
  const known =
    app.friends.friend(user)?.user ?? [...app.friends.list.incoming, ...app.friends.list.outgoing].find((r) => r.user.id === user)?.user;
  return known?.display_name ?? null;
}

/** `content` as shown: mentions as "@Name", and the links outside them (`shown_text`). */
export function shownText(content: string) {
  const [text, mentions] = renderMentions(content, mentionName);
  const links = findLinks(text).filter((l) => !mentions.some((m) => m.start < l.end && l.start < m.end));
  return { text, links, mentions };
}

/** The links of a message that get previews (`message_links`). */
export function messageLinks(message: ChatMessage): string[] {
  const urls: string[] = [];
  const spoilers = [...message.content.matchAll(/\|\|[\s\S]+?\|\|/g)].map((m) => [m.index, m.index + m[0].length]);
  for (const link of findLinks(message.content)) {
    if (spoilers.some(([start, end]) => link.start >= start && link.end <= end)) continue;
    // `<link>` asks for no preview, as on Discord.
    const suppressed = message.content.slice(0, link.start).endsWith('<') && message.content.slice(link.end).startsWith('>');
    if (!suppressed && !urls.includes(link.url)) urls.push(link.url);
  }
  return urls.slice(0, PER_MESSAGE);
}

/** A GIF of a message as a picker entry, for favorites; null without a signature (`ChatGif::gif_result`). */
export function gifResultOf(gif: ChatGif): GifResult | null {
  if (!gif.sig) return null;
  return {
    id: gif.url, title: gif.title, url: gif.url, width: gif.width, height: gif.height,
    preview: gif.url, preview_width: gif.width, preview_height: gif.height, sig: gif.sig,
  };
}

/** `ChatGif` of a picker entry (`GifResult::chat_gif`). */
export const chatGifOf = (gif: GifResult): ChatGif => ({
  url: gif.url, width: gif.width, height: gif.height, title: gif.title, sig: gif.sig,
});

export const composerInput = () =>
  (typeof document === 'undefined' ? null : document.querySelector('.chat-view .composer textarea')) as HTMLTextAreaElement | null;

/** The link under an event's target, when the message's link spans carry `data-url`. */
export function linkUnder(e: Event): string | null {
  return (e.target as HTMLElement | null)?.closest?.('[data-url]')?.getAttribute('data-url') ?? null;
}

/** The text selected inside `row`, if any. */
export function selectionIn(row: Element | null): string {
  const selection = typeof getSelection === 'undefined' ? null : getSelection();
  if (!row || !selection || selection.isCollapsed) return '';
  const inside = (n: Node | null) => !!n && row.contains(n);
  return inside(selection.anchorNode) && inside(selection.focusNode) ? selection.toString() : '';
}

// ------------------------------------------------------------------ state

class ChatExtras {
  // ---- pickers
  /** Where the click that opened the picker was (reaction and `into` pickers). */
  picker_at = $state<[number, number]>([0, 0]);
  /** The text field an `into` picker types into. */
  into = $state.raw<IntoTarget | null>(null);
  emoji_query = $state('');
  emoji_hover = $state<string | null>(null);
  gif_query = $state('');
  gif_results = $state.raw<GifOutcome | null>(null);
  gif_loading = $state(false);
  gif_shown = $state<string | null>(null);
  /** When the GIF search text last changed (ms). */
  gif_typed = 0;
  /** With an empty search, the GIF picker shows the favorites instead of trending. */
  gif_favorites = $state(false);
  /** The GIF picker was opened from the profile editor: the GIF goes there. */
  gif_for = $state.raw<GifFor | null>(null);

  // ---- message menu (its animation is `app.chat.menuAnim`)
  menu = $state<MessageMenu | null>(null);

  // ---- picture viewer
  viewer = $state<Viewer | null>(null);
  viewer_anim = $state(0);

  // ---- link previews, by link (null: nothing to show)
  embeds = $state<Record<string, Embed | null>>({});
  embeds_loading = new Set<string>();
  private embeds_waiting = new Set<string>();
  /** The video playing in a preview, by video address (one at a time). */
  video = $state<string | null>(null);

  // ---- pictures
  /** Pictures attached in the composer. */
  attachments = $state<Attachment[]>([]);
  /** Messages whose old picture (past the newest of their chat) someone asked to see. */
  unlocked = $state<Record<string, true>>({});
  /** Files are being dragged over the chat. */
  dropping = $state(false);
  /** The preview of the picture going with a message on its way, by nonce. */
  pending_pictures = $state<Record<string, { thumb: string; width: number; height: number }>>({});
  private attachment_seq = 0;

  // ------------------------------------------------------------ pickers

  /** The picker open, with `into` told apart from the plain emoji picker. */
  get picker(): Picker | null {
    const picker = app.chat.picker;
    if (!picker) return null;
    if (picker.kind === 'emoji' && this.into) return { kind: 'into', id: this.into.id };
    return picker;
  }

  openChatPicker(picker: Picker, x = 0, y = 0, into: IntoTarget | null = null) {
    // A phone's picker takes the keyboard's place.
    if (app.layout.mobile) (document.activeElement as HTMLElement | null)?.blur?.();
    const current = this.picker;
    const same = (a: Picker, b: Picker) => a.kind === b.kind && (!('id' in a && 'id' in b) || a.id === b.id);
    if (current && same(current, picker)) {
      this.closeChatPicker();
      return;
    }
    this.picker_at = [x, y];
    app.chat.pickerAnim = 0;
    this.emoji_hover = null;
    if (picker.kind === 'gif' && !app.info.features.gifs) {
      toast('info', 'Esta comunidade não tem GIFs configurados.');
      return;
    }
    if (picker.kind === 'gif') {
      this.into = null;
      app.chat.picker = { kind: 'gif' };
      // Like Discord, the favorites come first once there are any.
      this.gif_favorites = app.settings.favorite_gifs.length > 0;
      if (!(this.gif_results && 'ok' in this.gif_results) && !this.gif_loading) this.searchGifs();
    } else {
      this.into = picker.kind === 'into' ? into : null;
      app.chat.picker = picker.kind === 'reaction' ? { kind: 'reaction', id: picker.id } : { kind: 'emoji' };
      this.emoji_query = '';
    }
    animating();
  }

  closeChatPicker() {
    const into = app.chat.picker?.kind === 'emoji' ? this.into : null;
    app.chat.picker = null;
    this.into = null;
    if (into) {
      into.restore();
      return;
    }
    const profile = this.gif_for;
    this.gif_for = null;
    if (profile && (profile.target === 'screen' || app.dialogs.profileOpen || app.dialogs.settingsOpen)) return;
    if (app.chat.activeRoom() && !app.layout.mobile) this.focusComposer();
  }

  /** Opens the GIF picker (Klipy) to choose the avatar's or the banner's GIF. */
  openProfileGifPicker(target: GifFor) {
    app.chat.picker = null;
    this.openChatPicker({ kind: 'gif' }, 0, 0);
    this.gif_for = target;
  }

  /** A GIF picked in the picker: sent in the chat, or set as the avatar or banner. */
  pickGif(gif: GifResult) {
    const target = this.gif_for;
    if (target) {
      this.closeChatPicker();
      target.pick(gif.url, gif);
    } else void this.sendGif(gif);
  }

  gifQueryChanged() {
    this.gif_typed = performance.now();
    animating();
  }

  searchGifs() {
    const query = this.gif_query.trim();
    this.gif_loading = true;
    invoke<{ gifs: GifResult[] }>('api_gifs', { query, page: 1 }).then(
      (page): GifOutcome => ({ ok: page.gifs }),
      (e): GifOutcome => ({ error: friendly(String(e)) }),
    ).then((result) => this.gifResults(query, result));
  }

  gifResults(query: string, result: GifOutcome) {
    this.gif_loading = false;
    this.gif_shown = query;
    this.gif_results = result;
  }

  favoriteGifUrls = $derived(new Set((app.settings.favorite_gifs as GifResult[]).map((g) => g.url)));

  isFavoriteGif(url: string): boolean {
    return this.favoriteGifUrls.has(url);
  }

  /** Stars or unstars a GIF, from the picker or from a message. */
  toggleFavoriteGif(gif: GifResult) {
    const list = [...(app.settings.favorite_gifs as GifResult[])];
    const at = list.findIndex((g) => g.url === gif.url);
    if (at >= 0) list.splice(at, 1);
    else if (list.length >= MAX_FAVORITE_GIFS) {
      toast('error', `Você já tem ${MAX_FAVORITE_GIFS} GIFs favoritos. Tire a estrela de algum para guardar outro.`);
      return;
    } else list.unshift(gif);
    app.settings.favorite_gifs = list;
    app.saveSettings();
  }

  /** The favorites shown in the GIF picker right now (empty search, favorites tab). */
  showingFavoriteGifs(): boolean {
    return this.gif_favorites && this.gif_query.trim() === '';
  }

  /** Picks an emoji for the composer or as a reaction; remembers it as recent. */
  pickEmoji(glyph: string) {
    app.settings.recent_emojis = [glyph, ...app.settings.recent_emojis.filter((g) => g !== glyph)].slice(0, RECENT_EMOJIS);
    app.saveSettings();
    const picker = this.picker;
    if (picker?.kind === 'reaction') {
      this.toggleReaction(picker.id, glyph);
      this.closeChatPicker();
    } else if (picker?.kind === 'into') {
      this.into?.insert(glyph);
    } else {
      this.insertIntoComposer(glyph);
    }
  }

  /** Puts `text` at the caret of the chat composer. */
  insertIntoComposer(text: string) {
    const input = composerInput();
    const value = app.chat.draft;
    const start = Math.min(input?.selectionStart ?? value.length, value.length);
    const end = Math.min(input?.selectionEnd ?? start, value.length);
    app.chat.draft = value.slice(0, start) + text + value.slice(end);
    const caret = start + text.length;
    void tick().then(() => {
      const field = composerInput();
      if (!field) return;
      field.focus();
      field.setSelectionRange(caret, caret);
    });
  }

  focusComposer() {
    // On a phone the keyboard would come up over an open picker.
    if (app.layout.mobile && this.picker) return;
    void tick().then(() => composerInput()?.focus());
  }

  // ------------------------------------------------------------ sending

  /** The reply being written in `room`, which the message about to go out takes (`take_reply`). */
  takeReply(room: string): [string, boolean] | null {
    const reply = app.chat.replying;
    app.chat.replying = null;
    return reply && reply.room === room ? [reply.message, reply.ping] : null;
  }

  private async finishSend(room: string, nonce: string, call: Promise<ChatMessage>) {
    const chat = app.chat.roomChat(room);
    try {
      const message = await call;
      chat.pending = chat.pending.filter((p) => p.nonce !== nonce);
      if (nonce in this.pending_pictures) delete this.pending_pictures[nonce];
      if (!chat.messages.some((m) => m.id === message.id)) chat.messages.push(message);
    } catch (e) {
      const p = chat.pending.find((p) => p.nonce === nonce);
      if (p) p.failed = friendly(String(e));
    }
  }

  async sendGif(gif: GifResult) {
    const room = app.chat.activeRoom();
    if (!room || !app.rooms.chatWritable()) return;
    const reply = this.takeReply(room);
    const nonce = app.chat.nextNonce();
    app.chat.roomChat(room).pending.push({ nonce, content: '', gif: chatGifOf(gif), failed: null, replyTo: reply?.[0] ?? null });
    app.chat.picker = null;
    this.into = null;
    app.chat.stick = true;
    this.focusComposer();
    await this.finishSend(room, nonce, invoke<ChatMessage>('api_send_message', { room, content: '', gif, nonce, reply }));
  }

  // ------------------------------------------------------------ message actions

  /** The chat on screen, or a private conversation's chat while the stage covers it. */
  drawnChatRoom(): string | null {
    return app.chat.activeRoom() ?? (app.chat.dmChatHidden() ? app.chat.draftRoom : null);
  }

  /** Answers `id` from the composer (hover button, right-click menu). */
  startReply(id: string) {
    const room = app.chat.activeRoom();
    if (!room || !app.rooms.chatWritable()) return;
    const message = app.chat.rooms[room]?.messages.find((m) => m.id === id);
    if (!message) return;
    // Answering yourself pings no one, like on Discord.
    const ping = app.account.me() !== message.author_id;
    this.cancelEdit();
    app.chat.replying = { room, message: id, ping };
    app.chat.picker = null;
    this.into = null;
    this.focusComposer();
  }

  startEdit(id: string) {
    const room = app.chat.activeRoom();
    if (!room) return;
    const message = app.chat.rooms[room]?.messages.find((m) => m.id === id);
    if (!message) return;
    // Mentions are edited as the "@Name" they show, and sent back as ids.
    const content = shownText(message.content).text;
    if (!app.chat.editing) {
      app.chat.editBackup = app.chat.draft;
      app.chat.draft = '';
    }
    app.chat.draft = content;
    app.chat.editing = id;
    app.chat.replying = null;
    app.chat.picker = null;
    this.into = null;
    this.focusComposer();
  }

  cancelEdit() {
    if (app.chat.editing) {
      app.chat.cancelEdit();
      this.focusComposer();
    }
  }

  deleteMessage(room: string, id: string) {
    const chat = app.chat.rooms[room];
    if (chat) chat.messages = chat.messages.filter((m) => m.id !== id);
    app.chat.deleteArmed = null;
    this.job(invoke('api_delete_message', { room, id }));
  }

  toggleReaction(id: string, glyph: string) {
    const room = app.chat.activeRoom();
    if (!room) return;
    const me = app.account.me() ?? '';
    const message = app.chat.rooms[room]?.messages.find((m) => m.id === id);
    if (!message) return;
    const add = !message.reactions.some((r) => r.emoji === glyph && r.users.includes(me));
    const reaction = message.reactions.find((r) => r.emoji === glyph);
    if (reaction && add) reaction.users.push(me);
    else if (reaction) reaction.users = reaction.users.filter((u) => u !== me);
    else if (add) message.reactions.push({ emoji: glyph, users: [me] });
    message.reactions = message.reactions.filter((r) => r.users.length > 0);
    this.job(invoke('api_react', { room, id, emoji: glyph, add }));
  }

  /** A request nobody waits for: a failure shows as a toast (`chat_job`). */
  private job(call: Promise<unknown>) {
    call.catch((e) => toast('error', friendly(String(e))));
  }

  // ------------------------------------------------------------ message menu

  /** Opens the menu of `message` at the mouse, offering the link under it if any. */
  openMessageMenu(
    message: string, at: { x: number; y: number }, canEdit: boolean, canDelete: boolean,
    opts: { link?: string | null; selection?: string } = {},
  ) {
    const room = this.drawnChatRoom();
    if (!room) return;
    const found = app.chat.rooms[room]?.messages.find((m) => m.id === message);
    if (!found) return;
    const content = shownText(found.content).text;
    const canReply = app.chat.activeRoom() === room && app.rooms.chatWritable();
    const selection = opts.selection ?? '';
    const link = opts.link ?? null;
    const items = (link ? 2 : 0) + (content ? 1 : 0) + (canReply ? 1 : 0) + (canEdit ? 1 : 0) + (canDelete ? 1 : 0) + 3;
    const menuH = items * 38 + 72;
    const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
    this.menu = {
      room, message, link, selected: selection !== '', text: selection || content,
      can_reply: canReply, can_edit: canEdit, can_delete: canDelete, delete_armed: false,
      x: clamp(at.x, 8, Math.max(app.layout.viewportW - MENU_W - 8, 8)),
      y: clamp(at.y, 8, Math.max(app.layout.viewportH - menuH - 8, 8)),
    };
    app.chat.menuAnim = 0;
    animating();
  }

  closeMessageMenu() {
    this.menu = null;
  }

  // ------------------------------------------------------------ link previews

  /** Fetches the preview of `url` if not known (at most `LOADING_MAX` at once). */
  requestEmbed(url: string) {
    if (url in this.embeds || this.embeds_loading.has(url)) return;
    if (this.embeds_loading.size >= LOADING_MAX) {
      this.embeds_waiting.add(url);
      return;
    }
    this.embeds_loading.add(url);
    this.embeds_waiting.delete(url);
    invoke<Embed | null>('embed_fetch', { url }).then(
      (embed) => embed,
      (e) => {
        console.error('[Chat] Prévia indisponível para', url, e);
        return null;
      },
    ).then((embed) => {
      this.embeds_loading.delete(url);
      this.embeds[url] = embed;
      const known = Object.keys(this.embeds);
      for (let i = 0; i < known.length - embedsKept; i++) delete this.embeds[known[i]];
      for (const next of this.embeds_waiting) {
        if (this.embeds_loading.size >= LOADING_MAX) break;
        this.embeds_waiting.delete(next);
        this.requestEmbed(next);
      }
    });
  }

  /** Starts `video`, stopping any other. */
  playVideo(video: string) {
    this.video = video;
  }

  stopVideos() {
    this.video = null;
  }

  // ------------------------------------------------------------ picture viewer

  /** Opens `image` over everything, loading it at full size. */
  openImage(image: string, link: string | null = null) {
    const viewer: Viewer = { image, link: link && link !== image ? link : null, full: null, preview: null, failed: false };
    this.viewer = viewer;
    this.viewer_anim = 0;
    const current = () => (this.viewer?.image === image ? this.viewer : null);
    if (isKey(image)) {
      const preview = new Image();
      preview.onload = () => {
        const v = current();
        if (v && !v.full) v.preview = { w: preview.naturalWidth, h: preview.naturalHeight };
      };
      preview.src = imageUrl(previewKey(image));
    }
    const full = new Image();
    full.onload = () => {
      const v = current();
      if (v) v.full = { w: full.naturalWidth, h: full.naturalHeight };
    };
    full.onerror = () => {
      const v = current();
      if (v) v.failed = true;
    };
    full.src = imageUrl(image);
    animating();
  }

  closeImageViewer() {
    this.viewer = null;
  }

  gallery(key: string): string[] {
    const room = keyRoom(key);
    const shown = (app.chat.rooms[room]?.messages ?? []).filter((m) => m.image && !m.image.removed && (m.image.recent || this.unlocked[m.id]));
    return shown.map((m) => pictureKey(room, m.image!.id, false));
  }

  stepImage(by: number) {
    const image = this.viewer?.image;
    if (!image || !isKey(image)) return;
    const list = this.gallery(image);
    const next = list[list.indexOf(image) + by];
    if (!next) return;
    this.openImage(next);
    this.viewer_anim = 1;
  }

  openGifSearch(query: string) {
    this.openChatPicker({ kind: 'gif' });
    this.gif_query = query;
    this.gifQueryChanged();
  }

  /** Asks where to save the picture, then downloads it there (the `save_image` command). */
  async saveViewedImage() {
    const image = this.viewer?.image;
    if (!image) return;
    const id = keyId(image);
    const name = id ? `telinha-${[...id].slice(0, 8).join('')}.jpg` : fileName(image);
    try {
      const path = await invoke<string | null>('save_image', { image, name });
      if (path) toast('success', `Imagem salva em ${path}`);
    } catch (e) {
      toast('error', `Não foi possível baixar a imagem: ${e}`);
    }
  }

  // ------------------------------------------------------------ attachments

  /** Room left for pictures in the composer, with a heads-up when it is full. */
  private attachmentRoom(): boolean {
    if (app.chat.editing || !app.rooms.chatWritable() || !app.chat.activeRoom()) return false;
    if (!app.info.features.images) {
      toast('info', 'Esta comunidade não aceita imagens no chat.');
      return false;
    }
    if (this.attachments.length >= MAX_ATTACHMENTS) {
      toast('info', `Dá para mandar até ${MAX_ATTACHMENTS} imagens de uma vez.`);
      return false;
    }
    return true;
  }

  private startAttachment(name: string, job: (id: number) => Promise<Prepared>) {
    const id = ++this.attachment_seq;
    this.attachments.push({ id, name, ready: null });
    this.focusComposer();
    job(id).then(
      (prepared) => this.attached(id, prepared),
      (e) => this.attached(id, String(e)),
    );
  }

  /** Opens the file picker for pictures to send. */
  async choosePictures() {
    if (app.layout.mobile) {
      const files = await pickFiles('image/*', true);
      for (const file of files) void bytesOf(file).then((bytes) => this.attachBytes(bytes, file.name));
      return;
    }
    try {
      const paths = await invoke<string[]>('image_pick');
      if (paths.length) this.attachFiles(paths);
    } catch (e) {
      console.error('[Imagem]', e);
    }
  }

  /** Attaches the pictures among `paths` (from the picker or dropped on the chat). */
  attachFiles(paths: string[]) {
    const pictures = paths.filter(isPicture);
    if (pictures.length < paths.length) toast('info', 'Por enquanto o Telinha manda só imagens.');
    for (const path of pictures) {
      if (!this.attachmentRoom()) break;
      const name = path.split(/[\\/]/).pop() || 'imagem';
      this.startAttachment(name, (id) => invoke<Prepared>('image_prepare_file', { id, path }));
    }
  }

  /** Attaches a pasted picture. */
  attachBytes(bytes: BinaryBody, name = 'imagem colada') {
    if (!this.attachmentRoom()) return;
    const body = bytes instanceof Uint8Array ? encodeBinaryBody(bytes, app.layout.mobile) : bytes;
    this.startAttachment(name, (id) => invoke<Prepared>('image_prepare_bytes', body, { headers: { 'x-id': String(id) } }));
  }

  /** `paste` on the composer: attaches the pictures on the clipboard; true when there were. */
  onPaste(e: ClipboardEvent): boolean {
    const files = [...(e.clipboardData?.items ?? [])]
      .filter((item) => item.kind === 'file' && item.type.startsWith('image/'))
      .map((item) => item.getAsFile())
      .filter((f): f is File => f != null);
    if (files.length === 0) return false;
    e.preventDefault();
    for (const file of files) void bytesOf(file).then((bytes) => this.attachBytes(bytes));
    return true;
  }

  private attached(id: number, result: Prepared | string) {
    const index = this.attachments.findIndex((a) => a.id === id);
    if (index < 0) {
      if (typeof result !== 'string') void invoke('image_discard', { id });
      return;
    }
    if (typeof result === 'string') {
      const name = this.attachments[index].name;
      this.attachments.splice(index, 1);
      toast('error', `Não foi possível usar ${name}: ${result}`);
      return;
    }
    this.attachments[index].ready = result;
  }

  removeAttachment(id: number) {
    const index = this.attachments.findIndex((a) => a.id === id);
    if (index < 0) return;
    const [removed] = this.attachments.splice(index, 1);
    if (removed.ready) void invoke('image_discard', { id });
  }

  /** Sends the attached pictures, the first one with `text` (and the reply); false when
   * none is attached. */
  sendPictures(room: string, text: string): boolean {
    if (this.attachments.length === 0) return false;
    if (this.attachments.some((a) => a.ready == null)) {
      toast('info', 'Espere a imagem terminar de ser preparada.');
      return true;
    }
    const ready = this.attachments.map((a) => a.ready!).filter(Boolean);
    this.attachments = [];
    let reply = this.takeReply(room);
    let first: string | null = text;
    for (const prepared of ready) {
      const content = first ?? '';
      first = null;
      const nonce = app.chat.nextNonce();
      app.chat.roomChat(room).pending.push({ nonce, content, gif: null, failed: null, replyTo: reply?.[0] ?? null });
      this.pending_pictures[nonce] = { thumb: prepared.thumb, width: prepared.thumb_width, height: prepared.thumb_height };
      const sent = reply;
      reply = null;
      void this.finishSend(
        room, nonce,
        invoke<ChatMessage>('api_send_image_message', { room, content, nonce, reply: sent, prepared: prepared.id }),
      );
    }
    app.chat.draft = '';
    app.chat.stick = true;
    this.focusComposer();
    return true;
  }

  // ------------------------------------------------------------ dropping files on the chat

  private zone: HTMLElement | null = null;
  private unlistenDrop: (() => void) | null = null;

  /** `use:dropzone` on the chat view: files dragged onto it are attached (`on_drop`/`on_drag_move`). */
  dropzone = (node: HTMLElement) => {
    this.zone = node;
    if (!this.unlistenDrop) {
      void getCurrentWebview()
        .onDragDropEvent((event) => {
          const zone = this.zone;
          const payload = event.payload;
          if (payload.type === 'leave' || !zone) {
            this.dropping = false;
            return;
          }
          const ratio = window.devicePixelRatio || 1;
          const rect = zone.getBoundingClientRect();
          const [x, y] = [payload.position.x / ratio, payload.position.y / ratio];
          const over = x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom;
          if (payload.type === 'drop') {
            this.dropping = false;
            if (over && app.rooms.chatWritable()) this.attachFiles(payload.paths);
          } else this.dropping = over;
        })
        .then((un) => (this.unlistenDrop = un));
    }
    return {
      destroy: () => {
        if (this.zone === node) this.zone = null;
        this.dropping = false;
      },
    };
  };

  // ------------------------------------------------------------ frames

  /** Once per frame: the menu's and viewer's transitions, and the GIF search's pause. */
  step(dt: number) {
    const m = motionSpeed(app.settings);
    app.chat.menuAnim = approach(app.chat.menuAnim, this.menu ? 1 : 0, 20, dt, m);
    this.viewer_anim = approach(this.viewer_anim, this.viewer ? 1 : 0, 16, dt, m);
    if (app.chat.picker?.kind === 'gif' && !this.gif_loading && this.gif_shown !== this.gif_query.trim()) {
      if (performance.now() >= this.gif_typed + GIF_SEARCH_PAUSE) this.searchGifs();
      else animating();
    }
  }

  /** Escape closes what is open: the viewer, then the menu, then the picker. True when it did. */
  escape(): boolean {
    if (this.viewer) this.closeImageViewer();
    else if (this.menu) this.closeMessageMenu();
    else if (app.chat.picker) this.closeChatPicker();
    else return false;
    return true;
  }
}

/** A file name for the picture at `url`: the last part of its path (`image_viewer::file_name`). */
export function fileName(url: string): string {
  const path = url.split(/[?#]/)[0] ?? '';
  let name = path.split('/').pop() || 'imagem';
  name = [...name].filter((c) => !'\\/:*?"<>|'.includes(c)).join('');
  return name.includes('.') ? name : `${name}.png`;
}

export const extras = new ChatExtras();
hooks.startEdit = (id) => extras.startEdit(id);
hooks.openGifSearch = (query) => extras.openGifSearch(query);

onFrame((dt) => extras.step(dt));

if (typeof window !== 'undefined') {
  addEventListener(
    'keydown',
    (e) => {
      if (e.key === 'Escape' && extras.escape()) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
    },
    true,
  );
}
