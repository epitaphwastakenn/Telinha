// GPU-accelerated live video filter & Anti-HDR tone-mapping engine for stream viewers.
// Uses CSS filter functions + a lightweight 17-point SVG <feComponentTransfer> curve so all
// pixel work runs natively on the Chromium/WebView2 GPU compositor with 0% CPU overhead.

import type { StreamFilterSaved } from './theme';

export type FilterPresetId =
  | 'none'
  | 'anti-hdr'
  | 'anti-hdr-strong'
  | 'shadow-boost'
  | 'cinema'
  | 'warm-night'
  | 'custom';

export interface StreamFilterConfig {
  preset: FilterPresetId;
  /** 0..100: compresses blown-out HDR highlights, restores gamma & pulls down grey black floor */
  antiHdr: number;
  /** 0..100: lifts dark cave/horror shadow details without clipping bright HUDs */
  shadows: number;
  /** 50..140 (100 = neutral) */
  brightness: number;
  /** 70..160 (100 = neutral) */
  contrast: number;
  /** 0..180 (100 = neutral) */
  saturation: number;
  /** 0..100: warm night shift */
  warmth: number;
}

export const DEFAULT_STREAM_FILTER: StreamFilterConfig = {
  preset: 'none',
  antiHdr: 0,
  shadows: 0,
  brightness: 100,
  contrast: 100,
  saturation: 100,
  warmth: 0,
};

export interface FilterPresetMeta {
  id: Exclude<FilterPresetId, 'custom'>;
  label: string;
  short: string;
  description: string;
  config: StreamFilterConfig;
}

export const FILTER_PRESETS: FilterPresetMeta[] = [
  {
    id: 'none',
    label: 'Original',
    short: 'Original',
    description: 'Imagem original da transmissão sem ajustes.',
    config: { ...DEFAULT_STREAM_FILTER },
  },
  {
    id: 'anti-hdr',
    label: 'Anti-HDR',
    short: 'Anti-HDR',
    description: 'Corrige telas estouradas e lavadas de quem joga com HDR do Windows ligado.',
    config: {
      preset: 'anti-hdr',
      antiHdr: 58,
      shadows: 0,
      brightness: 94,
      contrast: 108,
      saturation: 92,
      warmth: 0,
    },
  },
  {
    id: 'anti-hdr-strong',
    label: 'Anti-HDR Forte',
    short: 'HDR Forte',
    description: 'Para monitores HDR 1000+ nits ou Auto-HDR muito claros e estourados.',
    config: {
      preset: 'anti-hdr-strong',
      antiHdr: 88,
      shadows: 0,
      brightness: 88,
      contrast: 114,
      saturation: 86,
      warmth: 0,
    },
  },
  {
    id: 'shadow-boost',
    label: 'Jogo Escuro',
    short: 'Sombras+',
    description: 'Clareia cavernas e cantos escuros sem estourar o que já está claro.',
    config: {
      preset: 'shadow-boost',
      antiHdr: 0,
      shadows: 62,
      brightness: 104,
      contrast: 104,
      saturation: 106,
      warmth: 0,
    },
  },
  {
    id: 'cinema',
    label: 'Cinema Vivo',
    short: 'Cinema',
    description: 'Pretos profundos e cores mais ricas para filmes, séries e animes.',
    config: {
      preset: 'cinema',
      antiHdr: 14,
      shadows: 0,
      brightness: 98,
      contrast: 112,
      saturation: 122,
      warmth: 0,
    },
  },
  {
    id: 'warm-night',
    label: 'Luz Noturna',
    short: 'Noturno',
    description: 'Suaviza o brilho azulado para assistir de madrugada sem cansar a vista.',
    config: {
      preset: 'warm-night',
      antiHdr: 22,
      shadows: 0,
      brightness: 93,
      contrast: 102,
      saturation: 96,
      warmth: 48,
    },
  },
];

export function normalizeFilter(raw?: Partial<StreamFilterSaved> | null): StreamFilterConfig {
  if (!raw) return { ...DEFAULT_STREAM_FILTER };
  const clamp = (v: unknown, lo: number, hi: number, def: number) =>
    typeof v === 'number' && Number.isFinite(v) ? Math.min(Math.max(Math.round(v), lo), hi) : def;
  const validPresets: FilterPresetId[] = [
    'none',
    'anti-hdr',
    'anti-hdr-strong',
    'shadow-boost',
    'cinema',
    'warm-night',
    'custom',
  ];
  const preset = validPresets.includes(raw.preset as FilterPresetId)
    ? (raw.preset as FilterPresetId)
    : 'custom';
  return {
    preset,
    antiHdr: clamp(raw.antiHdr, 0, 100, 0),
    shadows: clamp(raw.shadows, 0, 100, 0),
    brightness: clamp(raw.brightness, 50, 140, 100),
    contrast: clamp(raw.contrast, 70, 160, 100),
    saturation: clamp(raw.saturation, 0, 180, 100),
    warmth: clamp(raw.warmth, 0, 100, 0),
  };
}

