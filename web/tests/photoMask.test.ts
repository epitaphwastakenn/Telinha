import assert from 'node:assert/strict';
import { test } from 'node:test';
import { solidDisc } from '../src/lib/art/photoMask.ts';

const side = 32;
const photo = (alpha: (x: number, y: number) => number) => {
  const data = new Uint8ClampedArray(side * side * 4);
  for (let y = 0; y < side; y++) for (let x = 0; x < side; x++) data[(y * side + x) * 4 + 3] = alpha(x, y);
  return data;
};

test('an opaque photo, or one only cut to a circle, is solid', () => {
  assert.ok(solidDisc(photo(() => 255), side));
  assert.ok(solidDisc(photo((x, y) => (Math.hypot(x - 15.5, y - 15.5) <= 15.5 ? 255 : 0)), side));
});

test('a see-through spot anywhere inside the circle is not', () => {
  assert.ok(!solidDisc(photo((x, y) => (x === 16 && y === 16 ? 0 : 255)), side));
  assert.ok(!solidDisc(photo((x, y) => (x === 4 && y === 16 ? 120 : 255)), side));
  assert.ok(!solidDisc(photo(() => 0), side));
});
