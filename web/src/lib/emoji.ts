// Port of crates/app/src/ui/emoji.rs (data: data/emoji.tsv, generated from emojibase-data
// 16.0.3, MIT): emoji for the picker, `:shortcode:` completion and the jumbo rule (the
// jumbo rule itself lives in chatText.ts), plus the picker's rows (`chat::emoji_rows`).

import raw from './data/emoji.tsv?raw';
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

let cache: Emoji[] | null = null;

export function all(): Emoji[] {
  if (cache) return cache;
  const list: Emoji[] = [];
  for (const line of raw.split(/\r?\n/)) {
    if (!line || line.startsWith('#')) continue;
    const cols = line.split('\t');
    const category = Number.parseInt(cols[1] ?? '', 10);
    if (!cols[0] || Number.isNaN(category) || cols[2] === undefined) continue;
    list.push({ glyph: cols[0], category, name: cols[2], codes: cols[3] ?? '', tags: cols[4] ?? '' });
  }
  return (cache = list);
}

export function find(glyph: string): Emoji | undefined {
  return all().find((e) => e.glyph === glyph);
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
  all().forEach((e, i) => {
    const codes = e.codes.toLowerCase();
    const list = codes.split(',');
    const name = fold(e.name);
    let score: number;
    if (list.some((c) => c === q)) score = 0;
    else if (list.some((c) => c.startsWith(q))) score = 1;
    else if (name.startsWith(q)) score = 2;
    else if (name.includes(q) || codes.includes(q)) score = 3;
    else if (fold(e.tags).split(' ').some((t) => t.startsWith(q))) score = 4;
    else return;
    scored.push([score, i, e]);
  });
  scored.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  return scored.slice(0, limit).map(([, , e]) => e);
}

/** Emoji for an exact shortcode (`joy`, `+1`), if any. */
export function byCode(code: string): Emoji | undefined {
  const c = code.toLowerCase();
  return all().find((e) => e.codes.split(',').some((x) => x === c));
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
  CATEGORIES.forEach(([label], index) => {
    push(label.toUpperCase(), all().filter((e) => e.category === index).map((e) => e.glyph));
  });
  return { rows, starts };
}
