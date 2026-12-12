import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { ChatMessage } from '../src/lib/types.ts';
import type { Look } from '../src/lib/chat/look.ts';
import { buildRows, firstNewId, groupMs, newBelowCount, pinged, type Row } from '../src/lib/chat/rows.ts';

const base = new Date(2026, 5, 10, 10, 0).getTime();
const message = (id: string, author: string, minutes: number, more: Partial<ChatMessage> = {}) =>
  ({ id, author_id: author, author: null, content: id, gif: null, created_at: base + minutes * 60_000, edited_at: null, reactions: [], nonce: null, reply_to: null, reply_ping: false, reply: null, image: null, ...more }) as ChatMessage;
const looks = new Map<string, Look>();
const lookFor = (m: ChatMessage): Look => {
  const day = new Date(m.created_at).toDateString();
  const key = `${m.id}|${day}`;
  let look = looks.get(key);
  if (!look) looks.set(key, (look = { text: m.content, links: [], mentions: [], blocks: [], jumbo: false, day, date: day, full: day, stamp: day, clock: '' }));
  return look;
};
const heads = (rows: Row[]) => rows.map((row) => row.head);

test('messages group by author, time, day, reply and divider', () => {
  const list = [
    message('a', 'ana', 0),
    message('b', 'ana', 1),
    message('c', 'bia', 2),
    message('d', 'bia', 2 + groupMs / 60_000),
    message('e', 'bia', 3 + 2 * (groupMs / 60_000)),
    message('f', 'bia', 4 + 2 * (groupMs / 60_000), { reply_to: 'a' }),
    message('g', 'bia', 5 + 2 * (groupMs / 60_000)),
    message('h', 'bia', 24 * 60),
  ];
  const { list: rows } = buildRows(list, lookFor, null, new Map());
  assert.deepEqual(heads(rows), [true, false, true, false, true, true, false, true]);
  assert.deepEqual(rows.map((row) => row.day), [true, false, false, false, false, false, false, true]);
  assert.deepEqual(heads(buildRows(list, lookFor, 'b', new Map()).list).slice(0, 3), [true, true, true]);
});

test('unchanged rows keep their identity', () => {
  const list = [message('a', 'ana', 0), message('b', 'ana', 1)];
  const first = buildRows(list, lookFor, null, new Map());
  const grown = [...list, message('c', 'ana', 2)];
  const second = buildRows(grown, lookFor, null, first.next);
  assert.equal(second.list[0], first.list[0]);
  assert.equal(second.list[1], first.list[1]);
  assert.equal(second.next.size, 3);
  const divided = buildRows(grown, lookFor, 'b', second.next);
  assert.equal(divided.list[0], second.list[0]);
  assert.notEqual(divided.list[1], second.list[1]);
  const replaced = buildRows([list[0], { ...list[1] }], lookFor, null, first.next);
  assert.notEqual(replaced.list[1], first.list[1]);
  assert.equal(replaced.next.size, 2);
});

test('who a message pings', () => {
  const mention = { mentions: [{ start: 0, end: 4, user: 'eu' }] };
  const none = { mentions: [] };
  assert.equal(pinged(message('a', 'ana', 0), mention, 'eu'), true);
  assert.equal(pinged(message('a', 'eu', 0), mention, 'eu'), false);
  assert.equal(pinged(message('a', 'ana', 0), mention, ''), false);
  assert.equal(pinged(message('a', 'ana', 0), none, 'eu'), false);
  const reply = { author_id: 'eu' } as ChatMessage['reply'];
  assert.equal(pinged(message('a', 'ana', 0, { reply_ping: true, reply }), none, 'eu'), true);
  assert.equal(pinged(message('a', 'ana', 0, { reply_ping: false, reply }), none, 'eu'), false);
});

test('first new message and how many arrived below', () => {
  const list = [message('a', 'ana', 0), message('b', 'eu', 1), message('c', 'eu', 2), message('d', 'bia', 3), message('e', 'ana', 4)];
  assert.equal(firstNewId(list, base, 'eu'), 'd');
  assert.equal(firstNewId(list, base + 4 * 60_000, 'eu'), null);
  assert.equal(newBelowCount(list, base, 'eu'), 2);
  assert.equal(newBelowCount(list, base + 4 * 60_000, 'eu'), 0);
  assert.equal(newBelowCount(list, 0, 'eu'), 3);
});
