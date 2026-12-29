// The plain data and helpers behind Configurações (crates/app/src/ui/settings.rs and the
// theme types of crates/cloud/src/customization.rs): pages, slider ranges, theme drafts,
// theme JSON, the photo backdrop's looks.

import * as icons from './icons';
import type { PhotoBackdrop, ThemeColors, ThemeDesign, ThemeGradient } from './theme';

// ---- pages -------------------------------------------------------------------------

export type Page =
  | 'Appearance'
  | 'Background'
  | 'Interface'
  | 'Streaming'
  | 'Notifications'
  | 'Sounds'
  | 'Shortcuts'
  | 'Account';

/** (icon, name, description) */
export const PAGE_INFO: Record<Page, [string, string, string]> = {
  Account: [icons.PERSON, 'Minha conta', 'Seu perfil, sessão e informações do app.'],
  Appearance: [icons.PALETTE, 'Tema', 'Modo, tema, cor de destaque e sincronização com a conta.'],
  Background: [icons.PHOTO, 'Fundo', 'Foto, GIF ou gradiente atrás do vidro, e quanto o vidro deixa passar.'],
  Interface: [icons.SLIDERS, 'Interface', 'Texto, cantos, densidade e animações.'],
  Streaming: [icons.VIDEO, 'Transmissão', 'Qualidade e áudio padrão ao compartilhar.'],
  Notifications: [icons.BELL, 'Notificações', 'Avisos do Windows, a barra de tarefas e quais mensagens avisam.'],
  Sounds: [icons.VOLUME, 'Sons', 'Efeitos sonoros e volume das notificações.'],
  Shortcuts: [icons.KEYBOARD, 'Atalhos', 'Tudo que dá para fazer sem o mouse.'],
};

/** The pages by category, in the order of the column on the left. */
export const NAV: [string, Page[]][] = [
  ['Conta', ['Account']],
  ['Personalização', ['Appearance', 'Background', 'Interface']],
  ['App', ['Streaming', 'Notifications', 'Sounds', 'Shortcuts']],
];

export const PAGE_NUMBER: Record<Page, number> = {
  Appearance: 0, Background: 1, Interface: 2, Streaming: 3, Notifications: 4, Sounds: 5, Shortcuts: 6, Account: 7,
};

// ---- sliders -------------------------------------------------------------------------

export type SliderKind =
  | 'Glass' | 'TextScale' | 'SoundVolume' | 'MessageVolume'
  | 'GradientAngle' | 'GradientStart' | 'GradientEnd' | 'GradientStrength'
  | 'PhotoStrength' | 'PhotoBlur' | 'PhotoZoom' | 'PhotoX' | 'PhotoY'
  | 'PhotoPixel' | 'PhotoDither' | 'PhotoGrain' | 'PhotoSaturation' | 'PhotoBrightness' | 'PhotoFadeSize' | 'PhotoVignette'
  | 'PhotoFadeAngle' | 'PhotoParallax' | 'PhotoDuotone'
  | 'PhotoHalftone' | 'PhotoScanlines' | 'PhotoPosterize' | 'PhotoChroma' | 'PhotoGlitch' | 'PhotoEdges' | 'PhotoBloom'
  | 'PhotoHue' | 'PhotoInvert'
  | 'AmbilightIntensity' | 'WeatherAmount' | 'WeatherSpeed';

/** (min, max, keyboard step) */
export function sliderRange(kind: SliderKind): [number, number, number] {
  switch (kind) {
    case 'Glass': return [30, 100, 1];
    case 'TextScale': return [85, 130, 5];
    case 'SoundVolume':
    case 'MessageVolume': return [0, 100, 5];
    case 'GradientAngle':
    case 'PhotoFadeAngle': return [0, 72, 1];
    case 'PhotoBlur': return [0, 40, 2];
    case 'PhotoZoom': return [100, 250, 5];
    case 'PhotoPixel': return [1, 12, 1];
    case 'PhotoSaturation': return [0, 200, 5];
    case 'PhotoBrightness': return [50, 150, 5];
    case 'PhotoFadeSize': return [10, 100, 5];
    case 'AmbilightIntensity': return [20, 200, 5];
    case 'WeatherAmount': return [15, 100, 5];
    case 'WeatherSpeed': return [25, 150, 5];
    default: return [0, 100, 5];
  }
}

