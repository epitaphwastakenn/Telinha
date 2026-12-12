// The state and logic of Configurações: a port of crates/app/src/ui/settings.rs (the
// `AppearanceEditor`, pages, sliders, theme editor, photo styles), crates/app/src/ui/picker.rs
// (the color picker's state), crates/app/src/ui/dropdown.rs (the open dropdown) and the parts of
// main.rs that serve them (keys, drags, `toggle_settings`, `close_appearance`).
//
// `app.dialogs.settingsOpen`, `app.dialogs.settingsAnim` and `app.dialogs.settingsPeekAnim` stay on `app`; everything
// else the dialog needs lives in `settingsUi`.

import { bytesOf, pickFiles } from './filePick';
import { invoke } from './api';
import { animating, approach, onFrame } from './anim.svelte';
import { app } from './state.svelte';
import { askToPick } from './server';
import { extras } from './chatExtras.svelte';
import { stage } from './stage.svelte';
import { toast, type ToastKind } from './toasts.svelte';
import { draft } from './draft.svelte';
import { NavSlider } from './navSlider.svelte';
import * as shortcuts from './shortcuts';
import { revealTheme } from './reveal';
import { openAllChangelog } from './changelog.svelte';
import { hooks as profileHooks, profile } from './profile.svelte';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  defaultGradient,
  designColors,
  motionSpeed,
  paletteCustom,
  preset,
  rgbToHsv,
  hsvToRgb,
  settingsPalette,
  withGlassOpacity,
  type PhotoBackdrop,
  type ThemeColors,
  type ThemeDesign,
  type ThemeGradient,
  type ThemeMode,
  defaultSettings,
} from './theme';
import {
  appearanceJson,
  clearEffects,
  cloneDesign,
  colorValues,
  colorsFrom,
  designJson,
  EFFECT_SPECS,
  fadeDegrees,
  hex,
  isPlain,
  MESSAGE_SOUND,
  newPhoto,
  PAGE_NUMBER,
  parseColor,
  parseDesign,
  PHOTO_PRESETS,
  presetValueFor,
  restylesPhoto,
  sameDesign,
  sameLook,
  sliderRange,
  validateAppearance,
  validateDesign,
  withLook,
  type EffectSpec,
  type Page,
  type SliderKind,
} from './settingsModel';
import { SAVED_MAX, barycentric, center, ringInner, ringOuter } from './colorWheel';

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

// ---- hooks the rest of the app can set -------------------------------------------------------

/** What Configurações asks of the rest of the app; the defaults are the other ports'. */
export const hooks = {
  /** Reveals a theme change as a circle growing from (x, y); `change` makes the change. */
  reveal: (x: number, y: number, change: () => void) => revealTheme(change, { x, y }),
  /** `open_profile`. */
  openProfile: () => profile.openProfile(),
  /** `open_profile` on its "Segurança" tab. */
  openProfileSecurity: () => {
    profile.openProfile();
    profile.openTab('Security');
  },
  /** `open_changelog(changelog::since(None))`. */
  openChangelog: () => void openAllChangelog(),
  /** `logout`. */
  logout: async () => {
    try {
      await invoke('api_logout');
    } catch (e) {
      toast('error', String(e));
      return;
    }
    // Signed out: nothing keeps sharing the screen or playing a stream (`Message::LoggedOut`).
    await stage.watch.stopAll().catch(() => {});
    location.reload();
  },
  switchCommunity: async () => {
    await stage.watch.stopAll().catch(() => {});
    askToPick();
    location.reload();
  },
};

// ---- the color picker ----------------------------------------------------------------------

export type PickerTarget =
  | { kind: 'accent' }
  | { kind: 'themeColor'; index: number }
  | { kind: 'gradientColor'; index: number }
  | { kind: 'fadeColor' }
  /** A color somebody else holds (the profile editor's name and banner colors). */
  | { kind: 'custom'; title: string; subtitle: string; start: number; live: (color: number) => void; cancel: () => void };

export interface ColorPickerState {
  target: PickerTarget;
  h: number;
  s: number;
  v: number;
  original: number | null;
  start: number;
  anim: number;
  drag: 'ring' | 'triangle' | null;
}

/** The look of a photo as the backend styles it (`PhotoLook::of`). */
export interface Photo {
  file: string;
  key: string;
  path: string;
  width: number;
  height: number;
  edges: number[];
  /** An animated GIF (an animated PNG here). */
  animated: boolean;
}

/** The style a photo has: the original, a saved one (with whether it was tweaked) or neither. */
export type PhotoStyle = { kind: 'original' } | { kind: 'saved'; index: number; tweaked: boolean } | { kind: 'custom' };

export interface Editor {
  editing: boolean;
  mode: ThemeMode;
  name: string;
  colors: string[];
  design: ThemeDesign;
  /** An appearance sync with the account is under way. */
  pending: boolean;
}

export interface OpenDropdown {
  id: string;
  at: number;
}

export interface DropdownMenuState {
  id: string;
  items: string[];
  selected: number;
  pick: (index: number) => void;
  trigger: HTMLElement;
}

/** The phone's picker for a backdrop photo; the backend keeps a copy, as `backdrop_choose` does. */
async function importPhoto(): Promise<string | null> {
  const [file] = await pickFiles('image/*');
  if (!file) return null;
  return invoke<string>('backdrop_import_bytes', await bytesOf(file), {
    headers: { 'x-name': encodeURIComponent(file.name) },
  });
}

class SettingsUi {
  // ---- the dialog
  /** The column's highlight, springing to the selected page (`settings_nav`). */
  nav = new NavSlider();
  page = $state<Page>('Account');
  page_anim = $state(1);
  editor = $state<Editor>({
    editing: false,
    mode: 'Dark',
    name: '',
    colors: ['', '', '', '', '', '', ''],
    design: preset(0),
    pending: false,
  });
  /** "Segure para ver no app" is held. */
  peek = $state(false);
  private wasOpen = false;
  slider_drag = $state<SliderKind | null>(null);
  slider_focus = $state<SliderKind | null>(null);
  /** Where each slider's track is (read to turn the cursor into a value). */
  sliderEls: Partial<Record<SliderKind, HTMLElement>> = {};

