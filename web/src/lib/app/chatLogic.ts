import type { ChatMessage } from '../types';

export const nonceOf = (now: number, seq: number) => `${now}-${seq}`;

export function olderMerged(messages: ChatMessage[], older: ChatMessage[]): ChatMessage[] {
  const known = new Set(messages.map((m) => m.id));
  return [...older.filter((m) => !known.has(m.id)), ...messages];
}

export function withoutMessage(messages: ChatMessage[], id: string): ChatMessage[] {
  return messages.filter((m) => m.id !== id).map((m) => (m.reply_to === id ? { ...m, reply: null } : m));
}

export function lastOwnMessage(messages: ChatMessage[], me: string): ChatMessage | undefined {
  return [...messages].reverse().find((m) => m.author_id === me && m.content !== '');
}

export const overLimit = (text: string, limit: number) => [...text].length > limit;
