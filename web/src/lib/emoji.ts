// Port of crates/app/src/ui/emoji.rs (data: data/emoji.tsv, generated from emojibase-data
// 16.0.3, MIT): emoji for the picker, `:shortcode:` completion and the jumbo rule (the
// jumbo rule itself lives in chatText.ts), plus the picker's rows (`chat::emoji_rows`).

import { createSubscriber } from 'svelte/reactivity';
import { fold } from './chatText';

export interface Emoji {
  glyph: string;
  category: number;
  name: string;
  /** Comma-separated shortcodes, e.g. `joy` or `+1,thumbsup`. */
  codes: string;
  tags: string;
}

/** Picker categories in Discord's order, with their Lucide icon (a name of `line`/public icons). */
export const CATEGORIES: [string, string][] = [
  ['Pessoas', 'smile'],
  ['Natureza', 'leaf'],
  ['Comida', 'pizza'],
  ['Atividades', 'gamepad-2'],
  ['Viagens', 'plane'],
  ['Objetos', 'lightbulb'],
  ['Símbolos', 'heart'],
  ['Bandeiras', 'flag'],
];

interface Indexed {
  emoji: Emoji;
  nameFold: string;
  codesLower: string;
  codeList: string[];
  tagWords: string[];
}

interface Index {
  list: Emoji[];
  entries: Indexed[];
  byGlyph: Map<string, Emoji>;
  byShortcode: Map<string, Emoji>;
  byCategory: string[][];
}

let cache: Index | null = null;
let raw: string | null = null;
let loading: Promise<Emoji[]> | null = null;
const waiting = new Set<() => void>();
const track = createSubscriber((update) => {
  waiting.add(update);
  return () => waiting.delete(update);
});
const empty: Index = { list: [], entries: [], byGlyph: new Map(), byShortcode: new Map(), byCategory: CATEGORIES.map(() => []) };

export function emojisLoaded(): boolean {
  return raw != null;
}

export function ensureEmojis(): Promise<Emoji[]> {
  loading ??= import('./data/emoji.tsv?raw').then(
    (m) => {
      raw = m.default;
      cache = null;
      for (const update of waiting) update();
      return index().list;
    },
    (e) => {
      loading = null;
      throw e;
    },
  );
  return loading;
}

function index(): Index {
  if (cache) return cache;
  if (raw == null) {
    track();
    ensureEmojis().catch((e) => console.error('emoji', e));
    return empty;
  }
  const list: Emoji[] = [];
  const entries: Indexed[] = [];
  const byGlyph = new Map<string, Emoji>();
  const byShortcode = new Map<string, Emoji>();
  const byCategory: string[][] = CATEGORIES.map(() => []);
  for (const line of raw.split(/\r?\n/)) {
    if (!line || line.startsWith('#')) continue;
    const cols = line.split('\t');
    const category = Number.parseInt(cols[1] ?? '', 10);
    if (!cols[0] || Number.isNaN(category) || cols[2] === undefined) continue;
    const emoji: Emoji = { glyph: cols[0], category, name: cols[2], codes: cols[3] ?? '', tags: cols[4] ?? '' };
    list.push(emoji);
    const codesLower = emoji.codes.toLowerCase();
    const codeList = codesLower.split(',');
    entries.push({ emoji, nameFold: fold(emoji.name), codesLower, codeList, tagWords: fold(emoji.tags).split(' ') });
    if (!byGlyph.has(emoji.glyph)) byGlyph.set(emoji.glyph, emoji);
    for (const c of emoji.codes.split(',')) if (c !== '' && !byShortcode.has(c)) byShortcode.set(c, emoji);
    byCategory[category]?.push(emoji.glyph);
  }
  return (cache = { list, entries, byGlyph, byShortcode, byCategory });
}

export function all(): Emoji[] {
  return index().list;
}

export function find(glyph: string): Emoji | undefined {
  return index().byGlyph.get(glyph);
}

