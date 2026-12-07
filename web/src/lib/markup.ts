export interface Span {
  text: string;
  start: number;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  code: boolean;
  spoiler: number | null;
}

export type Block =
  | { kind: 'text'; spans: Span[] }
  | { kind: 'quote'; spans: Span[] }
  | { kind: 'heading'; level: number; spans: Span[] }
  | { kind: 'bullet'; spans: Span[] }
  | { kind: 'code'; lang: string; text: string };

export type Range = { start: number; end: number };

type Style = Omit<Span, 'text' | 'start'>;

const plainStyle: Style = { bold: false, italic: false, underline: false, strike: false, code: false, spoiler: null };
const anyMarkup = /(^|\n)(- |\* |> |#{1,3} )|[*_~`|\\]/;
const escapable = '\\*_~`|>#-';
const wordChar = /[\p{L}\p{N}_]/u;

export function hasMarkup(text: string): boolean {
  return anyMarkup.test(text);
}

function parseInline(text: string, base: number, style: Style, guarded: Range[], spoilers: { next: number }): Span[] {
  const spans: Span[] = [];
  let run = '';
  let runStart = base;
  const flush = (at: number) => {
    if (run) spans.push({ text: run, start: runStart, ...style });
    run = '';
    runStart = at;
  };
  const guardAt = (index: number) => guarded.find((g) => g.start <= base + index && base + index < g.end);

  const closing = (from: number, marker: string): number => {
    const single = marker.length === 1;
    for (let j = from; j < text.length; j++) {
      const guard = guardAt(j);
      if (guard) {
        j = guard.end - base - 1;
        continue;
      }
      if (text[j] === '\\') {
        j++;
        continue;
      }
      if (!text.startsWith(marker, j) || /\s/.test(text[j - 1] ?? ' ')) continue;
      if (single) {
        if (marker === '*' && (text[j + 1] === '*' || text[j - 1] === '*')) continue;
        if (marker === '_' && wordChar.test(text[j + 1] ?? '')) continue;
        return j;
      }
      let end = j;
      while (text[end + marker.length] === marker[0]) end++;
      return end;
    }
    return -1;
  };

  const rules: [string, (s: Style) => Style, boolean][] = [
    ['||', (s) => ({ ...s, spoiler: s.spoiler ?? spoilers.next++ }), false],
    ['**', (s) => ({ ...s, bold: true }), false],
    ['__', (s) => ({ ...s, underline: true }), false],
    ['~~', (s) => ({ ...s, strike: true }), false],
    ['*', (s) => ({ ...s, italic: true }), true],
    ['_', (s) => ({ ...s, italic: true }), true]
  ];

  let i = 0;
  while (i < text.length) {
    const guard = guardAt(i);
    if (guard) {
      const stop = Math.min(guard.end - base, text.length);
      run += text.slice(i, stop);
      i = stop;
      continue;
    }
    const char = text[i];
    if (char === '\\' && i + 1 < text.length && escapable.includes(text[i + 1])) {
      flush(base + i + 1);
      run += text[i + 1];
      i += 2;
      continue;
    }
    if (char === '`') {
      const ticks = text.startsWith('``', i) ? 2 : 1;
      const end = text.indexOf('`'.repeat(ticks), i + ticks);
      if (end > i + ticks) {
        flush(base + i);
        spans.push({ text: text.slice(i + ticks, end), start: base + i + ticks, ...style, code: true });
        i = end + ticks;
        runStart = base + i;
        continue;
      }
    }
    let matched = false;
    for (const [marker, apply, edge] of rules) {
      if (!text.startsWith(marker, i)) continue;
      const next = text[i + marker.length];
      if (next === undefined || /\s/.test(next)) continue;
      if (edge && wordChar.test(text[i - 1] ?? '')) continue;
      const end = closing(i + marker.length + 1, marker);
      if (end < 0) continue;
      flush(base + i);
      spans.push(...parseInline(text.slice(i + marker.length, end), base + i + marker.length, apply(style), guarded, spoilers));
      i = end + marker.length;
      runStart = base + i;
      matched = true;
      break;
    }
    if (matched) continue;
    run += char;
    i++;
  }
  flush(base + i);
  return spans;
}

function parseLines(text: string, base: number, guarded: Range[], spoilers: { next: number }): Block[] {
  const blocks: Block[] = [];
  let chunkStart = -1;
  let chunkEnd = -1;
  const endChunk = () => {
    if (chunkStart < 0) return;
    const chunk = text.slice(chunkStart, chunkEnd);
    if (chunk) blocks.push({ kind: 'text', spans: parseInline(chunk, base + chunkStart, plainStyle, guarded, spoilers) });
    chunkStart = -1;
  };
  let at = 0;
  while (at <= text.length) {
    const newline = text.indexOf('\n', at);
    const end = newline < 0 ? text.length : newline;
    const line = text.slice(at, end);
    const heading = /^(#{1,3}) +\S/.exec(line);
    const inline = (skip: number) => parseInline(line.slice(skip), base + at + skip, plainStyle, guarded, spoilers);
    if (line.startsWith('> ')) {
      endChunk();
      const inner = inline(2);
      const last = blocks[blocks.length - 1];
      if (last?.kind === 'quote') last.spans.push({ ...plainStyle, text: '\n', start: base + at }, ...inner);
      else blocks.push({ kind: 'quote', spans: inner });
    } else if (heading) {
      endChunk();
      blocks.push({ kind: 'heading', level: heading[1].length, spans: inline(heading[1].length + 1) });
    } else if (/^[-*] +\S/.test(line)) {
      endChunk();
      blocks.push({ kind: 'bullet', spans: inline(line.indexOf(' ') + 1) });
    } else {
      if (chunkStart < 0) chunkStart = at;
      chunkEnd = end;
    }
    if (newline < 0) break;
    at = newline + 1;
  }
  endChunk();
  return blocks;
}

export function parseMarkup(text: string, guarded: Range[] = []): Block[] {
  if (!hasMarkup(text)) return text ? [{ kind: 'text', spans: [{ text, start: 0, ...plainStyle }] }] : [];
  const blocks: Block[] = [];
  const spoilers = { next: 0 };
  const fence = /```(?:([\w+#.-]{1,20})\n)?([\s\S]+?)```/g;
  let last = 0;
  for (const match of text.matchAll(fence)) {
    const start = match.index;
    const before = text.slice(last, start).replace(/\n$/, '');
    blocks.push(...parseLines(before, last, guarded, spoilers));
    blocks.push({ kind: 'code', lang: match[1] ?? '', text: match[2].replace(/^\n/, '').replace(/\n$/, '') });
    last = start + match[0].length;
    if (text[last] === '\n') last++;
  }
  blocks.push(...parseLines(text.slice(last), last, guarded, spoilers));
  return blocks;
}

export function plainPreview(text: string, guarded: Range[] = []): string {
  if (!hasMarkup(text)) return text;
  const line = (spans: Span[]) => {
    let out = '';
    let spoiler: number | null = null;
    for (const span of spans) {
      if (span.spoiler == null) out += span.text;
      else if (span.spoiler !== spoiler) out += '▒▒▒▒';
      spoiler = span.spoiler;
    }
    return out;
  };
  return parseMarkup(text, guarded).map((block) => (block.kind === 'code' ? block.text : line(block.spans))).join('\n');
}
