import assert from 'node:assert/strict';
import { test } from 'node:test';
import { PlayoutBuffer } from '../src/lib/playoutBuffer.ts';

const sample = (at: number, nacks = 0, rtt = 0.05, freezes = 0) => ({ at, received: at, lost: 0, nacks, freezes, rtt });

test('a clean line keeps the short buffer', () => {
  const buffer = new PlayoutBuffer();
  for (let s = 0; s < 60; s++) assert.equal(buffer.next(sample(s * 2000)), 50);
});

test('loss grows the buffer enough for one resend', () => {
  const buffer = new PlayoutBuffer();
  buffer.next(sample(0));
  assert.equal(buffer.next(sample(2000, 4)), 90);
  assert.equal(buffer.next(sample(4000, 9, 0.12)), 160);
  assert.equal(buffer.next(sample(6000, 12, 0.02)), 160);
});

test('freezes keep growing it, up to the limit', () => {
  const buffer = new PlayoutBuffer();
  buffer.next(sample(0));
  let last = 0;
  for (let s = 1; s < 20; s++) last = buffer.next(sample(s * 2000, s * 5, 0.05, s));
  assert.equal(last, 300);
});

test('a line that calmed down gets its short buffer back', () => {
  const buffer = new PlayoutBuffer();
  buffer.next(sample(0));
  buffer.next(sample(2000, 4, 0.1));
  assert.equal(buffer.next(sample(40_000, 4, 0.1)), 140);
  assert.equal(buffer.next(sample(62_000, 4, 0.1)), 110);
  assert.equal(buffer.next(sample(64_000, 4, 0.1)), 110);
  for (let s = 70; s < 200; s += 2) buffer.next(sample(s * 1000, 4, 0.1));
  assert.equal(buffer.target, 50);
});

test('a new connection does not count as loss', () => {
  const buffer = new PlayoutBuffer();
  buffer.next(sample(0, 50));
  buffer.reset();
  assert.equal(buffer.next(sample(2000, 0)), 50);
  assert.equal(buffer.next(sample(4000, 0)), 50);
});
