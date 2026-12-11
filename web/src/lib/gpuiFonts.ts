// Declares Windows' font families again with GPUI's line metrics (see
// crates/desktop/src/fonts.rs): each face keeps its own glyphs (`local()`), but its
// ascent and descent are chosen so a line of text sits in its box where GPUI draws it.
//
// The two place the baseline differently. GPUI (DirectWrite) puts it at
// `floor(top + (lh + ascent - descent) / 2)`, the top rounded by Taffy. Blink rounds the
// font's ascent and descent to whole pixels, floors the half leading and rounds the
// glyph's position: `round(top + floor((lh - A - D) / 2) + A)`. With the font's true
// metrics that is a pixel off at some sizes, so the overrides are fitted: the ascent and
// descent closest to the font's own for which Blink lands where GPUI does at the sizes
// the interface uses with its default line height. Lines with a line height of their own
// can still be a pixel off: `nudge` says by how much.

import { invoke } from './api';
import { SvelteMap } from 'svelte/reactivity';
import { APP_FONTS, NAME_FONTS } from './fonts';

const PHI = 1.618034;

interface Face {
  full: string;
  postscript: string;
  weight: number;
  italic: boolean;
  stretch: number;
}

/** CSS `font-stretch` of DirectWrite's width classes. */
const STRETCH = ['100%', '50%', '62.5%', '75%', '87.5%', '100%', '112.5%', '125%', '150%', '200%'];

interface LineMetrics {
  family: string;
  ascent: number;
  descent: number;
  faces: Face[];
}

/** Per family: GPUI's ascent and descent (fractions of the size), and Blink's overrides. */
const fitted = new SvelteMap<string, { ascent: number; descent: number; a: number; d: number }>();

/** Blink's LayoutUnit: 1/64 px, truncated. */
const lu = (v: number) => Math.floor(v * 64) / 64;
const gpuiBaseline = (size: number, lh: number, ascent: number, descent: number) =>
  Math.floor((lh + (ascent - descent) * size) / 2);
const blinkBaseline = (size: number, lh: number, a: number, d: number) => {
  const ra = Math.round(a * size);
  const rd = Math.round(d * size);
  return Math.floor(lu(lu(lh) - ra - rd) / 2) + ra;
};

/** Sizes (px) the interface sets text at, with how much a pixel off there counts. */
const SIZES: [number, number][] = [];
for (let s = 7; s <= 40; s += 0.5) SIZES.push([s, s >= 9.5 && s <= 16 ? 10 : s <= 24 ? 4 : 1]);

const offsets: number[] = [];
for (let v = -0.15; v <= 0.15; v += 0.002) offsets.push(v);

function fit(ascent: number, descent: number) {
  const n = SIZES.length;
  const size = new Float64Array(n);
  const weight = new Float64Array(n);
  const lineBox = new Float64Array(n);
  const target = new Float64Array(n);
  SIZES.forEach(([s, w], k) => {
    const lh = s * PHI;
    size[k] = s;
    weight[k] = w;
    lineBox[k] = lu(lh);
    target[k] = gpuiBaseline(s, lh, ascent, descent);
  });
  const misses = (a: number, d: number, limit: number) => {
    let cost = 0;
    for (let k = 0; k < n; k++) {
      const ra = Math.round(a * size[k]);
      const rd = Math.round(d * size[k]);
      if (Math.floor((lineBox[k] - ra - rd) / 2) + ra === target[k]) continue;
      cost += weight[k];
      if (cost >= limit) break;
    }
    return cost;
  };
  let best = { cost: misses(ascent, descent, Infinity), a: ascent, d: descent };
  if (best.cost === 0) return best;
  for (const da of offsets) {
    for (const dd of offsets) {
      const d = descent + dd;
      if (d < 0) continue;
      const distance = Math.abs(da) + Math.abs(dd);
      if (distance >= best.cost) continue;
      // A miss outweighs any distance from the font's own metrics.
      const cost = misses(ascent + da, d, best.cost - distance) + Math.abs(da) + Math.abs(dd);
      if (cost < best.cost) best = { cost, a: ascent + da, d };
    }
  }
  return best;
}

/** Pixels to move a line of `family` at `size` with line height `lh` down (negative: up)
 * so its baseline is GPUI's. */
export function nudge(family: string | null | undefined, size: number, lh: number): number {
  const f = fitted.get(family || 'Segoe UI');
  if (!f) return 0;
  return gpuiBaseline(size, lh, f.ascent, f.descent) - blinkBaseline(size, lh, f.a, f.d);
}

const quote = (name: string) => `local('${name.replaceAll("'", "\\'")}')`;

const coreFamilies = ['Segoe UI', 'Segoe Fluent Icons', 'Segoe MDL2 Assets', 'Segoe UI Emoji'];

