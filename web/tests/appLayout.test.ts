import assert from 'node:assert/strict';
import { test } from 'node:test';
import { computeLayout, mobileLayout, mobilePeek } from '../src/lib/app/layoutMath.ts';
import type { LayoutLimits } from '../src/lib/app/types.ts';

const limits: LayoutLimits = { sidebarMin: 210, sidebarMax: 420, membersMin: 240, membersMax: 500, railW: 64, serverRailW: 72 };

test('a wide window keeps the members panel whole', () => {
  assert.deepEqual(computeLayout(1304, 260, 280, true, 1, limits), { sidebar: 260, right: 'Full', rightW: 280, content: 692 });
});

test('a closed members panel is its rail', () => {
  assert.deepEqual(computeLayout(1304, 260, 280, false, 0, limits), { sidebar: 260, right: 'Rail', rightW: 64, content: 908 });
});

test('the panel width follows its animation while it opens', () => {
  const half = computeLayout(1304, 260, 280, true, 0.5, limits);
  assert.equal(half.right, 'Full');
  assert.equal(half.rightW, 64 + (280 - 64) * 0.5);
  assert.equal(half.content, 1304 - 72 - 260 - half.rightW);
  assert.equal(computeLayout(1304, 260, 280, false, 0.5, limits).right, 'Full');
  assert.equal(computeLayout(1304, 260, 280, false, 0.01, limits).right, 'Rail');
});

test('a narrow window drops the panel to a rail, then hides it', () => {
  assert.equal(computeLayout(1000, 260, 280, true, 1, limits).right, 'Rail');
  assert.deepEqual(computeLayout(700, 260, 280, true, 1, limits), { sidebar: 210, right: 'Hidden', rightW: 0, content: 418 });
});

test('widths are clamped to their limits and to a share of the window', () => {
  assert.equal(computeLayout(2400, 900, 280, true, 1, limits).sidebar, 420);
  assert.equal(computeLayout(2400, 10, 280, true, 1, limits).sidebar, 210);
  assert.equal(computeLayout(1304, 400, 280, true, 1, limits).sidebar, 1304 * 0.24);
  assert.equal(computeLayout(2400, 260, 900, true, 1, limits).rightW, 500);
  assert.equal(computeLayout(2400, 260, 10, true, 1, limits).rightW, 240);
});

test('the phone layout leaves a peek of the content beside each panel', () => {
  assert.equal(mobilePeek, 56);
  assert.deepEqual(mobileLayout(500, limits), { sidebar: 372, right: 'Full', rightW: 444, content: 500 });
  assert.deepEqual(mobileLayout(280, limits), { sidebar: 210, right: 'Full', rightW: 240, content: 280 });
});
