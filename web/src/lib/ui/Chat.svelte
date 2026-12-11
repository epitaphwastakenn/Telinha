<!-- Messages plus composer for the open room (`chat::chat_view`): grouped by author,
     with days, edits, reactions, replies, mentions and GIFs. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { app, FLASH_MS, MAX_MESSAGE, MESSAGE_LIMIT, type Pending } from '../state.svelte';
  import { clock, useClockWhen } from '../anim.svelte';
  import { contentSolid, FONT, FONT_SM, hover, active, motionMs, motionSpeed, rad, readableName, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import { appFont, nameFamily, nameSize, nameStyle } from '../fonts';
  import { nudge, nudgeCss } from '../gpuiFonts';
  import { findLinks, isJumbo, matchingPeople, renderMentions, typedMention, type Link, type Mention, type Person } from '../chatText';
  import { code as emojiCode, ensureEmojis, search as searchEmojis, typedShortcode, type Emoji } from '../emoji';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import { openUrl } from '../open';
  import DecoratedAvatar from './DecoratedAvatar.svelte';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';
  import type { ChatMessage, User } from '../types';
  import { extras, linkUnder, RECENT, selectionIn } from '../chatExtras.svelte';
  import { chatSearch } from '../chatSearch.svelte';
  import { parseMarkup, plainPreview, type Block, type Span } from '../markup';
  import { matchingSlash, typedSlash, type SlashCommand } from '../slash';
  import ChatSearch from './ChatSearch.svelte';
  import { profile } from '../profile.svelte';
  import Attachments from './Attachments.svelte';
  import ChatPicture from './ChatPicture.svelte';
  import Embeds from './Embeds.svelte';
  import GifView from './GifView.svelte';

  let { room, narrow = false }: { room: string; narrow?: boolean } = $props();
  useClockWhen(() => app.settings.motion !== 0 && (app.chat.flash != null || !app.settings.still_art || app.chat.hovered != null));
  const p = $derived(app.palette);
  const bodyFont = $derived(appFont(app.settings.app_font));
  const t = $derived(clock.t);
  const MENTION_GOLD = 0xf0b232;
  const GROUP_MS = 7 * 60_000;
  const LIMIT_WARNING = 900;
  const defaultReactions = ['👍', '❤️', '😂'];
  const skeletonRows = [0.62, 0.34, 0.78, 0.46, 0.7];
  const wrapMarkers: Record<string, string> = { b: '**', i: '*', e: '`' };
  /** Suggestions listed for an `@name` (`MENTION_SUGGESTIONS`). */
  const MENTION_SUGGESTIONS = 8;
  /** Suggestions listed for a `:emoji` (`suggestions`). */
  const EMOJI_SUGGESTIONS = 8;
  const style = $derived(Math.min(app.settings.chat_style, 2));
  const chat = $derived(app.chat.rooms[room]);
  const me = $derived(app.me() ?? '');
  const canModerate = $derived(!!app.selected && app.selected.kind !== 'dm' && (app.myRole() ?? 'member') !== 'member');

  // ------------------------------------------------------------ looks

  const MONTHS = ['janeiro', 'fevereiro', 'março', 'abril', 'maio', 'junho', 'julho', 'agosto', 'setembro', 'outubro', 'novembro', 'dezembro'];
  const WEEKDAYS = ['domingo', 'segunda-feira', 'terça-feira', 'quarta-feira', 'quinta-feira', 'sexta-feira', 'sábado'];
  const pad = (n: number) => String(n).padStart(2, '0');
  const dayKey = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
  const clockOf = (d: Date) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;

  function stampOf(d: Date): string {
    const now = new Date();
    const yesterday = new Date(now.getTime() - 86_400_000);
    if (dayKey(d) === dayKey(now)) return `Hoje às ${clockOf(d)}`;
    if (dayKey(d) === dayKey(yesterday)) return `Ontem às ${clockOf(d)}`;
    return `${pad(d.getDate())}/${pad(d.getMonth() + 1)}/${d.getFullYear()} ${clockOf(d)}`;
  }

  const memberMap = $derived(new Map((app.selected?.members ?? []).map((m) => [m.id, m])));
  const readableCache = new Map<string, number>();

  function readableCached(color: number, background: number): number {
    const key = `${color}|${background}`;
    let value = readableCache.get(key);
    if (value === undefined) {
      if (readableCache.size > 500) readableCache.clear();
      readableCache.set(key, (value = readableName(color, background)));
    }
    return value;
  }

  function mentionName(user: string): string | null {
    if (app.me() === user) return app.user?.display_name ?? null;
    const member = memberMap.get(user);
    if (member) return member.display_name;
    for (const g of Object.values(app.group_cache)) {
      const m = g.members.find((m) => m.id === user);
      if (m) return m.display_name;
    }
    const known =
      app.friend(user)?.user ??
      [...app.friends.incoming, ...app.friends.outgoing].find((r) => r.user.id === user)?.user;
    return known?.display_name ?? null;
  }

  interface Look {
    text: string;
    links: Link[];
    mentions: Mention[];
    blocks: Block[];
    jumbo: boolean;
    day: string;
    date: string;
    full: string;
    stamp: string;
    clock: string;
  }

  function shown(content: string): { text: string; links: Link[]; mentions: Mention[] } {
    const [text, mentions] = renderMentions(content, mentionName);
    const links = findLinks(text).filter((l) => !mentions.some((m) => m.start < l.end && l.start < m.end));
    return { text, links, mentions };
  }

  function previewText(content: string): string {
    const base = shown(content);
    return plainPreview(base.text, [...base.links, ...base.mentions]);
  }

  function cutSpan(span: Span, look: Look) {
    const end = span.start + span.text.length;
    if (span.code) return [{ text: span.text, link: undefined, mention: undefined }];
    const cuts = new Set([span.start, end]);
    const edge = (at: number) => at > span.start && at < end && cuts.add(at);
    for (const l of look.links) (edge(l.start), edge(l.end));
    for (const m of look.mentions) (edge(m.start), edge(m.end));
    const sorted = [...cuts].sort((a, b) => a - b);
    return sorted.slice(0, -1).map((start, i) => {
      const stop = sorted[i + 1];
      const link = look.links.find((l) => l.start <= start && stop <= l.end);
      const mention = look.mentions.find((m) => m.start <= start && stop <= m.end);
      return { text: span.text.slice(start - span.start, stop - span.start), link, mention };
    });
  }

  let revealed = $state(new Set<string>());
  let copiedCode = $state<string | null>(null);

  function reveal(key: string) {
    revealed = new Set(revealed).add(key);
  }

  function copyCode(key: string, text: string) {
    void navigator.clipboard.writeText(text).catch(() => {});
    copiedCode = key;
    setTimeout(() => copiedCode === key && (copiedCode = null), 1500);
  }

  interface LookEntry {
    content: string;
    edited: number | null;
    at: number;
    gif: boolean;
    today: string;
    named: string;
    look: Look;
  }

  interface Row {
    message: ChatMessage;
    look: Look;
    day: boolean;
    head: boolean;
  }

  const lookCache = new Map<string, LookEntry>();
  let rowCache = new Map<string, Row>();

  function lookOf(message: ChatMessage, today: string): Look {
    const gif = !!message.gif;
    const named = message.content.includes('<@') ? renderMentions(message.content, mentionName)[0] : '';
    const known = lookCache.get(message.id);
    if (
      known &&
      known.content === message.content &&
      known.edited === message.edited_at &&
      known.at === message.created_at &&
      known.gif === gif &&
      known.today === today &&
      known.named === named
    ) {
      return known.look;
    }
    const at = new Date(message.created_at);
    const base = shown(message.content);
    const look: Look = {
      ...base,
      blocks: parseMarkup(base.text, [...base.links, ...base.mentions]),
      jumbo: !gif && isJumbo(message.content),
      day: dayKey(at),
      date: `${at.getDate()} de ${MONTHS[at.getMonth()]} de ${at.getFullYear()}`,
      full: `${WEEKDAYS[at.getDay()]}, ${at.getDate()} de ${MONTHS[at.getMonth()]} de ${at.getFullYear()} às ${clockOf(at)}`,
      stamp: stampOf(at),
      clock: clockOf(at),
    };
    lookCache.set(message.id, { content: message.content, edited: message.edited_at, at: message.created_at, gif, today, named, look });
    return look;
  }

  const rows = $derived.by((): Row[] => {
    if (!chat) return [];
    const today = dayKey(new Date());
    const next = new Map<string, Row>();
    let previous: { author: string; at: number; day: string } | null = null;
    const list = chat.messages.map((message) => {
      const look = lookOf(message, today);
      const dayChanged = !previous || previous.day !== look.day;
      const head =
        dayChanged ||
        message.reply_to != null ||
        message.id === dividerId ||
        !previous ||
        previous.author !== message.author_id ||
        message.created_at - previous.at > GROUP_MS;
      previous = { author: message.author_id, at: message.created_at, day: look.day };
      const old = rowCache.get(message.id);
      const row = old && old.message === message && old.look === look && old.day === dayChanged && old.head === head ? old : { message, look, day: dayChanged, head };
      next.set(message.id, row);
      return row;
    });
    rowCache = next;
    if (lookCache.size > next.size + 300) for (const id of lookCache.keys()) if (!next.has(id)) lookCache.delete(id);
    return list;
  });

  const byId = $derived(new Map((chat?.messages ?? []).map((m) => [m.id, m])));

  const hoverFlags = $state<Record<string, boolean>>({});
  let hoverFlagged: string | null = null;

  $effect.pre(() => {
    const id = app.chat.hovered;
    untrack(() => {
      if (hoverFlagged && hoverFlagged !== id) delete hoverFlags[hoverFlagged];
      if (id) hoverFlags[id] = true;
      hoverFlagged = id;
    });
  });

  /** Name, font, color and avatar decoration of anyone (`person_look`). */
  function personLook(userId: string, profile: User | null | undefined) {
    const member = memberMap.get(userId);
    const source = member ?? profile;
    const name = source?.display_name ?? 'Alguém';
    const font = source?.name_font ?? null;
    const decoration = source?.decoration ?? null;
    const isMe = app.me() === userId;
    const raw = isMe ? app.user?.name_color : member ? member.name_color : profile?.name_color;
    const color = raw != null ? readableCached(raw, contentSolid(p)) : p.text;
    return { name, font, color, decoration, version: source?.avatar_version ?? 0 };
  }

  function pinged(message: ChatMessage, look: Look): boolean {
    return (
      message.author_id !== me &&
      !!me &&
      (look.mentions.some((m) => m.user === me) || (message.reply_ping && message.reply?.author_id === me))
    );
  }

  function gifSize(gif: { width: number; height: number }): [number, number] {
    const scale = Math.min(400 / Math.max(gif.width, 1), 300 / Math.max(gif.height, 1), 1);
    return [Math.max(gif.width * scale, 60), Math.max(gif.height * scale, 40)];
  }

  function reactionLine(names: string[], emoji: string): string {
    if (names.length === 0) return '';
    if (names.length === 1) return `${names[0]} reagiu com ${emoji}`;
    if (names.length - 1 < 4) return `${names.slice(0, -1).join(', ')} e ${names[names.length - 1]} reagiram com ${emoji}`;
    return `${names.length} pessoas reagiram com ${emoji}`;
  }

  // ------------------------------------------------------------ scrolling

  let scroller = $state<HTMLDivElement>();
  let content = $state<HTMLDivElement>();
  let metrics = $state({ top: 0, height: 0, view: 0 });
  let scrollFrame = 0;

  function measure() {
    if (!scroller) return;
    const top = scroller.scrollTop;
    const height = scroller.scrollHeight;
    const view = scroller.clientHeight;
    if (metrics.top !== top || metrics.height !== height || metrics.view !== view) metrics = { top, height, view };
  }

  function onScroll() {
    if (!scroller) return;
    const max = scroller.scrollHeight - scroller.clientHeight;
    const stick = scroller.scrollTop >= max - 1;
    if (app.chat.stick !== stick) app.chat.stick = stick;
    if (scrollFrame) return;
    scrollFrame = requestAnimationFrame(() => {
      scrollFrame = 0;
      if (!scroller) return;
      measure();
      if (scroller.scrollTop < 500 && !app.chat.stick) loadOlder();
      showDatePill();
    });
  }

  $effect(() => () => cancelAnimationFrame(scrollFrame));

  let datePill = $state<string | null>(null);
  let dateTimer: ReturnType<typeof setTimeout> | null = null;

  function topRow(): HTMLElement | null {
    if (!scroller || !content) return null;
    const list = content.querySelectorAll<HTMLElement>('[data-msg]');
    const line = scroller.scrollTop + 12;
    let low = 0;
    let high = list.length - 1;
    let found = -1;
    while (low <= high) {
      const mid = (low + high) >> 1;
      if (list[mid].offsetTop <= line) {
        found = mid;
        low = mid + 1;
      } else high = mid - 1;
    }
    return found >= 0 ? list[found] : null;
  }

  function showDatePill() {
    if (!scroller) return;
    if (app.chat.stick) {
      datePill = null;
      return;
    }
    const row = topRow();
    const message = row?.dataset.msg ? byId.get(row.dataset.msg) : undefined;
    if (!message) return;
    const at = new Date(message.created_at);
    datePill = `${at.getDate()} de ${MONTHS[at.getMonth()]} de ${at.getFullYear()}`;
    if (dateTimer) clearTimeout(dateTimer);
    dateTimer = setTimeout(() => (datePill = null), 1200);
  }

  function loadOlder() {
    if (!scroller || !chat?.has_more || chat.loading) return;
    const fromEnd = scroller.scrollHeight - scroller.scrollTop;
    void app.loadChat(room, true).then(() => tick()).then(() => {
      if (!scroller) return;
      scroller.scrollTop = scroller.scrollHeight - fromEnd;
      measure();
    });
  }

  function toPresent() {
    app.chat.divider = null;
    app.chat.stick = true;
    if (scroller) scroller.scrollTop = scroller.scrollHeight;
  }

  function onWheel(e: WheelEvent) {
    if (e.deltaY < 0) app.chat.stick = false;
  }

  // Follow new messages while at the bottom.
  $effect(() => {
    void rows.length;
    void chat?.pending.length;
    void room;
    if (app.chat.stick) {
      void tick().then(() => {
        if (scroller && app.chat.stick) scroller.scrollTop = scroller.scrollHeight;
        measure();
      });
    } else void tick().then(measure);
  });

  $effect(() => {
    if (!scroller) return;
    const observer = new ResizeObserver(() => {
      if (app.chat.stick && scroller) scroller.scrollTop = scroller.scrollHeight;
      measure();
    });
    observer.observe(scroller);
    if (content) observer.observe(content);
    return () => observer.disconnect();
  });

  const max = $derived(Math.max(metrics.height - metrics.view, 0));
  const thumb = $derived.by(() => {
    const viewport = metrics.view;
    if (max < 1 || viewport < 60) return null;
    const size = Math.min(Math.max((viewport * viewport) / (viewport + max), 36), viewport);
    const top = (viewport - size) * Math.min(Math.max(metrics.top / Math.max(max, 1), 0), 1);
    return { size, top };
  });
  let dragging = $state<{ y: number; from: number } | null>(null);

  function trackDown(e: PointerEvent) {
    if (!scroller || !thumb) return;
    const rect = scroller.getBoundingClientRect();
    const y = e.clientY - rect.top;
    const page = Math.max(metrics.view - 40, 40);
    const target = y < thumb.top ? metrics.top - page : metrics.top + page;
    scroller.scrollTop = Math.min(Math.max(target, 0), max);
    app.chat.stick = target >= max - 1;
  }

  function thumbDown(e: PointerEvent) {
    e.stopPropagation();
    dragging = { y: e.clientY, from: metrics.top };
    app.chat.stick = false;
    const move = (ev: PointerEvent) => {
      if (!dragging || !scroller || !thumb) return;
      const target = Math.min(Math.max(dragging.from + ((ev.clientY - dragging.y) * max) / Math.max(metrics.view - thumb.size, 1), 0), max);
      scroller.scrollTop = target;
      app.chat.stick = target >= max - 1;
    };
    const up = () => {
      dragging = null;
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      removeEventListener('pointercancel', up);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    addEventListener('pointercancel', up);
  }

  const away = $derived(!app.chat.stick && max - metrics.top > 600);
  let leftAt = $state<number | null>(null);

  $effect(() => {
    if (app.chat.stick) leftAt = null;
    else if (leftAt == null) leftAt = untrack(() => chat?.messages[chat.messages.length - 1]?.created_at ?? 0);
  });

  const newBelow = $derived.by(() => {
    if (leftAt == null || !chat) return 0;
    let count = 0;
    for (let i = chat.messages.length - 1; i >= 0 && chat.messages[i].created_at > leftAt; i--) if (chat.messages[i].author_id !== me) count += 1;
    return count;
  });

  let freshFrom = $state(0);

  $effect(() => {
    if (freshFrom === 0 && chat?.loaded) freshFrom = untrack(() => chat?.messages[chat.messages.length - 1]?.created_at ?? 1);
  });

  const dividerId = $derived.by(() => {
    const divider = app.chat.divider;
    if (!divider || divider.room !== room || !chat) return null;
    return chat.messages.find((m) => m.created_at > divider.after && m.author_id !== me)?.id ?? null;
  });
  let dividerShown: string | null = null;

  $effect(() => {
    const id = dividerId;
    if (!id || !scroller || id === dividerShown) return;
    dividerShown = id;
    void tick().then(() => {
      const row = scroller?.querySelector<HTMLElement>(`[data-msg="${CSS.escape(id)}"]`);
      if (!scroller || !row) return;
      const top = row.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
      if (scroller.scrollHeight - top <= scroller.clientHeight - 40) return;
      app.chat.stick = false;
      scroller.scrollTop = Math.max(top - 64, 0);
      measure();
    });
  });

  // ------------------------------------------------------------ composer

  let input = $state<HTMLTextAreaElement>();
  const writable = $derived(app.chatWritable());
  const channel = $derived(app.currentTextChannel());
  const placeholder = $derived.by(() => {
    const friend = app.dmPartner();
    if (friend) return `Conversar com @${friend.user.username}`;
    if (channel) return `Conversar em #${channel.name}`;
    return 'Conversar';
  });
  const count = $derived([...app.chat.draft].length);
  const quickReactions = $derived([...new Set([...app.settings.recent_emojis, ...defaultReactions])].slice(0, 3));
  const gifOn = $derived(app.chat.picker?.kind === 'gif');
  const emojiOn = $derived(app.chat.picker?.kind === 'emoji');
  $effect(() => {
    void room;
    return () => extras.stopVideos();
  });
  const typing = $derived(Object.keys(app.chat.typing[room] ?? {}).map((u) => app.displayName(u)));
  const typingLine = $derived.by(() => {
    const n = typing;
    if (n.length === 0) return null;
    if (n.length === 1) return `${n[0]} está digitando…`;
    if (n.length === 2) return `${n[0]} e ${n[1]} estão digitando…`;
    if (n.length === 3) return `${n[0]}, ${n[1]} e ${n[2]} estão digitando…`;
    return 'Várias pessoas estão digitando…';
  });
  const stored = $derived(chat?.total ?? 0);
  const limit = $derived(chat && chat.limit > 0 ? chat.limit : MESSAGE_LIMIT);
  let focused = $state(false);

  // The keyboard goes to the composer of a room that opens; on a phone only when tapped
  // (the keyboard would cover the chat, and the composer can be off screen behind a panel).
  $effect(() => {
    void room;
    if (input && writable && !app.mobile) input.focus();
  });

  function wrapSelection(marker: string) {
    if (!input) return;
    const draft = app.chat.draft;
    const start = input.selectionStart;
    const end = input.selectionEnd;
    const size = marker.length;
    const wrapped = draft.slice(Math.max(start - size, 0), start) === marker && draft.slice(end, end + size) === marker;
    const middle = draft.slice(start, end);
    app.chat.draft = wrapped
      ? draft.slice(0, start - size) + middle + draft.slice(end + size)
      : draft.slice(0, start) + marker + middle + marker + draft.slice(end);
    const shift = wrapped ? -size : size;
    void tick().then(() => input?.setSelectionRange(start + shift, end + shift));
  }

  function grow() {
    if (!input) return;
    input.style.height = '0px';
    input.style.height = `${Math.min(input.scrollHeight, 220)}px`;
  }

  // Where the caret is: the `@name` or `:emoji` being typed ends there.
  let caret = $state(0);
  function syncCaret() {
    caret = input && document.activeElement === input ? input.selectionStart : app.chat.draft.length;
  }

  $effect(() => {
    void app.chat.draft;
    void tick().then(() => {
      grow();
      syncCaret();
    });
  });

  $effect(() => {
    document.addEventListener('selectionchange', syncCaret);
    return () => document.removeEventListener('selectionchange', syncCaret);
  });

  // `@name` suggestions come before `:emoji:` ones, and only while the composer has the keyboard.
  const before = $derived(app.chat.draft.slice(0, Math.min(caret, app.chat.draft.length)));
  const people = $derived.by((): Person[] => {
    if (!focused || !writable) return [];
    const partial = typedMention(before);
    return partial == null ? [] : matchingPeople(app.chatPeople(), partial, MENTION_SUGGESTIONS);
  });
  const commands = $derived.by((): SlashCommand[] => {
    if (!focused || !writable || app.chat.editing) return [];
    const partial = typedSlash(before);
    return partial == null ? [] : matchingSlash(partial);
  });
  const shortcodes = $derived.by((): Emoji[] => {
    if (!focused || !writable || people.length > 0 || commands.length > 0) return [];
    const partial = typedShortcode(before);
    return partial == null ? [] : searchEmojis(partial, EMOJI_SUGGESTIONS);
  });
  $effect(() => {
    if (focused && writable && typedShortcode(before) != null) void ensureEmojis().catch(() => []);
  });
  const suggestions = $derived(Math.max(people.length, shortcodes.length, commands.length));
  const chosen = $derived(Math.min(app.chat.suggest, Math.max(suggestions - 1, 0)));

  /** Puts `text` in place of the `remove` characters before the caret, caret after it. */
  function replaceBeforeCaret(remove: number, text: string) {
    const draft = app.chat.draft;
    const end = Math.min(caret, draft.length);
    const start = Math.max(end - remove, 0);
    app.chat.draft = draft.slice(0, start) + text + draft.slice(end);
    const at = start + text.length;
    caret = at;
    app.chat.suggest = 0;
    void tick().then(() => {
      if (!input) return;
      if (!app.mobile) input.focus();
      input.setSelectionRange(at, at);
      grow();
    });
  }

  /** Replaces the `@partial` before the caret with the chosen person's name (`complete_mention`). */
  function completeMention(person: Person) {
    const partial = typedMention(before);
    if (partial == null) return;
    replaceBeforeCaret(partial.length + 1, `@${person.name} `);
  }

  /** Replaces the `:partial` before the caret with the chosen emoji (`complete_shortcode`). */
  function completeShortcode(glyph: string) {
    const partial = typedShortcode(before);
    if (partial == null) return;
    replaceBeforeCaret(partial.length + 1, `${glyph} `);
    app.settings.recent_emojis = [glyph, ...app.settings.recent_emojis.filter((g) => g !== glyph)].slice(0, 27);
  }

  function completeCommand(command: SlashCommand) {
    app.chat.draft = '';
    caret = 0;
    replaceBeforeCaret(0, command.takesText ? `/${command.name} ` : `/${command.name}`);
  }

  function complete(index: number) {
    if (commands.length > 0) completeCommand(commands[index]);
    else if (people.length > 0) completeMention(people[index]);
    else if (shortcodes.length > 0) completeShortcode(shortcodes[index].glyph);
  }

  /** Composer keys (`chat_key`). A phone's Enter starts a new line (its keyboard has no
   * Shift+Enter): the send button sends, and suggestions are chosen by tapping them. */
  function keydown(e: KeyboardEvent) {
    if (e.isComposing) return;
    const marker = e.ctrlKey && !e.shiftKey && !e.altKey ? wrapMarkers[e.key.toLowerCase()] : undefined;
    if (marker) {
      e.preventDefault();
      wrapSelection(marker);
      return;
    }
    const shiftEnter = e.key === 'Enter' && e.shiftKey;
    if (!shiftEnter && suggestions > 0 && (e.key === 'Tab' || (e.key === 'Enter' && !app.mobile))) {
      e.preventDefault();
      complete(chosen);
    } else if (suggestions > 0 && e.key === 'ArrowUp') {
      e.preventDefault();
      app.chat.suggest = (chosen + suggestions - 1) % suggestions;
    } else if (suggestions > 0 && e.key === 'ArrowDown') {
      e.preventDefault();
      app.chat.suggest = (chosen + 1) % suggestions;
    } else if (e.key === 'Enter' && !e.shiftKey && !app.mobile) {
      e.preventDefault();
      void app.sendChat();
    } else if (e.key === 'ArrowUp' && app.chat.draft === '') {
      if (app.editLastMessage()) e.preventDefault();
    } else if (e.key === 'Escape') {
      if (app.chat.editing) extras.cancelEdit();
      else if (app.chat.replying) app.chat.replying = null;
      else toPresent();
    }
  }

  function typed() {
    app.chat.suggest = 0;
    syncCaret();
    app.noteTyping();
  }

  function limitNote() {
    const short = app.layout.content < 700;
    if (stored >= limit) {
      return { warning: short ? 'Limite: as antigas se apagam' : 'Limite atingido: cada mensagem nova apaga a mais antiga', color: p.danger };
    }
    if (stored >= Math.min(LIMIT_WARNING, limit)) {
      return { warning: short ? 'Perto do limite' : 'Perto do limite: as mensagens mais antigas vão se apagar sozinhas', color: 0xf5b942 };
    }
    return { warning: null, color: p.muted };
  }
  const note = $derived(limitNote());

  function startReply(id: string) {
    const message = byId.get(id);
    if (!message || !writable) return;
    app.chat.replying = { room, message: id, ping: app.me() !== message.author_id };
    if (!app.mobile) input?.focus();
  }

  const replyingTo = $derived.by(() => {
    const r = app.chat.replying;
    if (!r || r.room !== room || app.chat.editing) return null;
    const message = byId.get(r.message);
    return message ? { message, ping: r.ping } : null;
  });
  // Suggestions open above the "Editando" / "Respondendo a" bar when there is one.
  const raised = $derived(app.chat.editing || app.chat.replying ? 32 : 0);

  // ------------------------------------------------------------ jumping to a message

  // A reply's original brought into view: the minimal scroll that shows it whole (GPUI's
  // `scroll_to_item`), once its row is drawn. It glows meanwhile (`flashGlow`).
  $effect(() => {
    const id = app.chat.scroll_to;
    void rows.length;
    if (!id || !scroller) return;
    if (!byId.has(id)) {
      app.chat.scroll_to = null;
      return;
    }
    void tick().then(() => {
      if (!scroller || app.chat.scroll_to !== id) return;
      const row = scroller.querySelector(`[data-msg="${CSS.escape(id)}"]`);
      if (!row) return;
      app.chat.scroll_to = null;
      const view = scroller.getBoundingClientRect();
      const box = row.getBoundingClientRect();
      if (box.top < view.top) scroller.scrollTop += box.top - view.top;
      else if (box.bottom > view.bottom) scroller.scrollTop += box.bottom - view.bottom;
      app.chat.stick = false;
      measure();
    });
  });

  /** How lit a jumped-to message is, 1 to 0, or null when it is not the one (`message_row`'s `flash`). */
  function flashGlow(id: string): number | null {
    const flash = app.chat.flash;
    if (!flash || flash.id !== id) return null;
    void t;
    const x = (performance.now() - flash.at) / FLASH_MS;
    return 1 - Math.min(Math.max((x - 0.35) / 0.65, 0), 1);
  }

  /** "Descartar" on a message that failed to go out (`pending-drop`). */
  function discard(nonce: string) {
    for (const room of Object.values(app.chat.rooms)) room.pending = room.pending.filter((p) => p.nonce !== nonce);
    delete extras.pending_pictures[nonce];
  }

  /** The name of who wrote the message a pending one answers, for "Respondendo a" (`replied_name`). */
  function repliedName(id: string | null): string | null {
    const message = id ? byId.get(id) : undefined;
    return message ? (mentionName(message.author_id) ?? message.author?.display_name ?? null) : null;
  }
</script>

{#snippet inline(spans: Span[], look: Look, id: string)}
  {#each spans as span, s (s)}
    {@const key = `${id}:${span.spoiler}`}
    {@const hidden = span.spoiler != null && !revealed.has(key)}
    <span
      class:b={span.bold}
      class:it={span.italic}
      class:u={span.underline}
      class:st={span.strike}
      class:code={span.code}
      class:spoiler={span.spoiler != null}
      class:hidden
      role="presentation"
      onclick={hidden ? (e) => { e.stopPropagation(); reveal(key); } : undefined}
    >{#each cutSpan(span, look) as piece, i (i)}{#if piece.link}<span class="link" data-url={piece.link.url} style="color:{rgb(p.blue)}" role="presentation" onclick={() => openUrl(piece.link!.url)}>{piece.text}</span>{:else if piece.mention}{@const tint = piece.mention.user === me ? MENTION_GOLD : p.accent}<span
          class="mention"
          role="presentation"
          onclick={(e) => profile.openCard(piece.mention!.user, e.clientX, e.clientY)}
          style="color:{rgb(readableName(tint, contentSolid(p)))};--bg:{withAlpha(tint, 0.22)};--bg-lit:{withAlpha(tint, 0.42)};font-weight:500"
        >{piece.text}</span>{:else}{piece.text}{/if}{/each}</span>
  {/each}
{/snippet}

{#snippet messageText(look: Look, id: string)}
  <div class="message-text" style="--code-bg:{withAlpha(p.base, 0.55)};--code-border:{rgba(p.glass_border)};--spoiler:{rgb(p.muted)};--spoiler-open:{withAlpha(p.text, 0.1)}">
    {#each look.blocks as block, b (b)}
      {#if block.kind === 'text'}
        {@render inline(block.spans, look, id)}
      {:else if block.kind === 'code'}
        {@const key = `${id}/${b}`}
        <div class="code-block" style="border-radius:{rad(8)}px">
          <div class="code-head" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">
            <div class="grow">{block.lang}</div>
            <div class="copy" role="presentation" onclick={() => copyCode(key, block.text)} style="--hover:{hover(p)}">
              <LineIcon name={copiedCode === key ? line.CHECK : line.COPY} size={13} color={rgb(copiedCode === key ? p.green : p.muted)} />
              {copiedCode === key ? 'Copiado' : 'Copiar'}
            </div>
          </div>
          <pre style="font-size:{ts(FONT)}px;line-height:{ts(20)}px">{block.text}</pre>
        </div>
      {:else if block.kind === 'quote'}
        <div class="quote" style="border-left:3px solid {withAlpha(p.muted, 0.6)}">{@render inline(block.spans, look, id)}</div>
      {:else if block.kind === 'heading'}
        <div style="font-size:{ts([0, 22, 18, 16][block.level])}px;line-height:1.35;font-weight:600;margin:4px 0 2px">{@render inline(block.spans, look, id)}</div>
      {:else}
        <div class="bullet"><span style="color:{rgb(p.muted)}">•</span><div>{@render inline(block.spans, look, id)}</div></div>
      {/if}
    {/each}
  </div>
{/snippet}

{#snippet replyLine(message: ChatMessage)}
  {@const live = message.reply_to ? byId.get(message.reply_to) : undefined}
  {#if !live && !message.reply}
    <div style:--nudge="{nudge(bodyFont, ts(FONT_SM), ts(20))}px" class="reply-line" style="font-size:{ts(FONT_SM)}px;line-height:{ts(20)}px;color:{rgb(p.muted)}">
      <LineIcon name={line.MESSAGE_OFF} size={13} color={rgb(p.muted)} />
      <div class="gone" style="font-style:italic">A mensagem original foi apagada</div>
    </div>
  {:else}
    {@const author = live ? live.author_id : message.reply!.author_id}
    {@const profile = live ? live.author : message.reply!.author}
    {@const text = previewText(live ? live.content : message.reply!.content).replaceAll('\n', ' ')}
    {@const gif = live ? !!live.gif : message.reply!.gif}
    {@const picture = live ? !!live.image : message.reply!.image}
    {@const look = personLook(author, profile)}
    <div
      style:--nudge="{nudge(bodyFont, ts(FONT_SM), ts(20))}px"
      class="reply-line pointer"
      role="presentation"
      onclick={(e) => {
        e.stopPropagation();
        if (message.reply_to) app.jumpToMessage(message.reply_to);
      }}
      style="font-size:{ts(FONT_SM)}px;line-height:{ts(20)}px;color:{rgb(p.muted)};--text:{rgb(p.text)}"
    >
      <DecoratedAvatar user={author} version={look.version} size={16} decoration={null} t={-1} />
      <div class="noshrink" style="{nameStyle(look.font, FONT_SM)}font-weight:600;color:{rgb(look.color)};opacity:0.9">
        {message.reply_ping ? '@' : ''}{look.name}
      </div>
      {#if text.trim()}
        <div class="preview truncate">{text}</div>
      {:else}
        <div class="preview truncate" style="font-style:italic">
          {picture ? 'Clique para ver a imagem' : gif ? 'Clique para ver o GIF' : 'Clique para ver a mensagem'}
        </div>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet gifView(gif: { url: string; width: number; height: number })}
  {@const [w, h] = gifSize(gif)}
  <div style="margin-top:4px;width:{w}px;height:{h}px;border-radius:{rad(8)}px;overflow:hidden;background:{rgba(p.glass_elevated)}">
    <img src={gif.url} alt="" loading="lazy" style="width:100%;height:100%;object-fit:cover" />
  </div>
{/snippet}

{#snippet reactions(message: ChatMessage)}
  {#if message.reactions.length}
    <div style="margin-top:4px;display:flex;flex-wrap:wrap;gap:4px">
      {#each message.reactions as reaction (reaction.emoji)}
        {@const mine = reaction.users.includes(me)}
        <div
          class="reaction"
          role="presentation"
          onclick={(e) => {
            e.stopPropagation();
            extras.toggleReaction(message.id, reaction.emoji);
          }}
          use:tip={reactionLine(reaction.users.map((u) => app.displayName(u)), reaction.emoji)}
          style="height:24px;padding:0 6px;border-radius:{rad(8)}px;background:{mine ? withAlpha(p.accent, 0.18) : rgba(p.glass_elevated)};border:1px solid {mine ? withAlpha(p.accent, 0.8) : 'transparent'};--hover:{withAlpha(p.accent, 0.5)}"
        >
          <div style="font-size:{ts(15)}px">{reaction.emoji}</div>
          <div style="font-size:{ts(FONT_SM)}px;font-weight:600;color:{rgb(mine ? p.accent : p.muted)}">{reaction.users.length}</div>
        </div>
      {/each}
    </div>
  {/if}
{/snippet}

{#snippet actions(message: ChatMessage)}
  {@const mine = me === message.author_id}
  {@const canDelete = mine || canModerate}
  {@const armed = app.chat.delete_armed === message.id}
  <div
    class="actions"
    style="border-radius:{rad(8)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(0.5)}"
  >
    {#each quickReactions as glyph (glyph)}
      <div class="act quick" role="presentation" onclick={(e) => { e.stopPropagation(); extras.toggleReaction(message.id, glyph); }} use:tip={`Reagir com ${glyph}`} style="border-radius:{rad(6)}px;font-size:{ts(16)}px;--rest:{rgb(p.muted)};--hover:{hover(p)};--color:{rgb(p.text)}">{glyph}</div>
    {/each}
    <div class="act" role="presentation" onclick={(e) => { e.stopPropagation(); extras.openChatPicker({ kind: 'reaction', id: message.id }, e.clientX, e.clientY); }} use:tip={'Adicionar reação'} style="border-radius:{rad(6)}px;--rest:{rgb(p.muted)};--hover:{hover(p)};--color:{rgb(p.text)}">
      <LineIcon name={line.SMILE_PLUS} size={17} />
    </div>
    {#if writable}
      <div class="act" use:tip={'Responder'} role="presentation" onclick={(e) => { e.stopPropagation(); extras.startReply(message.id); }} style="border-radius:{rad(6)}px;--rest:{rgb(p.muted)};--hover:{hover(p)};--color:{rgb(p.text)}">
        <LineIcon name={line.REPLY} size={17} />
      </div>
    {/if}
    {#if mine && message.content}
      <div class="act" role="presentation" onclick={(e) => { e.stopPropagation(); extras.startEdit(message.id); }} use:tip={'Editar'} style="border-radius:{rad(6)}px;--rest:{rgb(p.muted)};--hover:{hover(p)};--color:{rgb(p.text)}">
        <LineIcon name={line.PENCIL} size={17} />
      </div>
    {/if}
    {#if canDelete}
      <div
        class="act"
        use:tip={armed ? 'Clique de novo para apagar' : 'Apagar'}
        role="presentation"
        onclick={(e) => {
          e.stopPropagation();
          if (armed) extras.deleteMessage(room, message.id);
          else app.chat.delete_armed = message.id;
        }}
        style="border-radius:{rad(6)}px;--rest:{rgb(p.muted)};--hover:{hover(p)};--color:{rgb(p.danger)};background:{armed ? withAlpha(p.danger, 0.2) : ''}"
      >
        <LineIcon name={line.TRASH} size={17} />
      </div>
    {/if}
  </div>
{/snippet}

<div class="chat-view" use:extras.dropzone style="--message-ms:{motionMs(app.settings, 170)}ms">
  {#if chatSearch.open && chatSearch.room === room}<ChatSearch />{/if}
  <div class="rel grow col">
    <div class="list" bind:this={scroller} onscroll={onScroll} onwheel={onWheel}>
      <div class="content" bind:this={content}>
        {#if !chat?.loaded}
          <div class="skeleton" class:still={motionSpeed(app.settings) == null} style="--shade:{withAlpha(p.text, 0.08)}">
            {#each skeletonRows as width, i (i)}
              <div class="sk-row">
                <div class="sk-avatar"></div>
                <div class="grow">
                  <div class="sk-line" style="width:{Math.round(width * 40) + 10}%;height:11px"></div>
                  <div class="sk-line" style="width:{Math.round(width * 100)}%;height:13px;margin-top:8px"></div>
                </div>
              </div>
            {/each}
          </div>
        {:else}
          {#if chat.has_more}
            <div style="display:flex;justify-content:center;padding:12px 0">
              <div
                class="older"
                role="presentation"
                onclick={() => app.loadChat(room, true)}
                style="background:{rgba(p.glass_elevated)};font-size:{ts(FONT_SM)}px;color:{rgb(p.text)};--hover:{hover(p)}"
              >
                {chat.loading ? 'Carregando…' : 'Carregar mensagens anteriores'}
              </div>
            </div>
          {:else}
            {@const friend = app.dmPartner()}
            <div style="padding:24px 16px 8px;display:flex;flex-direction:column;gap:8px">
              {#if friend}
                <DecoratedAvatar user={friend.user.id} version={friend.user.avatar_version} size={64} decoration={friend.user.decoration} t={app.artT(false, t)} />
                <div style="{nameStyle(friend.user.name_font, 22)}font-weight:600;color:{rgb(p.text)}">{friend.user.display_name}</div>
                <div style="font-size:{ts(FONT)}px;color:{rgb(p.muted)}">@{friend.user.username}</div>
                <div style="font-size:{ts(FONT)}px;color:{rgb(p.muted)}">Começo da conversa. Só vocês dois veem estas mensagens.</div>
              {:else}
                {@const name = app.selected?.name ?? ''}
                {@const channelName = channel?.name ?? 'chat'}
                <div style="font-size:{ts(22)}px;font-weight:600;color:{rgb(p.text)}">#{channelName}</div>
                <div style="font-size:{ts(FONT)}px;color:{rgb(p.muted)}">Começo do canal em {name}</div>
              {/if}
            </div>
          {/if}
          {#each rows as { message, look, day, head }, i (message.id)}
            {#if day}
              <div style="margin:16px 16px 4px;display:flex;align-items:center;gap:8px">
                <div class="grow" style="height:1px;background:{rgba(p.glass_border)}"></div>
                <div style="font-size:{ts(11)}px;font-weight:600;color:{rgb(p.muted)}">{look.date}</div>
                <div class="grow" style="height:1px;background:{rgba(p.glass_border)}"></div>
              </div>
            {/if}
            {#if message.id === dividerId}
              <div class="new-line" style="--danger:{rgb(p.danger)};font-size:{ts(10.5)}px">
                <div class="grow" style="height:1px;background:{rgb(p.danger)}"></div>
                <div class="new-tag">Novas</div>
              </div>
            {/if}
            {@const mine = me === message.author_id}
            {@const hovered = hoverFlags[message.id] === true}
            {@const author = personLook(message.author_id, message.author)}
            {@const lit = pinged(message, look)}
            {@const replying = message.reply_to != null}
            {@const editing = app.chat.editing === message.id}
            {@const glow = flashGlow(message.id)}
            {@const pad = style === 1 ? [12, 48, head ? 4 : 1, 1] : style === 2 ? (mine ? [narrow ? 40 : 96, 14, head ? 10 : 2, 2] : [54, narrow ? 24 : 96, head ? 10 : 2, 2]) : [60, narrow ? 12 : 20, head ? 12 : 1, 1]}
            {@const litBg = glow != null ? withAlpha(p.accent, 0.24 * glow) : editing ? withAlpha(p.accent, 0.08) : null}
            <div
              class="row msg-row style-{style}"
              class:mine
              class:hot={hovered}
              class:fresh={freshFrom > 0 && !mine && message.created_at > freshFrom}
              data-msg={message.id}
              role="presentation"
              oncontextmenu={(e) => {
                e.preventDefault();
                e.stopPropagation();
                extras.openMessageMenu(message.id, { x: e.clientX, y: e.clientY }, mine && !!message.content, mine || canModerate, {
                  link: linkUnder(e),
                  selection: selectionIn(e.currentTarget as Element),
                });
              }}
              onpointerenter={(e) => {
                if (e.pointerType !== 'touch') app.chat.hovered = message.id;
              }}
              onclick={app.mobile
                ? (e) => {
                    if ((e.target as Element).closest('a, img, video, button, [role="button"], .pointer')) return;
                    app.chat.hovered = app.chat.hovered === message.id ? null : message.id;
                    app.chat.delete_armed = null;
                  }
                : undefined}
              onpointerleave={(e) => {
                if (e.pointerType === 'touch') return;
                if (app.chat.hovered === message.id) {
                  app.chat.hovered = null;
                  app.chat.delete_armed = null;
                }
              }}
              style="padding:{pad[2]}px {pad[1]}px {pad[3]}px {pad[0]}px;background:{litBg ?? (lit ? withAlpha(MENTION_GOLD, 0.09) : '')};--row-hover:{litBg ?? (lit ? withAlpha(MENTION_GOLD, 0.14) : withAlpha(p.base, 0.22))}"
            >
              {#if lit}<div class="abs" style="left:0;top:0;bottom:0;width:2px;background:{rgb(MENTION_GOLD)}"></div>{/if}
              {#if replying && style === 0}
                <div class="abs" style="left:31px;top:22px;width:22px;height:11px;border-left:2px solid {withAlpha(p.muted, 0.45)};border-top:2px solid {withAlpha(p.muted, 0.45)};border-top-left-radius:6px"></div>
              {/if}
              {#if head && (style === 0 || (style === 2 && !mine))}
                {@const [size, left, top] = style === 2 ? [32, 12, 12] : [32, 16, replying ? 34 : 12]}
                <div class="abs pointer" role="presentation" onclick={(e) => { e.stopPropagation(); profile.openCard(message.author_id, e.clientX, e.clientY); }} style="left:{left}px;top:{top}px">
                  <DecoratedAvatar user={message.author_id} version={author.version} {size} decoration={author.decoration} t={app.artT(hovered, t)} />
                </div>
              {:else if hovered && style === 0}
                <div class="abs" style="left:4px;width:52px;top:4px;display:flex;justify-content:center;font-size:{ts(10)}px;color:{rgb(p.muted)}">{look.clock}</div>
              {/if}
              {#snippet body()}
                <div class="col" style="min-width:0">
                  {#if replying}{@render replyLine(message)}{/if}
                  {#if head && style === 2 && !mine}
                    <div style="{nameStyle(author.font, FONT)}font-weight:600;color:{rgb(author.color)}">{author.name}</div>
                  {/if}
                  {#if head && style === 0}
                    <div style="display:flex;align-items:center;gap:8px">
                      <div class="name pointer" role="presentation" onclick={(e) => { e.stopPropagation(); profile.openCard(message.author_id, e.clientX, e.clientY); }} style="{nameStyle(author.font, FONT + 2)}font-weight:600;color:{rgb(author.color)}">{author.name}</div>
                      <div class="grow"></div>
                      <div class="noshrink" use:tip={look.full} style="font-size:{ts(11)}px;color:{rgb(p.muted)}">{look.stamp}</div>
                    </div>
                  {/if}
                  {#if message.content}
                    <div style="font-size:{ts(look.jumbo ? 40 : FONT + 2)}px;line-height:{ts(look.jumbo ? 50 : 22)}px;color:{rgb(p.text)};{nudgeCss(bodyFont, ts(look.jumbo ? 40 : FONT + 2), ts(look.jumbo ? 50 : 22))}">
                      {@render messageText(look, message.id)}
                      {#if message.edited_at != null}
                        <div style="font-size:{ts(10.5)}px;color:{rgb(p.muted)}">(editado)</div>
                      {/if}
                    </div>
                  {/if}
                  {#if message.image}<ChatPicture {message} image={message.image} {room} />{/if}
                  {#if message.gif}<GifView gif={message.gif} />{/if}
                  {#if look.links.length > 0}<Embeds {message} {room} isRecent={i >= rows.length - RECENT} />{/if}
                  {#if style !== 2}{@render reactions(message)}{/if}
                </div>
              {/snippet}
              {#if style === 1}
                <div class="noshrink" style="width:38px;padding-top:4px;font-size:{ts(10.5)}px;color:{rgb(p.muted)}">{look.clock}</div>
                <div class="name truncate noshrink pointer" role="presentation" onclick={(e) => { e.stopPropagation(); profile.openCard(message.author_id, e.clientX, e.clientY); }} style="max-width:180px">
                  <div style="{nameStyle(author.font, FONT + 1)}line-height:{ts(22)}px;{nudgeCss(nameFamily(author.font) ?? bodyFont, nameSize(author.font, FONT + 1), ts(22))}font-weight:600;color:{rgb(author.color)}">{author.name}</div>
                </div>
                <div class="grow">{@render body()}</div>
              {:else if style === 2}
                <div
                  class="bubble"
                  style="border-radius:{rad(16)}px;{mine ? `border-top-right-radius:${head ? 4 : 14}px` : `border-top-left-radius:${head ? 4 : 14}px`};background:{mine ? withAlpha(p.accent, 0.24) : rgba(p.glass_elevated)};border:1px solid {mine ? withAlpha(p.accent, 0.4) : rgba(p.glass_border)}"
                >
                  {@render body()}
                  <div style="display:flex;justify-content:flex-end;font-size:{ts(10)}px;color:{rgb(p.muted)}">{look.clock}</div>
                </div>
                {@render reactions(message)}
              {:else}
                {@render body()}
              {/if}
              {#if hovered}{@render actions(message)}{/if}
            </div>
          {/each}
          {#each chat.pending as pending, i (pending.nonce)}
            {@render pendingRow(pending, i === 0 && (rows.length === 0 || rows[rows.length - 1].message.author_id !== me))}
          {/each}
          <div class="noshrink" style="height:18px"></div>
        {/if}
      </div>
    </div>
    {#if datePill}
      <div class="date-pill" style="background:{withAlpha(p.panel, 0.92)};border:1px solid {rgba(p.glass_border)};font-size:{ts(11)}px;color:{rgb(p.text)}">{datePill}</div>
    {/if}
    {#if thumb}
      <div class="scrollbar" role="presentation" onpointerdown={trackDown}>
        <div
          class="thumb"
          role="presentation"
          onpointerdown={thumbDown}
          style="top:{thumb.top}px;height:{thumb.size}px;background:{withAlpha(p.text, dragging ? 0.42 : 0.18)};--hover:{withAlpha(p.text, 0.32)}"
        ></div>
      </div>
    {/if}
  </div>
  {#if away || newBelow > 0}
    <div class="rel" style="height:0">
      <div
        class="jump"
        role="presentation"
        onclick={toPresent}
        style="border-radius:{rad(8)}px;background:{rgb(p.accent)};font-size:{ts(FONT_SM)}px;color:{rgb(readableName(0xffffff, p.accent))}"
      >
        {newBelow > 0 ? (newBelow === 1 ? '1 mensagem nova' : `${newBelow} mensagens novas`) : 'Você está vendo mensagens antigas'}
        <div style="display:flex;align-items:center;gap:4px">
          Ir para o presente
          <LineIcon name={line.ARROW_DOWN} size={14} color={rgb(readableName(0xffffff, p.accent))} />
        </div>
      </div>
    </div>
  {/if}
  {#if channel && !app.canTalk(channel)}
    <div class="noshrink" style="padding:0 16px 4px">
      <div
        style="min-height:46px;padding:0 14px;border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};display:flex;align-items:center;gap:8px;font-size:{ts(FONT + 1)}px;color:{rgb(p.muted)}"
      >
        <LineIcon name={line.LOCK} size={16} color={rgb(p.muted)} />
        Você não tem permissão para mandar mensagens em #{channel.name}. Só alguns cargos falam aqui.
      </div>
      <div style="height:20px"></div>
    </div>
  {:else}
    <div class="composer-box rel noshrink">
      {#if commands.length > 0}
        <div class="suggest" role="presentation" onpointerdown={(e) => e.preventDefault()} style="bottom:{58 + raised}px;border-radius:{rad(10)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(0.8)}">
          <div class="suggest-title" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">{app.mobile ? 'Comandos · toque para escolher' : 'Comandos · Tab ou Enter para escolher'}</div>
          {#each commands as command, i (command.name)}
            <div
              class="suggest-row"
              role="presentation"
              onclick={(e) => {
                e.stopPropagation();
                completeCommand(command);
              }}
              style="height:34px;border-radius:{rad(6)}px;--hover:{hover(p)};{i === chosen ? `background:${active(p)}` : ''}"
            >
              <div class="noshrink" style="font-size:{ts(FONT)}px;font-weight:600;color:{rgb(p.text)}">/{command.name}</div>
              <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{command.hint}</div>
            </div>
          {/each}
        </div>
      {:else if people.length > 0}
        <!-- Like Discord's list above the composer (`mention_list`); a tap picks on a phone. -->
        <div class="suggest" role="presentation" onpointerdown={(e) => e.preventDefault()} style="bottom:{58 + raised}px;border-radius:{rad(10)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(0.8)}">
          <div class="suggest-title" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">
            {app.mobile ? 'Membros · toque para mencionar' : 'Membros · Tab ou Enter para mencionar'}
          </div>
          {#each people as person, i (person.id)}
            {@const look = personLook(person.id, null)}
            <div
              class="suggest-row"
              role="presentation"
              onclick={(e) => {
                e.stopPropagation();
                completeMention(person);
              }}
              style="height:38px;border-radius:{rad(6)}px;--hover:{hover(p)};{i === chosen ? `background:${active(p)}` : ''}"
            >
              <DecoratedAvatar user={person.id} version={look.version} size={26} decoration={look.decoration} t={-1} />
              <div class="noshrink" style="{nameStyle(look.font, FONT + 1)}font-weight:600;color:{rgb(look.color)}">{look.name}</div>
              <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">@{person.username}</div>
            </div>
          {/each}
        </div>
      {:else if shortcodes.length > 0}
        <!-- `:shortcode` completions (`suggestions`). -->
        <div class="suggest" role="presentation" onpointerdown={(e) => e.preventDefault()} style="bottom:{58 + raised}px;border-radius:{rad(10)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(0.8)}">
          <div class="suggest-title" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">
            {app.mobile ? 'Emojis · toque para escolher' : 'Emojis · Tab ou Enter para escolher'}
          </div>
          {#each shortcodes as emoji, i (i)}
            <div
              class="suggest-row"
              role="presentation"
              onclick={(e) => {
                e.stopPropagation();
                completeShortcode(emoji.glyph);
              }}
              style="height:34px;border-radius:{rad(6)}px;--hover:{hover(p)};{i === chosen ? `background:${active(p)}` : ''}"
            >
              <div class="noshrink" style="font-size:{ts(20)}px">{emoji.glyph}</div>
              <div class="noshrink" style="font-size:{ts(FONT)}px;color:{rgb(p.text)}">{emojiCode(emoji)}</div>
              <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{emoji.name}</div>
            </div>
          {/each}
        </div>
      {/if}
      {#if replyingTo}
        {@const look = personLook(replyingTo.message.author_id, replyingTo.message.author)}
        {@const mine = me === replyingTo.message.author_id}
        <div
          class="reply-bar"
          style="border-radius:{rad(10)}px {rad(10)}px 0 0;background:{rgba(p.glass_elevated)};font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}"
        >
          <LineIcon name={line.REPLY} size={14} color={rgb(p.muted)} />
          <div class="noshrink">Respondendo a</div>
          <div class="truncate" style="{nameStyle(look.font, FONT_SM)}font-weight:600;color:{rgb(look.color)}">{look.name}</div>
          <div class="grow"></div>
          {#if !mine}
            <div
              class="ping"
              role="presentation"
              use:tip={replyingTo.ping ? 'Quem escreveu vai ser mencionado. Clique para não mencionar.' : 'Clique para mencionar quem escreveu.'}
              onclick={() => app.chat.replying && (app.chat.replying.ping = !app.chat.replying.ping)}
              style="border-radius:{rad(5)}px;font-size:{ts(11)}px;color:{rgb(replyingTo.ping ? p.accent : p.muted)};--hover:{hover(p)}"
            >
              <LineIcon name={line.AT} size={13} color={rgb(replyingTo.ping ? p.accent : p.muted)} />
              {replyingTo.ping ? 'Ativado' : 'Desativado'}
            </div>
          {/if}
          <div class="x center" role="presentation" use:tip={'Cancelar resposta (Esc)'} onclick={() => (app.chat.replying = null)} style="--hover:{hover(p)}">
            <LineIcon name={line.X} size={14} color={rgb(p.muted)} />
          </div>
        </div>
      {/if}
      {#if app.chat.editing}
        <div
          class="reply-bar"
          style="border-radius:{rad(10)}px {rad(10)}px 0 0;background:{withAlpha(p.accent, 0.12)};opacity:1;font-size:{ts(FONT_SM)}px;color:{rgb(p.text)}"
        >
          <LineIcon name={line.PENCIL} size={13} color={rgb(p.accent)} />
          <div class="grow">Editando mensagem{app.mobile ? '' : ' · Esc cancela · Enter salva'}</div>
          <div class="pointer" role="presentation" onclick={() => extras.cancelEdit()}>
            <LineIcon name={line.X} size={14} color={rgb(p.muted)} />
          </div>
        </div>
      {/if}
      <Attachments />
      <div
        class="composer"
        role="presentation"
        onclick={() => input?.focus()}
        style="border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};border:1px solid {focused ? withAlpha(p.accent, 0.6) : rgba(p.glass_border)};{app.chat.editing ? 'padding-left:14px' : ''}"
      >
        {#if !app.chat.editing && app.features.images}
          <div class="icon-button" role="presentation" onclick={(e) => { e.stopPropagation(); extras.choosePictures(); }} use:tip={'Mandar imagem (ou cole / arraste aqui)'} style="border-radius:{rad(6)}px;--hover:{hover(p)}">
            <div class="attach center" style="--bg:{rgb(p.muted)};--bg-hover:{rgb(p.text)}">
              <LineIcon name={line.PLUS} size={15} color={rgb(contentSolid(p))} />
            </div>
          </div>
        {/if}
        <textarea
          bind:this={input}
          bind:value={app.chat.draft}
          rows="1"
          {placeholder}
          onkeydown={keydown}
          oninput={typed}
          onkeyup={syncCaret}
          onpointerup={syncCaret}
          onpaste={(e) => extras.onPaste(e)}
          onfocus={() => {
            focused = true;
            syncCaret();
          }}
          onblur={() => (focused = false)}
          style="font-size:{ts(FONT + 2)}px;line-height:{ts(22)}px;color:{rgb(p.text)};caret-color:{rgb(p.accent)};--placeholder:{rgb(p.muted)}"
        ></textarea>
        {#if count > MAX_MESSAGE - 200}
          <div style="font-size:{ts(11)}px;color:{rgb(count > MAX_MESSAGE ? p.danger : p.muted)}">{MAX_MESSAGE - count}</div>
        {/if}
        {#if app.features.gifs}
        <div class="icon-button gif" role="presentation" onclick={(e) => { e.stopPropagation(); extras.openChatPicker({ kind: 'gif' }); }} use:tip={'GIFs do Klipy'} style="border-radius:{rad(6)}px;--hover:{hover(p)};--muted:{rgb(gifOn ? p.text : p.muted)};--text:{rgb(p.text)};background:{gifOn ? active(p) : ''}">
          <div class="gif-mark" style="border-radius:{rad(4)}px;font-size:{ts(9.5)}px">GIF</div>
        </div>
        {/if}
        <div class="icon-button emoji" role="presentation" onclick={(e) => { e.stopPropagation(); extras.openChatPicker({ kind: 'emoji' }); }} use:tip={'Emojis'} style="border-radius:{rad(6)}px;--hover:{hover(p)};--muted:{rgb(emojiOn ? p.text : p.muted)};background:{emojiOn ? active(p) : ''}">
          <div class="smile"><LineIcon name={line.SMILE} size={21} /></div>
        </div>
        {#if app.mobile && (app.chat.draft.trim() || extras.attachments.length || app.chat.editing)}
          <!-- A phone's Enter makes a new line: this sends. Pressing it keeps the keyboard up. -->
          <div
            class="send noshrink center"
            role="presentation"
            onpointerdown={(e) => e.preventDefault()}
            onclick={(e) => {
              e.stopPropagation();
              void app.sendChat();
            }}
            style="background:{rgb(p.accent)}"
          >
            <LineIcon name={line.SEND} size={18} color={rgb(readableName(0xffffff, p.accent))} />
          </div>
        {/if}
      </div>
      <div class="under-note" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">
        {#if typingLine}
          <LoadingDots color={p.muted} style="opacity:0.8" />
          <div style="font-weight:600">{typingLine}</div>
        {/if}
        <div class="grow"></div>
        <div style="display:flex;align-items:center;gap:8px;min-width:0">
          {#if note.warning}
            <div class="truncate" style="color:{rgb(note.color)}">{note.warning}</div>
          {/if}
          {#if note.warning}
            <div class="noshrink" style="color:{rgb(note.color)};font-weight:600">{Math.min(stored, limit)}/{limit}</div>
          {/if}
        </div>
      </div>
    </div>
  {/if}
</div>

{#snippet pendingRow(pending: Pending, head: boolean)}
  {@const user = app.user!}
  {@const repliedTo = repliedName(pending.reply_to)}
  <div class="row rel fresh" style="padding:{head ? 12 : 1}px 20px 1px 60px">
    {#if head}
      <div class="abs" style="left:16px;top:12px;opacity:0.6">
        <DecoratedAvatar user={user.id} version={user.avatar_version} size={32} decoration={user.decoration} t={app.artT(false, t)} />
      </div>
    {/if}
    <div class="col" style="min-width:0">
      {#if head}
        <div style="{nameStyle(user.name_font, FONT + 2)}font-weight:600;color:{rgb(app.nameColorFor(user.id, contentSolid(p), p.text))};opacity:0.6">
          {user.display_name}
        </div>
      {/if}
      {#if repliedTo}
        <div style="display:flex;align-items:center;gap:4px;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
          <LineIcon name={line.REPLY} size={13} color={rgb(p.muted)} />
          Respondendo a {repliedTo}
        </div>
      {/if}
      {#if pending.content}
        <div style="font-size:{ts(FONT + 2)}px;line-height:{ts(22)}px;color:{rgb(pending.failed ? p.danger : p.muted)};white-space:pre-wrap;{nudgeCss(bodyFont, ts(FONT + 2), ts(22))}">
          {shown(pending.content).text}
        </div>
      {/if}
      {#if extras.pending_pictures[pending.nonce]}
        <ChatPicture pending={{ ...extras.pending_pictures[pending.nonce], failed: !!pending.failed }} />
      {/if}
      {#if pending.gif}<div style="opacity:0.6"><GifView gif={pending.gif} plain /></div>{/if}
      {#if pending.failed}
        <div style="display:flex;flex-wrap:wrap;gap:0 8px;font-size:{ts(11)}px;color:{rgb(p.danger)}" class="pointer" role="presentation" onclick={() => discard(pending.nonce)}>
          Não enviada: {pending.failed}
          {#if !extras.pending_pictures[pending.nonce] && !pending.gif}
            <div style="text-decoration:underline;font-weight:600" role="presentation" onclick={(e) => { e.stopPropagation(); app.retrySend(room, pending.nonce); }}>Tentar de novo</div>
          {/if}
          <div style="text-decoration:underline">Descartar</div>
        </div>
      {/if}
    </div>
  </div>
{/snippet}

<style>
  .chat-view {
    --message-ms: 170ms;
    position: relative;
    flex: 1 1 0%;
    min-height: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .list {
    flex: 1 1 0%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    overflow-x: hidden;
    scrollbar-width: none;
  }
  .list::-webkit-scrollbar {
    display: none;
  }
  .content {
    position: relative;
    flex: 1 0 auto;
    display: flex;
    flex-direction: column;
  }
  .older {
    padding: 0 12px;
    height: 28px;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    cursor: pointer;
  }
  .older:hover {
    background: var(--hover) !important;
  }
  .row {
    position: relative;
    flex-shrink: 0;
  }
  .msg-row {
    content-visibility: auto;
    contain-intrinsic-size: auto 64px;
  }
  .msg-row:hover {
    background: var(--row-hover) !important;
  }
  .msg-row.hot {
    content-visibility: visible;
  }
  .row.fresh {
    animation: message-in var(--message-ms, 180ms) cubic-bezier(0.22, 1, 0.36, 1) both;
  }
  @keyframes message-in {
    from {
      opacity: 0;
      transform: translate3d(0, 8px, 0) scale(0.99);
    }
  }
  .row.style-1 {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .row.style-2 {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }
  .row.style-2.mine {
    align-items: flex-end;
  }
  .bubble {
    max-width: 560px;
    min-width: 0;
    padding: 7px 12px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  :global(.mobile) .message-text {
    user-select: none;
    -webkit-user-select: none;
  }
  .message-text {
    white-space: pre-wrap;
    user-select: text;
    -webkit-user-select: text;
    cursor: text;
  }
  .b {
    font-weight: 700;
  }
  .it {
    font-style: italic;
  }
  .u {
    text-decoration: underline;
  }
  .st {
    text-decoration: line-through;
  }
  .u.st {
    text-decoration: underline line-through;
  }
  .code {
    padding: 1px 4px;
    border-radius: 4px;
    background: var(--code-bg);
    font-family: 'Cascadia Code', Consolas, monospace;
    font-size: 0.88em;
  }
  .spoiler {
    border-radius: 4px;
    background: var(--spoiler-open);
    transition: background 0.15s, color 0.15s;
  }
  .spoiler.hidden {
    background: var(--spoiler);
    color: transparent;
    cursor: pointer;
    user-select: none;
    -webkit-user-select: none;
  }
  .spoiler.hidden * {
    color: transparent !important;
    background: transparent !important;
    pointer-events: none;
  }
  .quote {
    margin: 2px 0;
    padding-left: 10px;
  }
  .bullet {
    display: flex;
    gap: 8px;
  }
  .code-block {
    white-space: normal;
    margin: 4px 0;
    max-width: 720px;
    background: var(--code-bg);
    border: 1px solid var(--code-border);
    overflow: hidden;
  }
  .code-head {
    height: 26px;
    padding: 0 4px 0 10px;
    display: flex;
    align-items: center;
    font-family: 'Cascadia Code', Consolas, monospace;
    user-select: none;
    -webkit-user-select: none;
  }
  .copy {
    height: 22px;
    padding: 0 6px;
    border-radius: 5px;
    display: flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
    font-family: inherit;
  }
  .copy:hover {
    background: var(--hover);
  }
  pre {
    max-height: 420px;
    margin: 0;
    padding: 2px 10px 10px;
    overflow: auto;
    font-family: 'Cascadia Code', Consolas, monospace;
    white-space: pre;
    tab-size: 4;
  }
  .date-pill {
    position: absolute;
    top: 8px;
    left: 50%;
    translate: -50% 0;
    z-index: 4;
    height: 24px;
    padding: 0 10px;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    font-weight: 600;
    white-space: nowrap;
    pointer-events: none;
  }
  .new-line {
    margin: 10px 16px 0;
    display: flex;
    align-items: center;
    color: var(--danger);
  }
  .new-tag {
    padding: 0 6px;
    height: 16px;
    display: flex;
    align-items: center;
    border-radius: 0 4px 4px 0;
    background: var(--danger);
    color: #ffffff;
    font-weight: 600;
  }
  .skeleton {
    margin-top: auto;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 22px;
    animation: skeleton 1.2s ease-in-out infinite alternate;
  }
  .skeleton.still {
    animation: none;
  }
  .sk-row {
    display: flex;
    gap: 16px;
  }
  .sk-avatar {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
    border-radius: 9999px;
    background: var(--shade);
  }
  .sk-line {
    border-radius: 6px;
    background: var(--shade);
  }
  @keyframes skeleton {
    from {
      opacity: 1;
    }
    to {
      opacity: 0.45;
    }
  }
  .link {
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
    text-decoration-thickness: 1px;
  }
  .mention {
    background: var(--bg);
    cursor: pointer;
  }
  .mention:hover {
    background: var(--bg-lit);
  }
  .name:hover {
    text-decoration: underline;
  }
  .send {
    width: 32px;
    height: 32px;
    border-radius: var(--ctl);
  }
  .reply-line {
    height: 20px;
    margin-bottom: 2px;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .reply-line > .preview,
  .reply-line > .gone {
    position: relative;
    top: var(--nudge, 0px);
  }
  .reply-line:hover .preview {
    color: var(--text);
  }
  .reaction {
    display: flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
  }
  .reaction:hover {
    border-color: var(--hover) !important;
  }
  .actions {
    position: absolute;
    top: -16px;
    right: 16px;
    padding: 2px;
    display: flex;
    gap: 2px;
  }
  .act {
    width: 30px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .act {
    color: var(--rest);
  }
  :global(.mobile) .act {
    width: 38px;
    height: 38px;
  }
  .act.quick {
    transition: transform 0.12s;
  }
  .act.quick:hover {
    transform: scale(1.22);
  }
  .act:hover {
    background: var(--hover);
    color: var(--color);
  }
  .scrollbar {
    position: absolute;
    top: 0;
    bottom: 0;
    right: 3px;
    width: 10px;
  }
  .thumb {
    position: absolute;
    left: 2px;
    right: 2px;
    border-radius: 9999px;
  }
  .scrollbar:hover .thumb {
    background: var(--hover) !important;
  }
  .jump {
    position: absolute;
    bottom: 6px;
    left: 16px;
    right: 16px;
    height: 30px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: pointer;
    font-weight: 600;
  }
  .composer-box {
    padding: 0 16px 16px;
  }
  .under-note {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 0;
    height: 16px;
    display: flex;
    align-items: center;
    gap: 8px;
    pointer-events: none;
  }
  .reply-bar {
    margin-bottom: -6px;
    padding: 6px 12px 12px;
    opacity: 0.95;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ping {
    flex-shrink: 0;
    padding: 0 6px;
    height: 20px;
    display: flex;
    align-items: center;
    gap: 3px;
    cursor: pointer;
    font-weight: 600;
  }
  .ping:hover,
  .x:hover {
    background: var(--hover);
  }
  .suggest {
    position: absolute;
    left: 16px;
    right: 16px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    z-index: 5;
  }
  .suggest-title {
    padding: 4px 8px;
    font-weight: 600;
  }
  .suggest-row {
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  .suggest-row:hover {
    background: var(--hover) !important;
  }
  .x {
    flex-shrink: 0;
    width: 22px;
    height: 22px;
    border-radius: var(--ctl-sm);
    cursor: pointer;
  }
  .composer {
    position: relative;
    min-height: 42px;
    padding: 5px 6px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: text;
    transition: border-color 0.16s var(--ease), box-shadow 0.16s var(--ease);
  }
  .icon-button {
    height: 32px;
    min-width: 32px;
    padding: 0 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
    transition: background-color 0.12s var(--ease), transform 0.12s var(--ease);
  }
  .icon-button:hover {
    background: var(--hover);
  }
  .icon-button:active {
    transform: scale(0.94);
  }
  .attach {
    width: 20px;
    height: 20px;
    border-radius: var(--ctl-sm);
    background: var(--bg);
  }
  .icon-button:hover .attach {
    background: var(--bg-hover);
  }
  .gif-mark {
    padding: 0 4px;
    height: 18px;
    border: 2px solid var(--muted);
    display: flex;
    align-items: center;
    font-weight: 600;
    color: var(--muted);
  }
  .gif:hover .gif-mark {
    border-color: var(--text);
    color: var(--text);
  }
  .smile {
    color: var(--muted);
    display: flex;
  }
  .emoji:hover .smile {
    color: #f5b942;
  }
  textarea {
    flex: 1 1 0%;
    min-width: 0;
    max-height: 220px;
    resize: none;
    border: none;
    outline: none;
    background: transparent;
    font-family: inherit;
    padding: 0;
    overflow-y: auto;
    scrollbar-width: none;
    user-select: text;
    -webkit-user-select: text;
  }
  textarea::placeholder {
    color: var(--placeholder);
    opacity: 1;
  }
</style>
