// Interface and display-name fonts (crates/app/src/ui/fonts.rs).
import { ts } from './theme';

/** Typefaces for the whole interface: (label, family; empty for Windows' own). */
export const APP_FONTS: [string, string][] = [
  ['Padrão do Windows', ''],
  ['Segoe UI Variable', 'Segoe UI Variable Text'],
  ['Bahnschrift', 'Bahnschrift'],
  ['Arial', 'Arial'],
  ['Verdana', 'Verdana'],
  ['Tahoma', 'Tahoma'],
  ['Trebuchet', 'Trebuchet MS'],
  ['Calibri', 'Calibri'],
  ['Candara', 'Candara'],
  ['Georgia', 'Georgia'],
  ['Comic Sans', 'Comic Sans MS'],
  ['Consolas', 'Consolas'],
];

export function appFont(index: number): string | null {
  const family = APP_FONTS[index]?.[1];
  return family ? family : null;
}

/** (id stored on the profile, label, font family, size correction) */
export const NAME_FONTS: [string, string, string, number][] = [
  ['padrao', 'Padrão', '', 1.0],
  ['classica', 'Clássica', 'Georgia', 1.0],
  ['manuscrita', 'Manuscrita', 'Segoe Script', 0.9],
  ['caneta', 'Caneta', 'Ink Free', 1.08],
  ['desenhada', 'Desenhada', 'Segoe Print', 0.9],
  ['divertida', 'Divertida', 'Comic Sans MS', 0.98],
  ['moderna', 'Moderna', 'Bahnschrift', 1.0],
  ['codigo', 'Código', 'Consolas', 0.98],
  ['impacto', 'Impacto', 'Impact', 1.02],
  ['elegante', 'Elegante', 'Gabriola', 1.35],
  ['maquina', 'Máquina', 'Courier New', 1.0],
];

/** CSS for a display name in the user's font at (scaled) `size` points (`styled_name`). */
export function nameStyle(font: string | null | undefined, size: number): string {
  const found = font ? NAME_FONTS.find(([key, , family]) => key === font && family) : undefined;
  if (!found) return `font-size:${ts(size)}px;`;
  return `font-family:'${found[2]}';font-size:${ts(size * found[3])}px;`;
}

/** The family of a display-name font (null: the interface's). */
export function nameFamily(font: string | null | undefined): string | null {
  const found = font ? NAME_FONTS.find(([key, , family]) => key === font && family) : undefined;
  return found ? found[2] : null;
}

/** The size (px) `nameStyle` sets a name in that font at. */
export function nameSize(font: string | null | undefined, size: number): number {
  const found = font ? NAME_FONTS.find(([key, , family]) => key === font && family) : undefined;
  return ts(size * (found ? found[3] : 1));
}
