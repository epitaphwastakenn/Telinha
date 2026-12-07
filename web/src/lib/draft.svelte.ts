// The theme being edited in Configurações → Tema, as the whole app shows it while the editor
// is open (`SealScreenApp::chosen_palette` / `chosen_gradient`). `settings.svelte.ts` plugs the
// sources in; `app.palette` and the backdrop read `draft.palette` / `draft.gradient` first.

import type { Palette, ThemeGradient, ThemeMode } from './theme';

class Draft {
  paletteSource: (() => Palette | null) | null = null;
  gradientSource: (() => { gradient: ThemeGradient | null; mode: ThemeMode } | null) | null = null;

  /** The draft's palette while the theme editor is open, else null. */
  get palette(): Palette | null {
    return this.paletteSource?.() ?? null;
  }

  /** The draft's gradient (with the mode it is shown in) while the theme editor is open,
   *  else null (read `app.settings.design.gradient` then). */
  get gradient(): { gradient: ThemeGradient | null; mode: ThemeMode } | null {
    return this.gradientSource?.() ?? null;
  }
}

export const draft = new Draft();
