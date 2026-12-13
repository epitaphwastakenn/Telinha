// Port of crates/app/src/ui/theme.rs: the palette, the settings and the scaled metrics.
// Colors are 0xRRGGBB numbers (or 0xRRGGBBAA for the glass ones), as in the GPUI app.

export type ThemeMode = 'Dark' | 'Light' | 'Oled';

export interface ThemeColors {
  base: number;
  panel: number;
  elevated: number;
  accent: number;
  text: number;
  muted: number;
  border: number;
}

export interface ThemeGradient {
  angle: number;
  start: number;
  end: number;
  strength: number;
  dark: [number, number];
  light: [number, number];
}

export interface ThemeDesign {
  name: string;
  dark: ThemeColors;
  light: ThemeColors;
  gradient?: ThemeGradient | null;
}

export const PRESET_NAMES = ['Grafite', 'Meia-noite', 'Ametista', 'Oceano', 'Aurora', 'Musgo', 'Brasa', 'Crepúsculo'];

const fromValues = (v: number[]): ThemeColors => ({
  base: v[0], panel: v[1], elevated: v[2], accent: v[3], text: v[4], muted: v[5], border: v[6],
});

export function preset(index: number): ThemeDesign {
  const table: [number[], number[]][] = [
    [[0x0c0c0e, 0x151517, 0x222226, 0xf4f4f5, 0xf4f4f5, 0x9c9ca4, 0x2e2e34], [0xf4f4f5, 0xffffff, 0xe7e7ea, 0x18181b, 0x18181b, 0x6b6b73, 0xd4d4d8]],
    [[0x0b0d14, 0x12151f, 0x1c2030, 0x7c8cff, 0xeef0fa, 0x9298b0, 0x2a2f45], [0xf1f3fa, 0xffffff, 0xe3e7f4, 0x4654d8, 0x151a2e, 0x646b85, 0xcdd3e6]],
    [[0x0f0c18, 0x171324, 0x221c36, 0xa78bfa, 0xf3efff, 0x9f95bc, 0x332a50], [0xf5f2fc, 0xffffff, 0xe8e1f7, 0x6d45d1, 0x1f1738, 0x6b6188, 0xd4caec]],
    [[0x08111c, 0x0e1a29, 0x16273b, 0x4db5ff, 0xeaf4ff, 0x8ca3bc, 0x243a54], [0xeef5fc, 0xffffff, 0xdce9f6, 0x0b6fc2, 0x0f2438, 0x58708a, 0xc0d5ea]],
    [[0x0a1214, 0x101b1e, 0x19292d, 0x34d8b4, 0xeaf7f5, 0x8fa9a7, 0x27403f], [0xeef6f5, 0xffffff, 0xddecea, 0x0e8c75, 0x10282a, 0x587573, 0xc2dad7]],
    [[0x0c110d, 0x131a14, 0x1d281f, 0x7ddb6a, 0xeff8ec, 0x97ab95, 0x2c3d2e], [0xf1f7ee, 0xffffff, 0xe0eddc, 0x2e8a2a, 0x16280f, 0x5e755a, 0xc6dbc1]],
    [[0x110e0c, 0x1a1613, 0x27211c, 0xff9147, 0xfaf3ec, 0xaa9c8f, 0x3b322a], [0xfaf5ef, 0xffffff, 0xf0e6da, 0xc25a12, 0x2b1e14, 0x7c6a5b, 0xe0d1c0]],
    [[0x120e17, 0x1a1522, 0x261e32, 0xf279a8, 0xf7eff6, 0xa897b0, 0x3a2e4a], [0xfaf2f6, 0xffffff, 0xf1e0ea, 0xc23a74, 0x2d1828, 0x7d6377, 0xe3cbd9]],
  ];
  const gradients: Record<number, [number, [number, number], [number, number]]> = {
    2: [135, [0x6d45d1, 0x1a1030], [0xc9b8f5, 0xf5f2fc]],
    3: [160, [0x0b6fc2, 0x062033], [0xb9dbf7, 0xeef5fc]],
    4: [120, [0x0e8c75, 0x3a1f6b], [0xa8e6d9, 0xd9ccf5]],
    7: [200, [0xc23a74, 0x2a1450], [0xf5c2d8, 0xd7ccf2]],
  };
  const [dark, light] = table[index];
  const g = gradients[index];
  return {
    name: PRESET_NAMES[index],
    dark: fromValues(dark),
    light: fromValues(light),
    gradient: g ? { angle: g[0], start: 0, end: 1, strength: 0.85, dark: g[1], light: g[2] } : null,
  };
}