  // ---- dropdowns
  dropdown_open = $state<OpenDropdown | null>(null);
  dropdown_closed: OpenDropdown | null = null;
  dropdown_menu = $state<DropdownMenuState | null>(null);

  // ---- shortcuts, photo styles
  recording_shortcut = $state<string | null>(null);
  style_naming = $state(false);
  style_name = $state('');
  bg_framing_open = $state(false);
  bg_open_effects = $state<SliderKind[]>([]);
  backdrop_gif_loading = $state(false);
  photo = $state<Photo | null>(null);
  private photoLoading: string | null = null;

  // ---- the color picker
  picker = $state<ColorPickerState | null>(null);
  /** The wheel's box, to turn the cursor into a color. */
  pickerEl: HTMLElement | null = null;

  constructor() {
    onFrame((dt) => this.updateAnimations(dt));
    draft.paletteSource = () => this.draftPalette();
    draft.gradientSource = () =>
      app.dialogs.settingsOpen && this.editor.editing
        ? { gradient: this.editor.design.gradient ?? null, mode: this.editor.mode }
        : null;
    profileHooks.openColorPicker ??= (r) =>
      this.openPicker({ kind: 'custom', title: r.title, subtitle: r.description, start: r.start, live: r.live, cancel: r.cancel });
    if (typeof window !== 'undefined') {
      addEventListener('pointermove', (e) => this.onPointerMove(e), { passive: true });
      addEventListener('pointerup', () => this.endDrags(), { passive: true });
      addEventListener('pointercancel', () => this.endDrags(), { passive: true });
      addEventListener('blur', () => this.endDrags());
      addEventListener('keydown', (e) => this.onKeyDown(e), { capture: true });
      addEventListener('pointerdown', (e) => this.onPointerDownOutside(e), { capture: true });
    }
  }

  // ---------------------------------------------------------------- frames

  /** `update_animations` for the settings: page 14, peek 14, picker 16. */
  private updateAnimations(dt: number) {
    // Opened or closed by something that sets `app.dialogs.settingsOpen` itself (the profile card's
    // button, the profile editor): the same bookkeeping `toggle_settings` does.
    if (app.dialogs.settingsOpen !== this.wasOpen) {
      this.wasOpen = app.dialogs.settingsOpen;
      if (app.dialogs.settingsOpen) {
        this.page_anim = 0;
        this.editor.editing = false;
        app.dialogs.memberMenu = null;
        app.dialogs.inviteMenuOpen = false;
        this.loadThemeEditor();
      } else {
        if (this.slider_drag != null) this.finishSliderDrag();
        this.editor.editing = false;
        this.slider_focus = null;
        this.dropdown_open = null;
        this.dropdown_menu = null;
        this.peek = false;
        this.bg_framing_open = false;
        this.bg_open_effects = [];
        if (extras.gif_for?.target === 'backdrop') extras.closeChatPicker();
      }
    }
    const m = motionSpeed(app.settings);
    this.page_anim = approach(this.page_anim, 1, 14, dt, m);
    app.dialogs.settingsPeekAnim = approach(app.dialogs.settingsPeekAnim, this.peek && app.dialogs.settingsOpen ? 1 : 0, 14, dt, m);
    if (this.picker) this.picker.anim = approach(this.picker.anim, 1, 16, dt, m);
  }

  // ---------------------------------------------------------------- open, close, pages

  /** `toggle_settings`. */
  toggle() {
    if (app.dialogs.settingsOpen) {
      this.close();
    } else {
      app.dialogs.settingsOpen = true;
      this.wasOpen = true;
      this.page_anim = 0;
      this.editor.editing = false;
      app.dialogs.profileOpen = false;
      app.dialogs.shareOpen = false;
      app.dialogs.memberMenu = null;
      app.dialogs.inviteMenuOpen = false;
      this.loadThemeEditor();
    }
  }

  /** `close_appearance`: the editor closes first, then the dialog. */
  close() {
    if (this.slider_drag != null) this.finishSliderDrag();
    this.slider_focus = null;
    if (this.editor.editing) {
      this.editor.editing = false;
      this.loadThemeEditor();
      this.page_anim = 0;
      return;
    }
    app.dialogs.settingsOpen = false;
    this.wasOpen = false;
    this.dropdown_open = null;
    this.dropdown_menu = null;
    this.peek = false;
    this.bg_framing_open = false;
    this.bg_open_effects = [];
    if (extras.gif_for?.target === 'backdrop') extras.closeChatPicker();
  }

  /** A press on the backdrop or on the close button: the editor is left, then the dialog closes. */
  dismiss() {
    this.editor.editing = false;
    this.close();
  }

  /** `open_page`. */
  openPage(page: Page) {
    if (this.page !== page) {
      this.page = page;
      this.page_anim = 0;
      this.slider_focus = null;
    }
    if (this.editor.editing) {
      this.editor.editing = false;
      this.loadThemeEditor();
    }
  }

  get pageNumber() {
    return PAGE_NUMBER[this.page];
  }

  // ---------------------------------------------------------------- sliders

  /** The gradient of the theme in use, edited on the Fundo page. */
  currentGradient(): ThemeGradient | null {
    return app.settings.design?.gradient ?? null;
  }

  /** The gradient of the theme being edited. */
  draftGradient(): ThemeGradient | null {
    return this.editor.design.gradient ?? null;
  }

  /** The pair of gradient colors for the mode in use: light or dark (OLED darkens it). */
  gradientColors(): [number, number] | null {
    const g = this.currentGradient();
    if (!g) return null;
    return app.settings.theme === 'Light' ? g.light : g.dark;
  }

  /** Volume of the message sound (the general one until it is set apart). */
  messageVolume(): number {
    return app.settings.message_volume ?? app.settings.sound_volume;
  }