/** The value shown beside the slider. */
export function sliderLabel(kind: SliderKind, value: number): string {
  switch (kind) {
    case 'GradientAngle':
    case 'PhotoFadeAngle': return `${value * 5}°`;
    case 'PhotoBlur': return String(value);
    case 'PhotoPixel': return `${value}×`;
    case 'PhotoHue': return `${Math.trunc((value * 360) / 100)}°`;
    default: return `${value}%`;
  }
}

/** Changing it styles the photo's pixels again (off the UI thread, once let go). */
export function restylesPhoto(kind: SliderKind): boolean {
  return [
    'PhotoBlur', 'PhotoPixel', 'PhotoDither', 'PhotoGrain', 'PhotoSaturation', 'PhotoBrightness', 'PhotoDuotone',
    'PhotoHalftone', 'PhotoScanlines', 'PhotoPosterize', 'PhotoChroma', 'PhotoGlitch', 'PhotoEdges', 'PhotoBloom',
    'PhotoHue', 'PhotoInvert',
  ].includes(kind);
}

// ---- colors ----------------------------------------------------------------------------

/** `#RRGGBB` (the `#` optional); throws the message shown to the user. */
export function parseColor(value: string): number {
  const text = value.trim();
  const hex = text.startsWith('#') ? text.slice(1) : text;
  if (!/^[0-9a-fA-F]{6}$/.test(hex)) throw new Error('Use uma cor no formato #RRGGBB.');
  return parseInt(hex, 16);
}

export const hex = (color: number) => `#${(color & 0xffffff).toString(16).toUpperCase().padStart(6, '0')}`;

export const colorValues = (c: ThemeColors): number[] => [c.base, c.panel, c.elevated, c.accent, c.text, c.muted, c.border];

export const colorsFrom = (v: number[]): ThemeColors => ({
  base: v[0], panel: v[1], elevated: v[2], accent: v[3], text: v[4], muted: v[5], border: v[6],
});

export const cloneDesign = (d: ThemeDesign): ThemeDesign => ({
  name: d.name,
  dark: { ...d.dark },
  light: { ...d.light },
  gradient: d.gradient ? { ...d.gradient, dark: [...d.gradient.dark], light: [...d.gradient.light] } : null,
});

const sameColors = (a: ThemeColors, b: ThemeColors) => colorValues(a).every((v, i) => v === colorValues(b)[i]);

const sameGradient = (a: ThemeGradient | null | undefined, b: ThemeGradient | null | undefined) => {
  if (!a || !b) return !a && !b;
  return (
    a.angle === b.angle && a.start === b.start && a.end === b.end && a.strength === b.strength &&
    a.dark[0] === b.dark[0] && a.dark[1] === b.dark[1] && a.light[0] === b.light[0] && a.light[1] === b.light[1]
  );
};

/** `ThemeDesign == ThemeDesign`. */
export const sameDesign = (a: ThemeDesign | null | undefined, b: ThemeDesign | null | undefined) =>
  !!a && !!b && a.name === b.name && sameColors(a.dark, b.dark) && sameColors(a.light, b.light) && sameGradient(a.gradient, b.gradient);

/** `ThemeDesign::validate`; throws the message shown to the user. */
export function validateDesign(d: ThemeDesign) {
  const length = [...d.name.trim()].length;
  if (length < 1 || length > 32) throw new Error('Use de 1 a 32 caracteres no nome do tema.');
  if (![...colorValues(d.dark), ...colorValues(d.light)].every((v) => v <= 0xffffff)) throw new Error('Use cores RGB válidas.');
  const g = d.gradient;
  if (g) {
    if (!(g.angle >= 0 && g.angle <= 360 && g.start >= 0 && g.start <= 1 && g.end >= 0 && g.end <= 1 && g.start < g.end && g.strength >= 0 && g.strength <= 1)) {
      throw new Error('O gradiente precisa de um ângulo de 0 a 360° e começar antes de terminar.');
    }
    if (![...g.dark, ...g.light].every((v) => v <= 0xffffff)) throw new Error('Use cores RGB válidas no gradiente.');
  }
}

