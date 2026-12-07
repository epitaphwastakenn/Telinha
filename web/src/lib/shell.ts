// The frame shared by the big dialogs (crates/app/src/ui/shell.rs): sizes and the blur/dim
// of what lies behind them. GPUI blurs the backdrop with a disk of radius `blur`; CSS's
// gaussian `blur(r)` looks the same at about 0.55 of it.

import { easeOutCubic } from './anim.svelte';
import { withAlpha } from './theme';

export const NAV_W = 248;

/** How much the app behind a dialog is blurred, and how much a dialog's glass blurs. */
export const SCRIM_BLUR = 7;
export const GLASS_BLUR = 30;

/** CSS `backdrop-filter` of GPUI's `paint_backdrop_blur(.., blur)`. */
export const frostCss = (blur: number) => (blur > 0.05 ? `blur(${(blur * 0.55).toFixed(2)}px)` : 'none');

/** The app behind a dialog, softly blurred; `anim` 0..1 fades it in (`scrim`). */
export const scrimBlur = (anim: number) => SCRIM_BLUR * easeOutCubic(anim);

/** Dimming of the app behind a dialog (`scrim_color`). */
export const scrimColor = (anim: number) => withAlpha(0, 0.36 * anim);

/** A dialog's frosted glass blur (`glass`). */
export const glassBlur = (anim: number) => GLASS_BLUR * easeOutCubic(anim);