  sliderValue(kind: SliderKind): number {
    const s = app.settings;
    const percent = (v: number) => Math.round(v * 100);
    const g = this.currentGradient();
    const b = s.backdrop;
    switch (kind) {
      case 'Glass': return s.glass_opacity;
      case 'TextScale': return s.text_scale;
      case 'SoundVolume': return s.sound_volume;
      case 'MessageVolume': return this.messageVolume();
      case 'GradientAngle': return g ? Math.round(g.angle / 5) : 0;
      case 'GradientStart': return g ? percent(g.start) : 0;
      case 'GradientEnd': return g ? percent(g.end) : 100;
      case 'GradientStrength': return g ? percent(g.strength) : 0;
      case 'PhotoStrength': return b?.strength ?? 100;
      case 'PhotoBlur': return b?.blur ?? 0;
      case 'PhotoZoom': return b?.zoom ?? 100;
      case 'PhotoX': return b?.x ?? 50;
      case 'PhotoY': return b?.y ?? 50;
      case 'PhotoPixel': return b?.pixel ?? 1;
      case 'PhotoDither': return b?.dither ?? 0;
      case 'PhotoGrain': return b?.grain ?? 0;
      case 'PhotoSaturation': return b?.saturation ?? 100;
      case 'PhotoBrightness': return b?.brightness ?? 100;
      case 'PhotoFadeSize': return b?.fade_size ?? 45;
      case 'PhotoVignette': return b?.vignette ?? 0;
      case 'PhotoFadeAngle': {
        const degrees = b ? fadeDegrees(b) : null;
        return degrees != null ? Math.trunc(degrees / 5) : 36;
      }
      case 'PhotoParallax': return b?.parallax_amount ?? 40;
      case 'PhotoDuotone': return b?.duotone ?? 0;
      case 'PhotoHalftone': return b?.halftone ?? 0;
      case 'PhotoScanlines': return b?.scanlines ?? 0;
      case 'PhotoPosterize': return b?.posterize ?? 0;
      case 'PhotoChroma': return b?.chroma ?? 0;
      case 'PhotoGlitch': return b?.glitch ?? 0;
      case 'PhotoEdges': return b?.edges ?? 0;
      case 'PhotoBloom': return b?.bloom ?? 0;
      case 'PhotoHue': return b?.hue ?? 0;
      case 'PhotoInvert': return b?.invert ?? 0;
      case 'AmbilightIntensity': return s.ambilight_intensity ?? 105;
      case 'WeatherAmount': return s.weather_amount ?? 50;
      case 'WeatherSpeed': return s.weather_speed ?? 80;
    }
  }

  setSliderValue(kind: SliderKind, raw: number) {
    const [min, max] = sliderRange(kind);
    const value = clamp(raw, min, max);
    const fraction = value / 100;
    const s = app.settings;
    switch (kind) {
      case 'Glass': s.glass_opacity = value; break;
      case 'TextScale': s.text_scale = value; break;
      case 'SoundVolume': s.sound_volume = value; break;
      case 'MessageVolume': s.message_volume = value; break;
      case 'AmbilightIntensity': s.ambilight_intensity = value; break;
      case 'WeatherAmount': s.weather_amount = value; break;
      case 'WeatherSpeed': s.weather_speed = value; break;
      case 'PhotoFadeAngle':
        if (s.backdrop) s.backdrop.fade_angle = (value * 5) % 360;
        break;
      case 'GradientAngle':
      case 'GradientStart':
      case 'GradientEnd':
      case 'GradientStrength': {
        const g = s.design?.gradient;
        if (!g) return;
        if (kind === 'GradientAngle') g.angle = value * 5;
        // The first color always gives way before the second is reached.
        else if (kind === 'GradientStart') g.start = Math.max(Math.min(fraction, g.end - 0.01), 0);
        else if (kind === 'GradientEnd') g.end = Math.min(Math.max(fraction, g.start + 0.01), 1);
        else g.strength = fraction;
        break;
      }
      default: {
        const b = s.backdrop;
        if (!b) return;
        const field: Partial<Record<SliderKind, keyof PhotoBackdrop>> = {
          PhotoStrength: 'strength', PhotoBlur: 'blur', PhotoZoom: 'zoom', PhotoX: 'x', PhotoY: 'y', PhotoPixel: 'pixel',
          PhotoDither: 'dither', PhotoGrain: 'grain', PhotoSaturation: 'saturation', PhotoBrightness: 'brightness',
          PhotoFadeSize: 'fade_size', PhotoVignette: 'vignette', PhotoParallax: 'parallax_amount', PhotoDuotone: 'duotone',
          PhotoHalftone: 'halftone', PhotoScanlines: 'scanlines', PhotoPosterize: 'posterize', PhotoChroma: 'chroma',
          PhotoGlitch: 'glitch', PhotoEdges: 'edges', PhotoBloom: 'bloom', PhotoHue: 'hue', PhotoInvert: 'invert',
        };
        const key = field[kind];
        if (key) (b[key] as number) = value;
      }
    }
    // The metrics follow the text size, corners and density as they change.
    app.applySettings();
  }

  /** A press on slider `kind`'s track (`slider` on_mouse_down). */
  startSliderDrag(kind: SliderKind, x: number) {
    this.slider_drag = kind;
    this.slider_focus = kind;
    this.setSliderFromCursor(kind, x);
  }

  setSliderFromCursor(kind: SliderKind, x: number) {
    const el = this.sliderEls[kind];
    if (!el) return;
    const r = el.getBoundingClientRect();
    const width = Math.max(r.width, 1);
    const fraction = clamp((x - r.left) / width, 0, 1);
    const [min, max] = sliderRange(kind);
    let value = min + fraction * (max - min);
    if (kind === 'TextScale') value = Math.round(value / 5) * 5;
    this.setSliderValue(kind, Math.round(value));
  }

  finishSliderDrag() {
    const kind = this.slider_drag;
    this.slider_drag = null;
    if (kind === 'SoundVolume' && app.settings.sounds) previewSound('FixedAStream.mp3', app.settings.sound_volume);
    if (kind === 'MessageVolume' && app.settings.sounds) previewSound(MESSAGE_SOUND, this.messageVolume());
    app.saveSettings();
  }

  // ---------------------------------------------------------------- the theme editor

