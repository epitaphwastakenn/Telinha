import assert from 'node:assert/strict';
import { test } from 'node:test';
import { dragTarget, flashAmount, lastAtOrAbove, pageTarget, rowPadding, scrollMax, thumbOf } from '../src/lib/chat/layout.ts';

test('row padding per chat style', () => {
  assert.deepEqual(rowPadding(0, false, false, true), [60, 20, 12, 1]);
  assert.deepEqual(rowPadding(0, true, true, false), [60, 12, 1, 1]);
  assert.deepEqual(rowPadding(1, false, true, true), [12, 48, 4, 1]);
  assert.deepEqual(rowPadding(2, true, false, true), [96, 14, 10, 2]);
  assert.deepEqual(rowPadding(2, true, true, false), [40, 14, 2, 2]);
  assert.deepEqual(rowPadding(2, false, true, false), [54, 24, 2, 2]);
});

test('scrollbar thumb', () => {
  const metrics = { top: 300, height: 1000, view: 400 };
  const max = scrollMax(metrics);
  assert.equal(max, 600);
  assert.deepEqual(thumbOf(metrics, max), { size: 160, top: 120 });
  assert.equal(thumbOf({ top: 0, height: 400, view: 400 }, 0), null);
  assert.equal(thumbOf({ top: 0, height: 900, view: 50 }, 850), null);
  assert.equal(thumbOf({ top: 0, height: 100_000, view: 400 }, 99_600)?.size, 36);
  assert.equal(scrollMax({ top: 0, height: 100, view: 400 }), 0);
});

test('paging and dragging the scrollbar', () => {
  const metrics = { top: 300, height: 1000, view: 400 };
  assert.equal(pageTarget(10, 120, metrics), -60);
  assert.equal(pageTarget(350, 120, metrics), 660);
  assert.equal(pageTarget(350, 120, { top: 0, height: 100, view: 60 }), 40);
  assert.equal(dragTarget(300, 24, 600, 400, 160), 360);
  assert.equal(dragTarget(300, -900, 600, 400, 160), 0);
  assert.equal(dragTarget(300, 900, 600, 400, 160), 600);
});

test('the last row at or above a line', () => {
  const tops = [0, 40, 90, 200, 260];
  const at = (index: number) => tops[index];
  assert.equal(lastAtOrAbove(tops.length, at, 100), 2);
  assert.equal(lastAtOrAbove(tops.length, at, 0), 0);
  assert.equal(lastAtOrAbove(tops.length, at, -1), -1);
  assert.equal(lastAtOrAbove(tops.length, at, 999), 4);
  assert.equal(lastAtOrAbove(0, at, 10), -1);
});

test('flash glow fades after a hold', () => {
  assert.equal(flashAmount(0, 1800), 1);
  assert.equal(flashAmount(630, 1800), 1);
  assert.equal(flashAmount(1800, 1800), 0);
  assert.equal(flashAmount(5000, 1800), 0);
  assert.ok(Math.abs(flashAmount(1215, 1800) - 0.5) < 1e-9);
});
