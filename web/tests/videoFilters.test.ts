import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  buildCssFilter,
  buildToneMapTable,
  DEFAULT_STREAM_FILTER,
  FILTER_PRESETS,
  isFilterActive,
  normalizeFilter,
} from '../src/lib/videoFilters.ts';

test('default filter produces empty CSS filter string', () => {
  assert.equal(isFilterActive(DEFAULT_STREAM_FILTER), false);
  assert.equal(buildCssFilter(DEFAULT_STREAM_FILTER, 'telinha-vf-main-u1'), '');
});

test('Anti-HDR tone-map table pulls down blown-out midtones, restores black toe, and compresses peak white', () => {
  const antiHdr = FILTER_PRESETS.find((p) => p.id === 'anti-hdr')!.config;
  const stops = buildToneMapTable(antiHdr.antiHdr, antiHdr.shadows).split(' ').map(Number);
  assert.equal(stops.length, 17);
  // Black floor stays anchored at 0
  assert.equal(stops[0], 0);
  // Lifted grey black (1/16 = 0.0625) is pulled down sharply toward deep black
  assert.ok(stops[1] < 0.015, `expected black toe < 0.015, got ${stops[1]}`);
  // Midtone (8/16 = 0.5) is darker than linear 0.5
  assert.ok(stops[8] < 0.4, `expected midtone < 0.4, got ${stops[8]}`);
  // Blinding highlight (16/16 = 1.0) is softly compressed below 1.0
  assert.ok(stops[16] < 0.98 && stops[16] > 0.85, `expected soft peak white, got ${stops[16]}`);
  // Strictly monotonic non-decreasing curve
  for (let i = 1; i < stops.length; i++) {
    assert.ok(stops[i] >= stops[i - 1], `curve must be monotonic at stop ${i}`);
  }
});

test('Shadow Boost lifts dark regions while keeping peak white at 1', () => {
  const darkBoost = FILTER_PRESETS.find((p) => p.id === 'shadow-boost')!.config;
  const stops = buildToneMapTable(darkBoost.antiHdr, darkBoost.shadows).split(' ').map(Number);
  // Dark shadow stop (2/16 = 0.125) is lifted significantly above 0.125
  assert.ok(stops[2] > 0.2, `expected shadow stop > 0.2, got ${stops[2]}`);
  assert.equal(stops[16], 1);
});

test('normalizeFilter clamps out-of-range values safely', () => {
  const norm = normalizeFilter({
    preset: 'anti-hdr',
    antiHdr: 250,
    shadows: -10,
    brightness: 10,
    contrast: 999,
    saturation: -5,
    warmth: 40,
  });
  assert.equal(norm.antiHdr, 100);
  assert.equal(norm.shadows, 0);
  assert.equal(norm.brightness, 50);
  assert.equal(norm.contrast, 160);
  assert.equal(norm.saturation, 0);
  assert.equal(norm.warmth, 40);
});