  /** `load_theme_editor`. */
  loadThemeEditor() {
    const design = this.currentDesign();
    this.editor.mode = app.settings.theme;
    const colors = app.settings.theme === 'Light' ? design.light : design.dark;
    this.editor.name = design.name;
    this.editor.colors = colorValues(colors).map(hex);
    this.editor.design = design;
  }

  /** `Settings::current_design`. */
  currentDesign(): ThemeDesign {
    const d = app.settings.design;
    if (d) return cloneDesign($state.snapshot(d) as ThemeDesign);
    const base = { ...$state.snapshot(app.settings), design: null, accent_override: null };
    const colors = (theme: ThemeMode) => {
      const p = settingsPalette({ ...base, theme });
      return colorsFrom([p.base, p.panel, p.elevated, p.accent, p.text, p.muted, p.border]);
    };
    return { name: 'Meu tema', dark: colors('Dark'), light: colors('Light'), gradient: null };
  }

  /** `draft_theme`: the editor's colors and name as a theme; throws the message to show. */
  draftTheme(): ThemeDesign {
    const design = cloneDesign($state.snapshot(this.editor.design) as ThemeDesign);
    design.name = this.editor.name.trim();
    const values = this.editor.colors.map((text) => parseColor(text));
    if (this.editor.mode === 'Light') design.light = colorsFrom(values);
    else design.dark = colorsFrom(values);
    validateDesign(design);
    return design;
  }

  /** The draft's palette while the theme is edited (`chosen_palette`), else null. */
  private draftPalette() {
    if (!(app.dialogs.settingsOpen && this.editor.editing)) return null;
    try {
      return withGlassOpacity(paletteCustom(designColors(this.draftTheme(), this.editor.mode)), app.settings.glass_opacity);
    } catch {
      return null;
    }
  }

  /** `draft_theme` or, when it does not parse, the design as loaded. */
  draftOrLoaded(): ThemeDesign {
    try {
      return this.draftTheme();
    } catch {
      return cloneDesign($state.snapshot(this.editor.design) as ThemeDesign);
    }
  }

  /** Gives the theme in use a gradient made from its colors, or takes it away. */
  toggleGradient() {
    if (!app.settings.design) app.settings.design = this.currentDesign();
    const design = app.settings.design;
    if (!design) return;
    design.gradient = design.gradient ? null : defaultGradient(design.dark, design.light);
    this.editor.design.gradient = design.gradient ? { ...$state.snapshot(design.gradient) } as ThemeGradient : null;
  }

  /** `use_design`. */
  useDesign(design: ThemeDesign) {
    this.editor.editing = false;
    app.settings.design = design;
    app.saveSettings();
    this.loadThemeEditor();
  }

  /** `save_custom_theme`. */
  saveCustomTheme() {
    try {
      const design = this.draftTheme();
      const themes = app.settings.custom_themes;
      const at = themes.findIndex((t) => t.name === design.name);
      if (at >= 0) {
        themes[at] = cloneDesign(design);
      } else {
        if (themes.length >= 24) throw new Error('Limite de 24 temas. Exclua um antes de criar outro.');
        themes.push(cloneDesign(design));
      }
      app.settings.theme = this.editor.mode;
      this.useDesign(design);
      this.page_anim = 0;
      this.toast('success', 'Tema salvo neste computador.');
    } catch (e) {
      this.toast('error', message(e));
    }
  }

  /** "Criar tema". */
  createTheme() {
    this.loadThemeEditor();
    this.editor.name = 'Meu tema';
    this.editor.editing = true;
    this.page_anim = 0;
  }

  /** "Editar atual". */
  editTheme() {
    this.loadThemeEditor();
    this.editor.editing = true;
    this.page_anim = 0;
  }

  /** "Importar": reads a theme's JSON from the clipboard. */
  async importTheme(x: number, y: number) {
    let design: ThemeDesign;
    try {
      const text = await navigator.clipboard.readText().catch(() => '');
      if (!text) throw new Error('Copie o JSON de um tema primeiro.');
      if (new TextEncoder().encode(text).length > 32768) throw new Error('O tema é grande demais.');
      design = parseDesign(text);
      validateDesign(design);
    } catch (e) {
      this.toast('error', message(e));
      return;
    }
    hooks.reveal(x, y, () => {
      this.useDesign(design);
      this.saveCustomTheme();
    });
  }

  /** "Copiar JSON". */
  async exportTheme() {
    try {
      const design = this.draftTheme();
      await navigator.clipboard.writeText(designJson(design));
      this.toast('success', 'JSON do tema copiado.');
    } catch (e) {
      this.toast('error', message(e));
    }
  }

  /** "Excluir tema" on custom theme `index`. */
  deleteCustomTheme(index: number) {
    if (index < app.settings.custom_themes.length) {
      const [removed] = app.settings.custom_themes.splice(index, 1);
      app.saveSettings();
      this.toast('info', `Tema "${removed.name}" excluído.`);
    }
  }

  /** A theme card was picked at (x, y). */
  pickTheme(design: ThemeDesign, x: number, y: number) {
    hooks.reveal(x, y, () => {
      // A theme brings its own accent; a color picked before would clash with it.
      app.settings.accent_override = null;
      this.useDesign(cloneDesign(design));
    });
  }

  /** The "Modo" cards: Automático. */
  async pickAutoMode(x: number, y: number) {
    if (this.editor.editing) return;
    app.settings.auto_theme = true;
    app.saveSettings();
    // With the automatic theme on, light or dark as Windows is now.
    const theme = await getCurrentWindow().theme().catch(() => null);
    const mode: ThemeMode = theme === 'light' ? 'Light' : app.settings.theme === 'Oled' ? 'Oled' : 'Dark';
    hooks.reveal(x, y, () => {
      if (mode !== app.settings.theme) {
        app.settings.theme = mode;
        app.saveSettings();
      }
      this.loadThemeEditor();
    });
  }

  /** The "Modo" cards: Claro, Escuro, OLED. */
  pickMode(mode: ThemeMode, x: number, y: number) {
    hooks.reveal(x, y, () => {
      if (this.editor.editing) {
        try {
          const design = this.draftTheme();
          this.editor.colors = colorValues(mode === 'Light' ? design.light : design.dark).map(hex);
          this.editor.design = design;
          this.editor.mode = mode;
        } catch (e) {
          this.toast('error', message(e));
        }
      } else {
        app.settings.theme = mode;
        app.settings.auto_theme = false;
        app.saveSettings();
        this.loadThemeEditor();
      }
    });
  }

