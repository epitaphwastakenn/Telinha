import assert from 'node:assert/strict';
import { test } from 'node:test';
import { lastOwnMessage, nonceOf, olderMerged, overLimit, withoutMessage } from '../src/lib/app/chatLogic.ts';
import { channelsOf, inGroup, isDm, streamChannelOf } from '../src/lib/app/groups.ts';
import type { ChatMessage, Channel, Group, StreamInfo } from '../src/lib/types.ts';

const message = (id: string, author: string, more: Partial<ChatMessage> = {}) =>
  ({ id, author_id: author, author: null, content: id, gif: null, created_at: 0, edited_at: null, reactions: [], nonce: null, reply_to: null, reply_ping: false, reply: null, image: null, ...more }) as ChatMessage;
const channel = (id: string, kind: 'text' | 'stream', position: number) => ({ id, kind, name: id, position, restricted: false, roles: [] }) as Channel;
const group = (channels: Channel[], kind = 'group') => ({ id: 'g1', name: 'G', owner_id: '', icon_version: 0, kind, members: [], channels, roles: [] }) as Group;

test('a nonce joins the clock and the count', () => {
  assert.equal(nonceOf(1700, 3), '1700-3');
});

test('an older page goes in front, without what is already there', () => {
  const current = [message('c', 'u1'), message('d', 'u2')];
  const merged = olderMerged(current, [message('a', 'u1'), message('b', 'u1'), message('c', 'u9')]);
  assert.deepEqual(merged.map((m) => m.id), ['a', 'b', 'c', 'd']);
  assert.equal(merged[2], current[0]);
  assert.deepEqual(olderMerged(current, []), current);
});

test('a deleted message goes, and its replies lose their original', () => {
  const reply = { author_id: 'u1' } as ChatMessage['reply'];
  const list = [message('a', 'u1'), message('b', 'u2', { reply_to: 'a', reply }), message('c', 'u2', { reply_to: 'z', reply })];
  const left = withoutMessage(list, 'a');
  assert.deepEqual(left.map((m) => m.id), ['b', 'c']);
  assert.equal(left[0].reply, null);
  assert.equal(left[0].reply_to, 'a');
  assert.equal(left[1], list[2]);
});

test('the last own message with text is the one to edit', () => {
  const list = [message('a', 'me'), message('b', 'u2'), message('c', 'me'), message('d', 'me', { content: '' }), message('e', 'u2')];
  assert.equal(lastOwnMessage(list, 'me')?.id, 'c');
  assert.equal(lastOwnMessage(list, 'u9'), undefined);
  assert.deepEqual(list.map((m) => m.id), ['a', 'b', 'c', 'd', 'e']);
});

test('the limit counts characters, not code units', () => {
  assert.equal(overLimit('😀😀', 2), false);
  assert.equal(overLimit('😀😀😀', 2), true);
  assert.equal(overLimit('abc', 3), false);
});

test('a chat key belongs to its group', () => {
  assert.equal(inGroup('g1', 'g1'), true);
  assert.equal(inGroup('g1/c1', 'g1'), true);
  assert.equal(inGroup('g10/c1', 'g1'), false);
  assert.equal(inGroup('g2', 'g1'), false);
});

test('channels come by kind in sidebar order', () => {
  const g = group([channel('s2', 'stream', 3), channel('t2', 'text', 1), channel('s1', 'stream', 2), channel('t1', 'text', 0)]);
  assert.deepEqual(channelsOf(g, false).map((c) => c.id), ['t1', 't2']);
  assert.deepEqual(channelsOf(g, true).map((c) => c.id), ['s1', 's2']);
  assert.equal(isDm(g), false);
  assert.equal(isDm(group([], 'dm')), true);
});

test('a stream without a channel belongs to the first stream channel', () => {
  const g = group([channel('s2', 'stream', 3), channel('s1', 'stream', 2)]);
  assert.equal(streamChannelOf(g, { channel_id: 's2' } as StreamInfo), 's2');
  assert.equal(streamChannelOf(g, { channel_id: null } as unknown as StreamInfo), 's1');
  assert.equal(streamChannelOf(group([]), {} as StreamInfo), null);
});
