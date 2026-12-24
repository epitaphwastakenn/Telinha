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

export const NAME_STYLES: [string, string, number[]][] = [
  ['brilho', 'Brilho', []],
  ['aurora', 'Aurora', [0x5eead4, 0x818cf8, 0xc084fc]],
  ['ouro', 'Ouro', [0xfde68a, 0xf59e0b, 0xfff7d6, 0xd97706]],
  ['fogo', 'Fogo', [0xfde047, 0xfb923c, 0xf43f5e]],
  ['neon', 'Neon', [0xf0abfc, 0x22d3ee]],
  ['oceano', 'Oceano', [0xa5f3fc, 0x3b82f6, 0x67e8f9]],
  ['sakura', 'Sakura', [0xfbcfe8, 0xf472b6, 0xfda4af]],
  ['arcoiris', 'Arco-íris', [0xf87171, 0xfbbf24, 0x4ade80, 0x22d3ee, 0x818cf8, 0xe879f9]],
  ['prata', 'Prata', [0xffffff, 0x94a3b8, 0xe2e8f0, 0x64748b]],
  ['esmeralda', 'Esmeralda', [0xbbf7d0, 0x34d399, 0x2dd4bf]],
  ['crepusculo', 'Crepúsculo', [0xfda4af, 0xc084fc, 0x818cf8]],
];

export function splitFont(font: string | null | undefined): [string | null, string | null] {
  if (!font) return [null, null];
  const at = font.indexOf('-fx');
  if (at < 0) return [font, null];
  const face = font.slice(0, at);
  return [face && face !== 'padrao' ? face : null, font.slice(at + 3) || null];
}

export function joinFont(face: string | null | undefined, fx: string | null | undefined): string | null {
  const plain = face && face !== 'padrao' ? face : null;
  return fx ? `${plain ?? 'padrao'}-fx${fx}` : plain;
}

const faceOf = (font: string | null | undefined) => {
  const [face] = splitFont(font);
  return face ? NAME_FONTS.find(([key, , family]) => key === face && family) : undefined;
};

const hex = (color: number) => `#${(color & 0xffffff).toString(16).padStart(6, '0')}`;

function fxCss(fx: string | null, live: boolean): string {
  const found = fx ? NAME_STYLES.find(([key]) => key === fx) : undefined;
  if (!found) return '';
  const colors = found[2];
  if (!colors.length) return 'text-shadow:0 0 0.3em currentColor,0 0 0.8em currentColor;';
  const stops = [...colors, colors[0]].map((c) => `color-mix(in srgb,${hex(c)},#000 var(--name-fx-shade,0%))`).join(',');
  return `background-image:linear-gradient(90deg,${stops});background-size:4.5em 100%;background-clip:text;-webkit-background-clip:text;-webkit-text-fill-color:transparent;text-shadow:none;filter:var(--name-fx-shadow,none);${live ? 'animation:telinha-name-flow 7s steps(210) infinite var(--name-flow,running);' : ''}`;
}

/** CSS for a display name in the user's font at (scaled) `size` points (`styled_name`). */
export function nameStyle(font: string | null | undefined, size: number, live = false): string {
  const found = faceOf(font);
  const fx = fxCss(splitFont(font)[1], live);
  if (!found) return `font-size:${ts(size)}px;${fx}`;
  return `font-family:'${found[2]}';font-size:${ts(size * found[3])}px;${fx}`;
}

/** The family of a display-name font (null: the interface's). */
export function nameFamily(font: string | null | undefined): string | null {
  const found = faceOf(font);
  return found ? found[2] : null;
}

/** The size (px) `nameStyle` sets a name in that font at. */
export function nameSize(font: string | null | undefined, size: number): number {
  const found = faceOf(font);
  return ts(size * (found ? found[3] : 1));
}