  /** The accent swatches. */
  pickAccent(color: number | null, x: number, y: number) {
    hooks.reveal(x, y, () => {
      app.settings.accent_override = color;
      app.saveSettings();
    });
  }

  /** Right click on a saved accent removes it. */
  removeSavedAccent(color: number) {
    app.settings.saved_accents = app.settings.saved_accents.filter((c) => c !== color);
    app.saveSettings();
  }

  // ---------------------------------------------------------------- the account's appearance

  private async themeJob(job: () => Promise<{ saved: true } | { loaded: { mode: ThemeMode; design: ThemeDesign; custom_themes: ThemeDesign[] } }>) {
    this.editor.pending = true;
    this.toast('info', 'Sincronizando aparência…');
    try {
      const result = await job();
      if ('saved' in result) {
        this.toast('success', 'Aparência salva na sua conta.');
      } else {
        const a = result.loaded;
        app.settings.theme = a.mode;
        app.settings.custom_themes = a.custom_themes;
        this.useDesign(a.design);
        this.toast('success', 'Aparência da conta carregada neste computador.');
      }
    } catch (e) {
      this.toast('error', message(e));
    } finally {
      this.editor.pending = false;
      animating();
    }
  }

  /** "Salvar na conta". */
  saveToAccount() {
    let design: ThemeDesign;
    try {
      design = this.draftTheme();
    } catch (e) {
      this.toast('error', message(e));
      return;
    }
    const appearance = appearanceJson(
      app.settings.theme,
      design,
      $state.snapshot(app.settings.custom_themes) as ThemeDesign[],
    );
    this.useDesign(design);
    void this.themeJob(async () => {
      await invoke('api_save_appearance', { appearance });
      return { saved: true };
    });
  }

  /** "Carregar da conta". */
  loadFromAccount() {
    void this.themeJob(async () => {
      const raw = await invoke<{ mode: ThemeMode; design: unknown; custom_themes: unknown[] } | null>('api_appearance');
      if (!raw) throw new Error('Nenhuma aparência salva na conta.');
      const design = parseDesign(JSON.stringify(raw.design));
      const custom_themes = raw.custom_themes.map((t) => parseDesign(JSON.stringify(t)));
      const loaded = { mode: raw.mode, design, custom_themes };
      validateAppearance(loaded);
      return { loaded };
    });
  }

  // ---------------------------------------------------------------- the photo backdrop

  /** The image's own color along the edge the photo fades toward (the nearest one). */
  photoEdgeColor(): number | null {
    const b = app.settings.backdrop;
    if (!b) return null;
    // Edges are kept bottom, top, left, right.
    const edge = [1, 3, 0, 2][Math.floor((((fadeDegrees(b) ?? 180) + 45) % 360) / 90)];
    const photo = this.photo;
    return photo && photo.file === b.file ? (photo.edges[edge] ?? null) : null;
  }

  /** Loads the photo styled with its look, unless it is shown or on its way (`sync_photo`). */
  syncPhoto() {
    const b = app.settings.backdrop;
    if (!b) {
      this.photo = null;
      return;
    }
    const p = app.palette;
    const look = {
      blur: b.blur, pixel: b.pixel, dither: b.dither, grain: b.grain, saturation: b.saturation, brightness: b.brightness,
      duotone: b.duotone,
      duo: b.duotone > 0 ? [mixColors(p.base, 0x000000, 0.35), mixColors(p.accent, 0xffffff, 0.15)] : [0, 0],
      halftone: b.halftone, scanlines: b.scanlines, posterize: b.posterize, chroma: b.chroma, glitch: b.glitch,
      edges: b.edges, bloom: b.bloom, hue: b.hue, invert: b.invert,
    };
    const key = JSON.stringify([b.file, look]);
    if (this.photo?.key === key || this.photoLoading === key) return;
    // Every frame of a GIF waits for the slider to be let go.
    if (this.photo?.animated && this.photo.file === b.file && this.slider_drag && restylesPhoto(this.slider_drag)) return;
    this.photoLoading = key;
    const file = b.file;
    void invoke<{ path: string; width: number; height: number; edges: number[]; animated: boolean }>('backdrop_photo', { file, look }).then(
      (pic) => {
        if (this.photoLoading !== key) return;
        this.photoLoading = null;
        this.photo = { file, key, ...pic };
      },
      (error) => {
        if (this.photoLoading === key) this.photoLoading = null;
        if (app.settings.backdrop?.file === file) {
          app.settings.backdrop = null;
          app.saveSettings();
        }
        this.toast('error', message(error));
      },
    );
  }

  /** `choose_photo` + `photo_chosen`: the backend shows the file dialog and keeps a copy. */
  async choosePhoto() {
    let file: string | null;
    try {
      file = app.layout.mobile ? await importPhoto() : await invoke<string | null>('backdrop_choose');
    } catch (e) {
      this.toast('error', message(e));
      return;
    }
    if (!file) return;
    await this.forgetPhotoFile();
    // A new picture keeps the look chosen for the last one, and starts framed in the middle.
    const old = app.settings.backdrop;
    app.settings.backdrop = old ? { ...$state.snapshot(old), file, x: 50, y: 50, zoom: 100 } as PhotoBackdrop : newPhoto(file);
    app.saveSettings();
  }

  /** Opens Klipy GIF picker to pick an animated GIF/WebP for the app backdrop. */
  openBackdropGifPicker() {
    extras.openProfileGifPicker({
      target: 'backdrop',
      pick: (url) => void this.chooseBackdropGif(url),
    });
  }