/** `Appearance::validate`. */
export function validateAppearance(a: { design: ThemeDesign; custom_themes: ThemeDesign[] }) {
  validateDesign(a.design);
  if (a.custom_themes.length > 24) throw new Error('Você pode salvar até 24 temas personalizados.');
  for (const theme of a.custom_themes) validateDesign(theme);
}

const COLOR_KEYS = ['base', 'panel', 'elevated', 'accent', 'text', 'muted', 'border'] as const;

function strict(value: unknown, what: string, keys: readonly string[], optional: readonly string[] = []): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) throw new Error(`invalid type: expected struct ${what}`);
  const object = value as Record<string, unknown>;
  for (const key of Object.keys(object)) {
    if (!keys.includes(key) && !optional.includes(key)) throw new Error(`unknown field \`${key}\`, expected one of ${keys.map((k) => `\`${k}\``).join(', ')}`);
  }
  for (const key of keys) if (!(key in object)) throw new Error(`missing field \`${key}\``);
  return object;
}

const u32 = (v: unknown, field: string) => {
  if (typeof v !== 'number' || !Number.isInteger(v) || v < 0 || v > 0xffffffff) throw new Error(`invalid value for \`${field}\`: expected u32`);
  return v;
};

const f32 = (v: unknown, field: string) => {
  if (typeof v !== 'number' || !Number.isFinite(v)) throw new Error(`invalid type for \`${field}\`: expected f32`);
  return v;
};

function readColors(value: unknown, what: string): ThemeColors {
  const o = strict(value, what, COLOR_KEYS);
  return colorsFrom(COLOR_KEYS.map((k) => u32(o[k], k)));
}

function readPair(value: unknown, field: string): [number, number] {
  if (!Array.isArray(value) || value.length !== 2) throw new Error(`invalid length for \`${field}\`: expected an array of 2 numbers`);
  return [u32(value[0], field), u32(value[1], field)];
}

/** `serde_json::from_str::<ThemeDesign>` (it denies unknown fields); throws the message shown. */
export function parseDesign(text: string): ThemeDesign {
  const o = strict(JSON.parse(text), 'ThemeDesign', ['name', 'dark', 'light'], ['gradient']);
  if (typeof o.name !== 'string') throw new Error('invalid type: expected a string for `name`');
  let gradient: ThemeGradient | null = null;
  if (o.gradient != null) {
    const g = strict(o.gradient, 'ThemeGradient', ['angle', 'start', 'end', 'strength', 'dark', 'light']);
    gradient = {
      angle: f32(g.angle, 'angle'), start: f32(g.start, 'start'), end: f32(g.end, 'end'), strength: f32(g.strength, 'strength'),
      dark: readPair(g.dark, 'dark'), light: readPair(g.light, 'light'),
    };
  }
  return { name: o.name, dark: readColors(o.dark, 'ThemeColors'), light: readColors(o.light, 'ThemeColors'), gradient };
}

/** `serde_json::to_string_pretty(&design)`: no gradient key when there is none. */
export function designJson(d: ThemeDesign): string {
  const out: Record<string, unknown> = { name: d.name, dark: { ...d.dark }, light: { ...d.light } };
  if (d.gradient) out.gradient = { ...d.gradient };
  return JSON.stringify(out, null, 2);
}

/** What `api_save_appearance` takes (the Worker's `Appearance`). */
export const appearanceJson = (mode: string, design: ThemeDesign, custom: ThemeDesign[]) => ({
  mode,
  design: JSON.parse(designJson(design)),
  custom_themes: custom.map((t) => JSON.parse(designJson(t))),
});

// ---- photo backdrop ---------------------------------------------------------------------

export function newPhoto(file: string): PhotoBackdrop {
  return {
    file, x: 50, y: 50, zoom: 100, blur: 0, strength: 100, pixel: 1, dither: 0, grain: 0, saturation: 100,
    brightness: 100, fade: 'none', fade_size: 45, fade_color: null, vignette: 0, parallax: false, style: null,
    fade_angle: null, parallax_amount: 40, duotone: 0, halftone: 0, scanlines: 0, posterize: 0, chroma: 0, glitch: 0,
    edges: 0, bloom: 0, hue: 0, invert: 0, saved_style: null,
  };
}

