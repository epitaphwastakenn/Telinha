import type { ChatMessage } from '../types';
import type { Look } from './look';

export const groupMs = 7 * 60_000;

export interface Row {
  message: ChatMessage;
  look: Look;
  day: boolean;
  head: boolean;
}

export function buildRows(messages: ChatMessage[], lookFor: (message: ChatMessage) => Look, dividerId: string | null, known: Map<string, Row>): { list: Row[]; next: Map<string, Row> } {
  const next = new Map<string, Row>();
  let previous: { author: string; at: number; day: string } | null = null;
  const list = messages.map((message) => {
    const look = lookFor(message);
    const dayChanged = !previous || previous.day !== look.day;
    const head =
      dayChanged ||
      message.reply_to != null ||
      message.id === dividerId ||
      !previous ||
      previous.author !== message.author_id ||
      message.created_at - previous.at > groupMs;
    previous = { author: message.author_id, at: message.created_at, day: look.day };
    const old = known.get(message.id);
    const row = old && old.message === message && old.look === look && old.day === dayChanged && old.head === head ? old : { message, look, day: dayChanged, head };
    next.set(message.id, row);
    return row;
  });
  return { list, next };
}

export function pinged(message: Pick<ChatMessage, 'author_id' | 'reply_ping' | 'reply'>, look: Pick<Look, 'mentions'>, me: string): boolean {
  return (
    message.author_id !== me &&
    !!me &&
    (look.mentions.some((m) => m.user === me) || (message.reply_ping && message.reply?.author_id === me))
  );
}

type Sent = Pick<ChatMessage, 'id' | 'author_id' | 'created_at'>;

export function firstNewId(messages: Sent[], after: number, me: string): string | null {
  return messages.find((m) => m.created_at > after && m.author_id !== me)?.id ?? null;
}

export function newBelowCount(messages: Sent[], leftAt: number, me: string): number {
  let count = 0;
  for (let i = messages.length - 1; i >= 0 && messages[i].created_at > leftAt; i--) if (messages[i].author_id !== me) count += 1;
  return count;
}