  /** Downloads a Klipy GIF/WebP and applies it as the app backdrop. */
  async chooseBackdropGif(url: string) {
    if (this.backdrop_gif_loading) return;
    this.backdrop_gif_loading = true;
    try {
      const file = await invoke<string>('backdrop_fetch_gif', { link: url });
      await this.forgetPhotoFile();
      const old = app.settings.backdrop;
      app.settings.backdrop = old ? ({ ...$state.snapshot(old), file, x: 50, y: 50, zoom: 100 } as PhotoBackdrop) : newPhoto(file);
      app.saveSettings();
    } catch (e) {
      this.toast('error', message(e));
    } finally {
      this.backdrop_gif_loading = false;
    }
  }

  async removePhoto() {
    await this.forgetPhotoFile();
    app.settings.backdrop = null;
    this.bg_framing_open = false;
    this.bg_open_effects = [];
    app.saveSettings();
  }

  /** Deletes the copy of the current photo. */
  private async forgetPhotoFile() {
    const b = app.settings.backdrop;
    if (b) await invoke('backdrop_forget', { file: b.file }).catch(() => {});
  }

  effectIsOpen(spec: EffectSpec): boolean {
    return this.sliderValue(spec.kind) !== spec.default || this.bg_open_effects.includes(spec.kind) || this.slider_drag === spec.kind;
  }

  toggleEffectPill(spec: EffectSpec) {
    if (this.effectIsOpen(spec)) {
      this.setSliderValue(spec.kind, spec.default);
      this.bg_open_effects = this.bg_open_effects.filter((k) => k !== spec.kind);
    } else {
      if (spec.initial !== spec.default) this.setSliderValue(spec.kind, spec.initial);
      if (!this.bg_open_effects.includes(spec.kind)) this.bg_open_effects = [...this.bg_open_effects, spec.kind];
    }
    app.saveSettings();
  }

  clearPhotoEffectsOnly() {
    for (const spec of EFFECT_SPECS) this.setSliderValue(spec.kind, spec.default);
    if (app.settings.backdrop) {
      app.settings.backdrop.style = null;
      app.settings.backdrop.saved_style = null;
    }
    this.bg_open_effects = [];
    app.saveSettings();
  }

  applyPhotoPreset(index: number) {
    const presetItem = PHOTO_PRESETS[index];
    if (!presetItem || !app.settings.backdrop) return;
    this.setSliderValue('PhotoBrightness', presetValueFor(presetItem, 'PhotoBrightness', 100));
    this.setSliderValue('PhotoSaturation', presetValueFor(presetItem, 'PhotoSaturation', 100));
    for (const spec of EFFECT_SPECS) this.setSliderValue(spec.kind, presetValueFor(presetItem, spec.kind, spec.default));
    app.settings.backdrop.style = index;
    app.settings.backdrop.saved_style = null;
    this.bg_open_effects = [];
    app.saveSettings();
  }

  activePhotoPreset(): number | null {
    const st = this.photoStyle();
    if (st.kind === 'saved') return null;
    const idx = PHOTO_PRESETS.findIndex(
      (presetItem) =>
        this.sliderValue('PhotoBrightness') === presetValueFor(presetItem, 'PhotoBrightness', 100) &&
        this.sliderValue('PhotoSaturation') === presetValueFor(presetItem, 'PhotoSaturation', 100) &&
        EFFECT_SPECS.every((spec) => this.sliderValue(spec.kind) === presetValueFor(presetItem, spec.kind, spec.default)),
    );
    return idx >= 0 ? idx : null;
  }

  centerPhotoFraming() {
    const b = app.settings.backdrop;
    if (!b) return;
    b.x = 50;
    b.y = 50;
    b.zoom = 100;
    app.saveSettings();
  }

  /** The photo as it is ("Original"). */
  applyOriginalStyle() {
    const b = app.settings.backdrop;
    if (!b) return;
    app.settings.backdrop = clearEffects($state.snapshot(b) as PhotoBackdrop);
    this.bg_open_effects = [];
    app.saveSettings();
  }

  /** Gives the photo the look saved as `photo_styles[index]`, keeping its framing. */
  applySavedStyle(index: number) {
    const saved = app.settings.photo_styles[index];
    const b = app.settings.backdrop;
    if (!saved || !b) return;
    app.settings.backdrop = {
      ...withLook($state.snapshot(b) as PhotoBackdrop, $state.snapshot(saved.look) as PhotoBackdrop),
      saved_style: saved.name,
    };
    app.saveSettings();
  }

  /** Saves the photo's current look under the name typed (replacing a style of the same name). */
  savePhotoStyle() {
    const b = app.settings.backdrop;
    if (!b) return;
    const typed = this.style_name.trim();
    const name = typed || `Meu estilo ${app.settings.photo_styles.length + 1}`;
    const snapshot = $state.snapshot(b) as PhotoBackdrop;
    const look = withLook(snapshot, snapshot);
    b.saved_style = name;
    const styles = app.settings.photo_styles;
    const found = styles.find((style) => style.name === name);
    if (found) found.look = look;
    else styles.push({ name, look });
    app.saveSettings();
    this.style_naming = false;
    this.style_name = '';
    this.toast('success', `Estilo “${name}” salvo neste computador.`);
  }

  /** Deletes the saved style `photo_styles[index]`. */
  deletePhotoStyle(index: number) {
    if (index >= app.settings.photo_styles.length) return;
    const [gone] = app.settings.photo_styles.splice(index, 1);
    const b = app.settings.backdrop;
    if (b && b.saved_style === gone.name) b.saved_style = null;
    app.saveSettings();
    this.toast('info', `Estilo “${gone.name}” apagado.`);
  }

  /** "Salvar como estilo". */
  startNamingStyle() {
    this.style_naming = true;
    this.style_name = app.settings.backdrop?.saved_style ?? '';
  }

  /** The style the photo has (`photo_style`). */
  photoStyle(): PhotoStyle {
    const b = app.settings.backdrop;
    if (!b) return { kind: 'custom' };
    const styles = app.settings.photo_styles;
    const index = b.saved_style ? styles.findIndex((style) => style.name === b.saved_style) : -1;
    const plain = $state.snapshot(b) as PhotoBackdrop;
    if (index >= 0) return { kind: 'saved', index, tweaked: !sameLook(plain, $state.snapshot(styles[index].look) as PhotoBackdrop) };
    return isPlain(plain) ? { kind: 'original' } : { kind: 'custom' };
  }