export function defaultGradient(dark: ThemeColors, light: ThemeColors): ThemeGradient {
  return {
    angle: 135, start: 0, end: 1, strength: 0.85,
    dark: [mix(dark.accent, dark.base, 0.55), dark.base],
    light: [mix(light.accent, 0xffffff, 0.65), light.base],
  };
}

function darken(color: number, amount: number): number {
  const a = clamp(amount, 0, 1);
  let out = 0;
  for (const shift of [16, 8, 0]) out |= Math.round(((color >>> shift) & 255) * (1 - a)) << shift;
  return out >>> 0;
}

export function designColors(d: ThemeDesign, mode: ThemeMode): ThemeColors {
  if (mode === 'Light') return d.light;
  if (mode === 'Dark') return d.dark;
  // OLED keeps the dark accent and text but pulls surfaces toward black.
  return {
    ...d.dark,
    base: 0,
    panel: darken(d.dark.panel, 0.55),
    elevated: darken(d.dark.elevated, 0.45),
    border: darken(d.dark.border, 0.3),
    muted: darken(d.dark.muted, 0.1),
  };
}

export function gradientColors(g: ThemeGradient, mode: ThemeMode): [number, number] {
  if (mode === 'Light') return g.light;
  if (mode === 'Dark') return g.dark;
  return [darken(g.dark[0], 0.45), darken(g.dark[1], 0.45)];
}

export const ACCENTS = [0x2f8cff, 0xb388ff, 0x3ddc84, 0xff8a3d, 0x5c6370];
export const FONT_XS = 11;
export const FONT_SM = 12;
export const FONT = 13;
export const FONT_MD = 14;
export const INPUT_H = 38;
export const BTN_H = 32;
export const ACCENT_SWATCHES = [0xf4f4f5, 0xa78bfa, 0x818cf8, 0x60a5fa, 0x38bdf8, 0x2dd4bf, 0x4ade80, 0xfacc15, 0xfb923c, 0xf87171, 0xf472b6];
export const SIDEBAR_MIN = 210;
export const SIDEBAR_MAX = 420;
export const MEMBERS_MIN = 240;
export const MEMBERS_MAX = 500;
export const RAIL_W = 64;
export const SERVER_RAIL_W = 56;

export interface PhotoBackdrop {
  file: string;
  x: number; y: number; zoom: number; blur: number; strength: number;
  pixel: number; dither: number; grain: number; saturation: number; brightness: number;
  fade: 'none' | 'bottom' | 'top' | 'left' | 'right';
  fade_size: number; fade_color: number | null; vignette: number; parallax: boolean;
  style: number | null; fade_angle: number | null; parallax_amount: number;
  duotone: number; halftone: number; scanlines: number; posterize: number; chroma: number;
  glitch: number; edges: number; bloom: number; hue: number; invert: number;
  saved_style: string | null;
}

/** A photo backdrop's look with serde's defaults for what the file leaves out
 * (`PhotoBackdrop`'s `#[serde(default…)]`s), as the GPUI app reads it. */
export function readBackdrop(raw: Partial<PhotoBackdrop> & { file: string }): PhotoBackdrop {
  return {
    x: 50, y: 50, zoom: 100, blur: 0, strength: 100,
    pixel: 1, dither: 0, grain: 0, saturation: 100, brightness: 100,
    fade: 'none', fade_size: 45, fade_color: null, vignette: 0, parallax: false,
    style: null, fade_angle: null, parallax_amount: 40,
    duotone: 0, halftone: 0, scanlines: 0, posterize: 0, chroma: 0,
    glitch: 0, edges: 0, bloom: 0, hue: 0, invert: 0,
    saved_style: null,
    ...raw,
  };
}

