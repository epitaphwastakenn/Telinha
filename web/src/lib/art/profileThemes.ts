// Profile themes (crates/app/src/ui/profile_themes.rs): the card's colors, with a
// matching nameplate and avatar border.

import { hueShift, splitHue, withHue } from './variant';

export interface ProfileTheme {
  id: string;
  name: string;
  nameplate: string;
  decoration: string;
  top: number;
  bottom: number;
  accent: number;
  hue: number;
}

const theme = (id: string, name: string, decoration: string, top: number, bottom: number, accent: number): ProfileTheme => ({
  id, name, nameplate: id, decoration, top, bottom, accent, hue: 0,
});

export const THEMES: ProfileTheme[] = [
  theme('galaxia', 'Galáxia', 'galaxia', 0x1b1545, 0x3b0764, 0xc4b5fd),
  theme('aurora', 'Aurora', 'aurora', 0x06302e, 0x1a1646, 0x5eead4),
  theme('por-do-sol', 'Pôr do sol', 'por-do-sol', 0x3a0b3f, 0x6b2410, 0xfdba74),
  theme('brasas', 'Brasas', 'fogo', 0x220707, 0x4a1206, 0xfb923c),
  theme('oceano', 'Oceano', 'oceano', 0x06304a, 0x0b1b3d, 0x7dd3fc),
  theme('sakura', 'Sakura', 'sakura', 0x3e1433, 0x5a1840, 0xf9a8d4),
  theme('neon', 'Neon', 'neon', 0x160a2e, 0x2e0b4a, 0xf0abfc),
  theme('vagalumes', 'Vagalumes', 'vagalumes', 0x062516, 0x0b1f12, 0xbef264),
  theme('ouro', 'Ouro', 'ouro', 0x1c1712, 0x42210b, 0xfcd34d),
  theme('coracoes', 'Corações', 'coracoes', 0x3d0a1f, 0x64102f, 0xfda4af),
  theme('neve', 'Neve', 'neve', 0x0d2a48, 0x1c3a5e, 0xbae6fd),
  theme('tempestade', 'Tempestade', 'tempestade', 0x0f172a, 0x1e2740, 0xa5b4fc),
  theme('arcade', 'Arcade', 'arcade', 0x0a0f26, 0x1c1650, 0x22d3ee),
  theme('arco-iris', 'Arco-íris', 'arco-iris', 0x1f1646, 0x0e2e48, 0xf9a8d4),
  theme('eclipse', 'Eclipse', 'eclipse', 0x15120e, 0x221807, 0xfbbf24),
  theme('gatinho', 'Gatinho', 'gatinho', 0x2a1845, 0x4a2159, 0xf0abfc),
  theme('hacker', 'Hacker', 'hacker', 0x061a10, 0x0b1510, 0x4ade80),
  theme('astrolabio', 'Astrolábio', 'astrolabio', 0x13193b, 0x221545, 0x67e8f9),
  theme('prisma', 'Prisma', 'prisma', 0x262a47, 0x191b30, 0xe0e7ff),
  theme('outono', 'Outono', 'outono', 0x3a1c0b, 0x24120a, 0xf0b168),
  theme('rosas', 'Rosas', 'rosas', 0x2a0710, 0x14060a, 0xff7d8c),
  theme('ressonancia', 'Ressonância', 'ressonancia', 0x24160a, 0x0b1a12, 0xffa94d),
];

const loose: Record<string, number> = { orbita: 0x60a5fa, estrelas: 0xfbbf24, cristal: 0x7dd3fc, bolhas: 0x22d3ee };

export function tintOf(id: string | null | undefined): number {
  const base = id ? splitHue(id)[0] : '';
  return THEMES.find((t) => t.id === base || t.decoration === base)?.accent ?? loose[base] ?? 0x94a3b8;
}

const turned = new Map<string, ProfileTheme>();

export function findTheme(id: string | null | undefined): ProfileTheme | undefined {
  if (!id) return undefined;
  const [base, hue] = splitHue(id);
  const found = THEMES.find((t) => t.id === base);
  if (!found || !hue) return found;
  const key = withHue(base, hue);
  let made = turned.get(key);
  if (!made) {
    made = { ...found, id: key, hue, nameplate: withHue(found.nameplate, hue), decoration: withHue(found.decoration, hue), top: hueShift(found.top, hue), bottom: hueShift(found.bottom, hue), accent: hueShift(found.accent, hue) };
    turned.set(key, made);
  }
  return made;
}