  /** "Dissolver numa cor". */
  toggleFade() {
    const b = app.settings.backdrop;
    if (!b) return;
    if (b.fade === 'none') {
      b.fade = 'bottom';
      b.fade_angle ??= 180;
    } else {
      b.fade = 'none';
    }
  }

  // ---------------------------------------------------------------- the interface page

  /** "Restaurar padrões" on the Interface page. */
  resetInterface() {
    const defaults = defaultSettings();
    const s = app.settings;
    s.text_scale = defaults.text_scale;
    s.corners = defaults.corners;
    s.density = defaults.density;
    s.motion = defaults.motion;
    s.calm_motion = defaults.calm_motion;
    s.app_font = defaults.app_font;
    s.chat_style = defaults.chat_style;
    s.ambient = defaults.ambient;
    s.ambient_level = defaults.ambient_level;
    s.status_bar = defaults.status_bar;
    s.still_art = defaults.still_art;
    s.sidebar_width = defaults.sidebar_width;
    app.layout.sidebarWidth = defaults.sidebar_width;
    app.layout.membersWidth = defaults.members_width;
    if (app.layout.membersOpen) s.members_width = defaults.members_width;
    app.saveSettings();
    this.toast('success', 'Interface restaurada.');
  }

  /** A settings toggle row: change, then save. */
  toggleSetting(change: () => void) {
    change();
    app.saveSettings();
  }

  // ---------------------------------------------------------------- shortcuts

  /** "Voltar ao padrão" on a shortcut. */
  resetShortcut(id: string) {
    const fallback = shortcuts.ACTIONS.find(([key]) => key === id)?.[2] ?? '';
    const other = shortcuts.assign(app.settings, id, fallback);
    if (other) this.toast('info', `Essas teclas eram de “${other}”, que ficou sem atalho.`);
    app.saveSettings();
  }

  /** "Restaurar atalhos padrão". */
  resetShortcuts() {
    app.settings.shortcuts = {};
    this.recording_shortcut = null;
    app.saveSettings();
    this.toast('success', 'Atalhos restaurados.');
  }

  // ---------------------------------------------------------------- dropdowns

  /** A press on dropdown `id`'s button (`dropdown_sized` on_click). */
  toggleDropdown(id: string, items: string[], selected: number, pick: (index: number) => void, trigger: HTMLElement) {
    // The press that closed the list (outside it, on this button) is not a request to open it again.
    const justClosed = this.dropdown_closed?.id === id && performance.now() - this.dropdown_closed.at < 300;
    if (this.dropdown_open?.id === id || justClosed) {
      this.dropdown_open = null;
    } else {
      this.dropdown_open = { id, at: performance.now() };
      this.dropdown_menu = { id, items, selected, pick, trigger };
      animating();
    }
  }

  /** An option of the open list was picked. */
  pickDropdown(index: number) {
    const menu = this.dropdown_menu;
    this.dropdown_open = null;
    this.dropdown_menu = null;
    menu?.pick(index);
  }

  /** A press outside the open list closes it. */
  closeDropdownOutside() {
    const open = this.dropdown_open;
    if (open) {
      this.dropdown_open = null;
      this.dropdown_closed = { id: open.id, at: performance.now() };
    }
  }

  // ---------------------------------------------------------------- the color picker

  /** `picker_target_value`. */
  pickerTargetValue(target: PickerTarget): number | null {
    switch (target.kind) {
      case 'accent': return app.settings.accent_override ?? app.palette.accent;
      case 'custom': return target.start;
      case 'themeColor':
        try {
          return parseColor(this.editor.colors[target.index]);
        } catch {
          return null;
        }
      case 'gradientColor': return this.gradientColors()?.[target.index] ?? null;
      case 'fadeColor': return app.settings.backdrop?.fade_color ?? this.photoEdgeColor();
    }
  }

  /** `open_picker`. */
  openPicker(target: PickerTarget) {
    let original: number | null;
    if (target.kind === 'accent') original = app.settings.accent_override;
    // null: the image's own color, given back when the picker is cancelled.
    else if (target.kind === 'fadeColor') original = app.settings.backdrop?.fade_color ?? null;
    else original = this.pickerTargetValue(target);
    const start = this.pickerTargetValue(target) ?? 0xa78bfa;
    const [h, s, v] = rgbToHsv(start);
    this.picker = { target, h, s, v, original, start, anim: 0, drag: null };
    animating();
  }

  private applyPickerLive() {
    const picker = this.picker;
    if (!picker) return;
    const color = hsvToRgb(picker.h, picker.s, picker.v);
    const target = picker.target;
    switch (target.kind) {
      case 'accent': app.settings.accent_override = color; break;
      case 'custom': target.live(color); break;
      case 'themeColor': this.editor.colors[target.index] = hex(color); break;
      case 'gradientColor': {
        const colors = this.gradientColors();
        if (colors) colors[target.index] = color;
        break;
      }
      case 'fadeColor':
        if (app.settings.backdrop) app.settings.backdrop.fade_color = color;
        break;
    }
  }

  /** `close_picker`. */
  closePicker(apply: boolean) {
    const picker = this.picker;
    if (!picker) return;
    this.picker = null;
    this.pickerEl = null;
    const color = hsvToRgb(picker.h, picker.s, picker.v);
    const target = picker.target;
    if (apply) {
      if (target.kind === 'gradientColor' || target.kind === 'fadeColor') app.saveSettings();
      if (target.kind === 'accent') {
        app.settings.accent_override = color;
        app.settings.saved_accents = [color, ...app.settings.saved_accents.filter((c) => c !== color)].slice(0, SAVED_MAX);
        app.saveSettings();
      }
      return;
    }
    switch (target.kind) {
      case 'accent': app.settings.accent_override = picker.original; break;
      case 'custom': target.cancel(); break;
      case 'themeColor':
        if (picker.original != null) this.editor.colors[target.index] = hex(picker.original);
        break;
      case 'gradientColor': {
        const colors = this.gradientColors();
        if (picker.original != null && colors) colors[target.index] = picker.original;
        break;
      }
      case 'fadeColor':
        if (app.settings.backdrop) app.settings.backdrop.fade_color = picker.original;
        break;
    }
  }