export interface StreamFilterSaved {
  preset: string;
  antiHdr: number;
  shadows: number;
  brightness: number;
  contrast: number;
  saturation: number;
  warmth: number;
}

export interface Settings {
  theme: ThemeMode;
  accent: number;
  members_width: number;
  design: ThemeDesign | null;
  custom_themes: ThemeDesign[];
  glass_opacity: number;
  sidebar_width: number;
  text_scale: number;
  corners: number;
  density: number;
  motion: number;
  accent_override: number | null;
  ambient: boolean;
  status_bar: boolean;
  still_art: boolean;
  sounds: boolean;
  sound_volume: number;
  message_volume: number | null;
  sound_events: number;
  share_resolution: number;
  share_fps: number;
  share_audio: number;
  saved_accents: number[];
  last_seen_version: string | null;
  last_room: string | null;
  recent_emojis: string[];
  favorite_gifs: unknown[];
  backdrop: PhotoBackdrop | null;
  desktop_alerts: boolean;
  taskbar_flash: boolean;
  taskbar_badge: boolean;
  group_alerts: number;
  photo_styles: { name: string; look: PhotoBackdrop }[];
  calm_motion: boolean;
  app_font: number;
  chat_style: number;
  auto_theme: boolean;
  ambient_level: number;
  shortcuts: Record<string, string>;
  show_stage_annotations: boolean;
  show_screen_annotations: boolean;
  show_annotation_labels: boolean;
  ping_sound: boolean;
  annotation_color: number | null;
  ping_style: number;
  laser_style: number;
  annotation_size: number;
  ping_duration: number;
  /** 0 = Curto, 1 = Médio, 2 = Longo */
  laser_trail_length: number;
  muted_rooms: Record<string, number>;
  dnd_until: number | null;
  close_to_tray: boolean;
  tray_hint_shown: boolean;
  pinned_dms: string[];
  group_order: string[];
  first_steps_hidden: boolean;
  stage_chat: boolean;
  live_alerts: boolean;
  background_keep: boolean;
  share_hide_previews: boolean;
  stream_stats: boolean;
  stream_quality: number;
  stream_levels: Record<string, number>;
  stream_silenced: Record<string, boolean>;
  last_share_monitor: string | null;
  ambilight: boolean;
  ambilight_intensity: number;
  /** 0 = Vídeo dinâmico, 1 = Cor do tema */
  ambilight_mode: number;
  ambilight_bleed: boolean;
  /** 0 = Desligado, 1 = Chuva, 2 = Neve, 3 = Sakura, 4 = Vagalumes, 5 = Estrelas, 6 = Brasas */
  weather_mode: number;
  weather_amount: number;
  weather_speed: number;
  show_floating_reactions: boolean;
  stream_filters: Record<string, StreamFilterSaved>;
  share_quality: number;
  draw_access: number;
  draw_allowed: string[];
  gif_cover: number;
  gif_seconds: number;
  gif_speed: number;
  gif_cutout: boolean;
  [extra: string]: unknown;
}

