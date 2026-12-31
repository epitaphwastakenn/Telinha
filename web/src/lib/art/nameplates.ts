// Animated nameplates (crates/app/src/ui/nameplates.rs): a scene behind someone's name in
// the lists and on the user card.

import { byTheme } from './registry';
import { grad, type Pen } from './pen';
import { splitHue } from './variant';

/** (id stored on the profile, name shown in the editor) */
export const NAMEPLATES: [string, string][] = [
  ['galaxia', 'Galáxia'], ['aurora', 'Aurora'], ['por-do-sol', 'Pôr do sol'], ['brasas', 'Brasas'], ['oceano', 'Oceano'],
  ['sakura', 'Sakura'], ['neon', 'Neon'], ['vagalumes', 'Vagalumes'], ['ouro', 'Ouro'], ['coracoes', 'Corações'],
  ['neve', 'Neve'], ['tempestade', 'Tempestade'], ['arcade', 'Arcade'], ['arco-iris', 'Arco-íris'], ['eclipse', 'Eclipse'],
  ['gatinho', 'Gatinho'], ['hacker', 'Hacker'], ['astrolabio', 'Astrolábio'], ['prisma', 'Prisma'], ['outono', 'Outono'],
  ['rosas', 'Rosas'], ['ressonancia', 'Ressonância'],
];

export function knownNameplate(id: string | null | undefined): string | null {
  if (!id) return null;
  const [base] = splitHue(id);
  return NAMEPLATES.some(([key]) => key === base) ? id : null;
}

/** Paints nameplate `id` over the pen's area, rounded by `r`. */
export function paintNameplate(id: string, p: Pen, r: number, t: number) {
  // A zero-sized plate (a layout frame mid-resize) has nothing to show.
  if (!(p.w >= 4 && p.h >= 4)) return;
  const art = byTheme(id);
  if (!art) return;
  const hue = p.hue;
  p.hue = splitHue(id)[1];
  art.nameplate(p, r, t);
  p.hue = hue;
  // Glassy light along the top edge ties every plate together.
  const [w, h] = [p.w, p.h];
  p.still(`placa-luz|${r}`, 0, 0, w, h * 0.5, (q) => q.rect(0, 0, w, h * 0.5, Math.min(r, h * 0.25), grad(180, 0xffffff, 0.07, 0xffffff, 0)));
}
