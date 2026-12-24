import assert from 'node:assert/strict';
import { test } from 'node:test';
import { SpriteShelf } from '../src/lib/art/spriteShelf.ts';

const shelfOf = (pixels: number, count = 100) => {
  const gone: string[] = [];
  return { gone, shelf: new SpriteShelf<string>(pixels, count, (value) => gone.push(value)) };
};

test('a sprite is found only at the same size, scale and hue', () => {
  const { shelf } = shelfOf(1000);
  shelf.keep('a', 40, 40, 10, 10, 0, 0, 'plain');
  shelf.keep('a', 40, 40, 10, 10, 120, 0, 'green');
  assert.equal(shelf.find('a', 40, 40, 10, 10, 0, 1), 'plain');
  assert.equal(shelf.find('a', 40, 40, 10, 10, 120, 1), 'green');
  assert.equal(shelf.find('a', 40, 40, 15, 15, 0, 1), undefined);
  assert.equal(shelf.find('b', 40, 40, 10, 10, 0, 1), undefined);
  assert.equal(shelf.pixels, 200);
  assert.equal(shelf.count, 2);
});

test('over the budget, the sprite unused for longest leaves first', () => {
  const { shelf } = shelfOf(300);
  for (const [i, name] of ['a', 'b', 'c'].entries()) shelf.keep(name, 1, 1, 10, 10, 0, i, name);
  shelf.find('a', 1, 1, 10, 10, 0, 5000);
  shelf.keep('d', 1, 1, 10, 10, 0, 5000, 'd');
  assert.equal(shelf.find('b', 1, 1, 10, 10, 0, 5000), undefined);
  assert.equal(shelf.find('a', 1, 1, 10, 10, 0, 5000), 'a');
  assert.equal(shelf.find('c', 1, 1, 10, 10, 0, 5000), 'c');
});

test('sprites on screen are kept a little over the budget instead of being drawn again every frame', () => {
  const { shelf } = shelfOf(300);
  const names = ['a', 'b', 'c', 'd', 'e'];
  let drawn = 0;
  for (let frame = 0; frame < 20; frame++) {
    for (const [i, name] of names.entries()) {
      const now = frame * 33 + i;
      if (shelf.find(name, 1, 1, 10, 10, 0, now)) continue;
      drawn++;
      shelf.keep(name, 1, 1, 10, 10, 0, now, name);
    }
  }
  assert.equal(drawn, names.length);
});

test('twice the budget is never passed', () => {
  const { shelf } = shelfOf(300);
  for (let i = 0; i < 50; i++) shelf.keep(`s${i}`, 1, 1, 10, 10, 0, i, `s${i}`);
  assert.ok(shelf.pixels <= 600);
});

test('trimming drops only what has been idle, oldest first, down to the target', () => {
  const { shelf, gone } = shelfOf(10_000);
  for (let i = 0; i < 10; i++) shelf.keep(`s${i}`, 1, 1, 10, 10, 0, i, `s${i}`);
  shelf.find('s0', 1, 1, 10, 10, 0, 100);
  shelf.trim(500, 50);
  assert.deepEqual(gone, ['s1', 's2', 's3', 's4', 's5']);
  assert.equal(shelf.pixels, 500);
  shelf.trim(0, 50);
  assert.equal(shelf.find('s0', 1, 1, 10, 10, 0, 101), 's0');
  assert.equal(shelf.count, 1);
});