export function defaultSettings(): Settings {
  return {
    theme: 'Dark', accent: 0, members_width: 280, design: preset(0), custom_themes: [],
    glass_opacity: 75, sidebar_width: 260, text_scale: 100, corners: 1, density: 1, motion: 2,
    accent_override: null, ambient: true, status_bar: false, still_art: false, sounds: true,
    sound_volume: 35, message_volume: null, sound_events: 0xff, share_resolution: 2, share_fps: 1,
    share_audio: 1, saved_accents: [], last_seen_version: null, last_room: null, recent_emojis: [],
    favorite_gifs: [], backdrop: null, desktop_alerts: true, taskbar_flash: true, taskbar_badge: true,
    group_alerts: 0, photo_styles: [], calm_motion: false, app_font: 0, chat_style: 0,
    auto_theme: false, ambient_level: 2, shortcuts: {}, show_stage_annotations: true, show_screen_annotations: true, show_annotation_labels: true, ping_sound: true, annotation_color: null, ping_style: 0, laser_style: 0, annotation_size: 1, ping_duration: 1,
  laser_trail_length: 1, muted_rooms: {}, dnd_until: null, close_to_tray: true, tray_hint_shown: false,
    pinned_dms: [], group_order: [], first_steps_hidden: false, stage_chat: false, live_alerts: true, background_keep: false, share_hide_previews: true,
    stream_stats: false, stream_quality: 0, stream_levels: {}, stream_silenced: {}, last_share_monitor: null,
    ambilight: true, ambilight_intensity: 105, ambilight_mode: 0, ambilight_bleed: true,
    weather_mode: 0, weather_amount: 50, weather_speed: 80,
    show_floating_reactions: true, stream_filters: {}, share_quality: 0, draw_access: 0, draw_allowed: [],
    gif_cover: 0.4, gif_seconds: 5, gif_speed: 1, gif_cutout: false,
  };
}

/** The saved settings over the defaults, as serde's `#[serde(default)]` reads them. */
export function readSettings(raw: unknown): Settings {
  const base = defaultSettings();
  if (!raw || typeof raw !== 'object') return base;
  const s = { ...base, ...(raw as Record<string, unknown>) } as Settings;
  // `design` is `#[serde(default)]` = None when missing, unlike `Default` (preset 0).
  if (!('design' in (raw as object))) s.design = null;
  if (s.backdrop) s.backdrop = readBackdrop(s.backdrop);
  s.photo_styles = (s.photo_styles ?? []).map((saved) => ({ ...saved, look: readBackdrop(saved.look) }));
  return s;
}

// ---- Metrics (`ts`, `rad`, `dn`) -------------------------------------------------

import { metrics } from './metrics.svelte';
export { metrics };

export function applyMetrics(s: Settings) {
  metrics.text = clamp(s.text_scale, 85, 130) / 100;
  metrics.radius = [0.35, 1.0, 1.6][Math.min(s.corners, 2)];
  metrics.density = [0.82, 1.0, 1.18][Math.min(s.density, 2)];
}

/** Scaled text size, in px. */
export const ts = (v: number) => v * metrics.text;
/** Scaled corner radius. */
export const rad = (v: number) => (v >= 900 ? 6 : v >= 20 ? 10 : v >= 11 ? 8 : v >= 7 ? 6 : v >= 5 ? 4 : v > 0 ? 3 : 0) * metrics.radius;
/** Density-scaled length (row heights, paddings). */
export const dn = (v: number) => Math.round(v * metrics.density);

export function motionMs(s: Settings, ms: number): number {
  const speed = motionSpeed(s);
  return speed == null ? 0 : ms / speed;
}

/** Multiplier for animation speeds; `null` disables motion. */
export function motionSpeed(s: Settings): number | null {
  switch (s.motion) {
    case 0: return null;
    case 1: return 1.7;
    case 3: return 0.6;
    default: return 1.0;
  }
}

// ---- Palette ---------------------------------------------------------------------

export interface Palette {
  base: number;
  panel: number;
  elevated: number;
  text: number;
  muted: number;
  accent: number;
  border: number;
  selected: number;
  green: number;
  purple: number;
  blue: number;
  glass_base: number;
  glass_panel: number;
  glass_topbar: number;
  glass_elevated: number;
  glass_border: number;
  danger: number;
}

