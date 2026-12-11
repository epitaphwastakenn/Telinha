import assert from 'node:assert/strict';
import { test } from 'node:test';
import { baseOf, hueOf, hueShift, splitHue, withHue } from '../src/lib/art/variant.ts';

test('a style id carries its hue after the base', () => {
  assert.deepEqual(splitHue('galaxia'), ['galaxia', 0]);
  assert.deepEqual(splitHue('galaxia-h120'), ['galaxia', 120]);
  assert.deepEqual(splitHue('por-do-sol-h350'), ['por-do-sol', 350]);
  assert.equal(baseOf('arco-iris-h40'), 'arco-iris');
  assert.equal(hueOf('arco-iris-h40'), 40);
  assert.equal(baseOf(null), null);
  assert.equal(hueOf(undefined), 0);
});

test('withHue replaces the hue and drops a full turn', () => {
  assert.equal(withHue('galaxia', 120), 'galaxia-h120');
  assert.equal(withHue('galaxia-h120', 200), 'galaxia-h200');
  assert.equal(withHue('galaxia-h120', 0), 'galaxia');
  assert.equal(withHue('galaxia', 360), 'galaxia');
  assert.equal(withHue('galaxia', -10), 'galaxia-h350');
});

test('every hue id fits what the server accepts', () => {
  for (const base of ['astrolabio', 'tempestade', 'por-do-sol', 'vagalumes']) {
    assert.match(withHue(base, 350), /^[a-z0-9-]{1,24}$/);
  }
});

test('hueShift turns the color and keeps grays', () => {
  assert.equal(hueShift(0xff0000, 0), 0xff0000);
  assert.equal(hueShift(0xff0000, 120), 0x00ff00);
  assert.equal(hueShift(0xff0000, 240), 0x0000ff);
  assert.equal(hueShift(0x00ff00, 360), 0x00ff00);
  assert.equal(hueShift(0x808080, 90), 0x808080);
  assert.equal(hueShift(0xffffff, 200), 0xffffff);
  assert.equal(hueShift(hueShift(0x3b82f6, 100), 260), 0x3b82f6);
});