/** The shortcode shown in the picker footer (`:joy:`), or the name. */
export function code(e: Emoji): string {
  const first = e.codes.split(',').find((c) => c !== '');
  return first ? `:${first}:` : e.name;
}

/** Emojis matching `query` by name, shortcode or keyword; best matches first. */
export function search(query: string, limit: number): Emoji[] {
  const q = fold(query.trim().replace(/^:+|:+$/g, ''));
  if (!q) return [];
  const scored: [number, number, Emoji][] = [];
  index().entries.forEach(({ emoji, nameFold, codesLower, codeList, tagWords }, i) => {
    let score: number;
    if (codeList.includes(q)) score = 0;
    else if (codeList.some((c) => c.startsWith(q))) score = 1;
    else if (nameFold.startsWith(q)) score = 2;
    else if (nameFold.includes(q) || codesLower.includes(q)) score = 3;
    else if (tagWords.some((t) => t.startsWith(q))) score = 4;
    else return;
    scored.push([score, i, emoji]);
  });
  scored.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  return scored.slice(0, limit).map(([, , e]) => e);
}

/** Emoji for an exact shortcode (`joy`, `+1`), if any. */
export function byCode(code: string): Emoji | undefined {
  return index().byShortcode.get(code.toLowerCase());
}

/** Replaces known `:shortcode:`s with their emoji, like Discord does when sending. */
export function replaceShortcodes(text: string): string {
  let out = '';
  let rest = text;
  while (true) {
    const start = rest.indexOf(':');
    if (start < 0) break;
    out += rest.slice(0, start);
    const after = rest.slice(start + 1);
    const end = after.indexOf(':');
    if (end > 0 && /^[A-Za-z0-9_+-]+$/.test(after.slice(0, end))) {
      const found = byCode(after.slice(0, end));
      if (found) {
        out += found.glyph;
        rest = after.slice(end + 1);
        continue;
      }
      out += ':';
      rest = after;
    } else {
      out += ':';
      rest = after;
    }
  }
  return out + rest;
}

/** The `:partial` being typed at the end of `text` (2+ characters), for completion. */
export function typedShortcode(text: string): string | null {
  const start = text.lastIndexOf(':');
  if (start < 0) return null;
  const partial = text.slice(start + 1);
  const before = text.slice(0, start);
  const beforeOk = before === '' || /\s/.test([...before].pop()!);
  return beforeOk && [...partial].length >= 2 && /^[\p{L}\p{N}_+-]+$/u.test(partial) ? partial : null;
}

// ---- The picker's rows (`chat::emoji_rows`) ------------------------------------------

export const EMOJIS_PER_ROW = 9;

/** A category title or up to `EMOJIS_PER_ROW` emojis. */
export type Row = { title: string } | { glyphs: string[] };

/** The rows for `query` (or the recents and categories), and where each tab's rows start. */
export function emojiRows(query: string, recent: string[]): { rows: Row[]; starts: number[] } {
  const rows: Row[] = [];
  const starts: number[] = [];
  const push = (title: string, glyphs: string[]) => {
    if (glyphs.length === 0) return;
    starts.push(rows.length);
    rows.push({ title });
    for (let i = 0; i < glyphs.length; i += EMOJIS_PER_ROW) rows.push({ glyphs: glyphs.slice(i, i + EMOJIS_PER_ROW) });
  };
  if (query.trim()) {
    const found = search(query, 270).map((e) => e.glyph);
    push(`RESULTADOS — ${found.length}`, found);
    return { rows, starts: [] };
  }
  const recents = recent.map((g) => find(g)?.glyph).filter((g): g is string => g !== undefined);
  const hasRecent = recents.length > 0;
  push('USADOS RECENTEMENTE', recents);
  if (!hasRecent) starts.push(0);
  CATEGORIES.forEach(([label], category) => {
    push(label.toUpperCase(), index().byCategory[category] ?? []);
  });
  return { rows, starts };
}
