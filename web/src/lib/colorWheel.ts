// The geometry and pictures of the HSV color wheel (crates/app/src/ui/picker.rs): a hue ring
// around a saturation/value triangle, and the small "any color" disc.

import { hsvToRgb } from './theme';

export const SIZE = 232;
export const RING = 22;
export const SAVED_MAX = 12;

export const center = () => SIZE / 2;
export const ringOuter = () => SIZE / 2 - 2;
export const ringInner = () => ringOuter() - RING;

/** Triangle vertices: pure hue (right), white (upper left), black (lower left). */
export function vertices(): [number, number][] {
  const c = center();
  const r = ringInner() - 8;
  const at = (deg: number): [number, number] => {
    const a = (deg * Math.PI) / 180;
    return [c + r * Math.cos(a), c - r * Math.sin(a)];
  };
  return [at(0), at(120), at(240)];
}

export function barycentric(x: number, y: number): [number, number, number] {
  const [[x1, y1], [x2, y2], [x3, y3]] = vertices();
  const det = (y2 - y3) * (x1 - x3) + (x3 - x2) * (y1 - y3);
  const a = ((y2 - y3) * (x - x3) + (x3 - x2) * (y - y3)) / det;
  const b = ((y3 - y1) * (x - x3) + (x1 - x3) * (y - y3)) / det;
  return [a, b, 1 - a - b];
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** The ring and the triangle for `hue`, as RGBA pixels (`wheel_image`). */
export function wheelPixels(hue: number): Uint8ClampedArray {
  const n = SIZE;
  const out = new Uint8ClampedArray(n * n * 4);
  const hueRgb = hsvToRgb(hue, 1, 1);
  const channel = (c: number, shift: number) => (c >>> shift) & 255;
  const height = 1.5 * (ringInner() - 8);
  const c0 = center();
  const inner = ringInner();
  const outer = ringOuter();
  for (let py = 0; py < n; py++) {
    for (let px = 0; px < n; px++) {
      const i = (py * n + px) * 4;
      const x = px + 0.5;
      const y = py + 0.5;
      const dx = x - c0;
      const dy = c0 - y;
      const d = Math.sqrt(dx * dx + dy * dy);
      const ringAlpha = clamp(d - inner + 0.5, 0, 1) * clamp(outer - d + 0.5, 0, 1);
      if (ringAlpha > 0) {
        const color = hsvToRgb((Math.atan2(dy, dx) * 180) / Math.PI, 1, 1);
        out[i] = channel(color, 16);
        out[i + 1] = channel(color, 8);
        out[i + 2] = channel(color, 0);
        out[i + 3] = Math.floor(ringAlpha * 255);
        continue;
      }
      let [wh, ww, wb] = barycentric(x, y);
      const edge = Math.min(wh, ww, wb) * height;
      const alpha = clamp(edge + 0.5, 0, 1);
      if (alpha <= 0) continue;
      wh = clamp(wh, 0, 1);
      ww = clamp(ww, 0, 1);
      const mixed = (shift: number) => clamp(wh * channel(hueRgb, shift) + ww * 255, 0, 255);
      out[i] = mixed(16);
      out[i + 1] = mixed(8);
      out[i + 2] = mixed(0);
      out[i + 3] = Math.floor(alpha * 255);
    }
  }
  return out;
}

let icon: string | null = null;

/** Small hue/saturation disc used as the "any color" button next to swatches (a data URL). */
export function wheelIconUrl(): string {
  if (icon) return icon;
  const n = 64;
  const c = n / 2;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = n;
  const ctx = canvas.getContext('2d')!;
  const image = ctx.createImageData(n, n);
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      const dx = x + 0.5 - c;
      const dy = c - (y + 0.5);
      const d = Math.sqrt(dx * dx + dy * dy);
      const alpha = clamp(c - d, 0, 1);
      const color = hsvToRgb((Math.atan2(dy, dx) * 180) / Math.PI, Math.min(Math.pow(d / c, 0.8), 1), 1);
      const i = (y * n + x) * 4;
      image.data[i] = (color >>> 16) & 255;
      image.data[i + 1] = (color >>> 8) & 255;
      image.data[i + 2] = color & 255;
      image.data[i + 3] = Math.floor(alpha * 255);
    }
  }
  ctx.putImageData(image, 0, 0);
  icon = canvas.toDataURL();
  return icon;
}