export async function declareGpuiFonts(activeAppFont?: string | null) {
  const core = new Set<string>(coreFamilies);
  if (activeAppFont) core.add(activeAppFont);
  const metrics = await invoke<LineMetrics[]>('font_metrics', { families: [...core] });
  // Not on Windows (the phone): free stand-ins under the Windows fonts' names.
  if (metrics.length === 0) return declareSubstitutes();
  await Promise.all(metrics.map(declareFamily));
  const rest = new Set<string>();
  for (const [, family] of APP_FONTS) if (family && !core.has(family)) rest.add(family);
  for (const [, , family] of NAME_FONTS) if (family && !core.has(family)) rest.add(family);
  if (rest.size > 0) setTimeout(() => void declareLater([...rest]), 0);
}

const idle = () =>
  new Promise<void>((resolve) => {
    if (typeof requestIdleCallback === 'function') requestIdleCallback(() => resolve(), { timeout: 500 });
    else setTimeout(resolve, 0);
  });

async function declareLater(families: string[]) {
  try {
    const metrics = await invoke<LineMetrics[]>('font_metrics', { families });
    for (let i = 0; i < metrics.length; i += 2) {
      await idle();
      await Promise.all(metrics.slice(i, i + 2).map(declareFamily));
    }
  } catch (e) {
    console.error('fonts', e);
  }
}

const symbolFamilies = new Set(['Segoe Fluent Icons', 'Segoe MDL2 Assets', 'Segoe UI Emoji']);
let ruler: OffscreenCanvasRenderingContext2D | null = null;

function opticalHeight(family: string): number | null {
  if (symbolFamilies.has(family) || typeof OffscreenCanvas !== 'function') return null;
  ruler ??= new OffscreenCanvas(8, 8).getContext('2d');
  if (!ruler) return null;
  ruler.font = `200px '${family}'`;
  const cap = ruler.measureText('H').actualBoundingBoxAscent / 200;
  const low = ruler.measureText('x').actualBoundingBoxAscent / 200;
  return cap > 0.3 && low > 0.2 ? (cap + low) / 2 : null;
}

async function declareFamily(m: LineMetrics) {
  if (fitted.has(m.family)) return;
  const height = opticalHeight(m.family);
  const span = m.ascent + m.descent;
  const ascent = height == null ? m.ascent : (span + height) / 2;
  const descent = height == null ? m.descent : (span - height) / 2;
  const { a, d } = fit(ascent, descent);
  const descriptors = {
    ascentOverride: `${(a * 100).toFixed(4)}%`,
    descentOverride: `${(d * 100).toFixed(4)}%`,
    lineGapOverride: '0%',
  };
  const loaded = await Promise.all(
    m.faces.map(async (face) => {
      const font = new FontFace(m.family, `${quote(face.full)}, ${quote(face.postscript)}`, {
        ...descriptors,
        weight: String(face.weight),
        style: face.italic ? 'italic' : 'normal',
        stretch: STRETCH[face.stretch] ?? '100%',
      });
      try {
        await font.load();
        document.fonts.add(font);
        return true;
      } catch {
        return false;
      }
    }),
  );
  // Named instances of a variable font may not be found by `local()`: the family's
  // regular face then covers every weight, the font itself varying them.
  if (loaded.some((ok) => !ok)) {
    const regular =
      m.faces.find((f, i) => loaded[i] && !f.italic && f.weight === 400) ?? m.faces.find((_, i) => loaded[i]);
    for (const italic of [false, true]) {
      const font = new FontFace(m.family, regular ? `${quote(regular.full)}, ${quote(m.family)}` : quote(m.family), {
        ...descriptors,
        weight: '1 1000',
        style: italic ? 'italic' : 'normal',
      });
      try {
        await font.load();
        document.fonts.add(font);
      } catch {
        /* the family keeps Windows' own faces */
      }
    }
  }
  fitted.set(m.family, { ascent, descent, a, d });
}

/** CSS moving such a line onto GPUI's baseline (empty when it is already there). */
export function nudgeCss(family: string | null | undefined, size: number, lh: number): string {
  const by = nudge(family, size, lh);
  return by ? `position:relative;top:${by}px;` : '';
}

/** The stand-ins for Windows' fonts (see public/fonts/README.md), declared under the
 * Windows names so every style that names those fonts finds them. */
async function declareSubstitutes() {
  const { default: substitutes } = await import('./fontSubstitutes.json');
  await Promise.all(
    substitutes.map(async (face) => {
      const font = new FontFace(face.family, `url(/fonts/${face.file}) format('woff2')`, {
        weight: face.weight,
        style: face.style,
        ...(face.range && { unicodeRange: face.range }),
      });
      try {
        // Only the faces in use download (the rest wait for text that needs them).
        document.fonts.add(font);
      } catch {
        /* the system's own font stays */
      }
    }),
  );
}