function paletteFrom(theme: ThemeMode, accentIndex: number): Palette {
  const accent = ACCENTS[accentIndex % ACCENTS.length];
  switch (theme) {
    case 'Light':
      return {
        base: 0xf3f5f9, panel: 0xffffff, elevated: 0xe8edf5, text: 0x121826, muted: 0x5b6780, accent,
        border: 0xc9d3e2, selected: 0xe4eefa, green: 0x1fa85a, purple: 0x7c4dff, blue: 0x2563eb,
        glass_base: 0xf3f5f9f2, glass_panel: 0xfffffff0, glass_topbar: 0xfffffff0,
        glass_elevated: 0xe8edf5cc, glass_border: 0xa8b8cc66, danger: 0xd92d3f,
      };
    case 'Oled':
      return {
        base: 0x000000, panel: 0x0a0a0a, elevated: 0x161616, text: 0xf5f7fb, muted: 0x8a97ad, accent,
        border: 0x222222, selected: 0x121212, green: 0x3ddc84, purple: 0xb388ff, blue: 0x60a5fa,
        glass_base: 0x000000fa, glass_panel: 0x0a0a0af5, glass_topbar: 0x000000f5,
        glass_elevated: 0x1a1a1ae6, glass_border: 0x3a3a3a66, danger: 0xf2555a,
      };
    default:
      return {
        base: 0x080c14, panel: 0x0e1522, elevated: 0x141c2c, text: 0xf5f7fb, muted: 0x8a97ad, accent,
        border: 0x2a3a50, selected: 0x12263c, green: 0x3ddc84, purple: 0xb388ff, blue: 0x60a5fa,
        glass_base: 0x080c14f2, glass_panel: 0x0e1522f5, glass_topbar: 0x0e1522f5,
        glass_elevated: 0x1b2638e6, glass_border: 0x486b9259, danger: 0xf2555a,
      };
  }
}

const shl8 = (c: number) => (c * 256) >>> 0;

export function paletteCustom(c: ThemeColors): Palette {
  const from = paletteFrom(luminance(c.base) > 0.4 ? 'Light' : 'Dark', 0);
  return {
    ...from,
    base: c.base, panel: c.panel, elevated: c.elevated, accent: c.accent, text: c.text, muted: c.muted,
    border: c.border, selected: c.elevated,
    glass_base: (shl8(c.base) | (c.base === 0 ? 0xff : 0xc4)) >>> 0,
    glass_panel: (shl8(c.panel) | 0xb8) >>> 0,
    glass_topbar: (shl8(c.panel) | 0xc4) >>> 0,
    glass_elevated: (shl8(c.elevated) | 0xa8) >>> 0,
    glass_border: (shl8(c.border) | 0x70) >>> 0,
  };
}

export function withGlassOpacity(p: Palette, percent: number): Palette {
  const alpha = Math.floor((clamp(percent, 30, 100) * 255 + 50) / 100);
  const glassPanel = (shl8(p.panel) | alpha) >>> 0;
  return {
    ...p,
    glass_base: (shl8(p.base) | alpha) >>> 0,
    glass_panel: glassPanel,
    glass_topbar: glassPanel,
    glass_elevated: (shl8(p.elevated) | alpha) >>> 0,
  };
}

export function settingsPalette(s: Settings): Palette {
  let p = s.design ? paletteCustom(designColors(s.design, s.theme)) : paletteFrom(s.theme, s.accent);
  p = withGlassOpacity(p, s.glass_opacity);
  if (s.accent_override != null) p = { ...p, accent: s.accent_override & 0xffffff };
  return p;
}

export const isLight = (p: Palette) => luminance(p.base) > 0.4;
const glass = (p: Palette, color: number) => rgba((shl8(color) | (p.glass_base & 0xff)) >>> 0);

/** Layout surfaces from deepest to nearest, like Discord. */
export const railSolid = (p: Palette) => (isLight(p) ? mix(p.base, p.elevated, 0.85) : p.base);
export const channelSolid = (p: Palette) => (isLight(p) ? p.base : p.panel);
export const contentSolid = (p: Palette) => (isLight(p) ? p.panel : mix(p.panel, p.elevated, 0.35));
export const railBg = (p: Palette) => glass(p, railSolid(p));
export const channelBg = (p: Palette) => glass(p, channelSolid(p));
export const contentBg = (p: Palette) => glass(p, contentSolid(p));
export const hover = (p: Palette) => withAlpha(p.text, 0.06);
export const active = (p: Palette) => withAlpha(p.text, 0.1);
export const hoverBorder = (p: Palette) => withAlpha(p.text, 0.28);
export const onAccent = (p: Palette) => readableName(0xffffff, p.accent);