/** The photo as it is: every effect off, its framing, blur, strength and drift kept. */
export function clearEffects(b: PhotoBackdrop): PhotoBackdrop {
  return {
    ...newPhoto(''),
    file: b.file, x: b.x, y: b.y, zoom: b.zoom, blur: b.blur, strength: b.strength,
    parallax: b.parallax, parallax_amount: b.parallax_amount,
  };
}

const PHOTO_KEYS: (keyof PhotoBackdrop)[] = [
  'file', 'x', 'y', 'zoom', 'blur', 'strength', 'pixel', 'dither', 'grain', 'saturation', 'brightness', 'fade', 'fade_size',
  'fade_color', 'vignette', 'parallax', 'style', 'fade_angle', 'parallax_amount', 'duotone', 'halftone', 'scanlines',
  'posterize', 'chroma', 'glitch', 'edges', 'bloom', 'hue', 'invert', 'saved_style',
];

const samePhoto = (a: PhotoBackdrop, b: PhotoBackdrop) => PHOTO_KEYS.every((k) => (a[k] ?? null) === (b[k] ?? null));

/** Whether every effect is off (the photo as it is). */
export function isPlain(b: PhotoBackdrop): boolean {
  const plain = clearEffects(b);
  plain.style = b.style ?? null;
  plain.saved_style = b.saved_style ?? null;
  return samePhoto(plain, b);
}

/** `look`'s settings on this photo, keeping its file and framing. */
export const withLook = (b: PhotoBackdrop, look: PhotoBackdrop): PhotoBackdrop => ({
  ...look, file: b.file, x: b.x, y: b.y, zoom: b.zoom, style: null, saved_style: null,
});

/** Whether it looks as `look` does (framing and names aside). */
export function sameLook(b: PhotoBackdrop, look: PhotoBackdrop): boolean {
  const mine = withLook(b, b);
  mine.saved_style = null;
  return samePhoto(mine, withLook(b, look));
}

/** The angle the fade melts toward, if it fades at all. */
export function fadeDegrees(b: PhotoBackdrop): number | null {
  const sides: Record<string, number | null> = { none: null, top: 0, right: 90, bottom: 180, left: 270 };
  const side = sides[b.fade] ?? null;
  if (side == null) return null;
  return (b.fade_angle ?? side) % 360;
}

export interface EffectSpec {
  kind: SliderKind;
  name: string;
  tooltip: string;
  default: number;
  initial: number;
}

export const EFFECT_SPECS: EffectSpec[] = [
  { kind: 'PhotoVignette', name: 'Vinheta', tooltip: 'Escurece suavemente os cantos da imagem', default: 0, initial: 50 },
  { kind: 'PhotoGrain', name: 'Granulado', tooltip: 'Textura de filme analógico', default: 0, initial: 35 },
  { kind: 'PhotoBloom', name: 'Brilho estourado', tooltip: 'Halo luminoso nas partes claras', default: 0, initial: 45 },
  { kind: 'PhotoDuotone', name: 'Duotone', tooltip: 'Recolore a imagem com as cores do tema', default: 0, initial: 75 },
  { kind: 'PhotoHue', name: 'Matiz', tooltip: 'Gira o espectro de cores da imagem', default: 0, initial: 33 },
  { kind: 'PhotoPixel', name: 'Pixel', tooltip: 'Blocos grandes estilo pixel art', default: 1, initial: 4 },
  { kind: 'PhotoDither', name: 'Pontilhado', tooltip: 'Sombra pontilhada estilo retrô (dithering)', default: 0, initial: 55 },
  { kind: 'PhotoScanlines', name: 'Linhas de TV', tooltip: 'Linhas horizontais de monitor CRT', default: 0, initial: 45 },
  { kind: 'PhotoHalftone', name: 'Retícula', tooltip: 'Pontos impressos estilo quadrinhos', default: 0, initial: 60 },
  { kind: 'PhotoPosterize', name: 'Posterizar', tooltip: 'Reduz a quantidade de tons de cor', default: 0, initial: 50 },
  { kind: 'PhotoEdges', name: 'Contorno', tooltip: 'Destaca os traços e bordas', default: 0, initial: 60 },
  { kind: 'PhotoChroma', name: 'Cores separadas', tooltip: 'Desloca os canais RGB nas bordas', default: 0, initial: 55 },
  { kind: 'PhotoGlitch', name: 'Glitch', tooltip: 'Faixas deslocadas de falha digital', default: 0, initial: 45 },
  { kind: 'PhotoInvert', name: 'Negativo', tooltip: 'Inverte as cores da imagem', default: 0, initial: 100 },
];