  /** Updates the color from a window-space cursor position (`picker_pick`). */
  pickerPick(x: number, y: number, start: boolean) {
    const picker = this.picker;
    const el = this.pickerEl;
    if (!picker || !el) return;
    const r = el.getBoundingClientRect();
    const lx = x - r.left;
    const ly = y - r.top;
    if (start) {
      const d = Math.sqrt((lx - center()) ** 2 + (ly - center()) ** 2);
      const [a, b, c] = barycentric(lx, ly);
      if (d >= ringInner() - 4 && d <= ringOuter() + 6) picker.drag = 'ring';
      else if (Math.min(a, b, c) > -0.08) picker.drag = 'triangle';
      else picker.drag = null;
    }
    if (picker.drag === 'ring') {
      const deg = (Math.atan2(center() - ly, lx - center()) * 180) / Math.PI;
      picker.h = ((deg % 360) + 360) % 360;
    } else if (picker.drag === 'triangle') {
      let [a, b, c] = barycentric(lx, ly);
      a = Math.max(a, 0);
      b = Math.max(b, 0);
      c = Math.max(c, 0);
      const sum = Math.max(a + b + c, 1e-5);
      const wh = a / sum;
      const ww = b / sum;
      picker.v = clamp(wh + ww, 0, 1);
      picker.s = picker.v > 1e-4 ? clamp(wh / picker.v, 0, 1) : picker.s;
    } else return;
    this.applyPickerLive();
  }

  /** A quick swatch (`picker_set`). */
  pickerSet(color: number) {
    const picker = this.picker;
    if (picker) {
      const [h, s, v] = rgbToHsv(color);
      if (s > 0) picker.h = h;
      picker.s = s;
      picker.v = v;
    }
    this.applyPickerLive();
  }

  // ---------------------------------------------------------------- drags and keys

  private onPointerMove(e: PointerEvent) {
    if (this.slider_drag) this.setSliderFromCursor(this.slider_drag, e.clientX);
    if (this.picker?.drag) this.pickerPick(e.clientX, e.clientY, false);
  }

  /** `end_drags`: what a mouse button let go ends. */
  private endDrags() {
    if (this.slider_drag) this.finishSliderDrag();
    this.peek = false;
    if (this.picker) this.picker.drag = null;
  }

  /** The press that closes an open dropdown list: any outside it (`on_mouse_down_out`). */
  private onPointerDownOutside(e: PointerEvent) {
    if (!this.dropdown_open) return;
    const target = e.target as Element | null;
    if (target?.closest?.('[data-dropdown-menu]')) return;
    this.closeDropdownOutside();
  }

  /**
   * The keys that belong to the dialog (`SealScreenApp::key`): the shortcut being recorded, the
   * picker, the dropdown, a focused slider, naming a photo style, Esc and Enter.
   */
  private onKeyDown(e: KeyboardEvent) {
    if (app.boot.booting) return;
    const key = shortcuts.keyOf(e);
    const consume = () => {
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    // The next keys pressed become the shortcut being changed.
    const id = this.recording_shortcut;
    if (id) {
      if (e.repeat) return consume();
      if (key === 'escape') this.recording_shortcut = null;
      else {
        const keys = shortcuts.binding(key, e.ctrlKey, e.shiftKey, e.altKey);
        if (keys) {
          const other = shortcuts.assign(app.settings, id, keys);
          if (other) this.toast('info', `Essas teclas eram de “${other}”, que ficou sem atalho.`);
          this.recording_shortcut = null;
          app.saveSettings();
        }
      }
      return consume();
    }
    if (this.picker) {
      if (key === 'escape') this.closePicker(false);
      else if (key === 'enter') this.closePicker(true);
      return consume();
    }
    if (app.chat.picker && key === 'escape') {
      extras.closeChatPicker();
      return consume();
    }
    if (this.dropdown_open && key === 'escape') {
      this.dropdown_open = null;
      return consume();
    }
    if (!app.dialogs.settingsOpen) return;
    const kind = this.slider_focus;
    if (kind) {
      const [min, max, step] = sliderRange(kind);
      const current = this.sliderValue(kind);
      let value: number | null = null;
      if (key === 'left' || key === 'down') value = Math.max(current - step, min);
      else if (key === 'right' || key === 'up') value = Math.min(current + step, max);
      else if (key === 'home') value = min;
      else if (key === 'end') value = max;
      if (value != null) {
        this.setSliderValue(kind, value);
        app.saveSettings();
        return consume();
      }
    }
    if (this.style_naming && key === 'escape') {
      this.style_naming = false;
      return consume();
    }
    if (key === 'enter' && !e.repeat) {
      if (this.style_naming) {
        this.savePhotoStyle();
        return consume();
      }
      if (this.editor.editing && !(e.target instanceof HTMLButtonElement)) {
        this.saveCustomTheme();
        return consume();
      }
    }
    if (
      key === 'escape' && !app.dialogs.profileOpen && !app.dialogs.shareOpen && !app.dialogs.groupSettingsOpen && !app.dialogs.createGroupOpen &&
      app.dialogs.friendMenu == null
    ) {
      this.close();
      return consume();
    }
  }

  // ---------------------------------------------------------------- small things

  toast(kind: ToastKind, text: string) {
    toast(kind, text);
  }
}

function message(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

function mixColors(a: number, b: number, t: number): number {
  let out = 0;
  for (const shift of [16, 8, 0]) {
    const x = (a >>> shift) & 255;
    const y = (b >>> shift) & 255;
    out |= Math.round(x + (y - x) * t) << shift;
  }
  return out >>> 0;
}

/** `sfx::preview`: plays a sound at `volume` percent (at least 5). */
export function previewSound(file: string, volume: number) {
  const audio = new Audio(`/sfx/${file}`);
  audio.volume = clamp(Math.max(volume, 5) / 100, 0, 1);
  void audio.play().catch(() => {});
}

export const settingsUi = new SettingsUi();
export { sameDesign };
export type { ThemeColors };
