// GPUI's drawing primitives as CSS: shadows (GPUI's blur radius is the gaussian's sigma,
// CSS's is twice it), linear gradients (GPUI lays them out differently off the axes)
// and the shared widget looks of crates/app/src/ui/widgets.rs.

import { rgb, rgba, withAlpha, mix } from './theme';
import { app } from './state.svelte';

export interface Shadow {
  color: string;
  x: number;
  y: number;
  blur: number;
  spread: number;
}

/** A GPUI `BoxShadow` list as CSS `box-shadow`. */
export function boxShadow(list: Shadow[]): string {
  const cap = app.layout.mobile ? 24 : Infinity;
  return list.map((s) => `${s.x}px ${s.y}px ${Math.min(s.blur * 2, cap)}px ${s.spread}px ${s.color}`).join(', ');
}

/** Soft colored glow, used for primary actions and live elements. */
export function glow(color: number, alpha: number, blur: number): Shadow[] {
  return [{ color: withAlpha(color, alpha), x: 0, y: blur * 0.25, blur, spread: 0 }];
}

/** Layered drop shadow for floating surfaces. */
export function elevation(strength: number): Shadow[] {
  return [
    { color: withAlpha(0, 0.18 * strength), x: 0, y: 2, blur: 6, spread: 0 },
    { color: withAlpha(0, 0.32 * strength), x: 0, y: 18, blur: 48, spread: -8 },
  ];
}

export const ringCss = (color: number, alpha = 0.32) => `0 0 0 3px ${withAlpha(color, alpha)}`;
export const glowCss = (color: number, alpha: number, blur: number) => boxShadow(glow(color, alpha, blur));
export const elevationCss = (strength: number) => boxShadow(elevation(strength));

/**
 * GPUI's `linear_gradient(angle, (c0, s0), (c1, s1))` on a `w`×`h` box, as CSS. On the
 * axes it is CSS's own; off them GPUI stretches the direction by the box's shape and
 * spans the long side, which this reproduces with an equivalent CSS angle and stops.
 */
export function gradient(angle: number, c0: string, s0: number, c1: string, s1: number, w = 0, h = 0): string {
  const a = ((angle % 360) + 360) % 360;
  if (a % 90 === 0 || !(w > 0 && h > 0)) {
    return `linear-gradient(${angle}deg, ${c0} ${s0 * 100}%, ${c1} ${s1 * 100}%)`;
  }
  const rad = ((a - 90) * Math.PI) / 180;
  let dx = Math.cos(rad), dy = Math.sin(rad);
  if (w > h) dy *= h / w;
  else dx *= w / h;
  const len = Math.hypot(dx, dy);
  const [ux, uy] = [dx / len, dy / len];
  // GPUI's t runs across the dominant axis' full size along the unit direction.
  const span = Math.abs(dx) > Math.abs(dy) ? w : h;
  // CSS angle of that direction, and its gradient line's length.
  const css = (Math.atan2(ux, -uy) * 180) / Math.PI;
  const line = Math.abs(w * ux) + Math.abs(h * uy);
  const at = (s: number) => ((s * span + (line - span) / 2) / line) * 100;
  return `linear-gradient(${css}deg, ${c0} ${at(s0)}%, ${c1} ${at(s1)}%)`;
}

/** `gradient` with GPUI's usual 0 → 1 stops of two RGB colors. */
export const gradientRgb = (angle: number, from: number, to: number, w = 0, h = 0) =>
  gradient(angle, rgb(from), 0, rgb(to), 1, w, h);

export { rgb, rgba, withAlpha, mix };

/** Groups' tile colors (`group_color`). */
export function groupColor(name: string): number {
  const tiles = [0x3b6fd9, 0x6d5ae0, 0x1f9a6b, 0xc45c2a, 0x2e8a9a, 0xb44572, 0x5a7a38, 0x8a5a2e];
  let hash = 0;
  for (const b of new TextEncoder().encode(name)) hash = (Math.imul(hash, 31) + b) >>> 0;
  return tiles[hash % tiles.length];
}

/** First letters of a group's first two words (the rail's tile). */
export function railInitials(name: string): string {
  const words = name.split(/\s+/).filter(Boolean).map((w) => [...w].find((c) => /[\p{L}\p{N}]/u.test(c))).filter(Boolean) as string[];
  if (words.length >= 2) return (words[0] + words[1]).toUpperCase();
  if (words.length === 1) return words[0].toUpperCase();
  return 'G';
}

/** Initials of `group_glyph`: two letters even for a one-word name. */
export function glyphInitials(name: string): string {
  const words = name.split(/\s+/).filter(Boolean).map((w) => [...w].find((c) => /[\p{L}\p{N}]/u.test(c))).filter(Boolean) as string[];
  if (words.length >= 2) return (words[0] + words[1]).toUpperCase();
  if (words.length === 1) {
    const rest = [...name].filter((c) => /[\p{L}\p{N}]/u.test(c));
    const a = rest[0] ?? 'G';
    return (a + (rest[1] ?? a)).toUpperCase();
  }
  return 'G';
}
