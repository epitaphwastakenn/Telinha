import assert from 'node:assert/strict';
import { test } from 'node:test';
import { clockOf, dateLine, dayKey, fullLine, pad, stampOf, stampsOf } from '../src/lib/chat/dates.ts';

test('clock and day key', () => {
  const at = new Date(2026, 0, 5, 9, 7);
  assert.equal(pad(7), '07');
  assert.equal(clockOf(at), '09:07');
  assert.equal(dayKey(at), '2026-0-5');
  assert.notEqual(dayKey(at), dayKey(new Date(2026, 0, 6, 9, 7)));
});

test('date lines in Portuguese', () => {
  const at = new Date(2026, 2, 1, 18, 30);
  assert.equal(dateLine(at), '1 de março de 2026');
  assert.equal(fullLine(at), 'domingo, 1 de março de 2026 às 18:30');
  assert.equal(fullLine(new Date(2026, 11, 11, 0, 5)), 'sexta-feira, 11 de dezembro de 2026 às 00:05');
});

test('stamp of today, yesterday and older', () => {
  const now = new Date(2026, 5, 10, 12, 0);
  assert.equal(stampOf(new Date(2026, 5, 10, 8, 3), now), 'Hoje às 08:03');
  assert.equal(stampOf(new Date(2026, 5, 9, 23, 59), now), 'Ontem às 23:59');
  assert.equal(stampOf(new Date(2026, 5, 8, 7, 5), now), '08/06/2026 07:05');
  assert.equal(stampOf(new Date(2025, 11, 31, 7, 5), now), '31/12/2025 07:05');
});

test('all stamps of a moment', () => {
  const at = new Date(2026, 5, 10, 8, 3);
  assert.deepEqual(stampsOf(at, new Date(2026, 5, 10, 12, 0)), {
    day: '2026-5-10',
    date: '10 de junho de 2026',
    full: 'quarta-feira, 10 de junho de 2026 às 08:03',
    stamp: 'Hoje às 08:03',
    clock: '08:03',
  });
});
