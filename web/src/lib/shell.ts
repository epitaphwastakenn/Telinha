// The frame shared by the big dialogs (crates/app/src/ui/shell.rs): sizes and the blur/dim
// of what lies behind them. GPUI blurs the backdrop with a disk of radius `blur`; CSS's
// gaussian `blur(r)` looks the same at about 0.55 of it.

import { withAlpha } from './theme';

export const NAV_W = 248;

/** How much a dialog's glass blurs. */
export const GLASS_BLUR = 30;

/** CSS `backdrop-filter` of GPUI's `paint_backdrop_blur(.., blur)`. */
export const frostCss = (blur: number) => (blur > 0.05 ? `blur(${(blur * 0.55).toFixed(2)}px)` : 'none');

/** Dimming of the app behind a dialog (`scrim_color`). */
export const scrimColor = (anim: number) => withAlpha(0, 0.36 * anim);