export interface PhotoPreset {
  name: string;
  description: string;
  effects: [SliderKind, number][];
}

export const PHOTO_PRESETS: PhotoPreset[] = [
  {
    name: 'Suave',
    description: 'Menos brilho e vinheta leve para destacar o texto do app.',
    effects: [['PhotoBrightness', 80], ['PhotoSaturation', 85], ['PhotoVignette', 55]],
  },
  {
    name: 'CRT',
    description: 'Linhas de TV, aberração de cor, halo suave e vinheta.',
    effects: [['PhotoScanlines', 50], ['PhotoChroma', 40], ['PhotoBloom', 35], ['PhotoVignette', 45]],
  },
  {
    name: 'Pixel Art',
    description: 'Blocos pixelados com pontilhado clássico.',
    effects: [['PhotoPixel', 4], ['PhotoDither', 60], ['PhotoSaturation', 120]],
  },
  {
    name: 'Quadrinhos',
    description: 'Retícula de HQ com tons reduzidos e contorno.',
    effects: [['PhotoHalftone', 65], ['PhotoPosterize', 45], ['PhotoEdges', 35]],
  },
  {
    name: 'Glitch',
    description: 'Duotone do tema com falha digital e scanlines.',
    effects: [['PhotoDuotone', 65], ['PhotoGlitch', 40], ['PhotoChroma', 60], ['PhotoScanlines', 30]],
  },
];

export function presetValueFor(preset: PhotoPreset, kind: SliderKind, fallback: number): number {
  return preset.effects.find(([k]) => k === kind)?.[1] ?? fallback;
}

// ---- sounds, streaming, shortcuts -------------------------------------------------------

/** (file, title, description), in mask bit order (`sfx::EVENTS`). */
export const SOUND_EVENTS: [string, string, string][] = [
  ['ScreenShareStarted.mp3', 'Transmissão iniciada', 'Quando alguém começa a compartilhar a tela.'],
  ['SomeoneStartedWatchingYourStream.mp3', 'Entrou para assistir', 'Quando alguém começa a ver você, ou você começa a ver alguém.'],
  ['SomeoneStoppedWatchingYourStream.mp3', 'Saiu da transmissão', 'Quando alguém para de assistir.'],
  ['FixedAStream.mp3', 'Transmissão fixada', 'Ao fixar uma tela no palco.'],
  ['RecebeuMensagem.mp3', 'Mensagem recebida', 'Quando chega mensagem numa conversa fechada ou com o app em segundo plano.'],
];
export const MESSAGE_SOUND = 'RecebeuMensagem.mp3';

export const RESOLUTIONS: [number, number][] = [[640, 360], [854, 480], [1280, 720], [1920, 1080], [2560, 1440]];
export const FPS_VALUES = [15, 30, 60];

/** Kilobits per second the stream is sent at (`bitrate` in main.rs). */
export function bitrate(_width: number, height: number, fps: number, quality = 0, phone = false): number {
  if (phone) {
    const full = height <= 360 ? 800 : height <= 480 ? 1500 : height <= 720 ? (fps >= 60 ? 3500 : 2500) : height <= 1080 ? (fps >= 60 ? 6000 : 4500) : fps >= 60 ? 9000 : 7000;
    return Math.max(Math.floor((full * (quality === 1 ? 45 : quality === 2 ? 100 : 70)) / 100), 500);
  }
  const [smooth, normal] = height <= 360 ? [2000, 1200] : height <= 480 ? [3500, 2200] : height <= 720 ? [7000, 4500] : height <= 1080 ? [12000, 8000] : [18000, 12000];
  const share = quality === 1 ? 35 : quality === 2 ? 100 : 65;
  return Math.min(Math.max(Math.floor(((fps >= 60 ? smooth : normal) * share) / 100), 500), 12000);
}

// ---- dropdowns --------------------------------------------------------------------------

/** Width of a dropdown and of its list. */
export const DROPDOWN_W = 210;
/** How long the list takes to open, at normal motion. */
export const OPEN_SECONDS = 0.2;
