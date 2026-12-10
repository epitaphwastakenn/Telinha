// The text of chat messages: mentions (`mentions.rs`), links (`links.rs`), emoji
// shortcodes and the jumbo rule (`emoji.rs`). Indices are JS string indices.

export interface Mention {
  start: number;
  end: number;
  user: string;
}

export interface Link {
  start: number;
  end: number;
  url: string;
}

export interface Person {
  id: string;
  name: string;
  username: string;
}

/** Characters that may come right before the `@` of a mention. */
const OPENERS = '([{"\'';

function* tokens(content: string): Generator<[number, number, string]> {
  let search = 0;
  while (true) {
    const start = content.indexOf('<@', search);
    if (start < 0) return;
    const rest = content.slice(start + 2);
    const len = rest.indexOf('>');
    if (len >= 1 && len <= 64 && /^[A-Za-z0-9_-]+$/.test(rest.slice(0, len))) {
      search = start + 2 + len + 1;
      yield [start, search, rest.slice(0, len)];
    } else search = start + 2;
  }
}

export function mentionsUser(content: string, user: string): boolean {
  for (const [, , id] of tokens(content)) if (id === user) return true;
  return false;
}

/** `content` as shown: each `<@id>` becomes "@Name" ("alguém" for unknown people). */
export function renderMentions(content: string, name: (id: string) => string | null): [string, Mention[]] {
  let text = '';
  const found: Mention[] = [];
  let last = 0;
  for (const [start, end, id] of tokens(content)) {
    text += content.slice(last, start);
    const at = text.length;
    text += '@' + (name(id) ?? 'alguém');
    found.push({ start: at, end: text.length, user: id });
    last = end;
  }
  text += content.slice(last);
  return [text, found];
}

const isWordChar = (c: string) => /[\p{L}\p{N}_]/u.test(c);

/** How many characters of `text` spell `word` (ignoring case), when the word ends there. */
function spelled(text: string, word: string): number | null {
  const chars = [...text];
  const expected = [...word];
  let i = 0;
  for (const e of expected) {
    const c = chars[i];
    if (c === undefined || c.toLowerCase() !== e.toLowerCase()) return null;
    i++;
  }
  const end = chars.slice(0, i).join('').length;
  const next = text[end];
  return next === undefined || !isWordChar(next) ? end : null;
}

/** The draft as sent: "@Name" or "@username" of someone in `people` becomes `<@id>`. */
export function encodeMentions(text: string, people: Person[]): string {
  let out = '';
  let copied = 0;
  let index = 0;
  while (true) {
    const at = text.indexOf('@', index);
    if (at < 0) break;
    index = at + 1;
    const prev = at > 0 ? text[at - 1] : undefined;
    if (prev !== undefined && !(/\s/.test(prev) || OPENERS.includes(prev))) continue;
    const after = text.slice(at + 1);
    let best: [number, Person] | null = null;
    for (const person of people) {
      for (const word of [person.name, person.username]) {
        if (!word) continue;
        const len = spelled(after, word);
        if (len != null && (!best || len > best[0])) best = [len, person];
      }
    }
    if (best) {
      out += text.slice(copied, at) + `<@${best[1].id}>`;
      copied = at + 1 + best[0];
      index = copied;
    }
  }
  return out + text.slice(copied);
}

/** The `@partial` being typed at the end of `before`, if any. */
export function typedMention(before: string): string | null {
  const at = before.lastIndexOf('@');
  if (at < 0) return null;
  const partial = before.slice(at + 1);
  const prev = at > 0 ? before[at - 1] : undefined;
  const starts = prev === undefined || /\s/.test(prev) || OPENERS.includes(prev);
  return starts && !/\s/.test(partial) && [...partial].length <= 32 ? partial : null;
}

const foldMap: Record<string, string> = {
  á: 'a', à: 'a', â: 'a', ã: 'a', ä: 'a', é: 'e', è: 'e', ê: 'e', ë: 'e', í: 'i', ì: 'i', î: 'i', ï: 'i',
  ó: 'o', ò: 'o', ô: 'o', õ: 'o', ö: 'o', ú: 'u', ù: 'u', û: 'u', ü: 'u', ç: 'c',
};
const foldChars = /[áàâãäéèêëíìîïóòôõöúùûüç]/g;
const foldOne = (c: string) => foldMap[c];
const nonAscii = /[^\x00-\x7f]/;