export function isFilterActive(cfg: StreamFilterConfig): boolean {
  return (
    cfg.antiHdr > 0 ||
    cfg.shadows > 0 ||
    cfg.brightness !== 100 ||
    cfg.contrast !== 100 ||
    cfg.saturation !== 100 ||
    cfg.warmth > 0
  );
}

export function needsCurveFilter(cfg: StreamFilterConfig): boolean {
  return cfg.antiHdr > 0 || cfg.shadows > 0 || cfg.warmth > 0;
}

/** Builds a 17-stop [0..1] tone-mapping transfer table for `<feFuncR/G/B type="table">`. */
export function buildToneMapTable(antiHdr: number, shadows: number): string {
  const a = Math.min(Math.max(antiHdr, 0), 100) / 100;
  const sh = Math.min(Math.max(shadows, 0), 100) / 100;
  const stops: string[] = [];
  const N = 16;

  // Black-floor toe cut (Windows HDR-to-SDR often lifts blacks to ~3-5% milky grey)
  const blackCut = a * 0.048;
  // Power gamma > 1 pulls down blinding HDR midtones & highlights smoothly without lifting shadows
  const gamma = 1 + a * 1.05;
  // Soft peak-white ceiling tames searing 1000-nit HDR whites
  const peakWhite = 1 - a * 0.11;

  for (let i = 0; i <= N; i++) {
    let x = i / N;
    if (a > 0.001) {
      x = Math.max(0, (x - blackCut) / (1 - blackCut));
      x = Math.pow(x, gamma);
      // Gentle upper-end rolloff so bright HUDs/skies retain detail instead of hard clipping
      const rolloff = 1 - a * 0.06 * x * x;
      x = x * rolloff * (peakWhite / (1 - a * 0.06));
    }
    if (sh > 0.001) {
      // Lift dark shadows smoothly while keeping highlights anchored
      const lifted = Math.pow(x, 1 - sh * 0.46);
      const weight = Math.pow(1 - x, 0.85);
      x = x + (lifted - x) * weight;
    }
    stops.push(Math.min(Math.max(x, 0), 1).toFixed(4));
  }
  return stops.join(' ');
}

/** Warmth color matrix (subtle amber night shift without muddy sepia). */
export function buildWarmthMatrix(warmth: number): string | null {
  const w = Math.min(Math.max(warmth, 0), 100) / 100;
  if (w <= 0.005) return null;
  const r = (1 + w * 0.06).toFixed(3);
  const g = (1 - w * 0.025).toFixed(3);
  const b = (1 - w * 0.18).toFixed(3);
  return `${r} 0 0 0 0  0 ${g} 0 0 0  0 0 ${b} 0 0  0 0 0 1 0`;
}

export function svgFilterId(scope: string, streamId: string): string {
  const safe = streamId.replace(/[^a-zA-Z0-9_-]/g, '_');
  return `telinha-vf-${scope}-${safe}`;
}

/** Computes the complete CSS `filter` string for a stream's `<canvas>` / `<video>`. */
export function buildCssFilter(cfg: StreamFilterConfig, svgId?: string): string {
  if (!isFilterActive(cfg)) return '';
  const parts: string[] = [];
  if (svgId && needsCurveFilter(cfg)) {
    parts.push(`url(#${svgId})`);
  } else if (!svgId && cfg.antiHdr > 0) {
    // Fallback when no SVG def is mounted (e.g. OffscreenCanvas print): approximate via CSS filters
    const a = cfg.antiHdr / 100;
    parts.push(`brightness(${(1 - a * 0.22).toFixed(3)}) contrast(${(1 + a * 0.14).toFixed(3)})`);
  }
  if (cfg.brightness !== 100) parts.push(`brightness(${(cfg.brightness / 100).toFixed(3)})`);
  if (cfg.contrast !== 100) parts.push(`contrast(${(cfg.contrast / 100).toFixed(3)})`);
  if (cfg.saturation !== 100) parts.push(`saturate(${(cfg.saturation / 100).toFixed(3)})`);
  return parts.join(' ');
}

export function filterBadgeLabel(cfg: StreamFilterConfig): string | null {
  if (!isFilterActive(cfg)) return null;
  const preset = FILTER_PRESETS.find((p) => p.id === cfg.preset);
  if (preset && preset.id !== 'none') return preset.short;
  if (cfg.antiHdr > 0) return `Anti-HDR ${cfg.antiHdr}%`;
  return 'Filtro';
}
