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
import { APP_FONTS, NAME_FONTS } from './fonts';
import substitutes from './fontSubstitutes.json';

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
const fitted = new Map<string, { ascent: number; descent: number; a: number; d: number }>();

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

function fit(ascent: number, descent: number) {
  const misses = (a: number, d: number) => {
    let cost = 0;
    for (const [s, weight] of SIZES) {
      const lh = s * PHI;
      if (gpuiBaseline(s, lh, ascent, descent) !== blinkBaseline(s, lh, a, d)) cost += weight;
    }
    return cost;
  };
  let best = { cost: misses(ascent, descent), a: ascent, d: descent };
  for (let da = -0.15; best.cost > 0 && da <= 0.15; da += 0.002) {
    for (let dd = -0.15; dd <= 0.15; dd += 0.002) {
      const d = descent + dd;
      if (d < 0) continue;
      // A miss outweighs any distance from the font's own metrics.
      const cost = misses(ascent + da, d) + Math.abs(da) + Math.abs(dd);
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

export async function declareGpuiFonts() {
  const families = new Set<string>(['Segoe UI', 'Segoe Fluent Icons', 'Segoe MDL2 Assets', 'Segoe UI Emoji']);
  for (const [, family] of APP_FONTS) if (family) families.add(family);
  for (const [, , family] of NAME_FONTS) if (family) families.add(family);
  const metrics = await invoke<LineMetrics[]>('font_metrics', { families: [...families] });
  // Not on Windows (the phone): free stand-ins under the Windows fonts' names.
  if (metrics.length === 0) return declareSubstitutes();
  await Promise.all(
    metrics.map(async (m) => {
      const { a, d } = fit(m.ascent, m.descent);
      fitted.set(m.family, { ascent: m.ascent, descent: m.descent, a, d });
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
    }),
  );
}

/** CSS moving such a line onto GPUI's baseline (empty when it is already there). */
export function nudgeCss(family: string | null | undefined, size: number, lh: number): string {
  const by = nudge(family, size, lh);
  return by ? `position:relative;top:${by}px;` : '';
}

/** The stand-ins for Windows' fonts (see public/fonts/README.md), declared under the
 * Windows names so every style that names those fonts finds them. */
async function declareSubstitutes() {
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