export function fold(text: string): string {
  const lower = text.toLowerCase();
  return nonAscii.test(lower) ? lower.replace(foldChars, foldOne) : lower;
}

export function matchingPeople(people: Person[], partial: string, max: number): Person[] {
  const query = fold(partial);
  const found: [boolean, string, Person][] = [];
  for (const person of people) {
    const name = fold(person.name), username = fold(person.username);
    const starts = name.startsWith(query) || username.startsWith(query) || name.split(/\s+/).some((w) => w.startsWith(query));
    if (starts || name.includes(query) || username.includes(query)) found.push([!starts, name, person]);
  }
  found.sort((a, b) => Number(a[0]) - Number(b[0]) || (a[1] < b[1] ? -1 : a[1] > b[1] ? 1 : 0));
  return found.slice(0, max).map(([, , p]) => p);
}

const TRAILING = ".,!?;:'\"*_~";

export function findLinks(text: string): Link[] {
  const links: Link[] = [];
  let search = 0;
  while (search < text.length) {
    const rest = text.slice(search);
    const offsets = ['https://', 'http://', 'www.'].map((p) => rest.indexOf(p)).filter((i) => i >= 0);
    if (offsets.length === 0) break;
    const start = search + Math.min(...offsets);
    const prev = start > 0 ? text[start - 1] : undefined;
    const boundary = prev === undefined || /\s/.test(prev) || '([{<"\''.includes(prev);
    let end = text.length;
    for (let i = start; i < text.length; i++) {
      if (/\s/.test(text[i]) || text[i] === '<' || text[i] === '>') {
        end = i;
        break;
      }
    }
    let word = text.slice(start, end);
    while (true) {
      let trimmed = word;
      while (trimmed.length && TRAILING.includes(trimmed[trimmed.length - 1])) trimmed = trimmed.slice(0, -1);
      const unbalanced = (open: string, close: string) =>
        trimmed.endsWith(close) && trimmed.split(open).length < trimmed.split(close).length;
      if (unbalanced('(', ')') || unbalanced('[', ']') || unbalanced('{', '}')) trimmed = trimmed.slice(0, -1);
      if (trimmed.length === word.length) break;
      word = trimmed;
    }
    const address = word.replace(/^https?:\/\//, '');
    const host = address.split(/[/?#]/)[0] ?? '';
    if (boundary && host.includes('.') && !host.startsWith('.') && !host.endsWith('.')) {
      const url = word.startsWith('www.') ? `https://${word}` : word;
      links.push({ start, end: start + word.length, url });
      search = start + word.length;
    } else search = start + 1;
  }
  return links;
}

function isEmojiChar(cp: number): boolean {
  return (
    [0x200d, 0xfe0f, 0x20e3, 0xa9, 0xae, 0x2122, 0x2139, 0x24c2, 0x3030, 0x303d, 0x3297, 0x3299, 0x2934, 0x2935].includes(cp) ||
    (cp >= 0x2190 && cp <= 0x21ff) ||
    (cp >= 0x231a && cp <= 0x23ff) ||
    (cp >= 0x25aa && cp <= 0x27bf) ||
    (cp >= 0x2b00 && cp <= 0x2bff) ||
    (cp >= 0x1f000 && cp <= 0x1faff) ||
    (cp >= 0xe0020 && cp <= 0xe007f)
  );
}

/** Messages made only of a few emojis are shown big, like on Discord. */
export function isJumbo(text: string): boolean {
  const t = text.trim();
  if (!t) return false;
  let count = 0;
  for (const c of t) {
    const cp = c.codePointAt(0)!;
    if (/\s/.test(c)) continue;
    if (!isEmojiChar(cp)) return false;
    if (cp !== 0x200d && cp !== 0xfe0f) count++;
  }
  return count <= 27;
}
