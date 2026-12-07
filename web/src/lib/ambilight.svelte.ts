// Ultra-lightweight dynamic Ambilight sampler: reads a tiny 6×4 pixel grid (24 pixels!)
// from the active watched video stream at ~4.5 Hz (220ms) ONLY while visible, then lets
// GPU CSS transitions interpolate the 4 edge zones smoothly at full monitor refresh rate.

import { isWindowPaused } from './anim.svelte';
import { app } from './state.svelte';
import { stage } from './stage.svelte';
import { hsvToRgb, mix, rgbToHsv } from './theme';

const SAMPLE_W = 6;
const SAMPLE_H = 4;
const SAMPLE_MS = 220;

export interface AmbilightZones {
  top: number;
  bottom: number;
  left: number;
  right: number;
  primary: number;
  secondary: number;
  /** 0..1 scene brightness factor so pitch-black scenes dim naturally instead of glowing grey */
  energy: number;
  active: boolean;
}

/** Boosts chroma and clamps value so sampled video colors project rich cinema light. */
function vivid(r: number, g: number, b: number, fallback: number): [number, number] {
  const luma = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
  if (luma < 0.025) return [mix(fallback, 0x000000, 0.7), 0.12];
  const raw = ((r & 0xff) << 16) | ((g & 0xff) << 8) | (b & 0xff);
  const [h, s, v] = rgbToHsv(raw);
  const boostedS = s < 0.08 ? s : Math.min(1, s * 1.38 + 0.08);
  const boostedV = Math.min(1, Math.max(0.32, Math.pow(v, 0.82) * 1.12));
  const energy = Math.min(1, 0.25 + luma * 1.15);
  return [hsvToRgb(h, boostedS, boostedV), energy];
}

function avgZone(data: Uint8ClampedArray, coords: [number, number][], fallback: number): [number, number] {
  let r = 0;
  let g = 0;
  let b = 0;
  for (const [x, y] of coords) {
    const idx = (y * SAMPLE_W + x) * 4;
    r += data[idx];
    g += data[idx + 1];
    b += data[idx + 2];
  }
  const n = Math.max(coords.length, 1);
  return vivid(Math.round(r / n), Math.round(g / n), Math.round(b / n), fallback);
}

class AmbilightState {
  zones = $state<AmbilightZones>({
    top: 0,
    bottom: 0,
    left: 0,
    right: 0,
    primary: 0,
    secondary: 0,
    energy: 0,
    active: false,
  });

  private canvas: OffscreenCanvas | null = null;
  private ctx: OffscreenCanvasRenderingContext2D | null = null;
  private timer: ReturnType<typeof setInterval> | null = null;

  start(): () => void {
    if (this.timer) return () => {};
    this.timer = setInterval(() => this.sample(), SAMPLE_MS);
    return () => {
      if (this.timer) clearInterval(this.timer);
      this.timer = null;
    };
  }

  /** Picks the primary watched ImageBitmap on stage (pinned first, then watched friend, then self preview). */
  private pickBitmap(): ImageBitmap | null {
    if (stage.focused) {
      const f = stage.frames[stage.focused];
      if (f instanceof ImageBitmap) return f;
    }
    const me = app.me();
    for (const s of app.streams) {
      if (s.user_id !== me && app.watching.has(s.user_id)) {
        const f = stage.frames[s.user_id];
        if (f instanceof ImageBitmap) return f;
      }
    }
    for (const s of app.streams) {
      if (app.watching.has(s.user_id)) {
        const f = stage.frames[s.user_id];
        if (f instanceof ImageBitmap) return f;
      }
    }
    return null;
  }

  private sample() {
    if (isWindowPaused() || (!app.settings.ambilight && !stage.cinema_mode)) {
      if (this.zones.active) this.zones = { ...this.zones, active: false, energy: 0 };
      return;
    }

    const accent = app.palette.accent;
    // Theme-color Ambilight mode (mode === 1): zero pixel readback needed!
    if (app.settings.ambilight_mode === 1) {
      const hasLive = app.frames_live || app.sharing || stage.cinema_mode;
      if (!hasLive) {
        if (this.zones.active) this.zones = { ...this.zones, active: false, energy: 0 };
        return;
      }
      const [h, s, v] = rgbToHsv(accent);
      const warm = hsvToRgb((h + 34) % 360, s, v);
      const cool = hsvToRgb((h + 326) % 360, s * 0.9, v);
      this.zones = {
        top: accent,
        bottom: mix(warm, cool, 0.5),
        left: warm,
        right: cool,
        primary: accent,
        secondary: warm,
        energy: 0.85,
        active: true,
      };
      return;
    }

    const bitmap = this.pickBitmap();
    if (!bitmap || bitmap.width === 0 || bitmap.height === 0) {
      if (this.zones.active) this.zones = { ...this.zones, active: false, energy: 0 };
      return;
    }

    try {
      if (!this.canvas) {
        this.canvas = new OffscreenCanvas(SAMPLE_W, SAMPLE_H);
        this.ctx = this.canvas.getContext('2d', { willReadFrequently: true });
      }
      if (!this.ctx) return;
      this.ctx.drawImage(bitmap, 0, 0, SAMPLE_W, SAMPLE_H);
      const data = this.ctx.getImageData(0, 0, SAMPLE_W, SAMPLE_H).data;

      const [top, eTop] = avgZone(
        data,
        [
          [1, 0],
          [2, 0],
          [3, 0],
          [4, 0],
        ],
        accent,
      );
      const [bottom, eBot] = avgZone(
        data,
        [
          [1, 3],
          [2, 3],
          [3, 3],
          [4, 3],
        ],
        accent,
      );
      const [left, eLeft] = avgZone(
        data,
        [
          [0, 1],
          [0, 2],
          [1, 1],
          [1, 2],
        ],
        accent,
      );
      const [right, eRight] = avgZone(
        data,
        [
          [5, 1],
          [5, 2],
          [4, 1],
          [4, 2],
        ],
        accent,
      );
      const energy = Math.min(1, (eTop + eBot + eLeft + eRight) * 0.25);
      this.zones = {
        top,
        bottom,
        left,
        right,
        primary: mix(left, top, 0.5),
        secondary: mix(right, bottom, 0.5),
        energy,
        active: true,
      };
    } catch {
      // Closed ImageBitmap race: ignore until next tick.
    }
  }
}

export const ambilight = new AmbilightState();
