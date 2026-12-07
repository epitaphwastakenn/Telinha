import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cutBackdrop, solidBackdrop, type Pixels } from '../src/lib/gifCutout.ts';

function frame(width: number, height: number, paint: (x: number, y: number) => [number, number, number, number]): Pixels {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) data.set(paint(x, y), (y * width + x) * 4);
  return { data, width, height };
}

const alphaAt = (pixels: Pixels, x: number, y: number) => pixels.data[(y * pixels.width + x) * 4 + 3];

test('a noisy green backdrop is found and removed around the subject', () => {
  const inside = (x: number, y: number) => x >= 6 && x < 14 && y >= 6 && y < 20;
  const hole = (x: number, y: number) => x >= 9 && x < 11 && y >= 9 && y < 11;
  const picture = frame(20, 20, (x, y) => (hole(x, y) ? [0, 255, 0, 255] : inside(x, y) ? [200, 40, 40, 255] : [(x * 7 + y * 3) % 12, 250 - ((x + y) % 9), (x * 5) % 10, 255]));
  const color = solidBackdrop([picture]);
  assert.ok(color);
  assert.ok(Math.abs(color[1] - 248) < 12, `expected a green backdrop, got ${color}`);
  cutBackdrop(picture, color);
  assert.equal(alphaAt(picture, 0, 0), 0);
  assert.equal(alphaAt(picture, 19, 3), 0);
  assert.equal(alphaAt(picture, 5, 10), 0);
  assert.equal(alphaAt(picture, 8, 8), 255);
  assert.equal(alphaAt(picture, 9, 9), 255);
});

test('a picture without a solid backdrop, or already see-through, is left alone', () => {
  const busy = frame(16, 16, (x, y) => [(x * 37) % 256, (y * 53) % 256, ((x + y) * 29) % 256, 255]);
  assert.equal(solidBackdrop([busy]), null);
  const clear = frame(16, 16, (x, y) => (x > 4 && x < 12 && y > 4 && y < 12 ? [255, 255, 255, 255] : [0, 0, 0, 0]));
  assert.equal(solidBackdrop([clear]), null);
  assert.equal(solidBackdrop([]), null);
});

test('the rim of the subject fades instead of keeping a hard backdrop line', () => {
  const picture = frame(12, 12, (x, y) => (x >= 4 && x < 8 && y >= 4 && y < 8 ? (x === 4 ? [50, 50, 50, 255] : [255, 255, 255, 255]) : [0, 0, 0, 255]));
  const color = solidBackdrop([picture]);
  assert.ok(color);
  cutBackdrop(picture, color);
  const rim = alphaAt(picture, 4, 5);
  assert.ok(rim > 0 && rim < 255, `expected a partial rim, got ${rim}`);
  assert.equal(alphaAt(picture, 6, 6), 255);
});
