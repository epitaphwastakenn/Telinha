import assert from 'node:assert/strict';
import test from 'node:test';
import { Keeper } from '../src/lib/keeper.ts';

const wait = (ms: number) => new Promise((next) => setTimeout(next, ms));

function keeper(limit = 2, idleMs = 40) {
  const dropped: string[] = [];
  let made = 0;
  const kept = new Keeper<string>(() => limit, idleMs, (value) => dropped.push(value));
  return { kept, dropped, hold: (key: string) => kept.hold(key, async () => (made++, key)), made: () => made };
}

test('a clip asked for twice is decoded once and goes a while after its last use', async () => {
  const { kept, dropped, hold, made } = keeper();
  const [a, b] = [hold('a'), hold('a')];
  assert.equal(await a.value, 'a');
  assert.equal(await b.value, 'a');
  assert.equal(made(), 1);
  a.release();
  a.release();
  await wait(80);
  assert.deepEqual(dropped, []);
  b.release();
  await wait(10);
  const again = hold('a');
  await wait(80);
  assert.deepEqual(dropped, []);
  assert.equal(made(), 1);
  again.release();
  await wait(80);
  assert.deepEqual(dropped, ['a']);
  assert.equal(kept.size, 0);
});

test('past the limit only clips nobody plays are dropped', async () => {
  const { kept, dropped, hold } = keeper(2, 400);
  const playing = hold('a');
  hold('b').release();
  const [c, d] = [hold('c'), hold('d')];
  await wait(5);
  assert.deepEqual(dropped, ['b']);
  assert.equal(kept.size, 3);
  playing.release();
  await wait(5);
  assert.deepEqual(dropped, ['b', 'a']);
  c.release();
  d.release();
  assert.equal(kept.size, 2);
  hold('e').release();
  hold('f').release();
  await wait(5);
  assert.deepEqual(dropped, ['b', 'a', 'c', 'd']);
});

test('a clip that could not be decoded is tried again', async () => {
  const kept = new Keeper<string>(() => 2, 40, () => assert.fail('nothing to drop'));
  let tries = 0;
  const fail = async () => (tries++, null);
  const first = kept.hold('a', fail);
  assert.equal(await first.value, null);
  await wait(0);
  first.release();
  assert.equal(await kept.hold('a', async () => Promise.reject(new Error('x'))).value, null);
  assert.equal(tries, 1);
  await wait(0);
  assert.equal(kept.size, 0);
});