// ---- Color helpers ---------------------------------------------------------------

export function clamp(v: number, lo: number, hi: number) {
  return Math.min(hi, Math.max(lo, v));
}

/** A 0xRRGGBB color as CSS. */
export function rgb(c: number): string {
  return `#${(c & 0xffffff).toString(16).padStart(6, '0')}`;
}

/** A 0xRRGGBBAA color as CSS. */
export function rgba(c: number): string {
  return `#${(c >>> 0).toString(16).padStart(8, '0')}`;
}

/** `rgb_hex` at `alpha` (truncated to a byte, like GPUI's `with_alpha`). */
export function withAlpha(c: number, alpha: number): string {
  const a = Math.trunc(clamp(alpha, 0, 1) * 255) & 0xff;
  return rgba((shl8(c & 0xffffff) | a) >>> 0);
}

/** Linear blend between two RGB colors. */
export function mix(a: number, b: number, t: number): number {
  const k = clamp(t, 0, 1);
  let out = 0;
  for (const shift of [16, 8, 0]) {
    const x = (a >>> shift) & 255;
    const y = (b >>> shift) & 255;
    out |= Math.round(x + (y - x) * k) << shift;
  }
  return out >>> 0;
}

export function luminance(c: number): number {
  const w = [0.2126, 0.7152, 0.0722];
  return [16, 8, 0].reduce((sum, shift, i) => {
    const v = ((c >>> shift) & 255) / 255;
    return sum + w[i] * (v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4));
  }, 0);
}

export function readableName(color: number, background: number): number {
  const bg = luminance(background);
  const target = bg < 0.179 ? 255 : 0;
  for (let step = 0; step <= 20; step++) {
    let adjusted = 0;
    for (const shift of [16, 8, 0]) {
      adjusted |= Math.floor((((color >>> shift) & 255) * (20 - step) + target * step) / 20) << shift;
    }
    adjusted >>>= 0;
    const fg = luminance(adjusted);
    if ((Math.max(fg, bg) + 0.05) / (Math.min(fg, bg) + 0.05) >= 4.5) return adjusted;
  }
  return target * 0x010101;
}

const remEuclid = (a: number, b: number) => ((a % b) + b) % b;

export function rgbToHsv(c: number): [number, number, number] {
  const r = ((c >>> 16) & 255) / 255, g = ((c >>> 8) & 255) / 255, b = (c & 255) / 255;
  const max = Math.max(r, g, b), d = max - Math.min(r, g, b);
  let h = 0;
  if (d === 0) h = 0;
  else if (max === r) h = 60 * remEuclid((g - b) / d, 6);
  else if (max === g) h = 60 * ((b - r) / d + 2);
  else h = 60 * ((r - g) / d + 4);
  return [h, max === 0 ? 0 : d / max, max];
}

export function hsvToRgb(h: number, s: number, v: number): number {
  const hh = remEuclid(h, 360) / 60;
  const c = v * s, x = c * (1 - Math.abs((hh % 2) - 1));
  let [r, g, b] = [c, 0, x];
  switch (Math.trunc(hh)) {
    case 0: [r, g, b] = [c, x, 0]; break;
    case 1: [r, g, b] = [x, c, 0]; break;
    case 2: [r, g, b] = [0, c, x]; break;
    case 3: [r, g, b] = [0, x, c]; break;
    case 4: [r, g, b] = [x, 0, c]; break;
  }
  const m = v - c;
  const byte = (f: number) => Math.round(clamp(f + m, 0, 1) * 255);
  return ((byte(r) << 16) | (byte(g) << 8) | byte(b)) >>> 0;
}
