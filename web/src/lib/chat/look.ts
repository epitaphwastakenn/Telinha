import type { Link, Mention } from '../chatText';
import type { Block, Range, Span } from '../markup';
import type { ChatMessage } from '../types';
import type { Stamps } from './dates';

export type NameOf = (user: string) => string | null;

export interface Shown {
  text: string;
  links: Link[];
  mentions: Mention[];
}

export interface Look extends Shown, Stamps {
  blocks: Block[];
  jumbo: boolean;
}

export interface Piece {
  text: string;
  link: Link | undefined;
  mention: Mention | undefined;
}

export interface LookTools {
  renderMentions: (content: string, name: NameOf) => [string, Mention[]];
  findLinks: (text: string) => Link[];
  isJumbo: (text: string) => boolean;
  parseMarkup: (text: string, guarded?: Range[]) => Block[];
  plainPreview: (text: string, guarded?: Range[]) => string;
  stampsOf: (at: Date) => Stamps;
}

export type LookSource = Pick<ChatMessage, 'id' | 'content' | 'edited_at' | 'created_at' | 'gif'>;

interface LookEntry {
  content: string;
  edited: number | null;
  at: number;
  gif: boolean;
  today: string;
  named: string;
  look: Look;
}

export function shown(content: string, nameOf: NameOf, tools: Pick<LookTools, 'renderMentions' | 'findLinks'>): Shown {
  const [text, mentions] = tools.renderMentions(content, nameOf);
  const links = tools.findLinks(text).filter((l) => !mentions.some((m) => m.start < l.end && l.start < m.end));
  return { text, links, mentions };
}

export function previewText(content: string, nameOf: NameOf, tools: Pick<LookTools, 'renderMentions' | 'findLinks' | 'plainPreview'>): string {
  const base = shown(content, nameOf, tools);
  return tools.plainPreview(base.text, [...base.links, ...base.mentions]);
}

export function cutSpan(span: Span, look: Pick<Shown, 'links' | 'mentions'>): Piece[] {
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

export function createLooks(tools: LookTools) {
  const cache = new Map<string, LookEntry>();

  function lookOf(message: LookSource, today: string, nameOf: NameOf): Look {
    const gif = !!message.gif;
    const named = message.content.includes('<@') ? tools.renderMentions(message.content, nameOf)[0] : '';
    const known = cache.get(message.id);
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
    const base = shown(message.content, nameOf, tools);
    const look: Look = {
      ...base,
      blocks: tools.parseMarkup(base.text, [...base.links, ...base.mentions]),
      jumbo: !gif && tools.isJumbo(message.content),
      ...tools.stampsOf(new Date(message.created_at)),
    };
    cache.set(message.id, { content: message.content, edited: message.edited_at, at: message.created_at, gif, today, named, look });
    return look;
  }

  function prune(kept: { size: number; has: (id: string) => boolean }) {
    if (cache.size > kept.size + 300) for (const id of cache.keys()) if (!kept.has(id)) cache.delete(id);
  }

  return { lookOf, prune, size: () => cache.size };
}
