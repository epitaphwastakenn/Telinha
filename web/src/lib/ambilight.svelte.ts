// Ultra-lightweight dynamic Ambilight sampler: reads a tiny 6×4 pixel grid (24 pixels!)
// from the active watched video stream every 350ms (500ms on phones, which never read
// pixels back) ONLY while ambilight is on and a stream is live, then lets GPU CSS
// transitions interpolate the 4 edge zones smoothly at full monitor refresh rate.

import { untrack } from 'svelte';
import { isWindowPaused } from './anim.svelte';
import { app } from './state.svelte';
import { stage } from './stage.svelte';
import { getVideoElement } from './ui/stage/FrameView.svelte';
import { hsvToRgb, mix, rgbToHsv } from './theme';

const SAMPLE_W = 6;
const SAMPLE_H = 4;
const sampleMs = 350;
const sampleMsMobile = 500;

export interface LightBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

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

const idleZones: AmbilightZones = { top: 0, bottom: 0, left: 0, right: 0, primary: 0, secondary: 0, energy: 0, active: false };

const boxOf = (el: Element): LightBox => {
  const r = el.getBoundingClientRect();
  return { x: r.left, y: r.top, w: r.width, h: r.height };
};

const sameBox = (a: LightBox | null, b: LightBox | null) => a === b || (!!a && !!b && a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h);

function nearColor(a: number, b: number) {
  for (const shift of [16, 8, 0]) if (Math.abs(((a >> shift) & 0xff) - ((b >> shift) & 0xff)) > 2) return false;
  return true;
}

const zoneKeys = ['top', 'bottom', 'left', 'right'] as const;

const nearZones = (a: AmbilightZones, b: AmbilightZones) => a.active === b.active && Math.abs(a.energy - b.energy) < 0.012 && zoneKeys.every((k) => nearColor(a[k], b[k]));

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
  zones = $state<AmbilightZones>(idleZones);
  layers = $state.raw<[AmbilightZones, AmbilightZones]>([idleZones, idleZones]);
  front = $state(0);
  source = $state.raw<LightBox | null>(null);

  private sourceEl: Element | null = null;
  private sheets = new Map<Element, (box: LightBox) => void>();
  private observer: ResizeObserver | null = null;

  private canvas: OffscreenCanvas | null = null;
  private ctx: OffscreenCanvasRenderingContext2D | null = null;
  private timer: ReturnType<typeof setInterval> | null = null;
  private stopRoot: (() => void) | null = null;

  start(): () => void {
    if (this.timer || this.stopRoot) return () => {};
    this.stopRoot = $effect.root(() => {
      $effect(() => {
        const wanted = (app.settings.ambilight || stage.controls.cinemaMode) && (app.rooms.framesLive || app.rooms.sharing);
        if (!wanted) {
          untrack(() => this.deactivate());
          return;
        }
        const timer = setInterval(() => this.sample(), app.layout.mobile ? sampleMsMobile : sampleMs);
        this.timer = timer;
        untrack(() => this.sample());
        return () => {
          clearInterval(timer);
          if (this.timer === timer) this.timer = null;
        };
      });
    });
    return () => {
      this.stopRoot?.();
      this.stopRoot = null;
      if (this.timer) clearInterval(this.timer);
      this.timer = null;
      this.deactivate();
    };
  }

  emit(el: HTMLElement): () => void {
    this.sourceEl = el;
    this.watch(el);
    this.measure();
    return () => {
      this.observer?.unobserve(el);
      if (this.sourceEl !== el) return;
      this.sourceEl = null;
      this.source = null;
    };
  }

  sheet = (el: HTMLElement, place: (box: LightBox) => void) => {
    this.sheets.set(el, place);
    this.watch(el);
    place(boxOf(el));
    return {
      destroy: () => {
        this.observer?.unobserve(el);
        this.sheets.delete(el);
      },
    };
  };

  private watch(el: Element) {
    this.observer ??= new ResizeObserver(() => this.measure());
    this.observer.observe(el);
  }

  private measure() {
    const source = this.sourceEl ? boxOf(this.sourceEl) : null;
    if (!sameBox(source, this.source)) this.source = source;
    for (const [el, place] of this.sheets) place(boxOf(el));
  }

  private show(zones: AmbilightZones) {
    this.zones = zones;
    if (nearZones(zones, this.layers[this.front])) return;
    const back = 1 - this.front;
    this.layers = back === 0 ? [zones, this.layers[1]] : [this.layers[0], zones];
    this.front = back;
  }

  private deactivate() {
    if (this.zones.active) this.zones = { ...this.zones, active: false, energy: 0 };
  }

  /** Picks the primary watched picture on stage (pinned first, then watched friend, then self preview). */
  private pickSource(): ImageBitmap | HTMLVideoElement | null {
    const sourceOf = (userId: string): ImageBitmap | HTMLVideoElement | null => {
      const f = stage.video.frames[userId];
      if (f instanceof ImageBitmap) return f.width > 0 && f.height > 0 ? f : null;
      if (f instanceof MediaStream) {
        const videoEl = getVideoElement(userId);
        if (videoEl && videoEl.readyState >= 2 && videoEl.videoWidth > 0) return videoEl;
      }
      return null;
    };
    if (stage.tiles.focused) {
      const f = sourceOf(stage.tiles.focused);
      if (f) return f;
    }
    const me = app.account.me();
    for (const s of app.rooms.selectedStreams) {
      if (s.user_id !== me && app.rooms.watching.has(s.user_id)) {
        const f = sourceOf(s.user_id);
        if (f) return f;
      }
    }
    for (const s of app.rooms.selectedStreams) {
      if (app.rooms.watching.has(s.user_id)) {
        const f = sourceOf(s.user_id);
        if (f) return f;
      }
    }
    return null;
  }

  private sample() {
    if (isWindowPaused() || (!app.settings.ambilight && !stage.controls.cinemaMode)) {
      this.deactivate();
      return;
    }

    const accent = app.palette.accent;
    if (app.settings.ambilight_mode === 1 || app.layout.mobile) {
      if (!(app.rooms.framesLive || app.rooms.sharing || stage.controls.cinemaMode)) {
        this.deactivate();
        return;
      }
      const [h, s, v] = rgbToHsv(accent);
      const warm = hsvToRgb((h + 34) % 360, s, v);
      const cool = hsvToRgb((h + 326) % 360, s * 0.9, v);
      const bottom = mix(warm, cool, 0.5);
      const z = this.zones;
      if (z.active && z.top === accent && z.bottom === bottom && z.left === warm && z.right === cool && z.energy === 0.85) return;
      this.show({ top: accent, bottom, left: warm, right: cool, primary: accent, secondary: warm, energy: 0.85, active: true });
      return;
    }

    const source = this.pickSource();
    if (!source) {
      this.deactivate();
      return;
    }

    try {
      if (!this.canvas) {
        this.canvas = new OffscreenCanvas(SAMPLE_W, SAMPLE_H);
        this.ctx = this.canvas.getContext('2d', { willReadFrequently: true });
      }
      if (!this.ctx) return;
      this.ctx.drawImage(source, 0, 0, SAMPLE_W, SAMPLE_H);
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
      this.show({ top, bottom, left, right, primary: mix(left, top, 0.5), secondary: mix(right, bottom, 0.5), energy, active: true });
    } catch {
      // Closed ImageBitmap race: ignore until next tick.
    }
  }
}

export const ambilight = new AmbilightState();
