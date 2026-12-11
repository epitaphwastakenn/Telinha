// The stage and the share dialog (crates/app/src/ui/stage.rs, share.rs, pip.rs and the
// watch/share methods of main.rs): what `SealScreenApp` keeps for them that `app` has no
// field for, and the methods that change it. The pieces that live in `app` (`streams`,
// `watching`, `watch_rooms`, `sharing`, `sharing_group`, `sharing_channel`, `share_open`,
// `share_modal_anim`, `chat.dm_hidden`, `chat.dm_hidden_anim`, `fullscreen`...) are changed
// there. The engine (capture, encoder, decoder, audio) runs in Rust: see `docs` at the end
// of this file for the commands and events it is asked for.

import { Channel } from '@tauri-apps/api/core';
import { h264Decoder, jpegFrames, videoChannel, type Decoder, type VideoMessage } from './videoDecode';
import { createRtcViewer, type RtcViewer } from './rtcViewer';
import { getVideoElement } from './ui/stage/FrameView.svelte';
import { chatGifOf, extras } from './chatExtras.svelte';
import { clipSpan, gifClip, gifSeconds, gifSpeed, type GifStyle } from './gifClip';
import { emitTo, listen, type UnlistenFn } from '@tauri-apps/api/event';
import { availableMonitors, getCurrentWindow, primaryMonitor } from '@tauri-apps/api/window';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import { untrack } from 'svelte';
import { invoke } from './api';
import { animating, approach, easeOutCubic, onFrame, progress } from './anim.svelte';
import { hooks } from './friends.svelte';
import { caps, globalActions, keysOf, shown as shortcutShown } from './shortcuts';
import { app, hooks as appHooks, isDm, playPingSound, playSound, streamChannelOf } from './state.svelte';
import { toast } from './toasts.svelte';
import { motionSpeed } from './theme';
import {
  buildCssFilter,
  DEFAULT_STREAM_FILTER,
  isFilterActive,
  normalizeFilter,
  type FilterPresetId,
  type StreamFilterConfig,
} from './videoFilters';

export const STAGE_PALETTE = [0xff4b6e, 0x38bdf8, 0x34d399, 0xfbbf24, 0xa78bfa, 0xf472b6, 0xfb923c, 0x2dd4bf, 0xa3e635, 0xffffff];
export const PING_STYLES = ['Sonar', 'Alvo', 'Pulso', 'Estrela'];
export const LASER_STYLES = ['Cometa', 'Neon', 'Tracejado', 'Ponto'];
export const ANNOTATION_SIZES = ['Compacto', 'Normal', 'Grande'];
export const PING_DURATIONS = ['Rápido (1,6s)', 'Normal (2,6s)', 'Longo (4,0s)'];
export const LASER_TRAIL_LENGTHS = ['Curto', 'Médio', 'Longo'];

export function laserTrailConfigOf(idx: number | undefined): { maxNormLen: number; maxScreenPx: number; durationMs: number; maxPoints: number } {
  return [
    { maxNormLen: 0.14, maxScreenPx: 220, durationMs: 240, maxPoints: 36 },
    { maxNormLen: 0.24, maxScreenPx: 380, durationMs: 360, maxPoints: 56 },
    { maxNormLen: 0.36, maxScreenPx: 540, durationMs: 480, maxPoints: 76 },
  ][idx ?? 1] ?? { maxNormLen: 0.24, maxScreenPx: 380, durationMs: 360, maxPoints: 56 };
}

function clampNormalizedTrail(trail: Array<{ x: number; y: number; at: number }>, maxNormLen: number, maxPoints: number) {
  if (trail.length > maxPoints) trail.splice(0, trail.length - maxPoints);
  let total = 0;
  for (let i = trail.length - 1; i >= 1; i--) {
    const seg = Math.hypot(trail[i].x - trail[i - 1].x, trail[i].y - trail[i - 1].y);
    if (total + seg > maxNormLen) {
      const remain = Math.max(0, maxNormLen - total);
      if (seg > 1e-5 && remain > 1e-4) {
        const t = remain / seg;
        trail[i - 1] = {
          x: trail[i].x + (trail[i - 1].x - trail[i].x) * t,
          y: trail[i].y + (trail[i - 1].y - trail[i].y) * t,
          at: trail[i - 1].at,
        };
        if (i - 1 > 0) trail.splice(0, i - 1);
      } else {
        trail.splice(0, i);
      }
      break;
    }
    total += seg;
  }
}

export function annotationScaleOf(sizeIdx: number | undefined): number {
  return [0.8, 1.0, 1.28][sizeIdx ?? 1] ?? 1.0;
}

export function pingDurationMsOf(durIdx: number | undefined): number {
  return [1600, 2600, 4000][durIdx ?? 1] ?? 2600;
}
function stageUserColor(seed: string): number {
  let h = 2166136261;
  for (let i = 0; i < seed.length; i++) h = Math.imul(h ^ seed.charCodeAt(i), 16777619);
  return STAGE_PALETTE[(h >>> 0) % STAGE_PALETTE.length];
}
import type { ChatGif, GifResult, RoomEvent, StreamInfo } from './types';

/** How long a pinned stream takes to fill the stage, at normal motion, in seconds. */
export const FOCUS_SECONDS = 0.42;

export const RES = ['360p', '480p', '720p', '1080p', '1440p'];
export const RATES = ['15 FPS', '30 FPS', '60 FPS'];
const SIZES: [number, number][] = [[640, 360], [854, 480], [1280, 720], [1920, 1080], [2560, 1440]];
const FRAME_RATES = [15, 30, 60];

/** `AudioShareMode`. */
export const AUDIO_NONE = 0;
export const AUDIO_DESKTOP = 1;
export const AUDIO_SELECTED = 2;
export const AUDIO_ALL_APPS = 3;

/** Bits of where a watched stream is shown (`ON_STAGE` / `IN_PIP`). */
const ON_STAGE = 1;
const IN_PIP = 2;

/** What a stream tile paints: a decoded frame, a `MediaStream` or the address of a picture. */
export type Frame = ImageBitmap | MediaStream | string;

/** A stream growing out of the stage's grid as it is pinned, or shrinking back into it
 *  as it is unpinned. `start` is `performance.now()`. */
export interface FocusMotion {
  id: string;
  pin: boolean;
  start: number;
}

/** `capture::MonitorInfo`. */
export interface MonitorInfo {
  handle: number;
  name: string;
  width: number;
  height: number;
  x: number;
  y: number;
  primary: boolean;
}

/** `audio::AudioApplication`. */
export interface AudioApp {
  name: string;
  process_ids: number[];
  playing: boolean;
}

/** A screen's picture (an image address), or why there is none. */
export type Preview = { ok: string } | { err: string };

/** What `share_sources` reports as it finds things (`ShareSourceEvent`). */
export type ShareSourceEvent =
  | { kind: 'monitors'; monitors: MonitorInfo[] }
  | { kind: 'monitors_error'; error: string }
  | { kind: 'apps'; apps: AudioApp[] }
  | { kind: 'preview'; handle: number; image?: string | null; error?: string | null };

export interface Pip {
  user_id: string;
  window: WebviewWindow;
}

/** Per-stream local zoom and pan state (purely client-side for the viewer). */
export interface StreamZoom {
  scale: number;
  targetScale: number;
  /** Pan offset in normalized video coordinates `[0..1]` (the video point at the top-left of the fitted box). */
  panX: number;
  panY: number;
  targetPanX: number;
  targetPanY: number;
}

export const STREAM_ZOOM_MIN = 1;
export const STREAM_ZOOM_MAX = 8;

/** An active ping on a stream tile (multiple pings can be active concurrently). */
export interface StagePing {
  id: number;
  user_id: string;
  display_name: string;
  avatar_version: number;
  avatar_animated: boolean;
  color: number;
  style: number;
  x: number;
  y: number;
  at: number;
}

/** A viewer's live laser pointer on a stream tile. */
export interface StageLaser {
  user_id: string;
  display_name: string;
  avatar_version: number;
  avatar_animated: boolean;
  color: number;
  style: number;
  x: number;
  y: number;
  trail: Array<{ x: number; y: number; at: number }>;
  updated: number;
}

export const STAGE_PING_MS = 2600;
export const STAGE_LASER_TTL_MS = 520;
export const STAGE_LASER_TRAIL_MS = 360;
const STAGE_PING_COOLDOWN_MS = 350;
const STAGE_LASER_SEND_MS = 16;
const STAGE_DRAW_SEND_MS = 20;
const MAX_STAGE_STROKES = 120;
const MAX_STROKE_PTS = 1200;
export const strokeLifetimeMs = 20_000;
export const strokeFadeMs = 1500;
export const drawAccessLabels = ['Todos', 'Escolher', 'Ninguém'];
const controlsIdleMs = 2600;
const watchingEveryMs = 20_000;
const pipBoundsKey = 'telinha.pip.bounds';

interface PipBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const DRAW_WIDTHS = ['Fino', 'Médio', 'Grosso'];
export const DRAW_SWATCHES = [0xff4b6e, 0xfb923c, 0xfbbf24, 0x34d399, 0x38bdf8, 0xa78bfa, 0xffffff];
export const QUICK_REACTIONS = ['🔥', '😂', '💀', '❤️', '👏', '😮', '🎉'];
export const STAGE_REACTION_MS = 2400;

/** A floating live emoji reaction rising on a stream tile. */
export interface StageReaction {
  id: number;
  user_id: string;
  display_name: string;
  emoji: string;
  /** Horizontal offset in % from right margin (6..32) */
  lane: number;
  /** Sway amplitude in px (-22..22) */
  sway: number;
  /** End rotation in deg (-16..16) */
  rot: number;
  scale: number;
  at: number;
}

const screenGifCooldownMs = 4000;

export interface StageGif {
  id: number;
  user_id: string;
  display_name: string;
  url: string;
  width: number;
  height: number;
  cover: number;
  cutout: boolean;
  seconds: number;
  speed: number;
  x: number;
  y: number;
  at: number;
  ms: number;
  plain: boolean;
}

export interface ReactionCombo {
  emoji: string;
  count: number;
  bump: number;
  at: number;
}

const emojiPngCache = new Map<string, Promise<number[] | null>>();
const sentEmojiSprites = new Set<string>();

async function rasterizeEmojiPng(emoji: string): Promise<number[] | null> {
  let cached = emojiPngCache.get(emoji);
  if (!cached) {
    cached = (async () => {
      try {
        const size = 56;
        const canvas = new OffscreenCanvas(size, size);
        const ctx = canvas.getContext('2d');
        if (!ctx) return null;
        ctx.clearRect(0, 0, size, size);
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.shadowColor = 'rgba(0, 0, 0, 0.48)';
        ctx.shadowBlur = 5;
        ctx.shadowOffsetY = 2;
        ctx.font = '38px "Segoe UI Emoji", "Apple Color Emoji", "Noto Color Emoji", sans-serif';
        ctx.fillText(emoji, size / 2, size / 2 + 2);
        const blob = await canvas.convertToBlob({ type: 'image/png' });
        return Array.from(new Uint8Array(await blob.arrayBuffer()));
      } catch {
        return null;
      }
    })();
    emojiPngCache.set(emoji, cached);
  }
  return cached;
}

/** A persistent freehand stroke drawn on a stream tile. */
export interface StageStroke {
  stroke_id: string;
  user_id: string;
  display_name: string;
  avatar_version: number;
  color: number;
  /** 0 = Fino, 1 = Médio, 2 = Grosso */
  width: number;
  pts: [number, number][];
  done: boolean;
  updated: number;
}

/** The state `pip-state` carries to the picture-in-picture window. */
export interface PipState {
  settings: unknown;
  name: string;
  muted: boolean;
  watching: boolean;
  pings: StagePing[];
  lasers: StageLaser[];
  drawings: StageStroke[];
  reactions: StageReaction[];
  gifs: StageGif[];
}

class Stage {
  // ---- stage
  /** The pinned stream. */
  focused = $state<string | null>(null);
  focus_motion = $state.raw<FocusMotion | null>(null);
  /** Decoded video of the streams being watched (and your own preview). */
  frames = $state.raw<Record<string, Frame>>({});
  hovered_stream = $state<string | null>(null);
  stream_hover_anim = $state(0);
  stream_hover_visual = $state<string | null>(null);
  /** Active pings per target stream user_id (multiple concurrent pings allowed). */
  stage_pings = $state<Record<string, StagePing[]>>({});
  private next_ping_id = 1;
  /** Active laser pointers keyed by `${target}:${user_id}`. */
  stage_lasers = $state<Record<string, StageLaser>>({});
  /** Persistent freehand drawings per target stream user_id. */
  stage_drawings = $state<Record<string, StageStroke[]>>({});
  /** Active floating live emoji reactions per target stream user_id. */
  stage_reactions = $state<Record<string, StageReaction[]>>({});
  /** Active hype combo counters per target stream user_id. */
  stage_combos = $state<Record<string, ReactionCombo>>({});
  stageGifs = $state<Record<string, StageGif[]>>({});
  gifPlacing = $state.raw<{ target: string; gif: GifResult } | null>(null);
  private nextGifId = 1;
  hotkeysPaused = $state(false);
  private hotkeysWarned = '';
  private lastGifSent = -Infinity;
  private gifSweep: ReturnType<typeof setTimeout> | null = null;
  /** Stream user_id whose quick reaction bar is currently open. */
  reaction_bar_stream = $state<string | null>(null);
  /** Stream user_id whose live Anti-HDR / image filter popover is open. */
  filter_menu_stream = $state<string | null>(null);
  filter_menu_x = $state(0);
  filter_menu_y = $state(0);
  /** Lights-off Theater / Cinema mode on the stage. */
  cinema_mode = $state(false);
  moreMenu = $state<{ stream: string; x: number; y: number; up: boolean } | null>(null);
  controlsIdle = $state(false);
  private controlsTimer: ReturnType<typeof setTimeout> | null = null;
  private controlsHeld = false;
  private strokeSweep: ReturnType<typeof setInterval> | null = null;
  private restoreMaximized = false;
  private next_reaction_id = 1;
  private last_react_sent = 0;
  private reactionCleanupTimer: ReturnType<typeof setTimeout> | null = null;
  /** Streams where the screensharer locked viewer drawings (`target` -> `true`). */
  draw_locked = $state<Record<string, boolean>>({});
  drawAllowed = $state<Record<string, string[]>>({});
  /** Stream user_id where hands-free laser pointer mode is toggled on. */
  laser_mode = $state<string | null>(null);
  /** Stream user_id where persistent pen/draw mode is toggled on. */
  draw_mode = $state<string | null>(null);
  /** Brush thickness in draw mode: 0 = Fino, 1 = Médio, 2 = Grosso. */
  draw_width = $state<number>(1);
  /** Optional quick-picked color in draw mode (`null` uses profile/annotation color). */
  draw_color = $state<number | null>(null);
  /** Local smooth zoom & pan per stream user_id. */
  stream_zooms = $state<Record<string, StreamZoom>>({});
  gestureOwned = false;
  private last_ping_sent = 0;
  private last_laser_sent: { target: string; x: number; y: number; at: number } | null = null;
  private pending_laser_pts: { target: string; pts: [number, number][] } | null = null;
  private active_own_stroke: { target: string; stroke_id: string; color: number; width: number } | null = null;
  private pending_draw_pts: { target: string; stroke_id: string; pts: [number, number][] } | null = null;
  private last_draw_sent = 0;
  private stroke_seq = 0;
  private fast_poll_rooms: Record<string, boolean> = {};

  // ---- volume menu
  stream_menu = $state<string | null>(null);
  stream_menu_x = $state(0);
  stream_menu_y = $state(0);
  stream_menu_anim = $state(0);
  volume_dragging = $state<string | null>(null);
  stream_volume_levels = $state<Record<string, number>>({});
  stream_muted = $state<Record<string, boolean>>({});
  stream_stats = $state<Record<string, { fps: number; mbps: number }>>({});
  frame_dims = $state<Record<string, { w: number; h: number }>>({});
  shutter = $state<{ id: string; at: number } | null>(null);
  private counters: Record<string, { frames: number; bytes: number }> = {};
  private statsTimer: ReturnType<typeof setInterval> | null = null;
  private levelSave: ReturnType<typeof setTimeout> | null = null;

  // ---- share dialog
  share_monitor = $state(0);
  share_monitors = $state<MonitorInfo[]>([]);
  share_audio_mode = $state(AUDIO_DESKTOP);
  share_audio_apps = $state<AudioApp[]>([]);
  share_audio_selected = $state<string[]>([]);
  share_previews = $state<Record<number, Preview>>({});
  share_sources_loading = $state(false);
  share_error = $state<string | null>(null);
  resolution = $state(2);
  fps = $state(1);
  share_audio_muted = $state(false);
  /** `stream_stop.is_some()`: our stream's thread is running (starting, live or ending). */
  stream_stop = $state(false);
  /** The monitor being shared, for the local preview. */
  sharing_monitor = 0;

  // ---- picture-in-picture
  pip = $state.raw<Pip | null>(null);
  private pip_opening = false;
  private pip_count = 0;
  private pipReturn: string | null = null;
  private pipOpenedAt = 0;
  private pipBounds: PipBounds | null = null;
  private pipBoundsSave: ReturnType<typeof setTimeout> | null = null;
  private pipUnlisten: Promise<UnlistenFn>[] = [];

  private share_ready = false;
  private share_request = 0;
  private dm_hidden_was = false;
  private visible_bits: Record<string, number> = {};
  private drag_stop: (() => void) | null = null;
  private decoders: Record<string, Decoder> = {};
  private rtcViewers: Record<string, RtcViewer> = {};
  private watchingTimer: ReturnType<typeof setInterval> | null = null;
  private watchingSaid = new Set<string>();
  private watchingLive = new Set<string>();
  private window_hidden = false;

  // ------------------------------------------------------------------ frames

  private countFrame(user: string, bytes: number, frames: number) {
    const counter = (this.counters[user] ??= { frames: 0, bytes: 0 });
    counter.frames += frames;
    counter.bytes += bytes;
  }

  private startStats() {
    if (this.statsTimer) return;
    this.statsTimer = setInterval(() => {
      if (app.watching.size === 0) {
        this.stopStats();
        return;
      }
      if (!app.settings.stream_stats) return;
      const next: Record<string, { fps: number; mbps: number }> = {};
      for (const [user, counter] of Object.entries(this.counters)) {
        if (this.frames[user] && !this.rtcViewers[user]) next[user] = { fps: counter.frames, mbps: (counter.bytes * 8) / 1_000_000 };
        counter.frames = 0;
        counter.bytes = 0;
      }
      const viewers = Object.entries(this.rtcViewers);
      if (viewers.length === 0) {
        this.stream_stats = next;
        return;
      }
      void Promise.all(viewers.map(async ([user, viewer]) => [user, viewer, await viewer.getStats()] as const)).then((results) => {
        for (const [user, viewer, stats] of results) {
          if (!stats || this.rtcViewers[user] !== viewer || !this.frames[user]) continue;
          next[user] = { fps: stats.fps, mbps: stats.mbps };
          if (stats.width > 0 && stats.height > 0) this.setFrameDims(user, stats.width, stats.height);
        }
        if (this.statsTimer) this.stream_stats = next;
      });
    }, 1000);
  }

  private stopStats() {
    if (this.statsTimer) clearInterval(this.statsTimer);
    this.statsTimer = null;
    this.stream_stats = {};
  }

  setFrameDims(user: string, w: number, h: number) {
    const old = this.frame_dims[user];
    if (old && old.w === w && old.h === h) return;
    this.frame_dims[user] = { w, h };
  }

  notifyFirstFrame(user: string) {
    this.rtcViewers[user]?.notifyFirstFrame();
  }

  toggleStats() {
    app.settings.stream_stats = !app.settings.stream_stats;
    app.saveSettings();
  }

  // ------------------------------------------------------------------ cinema mode & video filters

  cinemaActive(): boolean {
    const group = app.selected;
    return !app.mobile && !app.fullscreen && this.cinema_mode && !!group && ((!isDm(group) && app.chat.stage_view) || this.dmLive());
  }

  toggleCinemaMode() {
    this.cinema_mode = !this.cinema_mode;
    this.moreMenu = null;
    this.pokeControls();
    animating();
  }

  toggleMoreMenu(userId: string, x: number, y: number, up = false) {
    if (this.moreMenu?.stream === userId) {
      this.moreMenu = null;
      return;
    }
    this.stream_menu = null;
    this.filter_menu_stream = null;
    this.reaction_bar_stream = null;
    this.moreMenu = { stream: userId, x, y, up };
    animating();
  }

  closeMoreMenu() {
    this.moreMenu = null;
    animating();
  }

  pokeControls() {
    if (this.controlsIdle) {
      this.controlsIdle = false;
      animating();
    }
    if (this.controlsTimer) clearTimeout(this.controlsTimer);
    this.controlsTimer = setTimeout(() => {
      this.controlsTimer = null;
      if (this.controlsHeld || this.draw_mode != null || this.reaction_bar_stream != null) return;
      this.controlsIdle = true;
      animating();
    }, controlsIdleMs);
  }

  holdControls(held: boolean) {
    this.controlsHeld = held;
    this.pokeControls();
  }

  filterOf(userId: string): StreamFilterConfig {
    return normalizeFilter(app.settings.stream_filters?.[userId]);
  }

  setFilter(userId: string, next: StreamFilterConfig) {
    const filters = { ...(app.settings.stream_filters ?? {}) };
    if (!isFilterActive(next) || next.preset === 'none') {
      delete filters[userId];
    } else {
      filters[userId] = { ...next };
    }
    app.settings.stream_filters = filters;
    app.saveSettings();
  }

  applyFilterPreset(userId: string, preset: FilterPresetId, config: StreamFilterConfig) {
    this.setFilter(userId, { ...config, preset });
  }

  resetFilter(userId: string) {
    this.setFilter(userId, { ...DEFAULT_STREAM_FILTER });
  }

  toggleFilterMenu(userId: string, x: number, y: number) {
    if (this.filter_menu_stream === userId) {
      this.filter_menu_stream = null;
      return;
    }
    this.stream_menu = null;
    this.moreMenu = null;
    this.reaction_bar_stream = null;
    this.filter_menu_stream = userId;
    this.filter_menu_x = Math.min(Math.max(x - 148, 12), Math.max(app.viewport_w - 308, 12));
    this.filter_menu_y = Math.min(Math.max(y + 12, 44), Math.max(app.viewport_h - 370, 44));
    animating();
  }

  closeFilterMenu() {
    this.filter_menu_stream = null;
  }

  // ------------------------------------------------------------------ floating live reactions

  toggleReactionBar(userId: string) {
    if (this.reaction_bar_stream === userId) {
      this.reaction_bar_stream = null;
      return;
    }
    this.filter_menu_stream = null;
    this.moreMenu = null;
    this.reaction_bar_stream = userId;
    this.pokeControls();
    animating();
  }

  sendReaction(target: string, emoji: string) {
    const me = app.me();
    const groupId = app.watch_rooms[target] ?? app.selected?.id;
    if (!me || !groupId || !emoji) return;
    const now = performance.now();
    if (now - this.last_react_sent < 95) return;
    this.last_react_sent = now;

    // Keep recent emojis fresh
    if (!app.settings.recent_emojis.includes(emoji)) {
      app.settings.recent_emojis = [emoji, ...app.settings.recent_emojis.filter((e) => e !== emoji)].slice(0, 18);
      app.saveSettings();
    }

    this.spawnReaction(target, me, emoji, groupId);
    void invoke('room_signal', {
      room: groupId,
      payload: JSON.stringify({ type: 'stage.react', target, emoji }),
    }).catch(() => {});
  }

  private triggerScreenReaction(emoji: string) {
    const scale = annotationScaleOf(app.settings.annotation_size);
    if (sentEmojiSprites.has(emoji)) {
      void invoke('screen_reaction_trigger', {
        monitor: this.sharing_monitor,
        emoji,
        spritePng: null,
        scale,
      }).catch(() => {});
      return;
    }
    void rasterizeEmojiPng(emoji).then((bytes) => {
      if (bytes) sentEmojiSprites.add(emoji);
      void invoke('screen_reaction_trigger', {
        monitor: this.sharing_monitor,
        emoji,
        spritePng: bytes,
        scale,
      }).catch(() => {});
    });
  }

  private spawnReaction(target: string, userId: string, emoji: string, roomId: string) {
    const now = Date.now();
    const id = this.next_reaction_id++;
    const info = this.resolveStageUser(roomId, userId);

    if (app.settings.show_stage_annotations && app.settings.show_floating_reactions) {
      const u1 = ((id * 0.618034) % 1 + 1) % 1;
      const u2 = ((id * 0.381966) % 1 + 1) % 1;
      const item: StageReaction = {
        id,
        user_id: userId,
        display_name: info.display_name,
        emoji,
        lane: 6 + u1 * 20,
        sway: (u2 - 0.5) * 38,
        rot: (u1 - 0.5) * 28,
        scale: 0.92 + u2 * 0.32,
        at: now,
      };
      const prev = (this.stage_reactions[target] ?? []).filter((r) => now - r.at < STAGE_REACTION_MS);
      if (prev.length >= 22) prev.shift();
      this.stage_reactions[target] = [...prev, item];

      // Update Hype Combo counter when reactions arrive within 2.3s
      const curCombo = this.stage_combos[target];
      if (curCombo && now - curCombo.at < 2300) {
        this.stage_combos[target] = {
          emoji,
          count: curCombo.count + 1,
          bump: curCombo.bump + 1,
          at: now,
        };
      } else {
        this.stage_combos[target] = { emoji, count: 1, bump: 1, at: now };
      }
      this.scheduleReactionPrune();
    }

    const me = app.me();
    if (app.sharing && target === me && app.sharing_group === roomId && app.settings.show_screen_annotations) {
      this.triggerScreenReaction(emoji);
    }
  }

  private scheduleReactionPrune() {
    if (this.reactionCleanupTimer) return;
    this.reactionCleanupTimer = setTimeout(() => {
      this.reactionCleanupTimer = null;
      const now = Date.now();
      let anyLeft = false;
      for (const [k, list] of Object.entries(this.stage_reactions)) {
        const alive = list.filter((r) => now - r.at < STAGE_REACTION_MS);
        if (alive.length === 0) delete this.stage_reactions[k];
        else {
          this.stage_reactions[k] = alive;
          anyLeft = true;
        }
      }
      for (const [k, c] of Object.entries(this.stage_combos)) {
        if (now - c.at >= 2350) delete this.stage_combos[k];
        else anyLeft = true;
      }
      if (anyLeft) this.scheduleReactionPrune();
    }, 650);
  }

  gifCover(): number {
    const cover = Number(app.settings.gif_cover ?? 0.4);
    return Number.isFinite(cover) ? Math.min(1, Math.max(0.1, cover)) : 0.4;
  }

  setGifCover(cover: number, save: boolean) {
    app.settings.gif_cover = Math.min(1, Math.max(0.1, Math.round(cover * 20) / 20));
    if (save) app.saveSettings();
  }

  gifStyle(): GifStyle {
    const within = (value: unknown, range: { min: number; max: number; fallback: number }) => {
      const n = Number(value ?? range.fallback);
      return Number.isFinite(n) ? Math.min(range.max, Math.max(range.min, n)) : range.fallback;
    };
    return { cover: this.gifCover(), cutout: app.settings.gif_cutout === true, seconds: within(app.settings.gif_seconds, gifSeconds), speed: within(app.settings.gif_speed, gifSpeed) };
  }

  setGifSeconds(seconds: number, save: boolean) {
    app.settings.gif_seconds = Math.min(gifSeconds.max, Math.max(gifSeconds.min, Math.round(seconds * 10) / 10));
    if (save) app.saveSettings();
  }

  setGifSpeed(speed: number, save: boolean) {
    app.settings.gif_speed = Math.min(gifSpeed.max, Math.max(gifSpeed.min, Math.round(speed * 4) / 4));
    if (save) app.saveSettings();
  }

  toggleGifCutout() {
    app.settings.gif_cutout = app.settings.gif_cutout !== true;
    app.saveSettings();
  }

  openGifPicker(target: string) {
    if (this.isDrawLocked(target)) {
      toast('info', 'Quem está transmitindo não liberou GIFs para você nesta tela.');
      return;
    }
    if (!this.frames[target]) {
      toast('info', 'Assista à transmissão para mandar um GIF nela.');
      return;
    }
    this.moreMenu = null;
    this.filter_menu_stream = null;
    this.reaction_bar_stream = null;
    this.gifPlacing = null;
    extras.openProfileGifPicker({ target: 'screen', pick: (_url, gif) => this.pickScreenGif(target, gif) });
  }

  private gifCoolingDown(): boolean {
    if (performance.now() - this.lastGifSent >= screenGifCooldownMs) return false;
    toast('info', 'Espere alguns segundos para mandar outro GIF.');
    return true;
  }

  private pickScreenGif(target: string, gif: GifResult) {
    if (this.gifCoolingDown()) return;
    if (this.gifCover() >= 0.995) {
      this.sendScreenGif(target, gif, 0.5, 0.5);
      return;
    }
    if (this.laser_mode) {
      this.updateOwnLaser(this.laser_mode, null);
      this.laser_mode = null;
    }
    if (this.draw_mode) this.toggleDrawMode(this.draw_mode);
    this.gifPlacing = { target, gif };
    animating();
  }

  cancelGifPlacing() {
    this.gifPlacing = null;
    animating();
  }

  placeScreenGif(x: number, y: number) {
    const placing = this.gifPlacing;
    if (!placing) return;
    this.gifPlacing = null;
    this.sendScreenGif(placing.target, placing.gif, x, y);
  }

  private sendScreenGif(target: string, picked: GifResult, x: number, y: number) {
    const me = app.me();
    const room = app.watch_rooms[target] ?? app.selected?.id;
    if (!me || !room || this.gifCoolingDown()) return;
    this.lastGifSent = performance.now();
    const gif = chatGifOf(picked);
    const style = this.gifStyle();
    const at = { x: Math.round(Math.min(1, Math.max(0, x)) * 10000) / 10000, y: Math.round(Math.min(1, Math.max(0, y)) * 10000) / 10000 };
    this.spawnGif(target, me, gif, style, at, room);
    void invoke('room_signal', { room, payload: JSON.stringify({ type: 'stage.gif', target, gif, ...style, x: at.x, y: at.y }) }).catch(() => {});
  }

  private spawnGif(target: string, userId: string, gif: ChatGif, style: GifStyle, at: { x: number; y: number }, roomId: string) {
    const info = this.resolveStageUser(roomId, userId);
    if (app.sharing && target === app.me() && app.sharing_group === roomId && app.settings.show_screen_annotations) {
      void invoke('screen_gif_show', {
        monitor: this.sharing_monitor,
        user: userId,
        name: info.display_name,
        avatarVersion: info.avatar_version,
        url: gif.url,
        ...style,
        x: at.x,
        y: at.y,
        color: info.color,
        showLabel: app.settings.show_annotation_labels,
      }).catch(() => {});
    }
    if (!app.settings.show_stage_annotations) return;
    void gifClip(gif.url, style).then((clip) => {
      const [width, height] = clip ? [clip.width, clip.height] : [gif.width, gif.height];
      const ms = clipSpan(clip, style);
      if (width <= 0 || height <= 0) return;
      const now = Date.now();
      const kept = (this.stageGifs[target] ?? []).filter((g) => g.user_id !== userId && now - g.at < g.ms).slice(-3);
      const id = this.nextGifId++;
      this.stageGifs[target] = [...kept, { id, user_id: userId, display_name: info.display_name, url: gif.url, width, height, ...style, x: at.x, y: at.y, at: now, ms, plain: !clip }];
      this.scheduleGifSweep();
      animating();
    });
  }

  private scheduleGifSweep() {
    if (this.gifSweep) return;
    this.gifSweep = setTimeout(() => {
      this.gifSweep = null;
      const now = Date.now();
      for (const [target, list] of Object.entries(this.stageGifs)) {
        const alive = list.filter((g) => now - g.at < g.ms);
        if (alive.length === 0) delete this.stageGifs[target];
        else if (alive.length !== list.length) this.stageGifs[target] = alive;
      }
      if (Object.keys(this.stageGifs).length > 0) this.scheduleGifSweep();
    }, 200);
  }

  async printStream(id: string) {
    const frame = this.frames[id];
    const videoEl = frame instanceof MediaStream ? getVideoElement(id) : undefined;
    const image = frame instanceof ImageBitmap ? frame : videoEl && videoEl.readyState >= 2 && videoEl.videoWidth > 0 ? videoEl : null;
    if (!image) {
      toast('info', 'Ainda não há imagem para capturar.');
      return;
    }
    const [width, height] = image instanceof ImageBitmap ? [image.width, image.height] : [image.videoWidth, image.videoHeight];
    const canvas = new OffscreenCanvas(width, height);
    const cctx = canvas.getContext('2d');
    if (cctx) {
      const cssFilter = buildCssFilter(this.filterOf(id));
      if (cssFilter) cctx.filter = cssFilter;
      cctx.drawImage(image, 0, 0);
    }
    this.shutter = { id, at: performance.now() };
    const blob = await canvas.convertToBlob({ type: 'image/png' });
    const copied = await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]).then(() => true, () => false);
    if (app.chatRoom() && app.chatWritable()) {
      extras.attachBytes(new Uint8Array(await blob.arrayBuffer()), 'print da transmissão');
      toast('success', 'Print pronto para enviar no chat.');
    } else toast(copied ? 'success' : 'error', copied ? 'Print copiado. Cole com Ctrl+V.' : 'Não foi possível copiar o print.');
  }

  /** Shows `frame` on the tile of `user`, freeing the one it replaces. */
  setFrame(user: string, frame: Frame) {
    const old = this.frames[user];
    this.frames = { ...this.frames, [user]: frame };
    if (old instanceof ImageBitmap && old !== frame) old.close();
    app.frames_live = true;
  }

  removeFrame(user: string) {
    const old = this.frames[user];
    if (old === undefined) return;
    const { [user]: _gone, ...rest } = this.frames;
    this.frames = rest;
    if (old instanceof ImageBitmap) old.close();
    app.frames_live = Object.keys(rest).length > 0;
  }

  clearFrames() {
    for (const frame of Object.values(this.frames)) if (frame instanceof ImageBitmap) frame.close();
    this.frames = {};
    app.frames_live = false;
    this.stage_pings = {};
    this.stage_lasers = {};
    this.stage_drawings = {};
    this.laser_mode = null;
    this.draw_mode = null;
    this.active_own_stroke = null;
    this.pending_draw_pts = null;
    this.stream_zooms = {};
    const me = app.me();
    if (me) {
      delete this.stage_drawings[me];
      if (this.draw_mode === me) this.draw_mode = null;
    }
    void invoke('screen_ping_clear').catch(() => {});
  }

  /** The channel Rust sends a stream's video through: H.264 access units of a watched
   *  stream (decoded here with WebCodecs), or JPEG frames of the local preview. */
  private frameChannel(user: string, room: string | null, kind: 'h264' | 'jpeg'): Channel<VideoMessage> {
    // The viewer plays its own sound when its first frame decodes, the first time only
    // (the GPUI app's `!had_frames`); the room is told then too.
    let sounded = false;
    const sink = {
      frame: (bitmap: ImageBitmap) => {
        if (!app.watching.has(user)) return bitmap.close();
        this.countFrame(user, 0, 1);
        this.setFrame(user, bitmap);
      },
      // The first frame of every connection: Rust times a connection out without one.
      first: () => {
        if (kind !== 'h264' || !room) return;
        if (!sounded) {
          sounded = true;
          playSound('SomeoneStartedWatchingYourStream.mp3', app.settings);
        }
        void invoke('watch_ready', { room, user }).catch(() => {});
      },
    };
    this.decoders[user]?.close();
    const decoder = kind === 'h264' ? h264Decoder(user, sink) : jpegFrames(sink);
    this.decoders[user] = decoder;
    this.startStats();
    const counted: Decoder = {
      push: (data) => {
        this.countFrame(user, data.byteLength, 0);
        decoder.push(data);
      },
      reset: () => decoder.reset(),
      close: () => decoder.close()
    };
    return videoChannel(counted, () => app.watching.has(user));
  }

  private dropDecoder(user: string) {
    this.decoders[user]?.close();
    delete this.decoders[user];
  }

  // ------------------------------------------------------------------ animations

  /** The stage's share of `update_animations` (and `tick_chat`'s `dm_hidden_anim`). */
  step(dt: number) {
    const m = motionSpeed(app.settings);
    const on = (b: boolean) => (b ? 1 : 0);
    this.stream_menu_anim = approach(this.stream_menu_anim, on(this.stream_menu != null), 18, dt, m);
    this.stream_hover_anim = approach(
      this.stream_hover_anim,
      on((this.hovered_stream != null && !this.controlsIdle) || this.stream_menu != null || this.moreMenu != null),
      22,
      dt,
      m,
    );
    if (this.stream_hover_anim < 0.01 && this.hovered_stream == null) this.stream_hover_visual = null;
    const motion = this.focus_motion;
    if (motion && (m == null || ((performance.now() - motion.start) / 1000) * m >= FOCUS_SECONDS)) {
      this.focus_motion = null;
    }
    this.followDmChat();
    // A stage that appears (a stream starting) is already where the viewer left it.
    const cover = app.chat.dm_hidden ? 1 : 0;
    if (this.dmLive()) app.chat.dm_hidden_anim = approach(app.chat.dm_hidden_anim, cover, 14, dt, m);
    else app.chat.dm_hidden_anim = cover;

    const now = performance.now();
    let activeAnnotations = false;
    const pingDuration = pingDurationMsOf(app.settings.ping_duration);
    for (const [target, list] of Object.entries(this.stage_pings)) {
      const alive = list.filter((p) => now - p.at < pingDuration);
      if (alive.length === 0) {
        delete this.stage_pings[target];
      } else {
        if (alive.length !== list.length) this.stage_pings[target] = alive;
        activeAnnotations = true;
      }
    }
    for (const [key, laser] of Object.entries(this.stage_lasers)) {
      if (now - laser.updated >= STAGE_LASER_TTL_MS) {
        delete this.stage_lasers[key];
      } else {
        const cfg = laserTrailConfigOf(app.settings.laser_trail_length);
        laser.trail = laser.trail.filter((pt) => now - pt.at < cfg.durationMs);
        clampNormalizedTrail(laser.trail, cfg.maxNormLen, cfg.maxPoints);
        activeAnnotations = true;
      }
    }
    for (const list of Object.values(this.stage_drawings)) {
      for (const s of list) {
        if (!s.done) {
          if (now - s.updated >= 3000) s.done = true;
          else if (now - s.updated < 1400) activeAnnotations = true;
        }
        if (now - s.updated >= strokeLifetimeMs - strokeFadeMs) activeAnnotations = true;
      }
    }
    for (const [id, z] of Object.entries(this.stream_zooms)) {
      const ds = Math.abs(z.targetScale - z.scale);
      const dx = Math.abs(z.targetPanX - z.panX);
      const dy = Math.abs(z.targetPanY - z.panY);
      if (ds > 0.0005 || dx > 0.0002 || dy > 0.0002) {
        z.scale = approach(z.scale, z.targetScale, 24, dt, m);
        z.panX = approach(z.panX, z.targetPanX, 24, dt, m);
        z.panY = approach(z.panY, z.targetPanY, 24, dt, m);
        const maxPan = Math.max(0, 1 - 1 / Math.max(1, z.scale));
        z.panX = Math.min(maxPan, Math.max(0, z.panX));
        z.panY = Math.min(maxPan, Math.max(0, z.panY));
        activeAnnotations = true;
      } else if (z.targetScale <= 1.001) {
        delete this.stream_zooms[id];
      } else {
        z.scale = z.targetScale;
        z.panX = z.targetPanX;
        z.panY = z.targetPanY;
      }
    }
    if (activeAnnotations) animating();
  }

  /** The stream being pinned or unpinned, how far it has grown out of its place in the
   *  grid (0) towards the whole stage (1), overshooting a little, and how far along
   *  (0 to 1) the move is. */
  focusGrowth(fullscreen: boolean): [number, number, number] | null {
    const motion = this.focus_motion;
    if (!motion || fullscreen) return null;
    // Still the state it set out for.
    if ((this.focused === motion.id) !== motion.pin) return null;
    const index = app.streams.findIndex((s) => s.user_id === motion.id);
    if (index < 0) return null;
    const t = progress(motion.start, FOCUS_SECONDS, motionSpeed(app.settings));
    if (t >= 1) return null;
    const e = easeOutCubic(t);
    return [index, motion.pin ? e : 1 - e, t];
  }

  // ------------------------------------------------------------------ tiles

  /** The mouse came onto (`true`) or left a stream's tile. */
  hoverTile(id: string, hovered: boolean) {
    if (hovered) {
      if (this.stream_hover_visual !== id) this.stream_hover_anim = 0;
      this.hovered_stream = id;
      this.stream_hover_visual = id;
      this.pokeControls();
    } else if (this.hovered_stream === id) {
      this.hovered_stream = null;
    }
    animating();
  }

  /** The viewers of a stream in the open room. */
  viewersOf(id: string): number {
    const group = app.selected;
    const viewers = group ? app.room_viewers[group.id] : undefined;
    return viewers ? Object.values(viewers).filter((targets) => targets.includes(id)).length : 0;
  }

  viewerNames(id: string): string[] {
    const group = app.selected;
    const viewers = group ? app.room_viewers[group.id] : undefined;
    if (!viewers) return [];
    return Object.entries(viewers).filter(([, targets]) => targets.includes(id)).map(([viewer]) => app.displayName(viewer));
  }

  /** A tile's pin button. */
  togglePin(id: string) {
    const pin = this.focused !== id;
    this.focused = pin ? id : null;
    if (!app.fullscreen && app.streams.length > 1) {
      this.focus_motion = { id, pin, start: performance.now() };
    }
    if (pin) playSound('FixedAStream.mp3', app.settings);
    animating();
  }

  /** A tile's full screen button (also a double click on the video). */
  async toggleFullscreen() {
    const next = !app.fullscreen;
    app.fullscreen = next;
    app.fullscreenPending = true;
    this.moreMenu = null;
    this.pokeControls();
    animating();
    try {
      // A phone's app is full screen already: the stage just takes all of it.
      if (!app.mobile) {
        const wasMaximized = await invoke<boolean>('window_fullscreen', { on: next, maximize: !next && this.restoreMaximized });
        if (next) this.restoreMaximized = wasMaximized;
      }
    } catch (e) {
      app.fullscreen = !next;
      console.error('fullscreen', e);
    } finally {
      app.fullscreenPending = false;
      animating();
    }
  }

  /** "tela-cheia" shortcut: the pinned stream, or one with video, fills the window. */
  fullscreenShortcut() {
    const target = this.focused ?? Object.keys(this.frames)[0] ?? null;
    if (app.fullscreen || target) {
      if (!app.fullscreen) this.focused = target;
      void this.toggleFullscreen();
    }
  }

  /** Opens the stage where `user` is live (in the open group). */
  showStreamChannel(userId: string) {
    const group = app.selected;
    if (!group || isDm(group)) return;
    const stream = app.room_streams[group.id]?.find((s) => s.user_id === userId);
    const channel = stream ? streamChannelOf(group, stream) : null;
    if (channel && group.channels.some((c) => c.id === channel)) {
      this.stream_menu = null;
      app.chat.picker = null;
      app.openChannel(channel);
      this.updateWatchVisibility();
    } else if (channel) {
      // The channel list has not arrived yet: remember it for when it does.
      app.chat.stream_channel[group.id] = channel;
      app.showStage(true);
      app.refreshStreams();
    } else {
      app.showStage(true);
    }
  }

  // ------------------------------------------------------------------ volume menu

  openStreamMenu(id: string, x: number, y: number) {
    this.moreMenu = null;
    const [width, height, gap, edge] = [296, 250, 8, 8];
    const [vw, vh] = [app.viewport_w, app.viewport_h];
    const clamp = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo), hi);
    this.stream_menu_x = clamp(x + gap + width <= vw - edge ? x + gap : x - gap - width, edge, Math.max(vw - width - edge, edge));
    this.stream_menu_y = clamp(y + gap + height <= vh - edge ? y + gap : y - gap - height, edge, Math.max(vh - height - edge, edge));
    if (this.stream_menu !== id) this.stream_menu_anim = 0;
    this.stream_menu = id;
    animating();
  }

  closeStreamMenu() {
    this.stream_menu = null;
    this.volume_dragging = null;
    animating();
  }

  /** The tile's right click. */
  toggleStreamMenu(id: string, x: number, y: number) {
    if (this.stream_menu === id) this.stream_menu = null;
    else this.openStreamMenu(id, x, y);
    this.volume_dragging = null;
    animating();
  }

  volumeOf(user: string): number {
    return this.stream_volume_levels[user] ?? app.settings.stream_levels[user] ?? 100;
  }

  isMuted(user: string): boolean {
    return this.stream_muted[user] ?? app.settings.stream_silenced[user] ?? false;
  }

  /** What the player gets: 0 to 2 (the level over 100), 0 while muted. */
  private volumeValue(user: string): number {
    return this.isMuted(user) ? 0 : this.volumeOf(user) / 100;
  }

  private rememberVolume(user: string) {
    app.settings.stream_levels = { ...app.settings.stream_levels, [user]: this.volumeOf(user) };
    app.settings.stream_silenced = { ...app.settings.stream_silenced, [user]: this.isMuted(user) };
    if (this.levelSave) clearTimeout(this.levelSave);
    this.levelSave = setTimeout(() => app.saveSettings(), 600);
  }

  private sendVolume(user: string) {
    const viewer = this.rtcViewers[user];
    if (viewer) viewer.setVolume(this.volumeValue(user));
    else if (app.watching.has(user)) void invoke('watch_volume', { user, volume: this.volumeValue(user) }).catch(() => {});
  }

  setStreamVolume(user: string, level: number) {
    this.stream_volume_levels[user] = Math.min(Math.max(Math.round(level), 0), 200);
    this.rememberVolume(user);
    this.sendVolume(user);
  }

  /** The slider is 264 wide, 16 inside the menu's edge. */
  setVolumeFromCursor(user: string, cursorX: number) {
    this.setStreamVolume(user, ((cursorX - this.stream_menu_x - 16) / 264) * 200);
  }

  toggleStreamMute(user: string) {
    this.stream_muted[user] = !this.isMuted(user);
    this.rememberVolume(user);
    this.sendVolume(user);
  }

  /** The slider was pressed: follows the mouse until it is let go (`drag_to` / `end_drags`). */
  beginVolumeDrag(user: string, event: PointerEvent) {
    if (this.isMuted(user)) this.toggleStreamMute(user);
    this.volume_dragging = user;
    this.setVolumeFromCursor(user, event.clientX);
    this.drag_stop?.();
    const move = (e: PointerEvent) => this.setVolumeFromCursor(user, e.clientX);
    const stop = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', stop);
      removeEventListener('pointercancel', stop);
      this.volume_dragging = null;
      this.drag_stop = null;
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', stop);
    addEventListener('pointercancel', stop);
    this.drag_stop = stop;
  }

  // ------------------------------------------------------------------ watching

  private setWatching(user: string, on: boolean) {
    if (app.watching.has(user) === on) return;
    const next = new Set(app.watching);
    if (on) next.add(user);
    else next.delete(user);
    app.watching = next;
  }

  watchStream(userId: string) {
    if (app.watching.has(userId)) return;
    this.showStreamChannel(userId);
    if (app.sharing && app.me() === userId) {
      this.watchSelf(userId);
      return;
    }
    // The stream's own room: watching goes on when you open another one.
    const room =
      Object.entries(app.room_streams).find(([, streams]) => streams.some((s) => s.user_id === userId))?.[0] ??
      app.selected?.id;
    if (!room) return;
    app.watch_rooms[userId] = room;
    this.setWatching(userId, true);
    this.rtcViewers[userId]?.stop(true);
    this.watchingLive.delete(userId);
    let sounded = false;
    const viewer = createRtcViewer({
      room,
      user: userId,
      volume: this.volumeValue(userId),
      owner: 'main',
      onStream: (stream) => {
        if (this.rtcViewers[userId] !== viewer) return;
        if (stream) this.setFrame(userId, stream);
        else this.removeFrame(userId);
      },
      onFirstFrame: () => {
        if (this.rtcViewers[userId] !== viewer) return;
        if (!sounded) {
          sounded = true;
          playSound('SomeoneStartedWatchingYourStream.mp3', app.settings);
        }
        void invoke('watch_ready', { room, user: userId }).catch(() => {});
        if (!this.watchingLive.has(userId)) {
          this.watchingLive.add(userId);
          this.sayWatching();
        }
      },
      onEnded: (error) => {
        if (this.rtcViewers[userId] === viewer) this.watchEnded(userId, error);
      },
    });
    this.rtcViewers[userId] = viewer;
    this.startStats();
    this.updateWatchVisibility();
  }

  sayWatching(only?: string) {
    const rooms: Record<string, string[]> = {};
    for (const user of this.watchingLive) {
      const room = app.watch_rooms[user];
      if (room) (rooms[room] ??= []).push(user);
    }
    for (const room of only ? [only] : new Set([...Object.keys(rooms), ...this.watchingSaid])) {
      const targets = rooms[room] ?? [];
      if (!targets.length && !this.watchingSaid.has(room)) continue;
      void invoke('room_signal', { room, payload: JSON.stringify({ type: 'stream.watching', targets }) }).catch(() => {});
      if (targets.length) this.watchingSaid.add(room);
      else this.watchingSaid.delete(room);
    }
    const any = Object.keys(rooms).length > 0;
    if (any && !this.watchingTimer) this.watchingTimer = setInterval(() => this.sayWatching(), watchingEveryMs);
    if (!any && this.watchingTimer) {
      clearInterval(this.watchingTimer);
      this.watchingTimer = null;
    }
  }

  /** Mirrors the monitor being shared straight from a local capture: no network, no
   *  audio and practically no delay, so you see what the group sees. */
  watchSelf(userId: string) {
    const fps = FRAME_RATES[this.fps] ?? Math.min(Math.max(app.streams.find((s) => s.user_id === userId)?.fps ?? 30, 15), 60);
    this.setWatching(userId, true);
    const room = app.sharing_group ?? app.selected?.id;
    if (room) app.watch_rooms[userId] = room;
    void invoke('watch_self', {
      user: userId,
      monitor: this.sharing_monitor,
      fps,
      onFrame: this.frameChannel(userId, null, 'h264'),
    }).catch((e) => this.watchEnded(userId, String(e)));
    this.visible_bits[userId] = ON_STAGE;
    this.updateWatchVisibility();
  }

  restartSelfPreviewIfWatching() {
    const me = app.me();
    if (me && app.watching.has(me)) {
      this.watchSelf(me);
    }
  }

  /** `Message::Watching`: the thread of a watched stream ended (`error` when it failed). */
  watchEnded(user: string, error: string | null) {
    this.dropViewer(user, false);
    this.setWatching(user, false);
    delete app.watch_rooms[user];
    this.dropDecoder(user);
    this.removeFrame(user);
    delete this.visible_bits[user];
    delete this.frame_dims[user];
    delete this.stream_zooms[user];
    if (app.watching.size === 0) this.stopStats();
    if (error) app.error = error;
    app.loading = false;
  }

  private dropViewer(user: string, paused: boolean) {
    const viewer = this.rtcViewers[user];
    if (!viewer) return false;
    delete this.rtcViewers[user];
    this.watchingLive.delete(user);
    this.sayWatching();
    viewer.stop(paused);
    return true;
  }

  /** The main window was minimized, hidden to the tray or put in the background (and back). */
  setWindowHidden(hidden: boolean, immediate = false) {
    if (this.window_hidden === hidden && !immediate) return;
    this.window_hidden = hidden;
    this.updateWatchVisibility(immediate);
  }

  /** Tells each watching thread whether its stream is on screen right now. */
  updateWatchVisibility(immediate = false) {
    const group = app.selected;
    const open = group?.id ?? null;
    const onStageView = !!group && (isDm(group) || app.chat.stage_view);
    const pinned = this.focused && app.streams.some((s) => s.user_id === this.focused) ? this.focused : null;
    const pip = this.pip?.user_id ?? null;
    for (const [id, viewer] of Object.entries(this.rtcViewers)) {
      if (!app.watching.has(id)) continue;
      const here = (app.watch_rooms[id] ?? null) === open;
      const onStage = here && onStageView && app.streams.some((s) => s.user_id === id) && (pinned == null || pinned === id);
      viewer.setVisible(onStage && !this.window_hidden, immediate);
    }
    for (const id of Object.keys(this.visible_bits)) {
      if (!app.watching.has(id)) {
        delete this.visible_bits[id];
        continue;
      }
      const here = (app.watch_rooms[id] ?? null) === open;
      const onStage = here && onStageView && app.streams.some((s) => s.user_id === id) && (pinned == null || pinned === id);
      const bits = (onStage ? ON_STAGE : 0) | (pip === id ? IN_PIP : 0);
      if (bits !== this.visible_bits[id]) {
        this.visible_bits[id] = bits;
        void invoke('watch_visibility', { user: id, bits }).catch(() => {});
      }
    }
    const fastRooms = new Set<string>();
    if (app.sharing && app.sharing_group) fastRooms.add(app.sharing_group);
    for (const uid of app.watching) {
      const r = app.watch_rooms[uid];
      if (r) fastRooms.add(r);
    }
    for (const r of app.rooms) {
      const want = fastRooms.has(r);
      if (this.fast_poll_rooms[r] !== want) {
        this.fast_poll_rooms[r] = want;
        void invoke('room_fast_poll', { room: r, fast: want }).catch(() => {});
      }
    }
  }

  stopWatching(userId: string) {
    if (!this.dropViewer(userId, false)) void invoke('watch_stop', { user: userId }).catch(() => {});
    this.setWatching(userId, false);
    delete app.watch_rooms[userId];
    this.dropDecoder(userId);
    this.removeFrame(userId);
    delete this.visible_bits[userId];
    delete this.frame_dims[userId];
    if (app.watching.size === 0) this.stopStats();
    delete this.stage_pings[userId];
    for (const k of Object.keys(this.stage_lasers)) {
      if (k.startsWith(`${userId}:`)) delete this.stage_lasers[k];
    }
    if (this.laser_mode === userId) this.laser_mode = null;
    if (this.draw_mode === userId) {
      this.endOwnStroke(userId);
      this.draw_mode = null;
    }
    delete this.stream_zooms[userId];
    if (this.focused === userId) {
      this.focused = null;
      if (app.fullscreen) void this.toggleFullscreen();
    }
    if (this.stream_menu === userId) this.closeStreamMenu();
    if (this.moreMenu?.stream === userId) this.moreMenu = null;
    if (this.pipReturn === userId) this.pipReturn = null;
  }

  /** Logging out (`Message::LoggedOut`): every watch ends, and so does your own stream
   *  (waited for a moment, so the capture is released before the page starts over). */
  async stopAll() {
    this.closePip();
    for (const user of Object.keys(this.rtcViewers)) this.dropViewer(user, false);
    for (const user of [...app.watching]) this.stopWatching(user);
    const sharing = this.stream_stop;
    void invoke('streams_stop_all').catch(() => {});
    for (let i = 0; sharing && this.stream_stop && i < 60; i++) await new Promise((r) => setTimeout(r, 50));
  }

  // ------------------------------------------------------------------ private conversations

  /** The open private conversation has its stage up: someone there is live. */
  dmLive(): boolean {
    const group = app.selected;
    return (
      !!group &&
      isDm(group) &&
      (app.streams.length > 0 || (this.stream_stop && app.sharing_group === group.id))
    );
  }

  /** The stage of the open private conversation covers its chat. */
  dmChatHidden(): boolean {
    return app.chat.dm_hidden && this.dmLive();
  }

  /** Lets the stage of a private conversation cover its chat, or gives the chat back.
   *  The choice sticks for the next streams, until it is switched back. */
  toggleDmChat() {
    app.chat.dm_hidden = !app.chat.dm_hidden;
    app.chat.picker = null;
    app.chat.stick = true;
    this.followDmChat();
    animating();
  }

  /** The chat of a private conversation went under the stage or came back (also when a
   *  stream starts or ends): its unread count follows. */
  private followDmChat() {
    const hidden = this.dmChatHidden();
    if (hidden === this.dm_hidden_was) return;
    this.dm_hidden_was = hidden;
    if (!hidden) app.syncChatRoom();
  }

  // ------------------------------------------------------------------ sharing

  /** The share button and shortcut. */
  toggleShare() {
    if (app.loading) return;
    if (app.sharing) {
      if (this.stream_stop) {
        void invoke('share_stop').catch(() => {});
        app.loading = true;
        toast('info', 'Encerrando transmissão…');
      }
      return;
    }
    const channel = app.currentStreamChannel();
    if (channel && !app.canTalk(channel)) {
      toast('error', `Só alguns cargos podem transmitir em ${channel.name}.`);
      return;
    }
    app.share_open = !app.share_open;
    if (app.share_open) {
      app.settings_open = false;
      app.invite_menu_open = false;
      app.member_menu = null;
      this.stream_menu = null;
      this.refreshShareSources();
    }
    animating();
  }

  closeShare() {
    app.share_open = false;
    animating();
  }

  toggleAudioApp(name: string) {
    this.share_audio_mode = AUDIO_SELECTED;
    this.share_audio_selected = this.share_audio_selected.includes(name)
      ? this.share_audio_selected.filter((n) => n !== name)
      : [...this.share_audio_selected, name];
  }

  /** Apps whose sound the stream takes, `None` for the whole desktop mix. */
  private audioProcesses(): number[] | null {
    const apps = this.share_audio_apps;
    switch (this.share_audio_mode) {
      case AUDIO_NONE:
        return [];
      case AUDIO_DESKTOP:
        return null;
      case AUDIO_ALL_APPS:
        return apps.filter((a) => a.playing).flatMap((a) => a.process_ids);
      default:
        return apps.filter((a) => this.share_audio_selected.includes(a.name)).flatMap((a) => a.process_ids);
    }
  }

  /** How many apps' sound the chosen mode takes. */
  audioCount(): number {
    switch (this.share_audio_mode) {
      case AUDIO_SELECTED:
        return this.share_audio_apps.filter((a) => this.share_audio_selected.includes(a.name)).length;
      case AUDIO_ALL_APPS:
        return this.share_audio_apps.filter((a) => a.playing).length;
      default:
        return 0;
    }
  }

  /** The screen chosen, with its place in the list. */
  selectedMonitor(): [number, MonitorInfo] | null {
    const index = this.share_monitors.findIndex((m) => m.handle === this.share_monitor);
    return index < 0 ? null : [index, this.share_monitors[index]];
  }

  /** The start button works. */
  shareReady(): boolean {
    return (
      this.selectedMonitor() != null &&
      !app.loading &&
      !this.share_sources_loading &&
      this.share_error == null &&
      (this.share_audio_mode === AUDIO_NONE || this.share_audio_mode === AUDIO_DESKTOP || this.audioCount() > 0)
    );
  }

  /** What the dialog's choices start out as: the ones last used. */
  private initShare() {
    if (this.share_ready) return;
    this.share_ready = true;
    const s = app.settings;
    this.resolution = Math.min(s.share_resolution, 4);
    this.fps = Math.min(s.share_fps, 2);
    this.share_audio_mode = [0, 1, 2, 3].includes(s.share_audio) ? s.share_audio : AUDIO_DESKTOP;
  }

  refreshShareSources() {
    this.initShare();
    // The screens found last time show at once while they are looked up again.
    this.share_sources_loading = this.share_monitors.length === 0;
    this.share_error = null;
    // A fresh request prevents an older one from replacing newer choices.
    const request = ++this.share_request;
    const events = new Channel<ShareSourceEvent>();
    events.onmessage = (event) => {
      if (request === this.share_request) this.shareSourceEvent(event);
    };
    void invoke('share_sources', { onEvent: events }).catch((e) => {
      if (request !== this.share_request) return;
      this.share_sources_loading = false;
      this.share_error = String(e);
    });
  }

  /** The dialog closed for good: the lookup stops (`poll_share_sources`'s first lines). */
  cancelShareSources() {
    if (this.share_request === 0) return;
    this.share_request = 0;
    void invoke('share_sources_cancel').catch(() => {});
  }

  /** `poll_share_sources`: takes what was looked up for the share dialog. */
  private shareSourceEvent(event: ShareSourceEvent) {
    switch (event.kind) {
      case 'monitors': {
        this.share_sources_loading = false;
        const monitors = event.monitors;
        // Previews of screens that are gone.
        const previews = { ...this.share_previews };
        for (const key of Object.keys(previews)) {
          if (!monitors.some((m) => m.handle === Number(key))) delete previews[Number(key)];
        }
        this.share_previews = previews;
        if (!monitors.some((m) => m.handle === this.share_monitor)) {
          const last = monitors.find((m) => m.name === app.settings.last_share_monitor);
          this.share_monitor = (last ?? monitors.find((m) => m.primary) ?? monitors[0])?.handle ?? 0;
        }
        this.share_monitors = monitors;
        break;
      }
      case 'monitors_error':
        this.share_sources_loading = false;
        this.share_error = event.error;
        break;
      case 'apps':
        this.share_audio_selected = this.share_audio_selected.filter((name) => event.apps.some((a) => a.name === name));
        this.share_audio_apps = event.apps;
        break;
      case 'preview': {
        // A failed new picture keeps the one from before.
        const failed = !event.image;
        if (failed && 'ok' in (this.share_previews[event.handle] ?? {})) break;
        this.share_previews = {
          ...this.share_previews,
          [event.handle]: event.image ? { ok: event.image } : { err: event.error ?? 'erro desconhecido' },
        };
        break;
      }
    }
    animating();
  }

  startShare() {
    if (app.loading || app.sharing) return;
    const group = app.selected;
    const user = app.user;
    if (!group || !user) return;
    const [width, height] = SIZES[this.resolution];
    const fps = FRAME_RATES[this.fps];
    const audioProcesses = this.audioProcesses();
    const monitor = this.share_monitors.some((m) => m.handle === this.share_monitor)
      ? this.share_monitor
      : ((this.share_monitors.find((m) => m.primary) ?? this.share_monitors[0])?.handle ?? 0);
    if (monitor === 0) {
      toast('error', 'Nenhum monitor disponível.');
      return;
    }
    const channelId = app.currentStreamChannel()?.id ?? null;
    this.stream_stop = true;
    this.share_audio_muted = false;
    app.sharing_group = group.id;
    app.sharing_channel = channelId;
    this.sharing_monitor = monitor;
    app.loading = true;
    app.share_open = false;
    app.settings.last_share_monitor = this.share_monitors.find((m) => m.handle === monitor)?.name ?? null;
    app.settings.share_resolution = this.resolution;
    app.settings.share_fps = this.fps;
    app.settings.share_audio = this.share_audio_mode;
    app.saveSettings();
    if (channelId) {
      this.stream_menu = null;
      app.chat.picker = null;
      app.openChannel(channelId);
      this.updateWatchVisibility();
    } else if (!isDm(group)) {
      app.showStage(true);
    }
    void invoke('share_start', {
      group: group.id,
      monitor,
      width,
      height,
      fps,
      audioProcesses,
      channelId,
      userId: user.id,
      displayName: user.display_name,
    }).catch((e) => this.shareFailed(String(e)));
    animating();
  }

  private sendLiveAudioConfig() {
    const modeName =
      this.share_audio_mode === AUDIO_NONE
        ? 'none'
        : this.share_audio_mode === AUDIO_DESKTOP
          ? 'desktop'
          : this.share_audio_mode === AUDIO_ALL_APPS
            ? 'all_apps'
            : 'selected';
    const pids = this.audioProcesses() ?? [];
    void invoke('share_reconfigure_audio', { mode: modeName, pids }).catch(() => {});
  }

  setLiveResolution(resIdx: number) {
    const idx = Math.min(Math.max(resIdx, 0), SIZES.length - 1);
    this.resolution = idx;
    app.settings.share_resolution = idx;
    app.saveSettings();
    if (app.sharing) {
      const [width, height] = SIZES[this.resolution];
      const fps = FRAME_RATES[this.fps] ?? 30;
      void invoke('share_reconfigure_video', { monitor: this.sharing_monitor, width, height, fps }).catch(() => {});
    }
  }

  setLiveFps(fpsIdx: number) {
    const idx = Math.min(Math.max(fpsIdx, 0), FRAME_RATES.length - 1);
    this.fps = idx;
    app.settings.share_fps = idx;
    app.saveSettings();
    if (app.sharing) {
      const [width, height] = SIZES[this.resolution] ?? SIZES[2];
      const fps = FRAME_RATES[this.fps];
      void invoke('share_reconfigure_video', { monitor: this.sharing_monitor, width, height, fps }).catch(() => {});
      this.restartSelfPreviewIfWatching();
    }
  }

  setLiveAudioMode(mode: number) {
    this.share_audio_mode = mode;
    app.settings.share_audio = mode;
    app.saveSettings();
    if (app.sharing) {
      if (mode !== AUDIO_NONE) this.share_audio_muted = false;
      void invoke('share_set_muted', { muted: this.share_audio_muted }).catch(() => {});
      this.sendLiveAudioConfig();
    }
  }

  toggleLiveAudioMute() {
    if (!app.sharing) return;
    if (this.share_audio_mode === AUDIO_NONE) {
      this.setLiveAudioMode(AUDIO_DESKTOP);
      return;
    }
    this.share_audio_muted = !this.share_audio_muted;
    void invoke('share_set_muted', { muted: this.share_audio_muted }).catch(() => {});
  }

  openLiveShareModal() {
    if (!app.sharing) return;
    this.share_monitor = this.sharing_monitor;
    app.share_open = true;
    app.settings_open = false;
    app.invite_menu_open = false;
    app.member_menu = null;
    this.stream_menu = null;
    this.refreshShareSources();
    animating();
  }

  applyLiveShareModal() {
    if (!app.sharing) {
      this.startShare();
      return;
    }
    const monitor = this.share_monitors.some((m) => m.handle === this.share_monitor) ? this.share_monitor : this.sharing_monitor;
    const monitorChanged = monitor !== 0 && monitor !== this.sharing_monitor;
    if (monitor !== 0) {
      this.sharing_monitor = monitor;
      app.settings.last_share_monitor = this.share_monitors.find((m) => m.handle === monitor)?.name ?? null;
    }
    if (monitorChanged) {
      this.clearScreenAnnotations();
      const me = app.me();
      if (me) this.clearAllDrawings(me, false);
    }
    app.settings.share_resolution = this.resolution;
    app.settings.share_fps = this.fps;
    app.settings.share_audio = this.share_audio_mode;
    app.saveSettings();
    if (this.share_audio_mode !== AUDIO_NONE) this.share_audio_muted = false;
    const [width, height] = SIZES[this.resolution] ?? SIZES[2];
    const fps = FRAME_RATES[this.fps] ?? 30;
    void invoke('share_reconfigure_video', { monitor: this.sharing_monitor, width, height, fps }).catch(() => {});
    void invoke('share_set_muted', { muted: this.share_audio_muted }).catch(() => {});
    this.sendLiveAudioConfig();
    this.restartSelfPreviewIfWatching();
    app.share_open = false;
    toast('success', 'Transmissão atualizada ao vivo.');
    animating();
  }

  /** `Message::Stream(Ok(stream))`: our stream went live (or updated live). */
  shareStarted(stream: StreamInfo) {
    const wasSharing = app.sharing;
    app.loading = false;
    // The room we started in, even if another one is open by now.
    const room = app.sharing_group;
    if (room) {
      app.room_streams[room] = [...(app.room_streams[room] ?? []).filter((v) => v.user_id !== stream.user_id), stream];
      app.refreshStreams();
    }
    app.sharing = true;
    this.sendDrawAccess();
    if (!wasSharing) {
      toast('success', 'Você está ao vivo! Sua tela está sendo compartilhada.');
      playSound('ScreenShareStarted.mp3', app.settings);
    }
    animating();
  }

  /** `Message::Stream(Err(e))`: it could not start. */
  shareFailed(error: string) {
    app.loading = false;
    app.sharing = false;
    this.stream_stop = false;
    this.share_audio_muted = false;
    app.sharing_group = null;
    app.sharing_channel = null;
    const me = app.me();
    if (me) {
      delete this.stage_drawings[me];
      if (this.draw_mode === me) this.draw_mode = null;
    }
    void invoke('screen_ping_clear').catch(() => {});
    this.updateWatchVisibility();
    app.error = error;
    animating();
  }

  /** `Message::StreamStopped`: our stream ended (`error` when it broke). */
  shareStopped(error: string | null) {
    app.loading = false;
    const me = app.me();
    if (me && app.watching.has(me)) {
      void invoke('watch_stop', { user: me }).catch(() => {});
      this.setWatching(me, false);
      this.dropDecoder(me);
    }
    app.sharing = false;
    this.stream_stop = false;
    this.share_audio_muted = false;
    app.sharing_group = null;
    app.sharing_channel = null;
    if (me) {
      for (const room of Object.keys(app.room_streams)) {
        app.room_streams[room] = app.room_streams[room].filter((s) => s.user_id !== me);
      }
      app.streams = app.streams.filter((s) => s.user_id !== me);
      this.removeFrame(me);
      delete this.stage_drawings[me];
      if (this.draw_mode === me) this.draw_mode = null;
    }
    void invoke('screen_ping_clear').catch(() => {});
    if (error) toast('error', `Transmissão encerrada: ${error}`);
    else toast('info', 'Transmissão encerrada.');
    animating();
  }

  // ------------------------------------------------------------------ picture-in-picture

  pipUser(): string | null {
    return this.pip?.user_id ?? null;
  }

  /** Opens the stream of `userId` in picture-in-picture, or closes it if it is there. */
  async togglePip(userId: string) {
    if (this.pip_opening) return;
    this.pipReturn = null;
    const old = this.pip;
    if (old) {
      this.closePip();
      this.updateWatchVisibility();
      if (old.user_id === userId) return;
    }
    this.pip_opening = true;
    try {
      await this.openPip(userId);
    } finally {
      this.pip_opening = false;
    }
  }

  /** Closes the picture-in-picture window (if any) and lets go of its frames. */
  private closePip() {
    const old = this.pip;
    if (!old) return;
    this.pip = null;
    this.pipUnlisten.forEach((u) => void u.then((fn) => fn()).catch(() => {}));
    this.pipUnlisten = [];
    void old.window.close().catch(() => {});
    void invoke('pip_release', { user: old.user_id }).catch(() => {});
  }

  private async savedPipBounds(): Promise<PipBounds | null> {
    try {
      const saved = JSON.parse(localStorage.getItem(pipBoundsKey) ?? 'null') as PipBounds | null;
      if (!saved || ![saved.x, saved.y, saved.width, saved.height].every(Number.isFinite)) return null;
      if (saved.width < 160 || saved.height < 90) return null;
      const monitors = await availableMonitors();
      const visible = monitors.some((m) => {
        const w = Math.min(saved.x + saved.width, m.position.x + m.size.width) - Math.max(saved.x, m.position.x);
        const h = Math.min(saved.y + saved.height, m.position.y + m.size.height) - Math.max(saved.y, m.position.y);
        return w >= 120 && h >= 60;
      });
      return visible ? saved : null;
    } catch {
      return null;
    }
  }

  private notePipBounds(window: WebviewWindow, change: Partial<PipBounds>) {
    if (this.pip?.window !== window || !this.pipBounds) return;
    if ((change.x ?? 0) <= -30000 || (change.width ?? 160) < 100) return;
    this.pipBounds = { ...this.pipBounds, ...change };
    if (performance.now() - this.pipOpenedAt < 600) return;
    if (this.pipBoundsSave) clearTimeout(this.pipBoundsSave);
    this.pipBoundsSave = setTimeout(() => {
      this.pipBoundsSave = null;
      try {
        localStorage.setItem(pipBoundsKey, JSON.stringify(this.pipBounds));
      } catch {}
    }, 300);
  }

  private streamOnStage(userId: string): boolean {
    const group = app.selected;
    if (!group || app.watch_rooms[userId] !== group.id) return false;
    return (isDm(group) || app.chat.stage_view) && app.streams.some((s) => s.user_id === userId);
  }

  windowFocused() {
    const pip = this.pip;
    if (!pip || this.pip_opening || performance.now() - this.pipOpenedAt < 1200) return;
    if (!this.streamOnStage(pip.user_id)) return;
    this.closePip();
    this.pipReturn = pip.user_id;
    this.updateWatchVisibility();
  }

  pipWaiting(): boolean {
    return this.pipReturn != null && !this.pip;
  }

  windowHidden() {
    const user = this.pipReturn;
    if (!user || this.pip || this.pip_opening) return;
    if (!app.watching.has(user)) {
      this.pipReturn = null;
      return;
    }
    this.pip_opening = true;
    void this.openPip(user).finally(() => (this.pip_opening = false));
  }

  private async openPip(userId: string) {
    const name =
      Object.values(app.room_streams).flat().find((s) => s.user_id === userId)?.display_name ?? 'Transmissão';
    // Bottom-right corner of the main screen, above the taskbar.
    let [width, height] = [420, 236];
    let x = 1280 - width - 24;
    let y = 800 - height - 72;
    const monitor = await primaryMonitor().catch(() => null);
    const scale = monitor?.scaleFactor || 1;
    if (monitor) {
      x = (monitor.position.x + monitor.size.width) / scale - width - 24;
      y = (monitor.position.y + monitor.size.height) / scale - height - 72;
    }
    const saved = await this.savedPipBounds();
    if (saved) [x, y, width, height] = [saved.x / scale, saved.y / scale, saved.width / scale, saved.height / scale];
    // Stopped being watched while the screen was looked up.
    if (!app.watching.has(userId)) return;
    // Its own label every time, so one still closing never blocks the next (the
    // capabilities cover `pip-*`).
    const room = app.watch_rooms[userId] ?? '';
    const window = new WebviewWindow(`pip-${++this.pip_count}`, {
      url: `index.html?pip=${encodeURIComponent(userId)}&room=${encodeURIComponent(room)}${userId === app.me() ? '&self=1' : ''}`,
      title: `${name} · Telinha`,
      width,
      height,
      minWidth: 240,
      minHeight: 135,
      x,
      y,
      decorations: false,
      alwaysOnTop: true,
      resizable: true,
      minimizable: false,
      maximizable: false,
      focus: false,
    });
    this.pip = { user_id: userId, window };
    this.pipOpenedAt = performance.now();
    this.pipBounds = { x: Math.round(x * scale), y: Math.round(y * scale), width: Math.round(width * scale), height: Math.round(height * scale) };
    this.pipUnlisten = [
      window.listen<{ x: number; y: number }>('tauri://move', ({ payload }) => this.notePipBounds(window, { x: payload.x, y: payload.y })),
      window.listen<{ width: number; height: number }>('tauri://resize', ({ payload }) => this.notePipBounds(window, { width: payload.width, height: payload.height })),
    ];
    void window.once('tauri://error', (e) => {
      if (this.pip?.window === window) this.closePip();
      this.updateWatchVisibility();
      toast('error', `Não foi possível destacar a tela: ${String((e as { payload?: unknown }).payload ?? '')}`);
    });
    // Closed from its own buttons or by Windows (Alt+F4): forget it.
    void window.once('tauri://destroyed', () => {
      if (this.pip?.window === window) {
        this.closePip();
        this.updateWatchVisibility();
      }
    });
    this.updateWatchVisibility();
  }

  /** "Voltar para o app": opens the stream's room on its stage. */
  bringStreamBack(userId: string) {
    this.closePip();
    this.pipReturn = userId;
    const room = app.watch_rooms[userId];
    if (room) {
      if (app.selected?.id !== room) app.selectGroup(room);
      this.showStreamChannel(userId);
    }
    this.updateWatchVisibility();
  }

  // ------------------------------------------------------------------ stage ping & laser

  /** Current visual zoom scale of `target` (`1` when unzoomed). */
  zoomScale(target: string): number {
    return this.stream_zooms[target]?.scale ?? 1;
  }

  /** Resets local zoom on `target` smoothly back to `1x`. */
  resetZoom(target: string) {
    const z = this.stream_zooms[target];
    if (!z) return;
    z.targetScale = 1;
    z.targetPanX = 0;
    z.targetPanY = 0;
    animating();
  }

  /** Zooms `target` in or out anchored at normalized fitted-box coordinates `(fx, fy)` in `[0..1]`. */
  zoomAt(target: string, deltaY: number, fx: number, fy: number) {
    const cur = this.stream_zooms[target] ?? {
      scale: 1,
      targetScale: 1,
      panX: 0,
      panY: 0,
      targetPanX: 0,
      targetPanY: 0,
    };
    const clampedFx = Math.min(1, Math.max(0, fx));
    const clampedFy = Math.min(1, Math.max(0, fy));
    // Video coordinate currently under the cursor (using the current target so rapid wheel ticks accumulate seamlessly)
    const vx = cur.targetPanX + clampedFx / cur.targetScale;
    const vy = cur.targetPanY + clampedFy / cur.targetScale;

    // Exponential zoom factor so trackpads and mouse wheels both feel natural and seamless
    const factor = Math.exp(-deltaY * 0.0018);
    let nextScale = Math.min(STREAM_ZOOM_MAX, Math.max(STREAM_ZOOM_MIN, cur.targetScale * factor));
    if (nextScale < 1.03 && deltaY > 0) nextScale = 1;

    if (nextScale <= 1) {
      if (this.stream_zooms[target]) {
        this.stream_zooms[target].targetScale = 1;
        this.stream_zooms[target].targetPanX = 0;
        this.stream_zooms[target].targetPanY = 0;
        animating();
      }
      return;
    }

    const maxPan = Math.max(0, 1 - 1 / nextScale);
    const nextPanX = Math.min(maxPan, Math.max(0, vx - clampedFx / nextScale));
    const nextPanY = Math.min(maxPan, Math.max(0, vy - clampedFy / nextScale));

    if (!this.stream_zooms[target]) {
      this.stream_zooms[target] = {
        scale: cur.scale,
        targetScale: nextScale,
        panX: cur.panX,
        panY: cur.panY,
        targetPanX: nextPanX,
        targetPanY: nextPanY,
      };
    } else {
      const z = this.stream_zooms[target];
      z.targetScale = nextScale;
      z.targetPanX = nextPanX;
      z.targetPanY = nextPanY;
    }
    animating();
  }

  pinchZoom(target: string, factor: number, fx: number, fy: number, pfx: number, pfy: number) {
    const cur = this.stream_zooms[target];
    const scale = cur?.targetScale ?? 1;
    const next = Math.min(STREAM_ZOOM_MAX, Math.max(STREAM_ZOOM_MIN, scale * factor));
    const maxPan = Math.max(0, 1 - 1 / next);
    const panX = Math.min(maxPan, Math.max(0, (cur?.targetPanX ?? 0) + pfx / scale - fx / next));
    const panY = Math.min(maxPan, Math.max(0, (cur?.targetPanY ?? 0) + pfy / scale - fy / next));
    this.stream_zooms[target] = { scale: next, targetScale: next, panX, panY, targetPanX: panX, targetPanY: panY };
    animating();
  }

  settleZoom(target: string) {
    const z = this.stream_zooms[target];
    if (z && z.targetScale < 1.06) this.resetZoom(target);
  }

  /** Pans an already-zoomed stream by `(dfx, dfy)` in normalized fitted-box units. */
  panZoom(target: string, dfx: number, dfy: number) {
    const z = this.stream_zooms[target];
    if (!z || z.targetScale <= 1.001) return;
    const maxPan = Math.max(0, 1 - 1 / z.targetScale);
    z.targetPanX = Math.min(maxPan, Math.max(0, z.targetPanX - dfx / z.targetScale));
    z.targetPanY = Math.min(maxPan, Math.max(0, z.targetPanY - dfy / z.targetScale));
    z.panX = z.targetPanX;
    z.panY = z.targetPanY;
    animating();
  }

  clearScreenAnnotations() {
    void invoke('screen_ping_clear').catch(() => {});
  }

  toggleScreenAnnotations() {
    const on = !app.settings.show_screen_annotations;
    app.settings.show_screen_annotations = on;
    if (on) this.syncScreenDrawings();
    else this.clearScreenAnnotations();
    app.saveSettings();
    toast('info', on ? 'Desenhos e GIFs ligados na sua tela.' : 'Desenhos e GIFs desligados na sua tela.');
  }

  runHotkey(id: string) {
    if (id === 'limpar-tela') this.clearDrawingsOnSharedScreen();
    else if (id === 'anotacoes-tela') this.toggleScreenAnnotations();
  }

  setHotkeys(bindings: [string, string][]) {
    void invoke<string[]>('hotkeys_set', { bindings }).then((failed) => {
      const taken = failed.map((id) => caps(keysOf(app.settings, id)).join('+')).join(' e ');
      if (taken && taken !== this.hotkeysWarned) toast('error', `${taken} já ${failed.length > 1 ? 'estão' : 'está'} em uso por outro programa: fora do Telinha não vai funcionar.`);
      this.hotkeysWarned = taken;
    }).catch(() => {});
  }

  /** Re-renders any active persistent strokes onto the sharer's physical monitor (e.g. after re-enabling screen annotations). */
  syncScreenDrawings() {
    const me = app.me();
    if (!app.sharing || !me || !app.settings.show_screen_annotations) return;
    const strokes = this.stage_drawings[me] ?? [];
    if (strokes.length === 0) return;
    const scale = annotationScaleOf(app.settings.annotation_size);
    for (const s of strokes) {
      if (s.pts.length === 0) continue;
      void invoke('screen_draw_update', {
        monitor: this.sharing_monitor,
        user: s.user_id,
        strokeId: s.stroke_id,
        pts: s.pts,
        color: s.color,
        width: s.width,
        scale,
      }).catch(() => {});
    }
  }

  private resolveStageUser(groupId: string, userId: string): {
    display_name: string;
    avatar_version: number;
    avatar_animated: boolean;
    color: number;
  } {
    const group = app.selected?.id === groupId ? app.selected : app.group_cache[groupId];
    const member = group?.members.find((m) => m.id === userId);
    if (member) {
      const color = member.name_color && member.name_color > 0 ? member.name_color : stageUserColor(member.display_name);
      return {
        display_name: member.display_name,
        avatar_version: member.avatar_version,
        avatar_animated: !!member.avatar_animated,
        color,
      };
    }
    if (app.user?.id === userId) {
      const u = app.user;
      const color = u.name_color && u.name_color > 0 ? u.name_color : stageUserColor(u.display_name);
      return {
        display_name: u.display_name,
        avatar_version: u.avatar_version,
        avatar_animated: !!u.avatar_animated,
        color,
      };
    }
    const friend = app.friend(userId)?.user;
    if (friend) {
      const color = friend.name_color && friend.name_color > 0 ? friend.name_color : stageUserColor(friend.display_name);
      return {
        display_name: friend.display_name,
        avatar_version: friend.avatar_version,
        avatar_animated: !!friend.avatar_animated,
        color,
      };
    }
    return {
      display_name: 'Alguém',
      avatar_version: 0,
      avatar_animated: false,
      color: app.palette.accent,
    };
  }

  /** Triggers a ping at normalized `(x, y)` on `target`'s stream.
   *  Multiple pings can be active concurrently on the stream and on the sharer's physical screen. */
  triggerPing(target: string, x: number, y: number) {
    const groupId = app.watch_rooms[target] ?? app.selected?.id;
    const me = app.me();
    if (!groupId || !me) return;
    const now = performance.now();
    if (now - this.last_ping_sent < STAGE_PING_COOLDOWN_MS) return;
    this.last_ping_sent = now;

    const cx = Math.min(1, Math.max(0, x));
    const cy = Math.min(1, Math.max(0, y));
    const info = this.resolveStageUser(groupId, me);
    const color = app.settings.annotation_color ?? info.color;
    const style = app.settings.ping_style ?? 0;
    const pingDuration = pingDurationMsOf(app.settings.ping_duration);
    const scale = annotationScaleOf(app.settings.annotation_size);

    if (app.settings.show_stage_annotations) {
      const list = (this.stage_pings[target] ?? []).filter((p) => now - p.at < pingDuration);
      if (list.length >= 16) list.shift();
      this.stage_pings[target] = [
        ...list,
        {
          id: this.next_ping_id++,
          user_id: me,
          display_name: info.display_name,
          avatar_version: info.avatar_version,
          avatar_animated: info.avatar_animated,
          color,
          style,
          x: cx,
          y: cy,
          at: now,
        },
      ];
      if (app.settings.ping_sound) playPingSound(app.settings);
    }
    if (app.sharing && target === me && app.settings.show_screen_annotations) {
      void invoke('screen_ping_trigger', {
        monitor: this.sharing_monitor,
        user: me,
        name: info.display_name,
        avatarVersion: info.avatar_version,
        x: cx,
        y: cy,
        color,
        style,
        scale,
        duration: pingDuration / 1000,
        showLabel: app.settings.show_annotation_labels,
      }).catch(() => {});
    }
    void invoke('room_signal', {
      room: groupId,
      payload: JSON.stringify({ type: 'stage.ping', target, x: cx, y: cy, color, style }),
    }).catch(() => {});
    animating();
  }

  /** Updates (or clears when `pos == null`) the viewer's own live laser pointer on `target`. */
  updateOwnLaser(target: string, pos: [number, number] | null) {
    const groupId = app.watch_rooms[target] ?? app.selected?.id;
    const me = app.me();
    if (!groupId || !me) return;
    const now = performance.now();
    const key = `${target}:${me}`;

    if (pos) {
      const cx = Math.min(1, Math.max(0, pos[0]));
      const cy = Math.min(1, Math.max(0, pos[1]));
      const info = this.resolveStageUser(groupId, me);
      const color = app.settings.annotation_color ?? info.color;
      const style = app.settings.laser_style ?? 0;
      const scale = annotationScaleOf(app.settings.annotation_size);
      const existing = this.stage_lasers[key];
      if (existing) {
        existing.x = cx;
        existing.y = cy;
        existing.color = color;
        existing.style = style;
        existing.updated = now;
        const last = existing.trail[existing.trail.length - 1];
        const trailCfg = laserTrailConfigOf(app.settings.laser_trail_length);
        if (!last || Math.hypot(cx - last.x, cy - last.y) >= 0.001) {
          existing.trail.push({ x: cx, y: cy, at: now });
          clampNormalizedTrail(existing.trail, trailCfg.maxNormLen, trailCfg.maxPoints);
        }
      } else {
        this.stage_lasers[key] = {
          user_id: me,
          display_name: info.display_name,
          avatar_version: info.avatar_version,
          avatar_animated: info.avatar_animated,
          color,
          style,
          x: cx,
          y: cy,
          trail: [{ x: cx, y: cy, at: now }],
          updated: now,
        };
      }
      const trailCfg2 = laserTrailConfigOf(app.settings.laser_trail_length);
      if (!this.pending_laser_pts || this.pending_laser_pts.target !== target) {
        this.pending_laser_pts = { target, pts: [[cx, cy]] };
      } else {
        const ppts = this.pending_laser_pts.pts;
        const plast = ppts[ppts.length - 1];
        if (!plast || Math.hypot(cx - plast[0], cy - plast[1]) >= 0.001) {
          ppts.push([cx, cy]);
          if (ppts.length > 24) ppts.shift();
        }
      }
      const prev = this.last_laser_sent;
      const shouldSend =
        !prev ||
        prev.target !== target ||
        (now - prev.at >= STAGE_LASER_SEND_MS && Math.hypot(cx - prev.x, cy - prev.y) >= 0.0008);
      if (app.sharing && target === me && app.settings.show_screen_annotations) {
        void invoke('screen_laser_update', {
          monitor: this.sharing_monitor,
          user: me,
          name: info.display_name,
          avatarVersion: info.avatar_version,
          x: cx,
          y: cy,
          pts: [[cx, cy]],
          color,
          style,
          scale,
          maxTrailPx: trailCfg2.maxScreenPx,
          trailDuration: trailCfg2.durationMs / 1000,
          showLabel: app.settings.show_annotation_labels,
        }).catch(() => {});
      }
      if (shouldSend) {
        const pts = (this.pending_laser_pts?.target === target && this.pending_laser_pts.pts.length > 0 ? this.pending_laser_pts.pts : [[cx, cy]]).map(([px, py]) => [Math.round(px * 10000) / 10000, Math.round(py * 10000) / 10000] as [number, number]);
        this.pending_laser_pts = { target, pts: [] };
        this.last_laser_sent = { target, x: cx, y: cy, at: now };
        void invoke('room_signal', {
          room: groupId,
          payload: JSON.stringify({ type: 'stage.laser', target, x: cx, y: cy, color, style, pts }),
        }).catch(() => {});
      }
      animating();
    } else {
      const had = key in this.stage_lasers;
      delete this.stage_lasers[key];
      const wasSending = this.last_laser_sent?.target === target;
      if (wasSending) this.last_laser_sent = null;
      if (this.pending_laser_pts?.target === target) this.pending_laser_pts = null;
      if (app.sharing && target === me) {
        void invoke('screen_laser_update', {
          monitor: this.sharing_monitor,
          user: me,
          x: null,
          y: null,
          color: 0,
        }).catch(() => {});
      }
      if (had || wasSending) {
        void invoke('room_signal', {
          room: groupId,
          payload: JSON.stringify({ type: 'stage.laser', target }),
        }).catch(() => {});
        animating();
      }
    }
  }

  /** Toggles hands-free laser pointer mode on a watched stream tile. */
  toggleLaserMode(target: string) {
    if (this.laser_mode === target) {
      this.laser_mode = null;
      this.updateOwnLaser(target, null);
    } else {
      if (this.draw_mode) {
        this.endOwnStroke(this.draw_mode);
        this.draw_mode = null;
      }
      if (this.laser_mode) this.updateOwnLaser(this.laser_mode, null);
      this.laser_mode = target;
    }
    animating();
  }

  // ------------------------------------------------------------------ persistent screen drawing

  /** Total persistent strokes currently on `target`. */
  drawingCount(target: string): number {
    return this.stage_drawings[target]?.length ?? 0;
  }

  /** Number of persistent strokes drawn by the current user on `target`. */
  ownDrawingCount(target: string): number {
    const me = app.me();
    if (!me) return 0;
    return (this.stage_drawings[target] ?? []).filter((s) => s.user_id === me).length;
  }

  /** Number of persistent strokes currently on the sharer's own live screen. */
  sharerDrawingCount(): number {
    const me = app.me();
    return app.sharing && me ? (this.stage_drawings[me]?.length ?? 0) : 0;
  }

  /** Active brush color for drawing on `target`. */
  effectiveDrawColor(target: string): number {
    if (this.draw_color !== null) return this.draw_color;
    if (app.settings.annotation_color !== null) return app.settings.annotation_color;
    const groupId = app.watch_rooms[target] ?? app.selected?.id ?? '';
    return this.resolveStageUser(groupId, app.me() ?? '').color;
  }

  setDrawColor(color: number | null) {
    this.draw_color = color;
    animating();
  }

  setDrawWidth(width: number) {
    this.draw_width = Math.min(2, Math.max(0, Math.round(width)));
    animating();
  }

  /** Whether viewer drawings are currently locked by `target` (the sharer themselves can still draw). */
  isDrawLocked(target: string): boolean {
    const me = app.me();
    return !!this.draw_locked[target] && me !== target && !(me && this.drawAllowed[target]?.includes(me));
  }

  drawAccess(): number {
    const mode = Number(app.settings.draw_access ?? 0);
    return mode === 1 || mode === 2 ? mode : 0;
  }

  drawAllowedList(): string[] {
    const list = app.settings.draw_allowed;
    return Array.isArray(list) ? list : [];
  }

  setDrawAccess(mode: number) {
    app.settings.draw_access = mode;
    app.saveSettings();
    this.sendDrawAccess();
    animating();
  }

  toggleDrawAllowed(userId: string) {
    const list = this.drawAllowedList();
    app.settings.draw_allowed = list.includes(userId) ? list.filter((u) => u !== userId) : [...list, userId].slice(-64);
    app.saveSettings();
    this.sendDrawAccess();
    animating();
  }

  private sendDrawAccess() {
    const me = app.me();
    const room = app.sharing_group;
    if (!app.sharing || !me || !room) return;
    const mode = this.drawAccess();
    const allowed = mode === 1 ? this.drawAllowedList() : [];
    if (mode === 0) {
      delete this.draw_locked[me];
      delete this.drawAllowed[me];
    } else {
      this.draw_locked[me] = true;
      this.drawAllowed[me] = allowed;
      this.dropLockedStrokes(me);
    }
    void invoke('room_signal', { room, payload: JSON.stringify({ type: 'stage.draw.lock', target: me, draw_locked: mode !== 0, allowed }) }).catch(() => {});
  }

  private dropLockedStrokes(target: string) {
    const list = this.stage_drawings[target];
    if (!list) return;
    const allowed = this.drawAllowed[target] ?? [];
    const kept = list.filter((s) => s.user_id === target || allowed.includes(s.user_id));
    if (kept.length === list.length) return;
    if (app.sharing && target === app.me()) {
      const dropped = new Set(list.filter((s) => s.user_id !== target && !allowed.includes(s.user_id)).map((s) => s.user_id));
      for (const user of dropped) void invoke('screen_draw_clear', { user, clearAll: false }).catch(() => {});
    }
    if (kept.length === 0) delete this.stage_drawings[target];
    else this.stage_drawings[target] = kept;
  }

  private watchStrokes() {
    if (this.strokeSweep) return;
    this.strokeSweep = setInterval(() => this.sweepStrokes(), 400);
  }

  private sweepStrokes() {
    const now = performance.now();
    const me = app.me();
    const held = this.active_own_stroke?.stroke_id;
    let left = 0;
    let fading = false;
    for (const [target, list] of Object.entries(this.stage_drawings)) {
      const expired = list.filter((s) => s.stroke_id !== held && now - s.updated >= strokeLifetimeMs);
      if (expired.length > 0) {
        if (app.sharing && target === me) {
          for (const s of expired) void invoke('screen_draw_clear', { user: s.user_id, strokeId: s.stroke_id, clearAll: false }).catch(() => {});
        }
        const kept = list.filter((s) => s.stroke_id === held || now - s.updated < strokeLifetimeMs);
        if (kept.length === 0) delete this.stage_drawings[target];
        else this.stage_drawings[target] = kept;
      }
      left += list.length - expired.length;
      if (list.some((s) => now - s.updated >= strokeLifetimeMs - strokeFadeMs)) fading = true;
    }
    if (left === 0 && this.strokeSweep) {
      clearInterval(this.strokeSweep);
      this.strokeSweep = null;
    }
    if (fading) animating();
  }

  toggleSharerDrawLock() {
    const locked = this.drawAccess() === 0;
    this.setDrawAccess(locked ? 2 : 0);
    toast('info', locked ? 'Desenhos e GIFs bloqueados na sua tela.' : 'Desenhos e GIFs liberados na sua tela.');
  }

  /** Toggles persistent freehand draw mode on a watched stream tile. */
  toggleDrawMode(target: string) {
    if (this.draw_mode === target) {
      this.endOwnStroke(target);
      this.draw_mode = null;
    } else {
      if (this.isDrawLocked(target)) {
        toast('info', 'Quem está transmitindo não liberou desenhos para você nesta tela.');
        return;
      }
      if (this.draw_mode) this.endOwnStroke(this.draw_mode);
      if (this.laser_mode) {
        this.updateOwnLaser(this.laser_mode, null);
        this.laser_mode = null;
      }
      this.draw_mode = target;
    }
    animating();
  }

  /** Begins a new persistent stroke at normalized `(x, y)` on `target`. */
  startOwnStroke(target: string, x: number, y: number) {
    const groupId = app.watch_rooms[target] ?? app.selected?.id;
    const me = app.me();
    if (!groupId || !me) return;
    if (this.active_own_stroke) this.endOwnStroke(this.active_own_stroke.target);

    const cx = Math.min(1, Math.max(0, x));
    const cy = Math.min(1, Math.max(0, y));
    const rx = Math.round(cx * 10000) / 10000;
    const ry = Math.round(cy * 10000) / 10000;
    const cleanUid = me.replace(/[^a-zA-Z0-9_-]/g, '').slice(0, 10) || 'u';
    const stroke_id = `${cleanUid}-${Date.now().toString(36)}-${(++this.stroke_seq).toString(36)}`;
    const info = this.resolveStageUser(groupId, me);
    const color = this.effectiveDrawColor(target);
    const width = this.draw_width;
    const scale = annotationScaleOf(app.settings.annotation_size);
    const now = performance.now();

    const list = [...(this.stage_drawings[target] ?? [])];
    if (list.length >= MAX_STAGE_STROKES) list.shift();
    list.push({
      stroke_id,
      user_id: me,
      display_name: info.display_name,
      avatar_version: info.avatar_version,
      color,
      width,
      pts: [[rx, ry]],
      done: false,
      updated: now,
    });
    this.stage_drawings[target] = list;
    this.watchStrokes();

    this.active_own_stroke = { target, stroke_id, color, width };
    this.pending_draw_pts = { target, stroke_id, pts: [] };
    this.last_draw_sent = now;

    if (app.sharing && target === me && app.settings.show_screen_annotations) {
      void invoke('screen_draw_update', {
        monitor: this.sharing_monitor,
        user: me,
        strokeId: stroke_id,
        pts: [[rx, ry]],
        color,
        width,
        scale,
      }).catch(() => {});
    }

    void invoke('room_signal', {
      room: groupId,
      payload: JSON.stringify({
        type: 'stage.draw',
        target,
        stroke_id,
        pts: [[rx, ry]],
        color,
        width,
      }),
    }).catch(() => {});
    animating();
  }

  /** Appends a normalized point `(x, y)` to the viewer's active stroke on `target`. */
  appendOwnStroke(target: string, x: number, y: number) {
    const active = this.active_own_stroke;
    if (!active || active.target !== target) return;
    const groupId = app.watch_rooms[target] ?? app.selected?.id;
    const me = app.me();
    if (!groupId || !me) return;

    const list = this.stage_drawings[target];
    const stroke = list?.find((s) => s.stroke_id === active.stroke_id);
    if (!stroke) return;

    const cx = Math.min(1, Math.max(0, x));
    const cy = Math.min(1, Math.max(0, y));
    const rx = Math.round(cx * 10000) / 10000;
    const ry = Math.round(cy * 10000) / 10000;
    const last = stroke.pts[stroke.pts.length - 1];
    if (last && Math.hypot(rx - last[0], ry - last[1]) < 0.0006) return;

    // Seamless continuation if a single continuous scribble exceeds MAX_STROKE_PTS
    if (stroke.pts.length >= MAX_STROKE_PTS) {
      this.endOwnStroke(target);
      this.startOwnStroke(target, rx, ry);
      return;
    }

    const now = performance.now();
    stroke.pts.push([rx, ry]);
    stroke.updated = now;

    if (app.sharing && target === me && app.settings.show_screen_annotations) {
      const scale = annotationScaleOf(app.settings.annotation_size);
      void invoke('screen_draw_update', {
        monitor: this.sharing_monitor,
        user: me,
        strokeId: active.stroke_id,
        pts: [[rx, ry]],
        color: active.color,
        width: active.width,
        scale,
      }).catch(() => {});
    }

    if (!this.pending_draw_pts || this.pending_draw_pts.stroke_id !== active.stroke_id) {
      this.pending_draw_pts = { target, stroke_id: active.stroke_id, pts: [[rx, ry]] };
    } else {
      this.pending_draw_pts.pts.push([rx, ry]);
    }

    if (now - this.last_draw_sent >= STAGE_DRAW_SEND_MS || this.pending_draw_pts.pts.length >= 28) {
      const pts = this.pending_draw_pts.pts.splice(0, 64);
      this.last_draw_sent = now;
      if (pts.length > 0) {
        void invoke('room_signal', {
          room: groupId,
          payload: JSON.stringify({
            type: 'stage.draw',
            target,
            stroke_id: active.stroke_id,
            pts,
            color: active.color,
            width: active.width,
          }),
        }).catch(() => {});
      }
    }
    animating();
  }

  /** Completes the viewer's active stroke and flushes any remaining buffered points. */
  endOwnStroke(target?: string) {
    const active = this.active_own_stroke;
    if (!active || (target && active.target !== target)) return;
    this.active_own_stroke = null;
    const pending = this.pending_draw_pts;
    this.pending_draw_pts = null;

    const list = this.stage_drawings[active.target];
    const stroke = list?.find((s) => s.stroke_id === active.stroke_id);
    if (stroke) {
      stroke.done = true;
      stroke.updated = performance.now();
    }

    const groupId = app.watch_rooms[active.target] ?? app.selected?.id;
    if (groupId) {
      const pts = pending?.stroke_id === active.stroke_id ? pending.pts.slice(0, 64) : [];
      void invoke('room_signal', {
        room: groupId,
        payload: JSON.stringify({
          type: 'stage.draw',
          target: active.target,
          stroke_id: active.stroke_id,
          ...(pts.length > 0 ? { pts } : {}),
          color: active.color,
          width: active.width,
          done: true,
        }),
      }).catch(() => {});
    }
    animating();
  }

  /** Undoes the viewer's most recent stroke on `target`. Returns true if a stroke was undone. */
  undoOwnDrawing(target: string): boolean {
    const me = app.me();
    if (!me) return false;
    if (this.active_own_stroke?.target === target) this.endOwnStroke(target);
    const list = this.stage_drawings[target];
    if (!list || list.length === 0) return false;
    let idx = -1;
    for (let i = list.length - 1; i >= 0; i--) {
      if (list[i].user_id === me) {
        idx = i;
        break;
      }
    }
    if (idx < 0) return false;
    const [removed] = list.splice(idx, 1);
    if (list.length === 0) delete this.stage_drawings[target];
    else this.stage_drawings[target] = [...list];

    if (app.sharing && target === me) {
      void invoke('screen_draw_clear', { user: me, strokeId: removed.stroke_id, clearAll: false }).catch(() => {});
    }
    const groupId = app.watch_rooms[target] ?? (target === me ? app.sharing_group : null) ?? app.selected?.id;
    if (groupId) {
      void invoke('room_signal', {
        room: groupId,
        payload: JSON.stringify({ type: 'stage.draw.clear', target, stroke_id: removed.stroke_id }),
      }).catch(() => {});
    }
    animating();
    return true;
  }

  /** Clears all strokes drawn by the current user on `target`. */
  clearOwnDrawings(target: string) {
    const me = app.me();
    if (!me) return;
    if (this.active_own_stroke?.target === target) this.endOwnStroke(target);
    const list = this.stage_drawings[target];
    if (list) {
      const rest = list.filter((s) => s.user_id !== me);
      if (rest.length === 0) delete this.stage_drawings[target];
      else this.stage_drawings[target] = rest;
    }
    if (app.sharing && target === me) {
      void invoke('screen_draw_clear', { user: me, clearAll: false }).catch(() => {});
    }
    const groupId = app.watch_rooms[target] ?? (target === me ? app.sharing_group : null) ?? app.selected?.id;
    if (groupId) {
      void invoke('room_signal', {
        room: groupId,
        payload: JSON.stringify({ type: 'stage.draw.clear', target }),
      }).catch(() => {});
    }
    animating();
  }

  /** Clears ALL strokes from everyone on `target` (only allowed when `target === me`, the screensharer!). */
  clearAllDrawings(target: string, notify = true) {
    const me = app.me();
    if (!me) return;
    if (target !== me) {
      this.clearOwnDrawings(target);
      return;
    }
    if (this.active_own_stroke?.target === target) this.endOwnStroke(target);
    const had = (this.stage_drawings[target]?.length ?? 0) > 0;
    delete this.stage_drawings[target];
    void invoke('screen_draw_clear', { clearAll: true }).catch(() => {});
    const groupId = app.sharing_group ?? app.watch_rooms[target] ?? app.selected?.id;
    if (groupId) {
      void invoke('room_signal', {
        room: groupId,
        payload: JSON.stringify({ type: 'stage.draw.clear', target, clear_all: true }),
      }).catch(() => {});
    }
    if (notify && had) toast('info', 'Desenhos da tela limpos.');
    animating();
  }

  /** Shortcut/StatusBar/Tray helper: clears all drawings on the sharer's screen (if sharing),
   *  or clears the viewer's own drawings on the currently focused/watched stream. */
  clearDrawingsOnSharedScreen() {
    const me = app.me();
    if (!me) return;
    if (app.sharing) {
      this.clearAllDrawings(me, false);
      this.clearScreenAnnotations();
      delete this.stageGifs[me];
      toast('info', 'Tela limpa.');
      return;
    }
    const target =
      this.draw_mode ??
      this.focused ??
      app.streams.find((s) => app.watching.has(s.user_id) && this.ownDrawingCount(s.user_id) > 0)?.user_id;
    if (target && this.ownDrawingCount(target) > 0) {
      this.clearOwnDrawings(target);
      toast('info', 'Seus desenhos foram apagados.');
    }
  }

  /** Handles live room events for stage pings, lasers, and stream/member stops. */
  handleRoomEvent(roomId: string, event: RoomEvent) {
    const me = app.me();
    switch (event.type) {
      case 'room.snapshot':
        this.sayWatching(roomId);
        return;
      case 'stage.ping': {
        const sender = event.user_id;
        const target = event.target;
        if (!sender || !target || event.x == null || event.y == null) return;
        if (sender === me) return;
        const cx = Math.min(1, Math.max(0, event.x));
        const cy = Math.min(1, Math.max(0, event.y));
        const info = this.resolveStageUser(roomId, sender);
        const color = typeof event.color === 'number' ? event.color : info.color;
        const style = typeof event.style === 'number' ? event.style : (app.settings.ping_style ?? 0);
        const pingDuration = pingDurationMsOf(app.settings.ping_duration);
        const scale = annotationScaleOf(app.settings.annotation_size);
        const onSharerScreen =
          app.sharing && target === me && app.sharing_group === roomId && app.settings.show_screen_annotations;
        if (onSharerScreen) {
          void invoke('screen_ping_trigger', {
            monitor: this.sharing_monitor,
            user: sender,
            name: info.display_name,
            avatarVersion: info.avatar_version,
            x: cx,
            y: cy,
            color,
            style,
            scale,
            duration: pingDuration / 1000,
            showLabel: app.settings.show_annotation_labels,
          }).catch(() => {});
        }
        const inRoom =
          (app.selected?.id === roomId || app.watch_rooms[target] === roomId) &&
          app.settings.show_stage_annotations;
        if (inRoom) {
          const now = performance.now();
          const list = (this.stage_pings[target] ?? []).filter((p) => now - p.at < pingDuration);
          if (list.length >= 16) list.shift();
          this.stage_pings[target] = [
            ...list,
            {
              id: this.next_ping_id++,
              user_id: sender,
              display_name: info.display_name,
              avatar_version: info.avatar_version,
              avatar_animated: info.avatar_animated,
              color,
              style,
              x: cx,
              y: cy,
              at: now,
            },
          ];
        }
        if (app.settings.ping_sound && (onSharerScreen || (inRoom && app.watching.has(target)))) {
          playPingSound(app.settings);
        }
        animating();
        break;
      }
      case 'stage.laser': {
        const sender = event.user_id;
        const target = event.target;
        if (!sender || !target || sender === me) return;
        const key = `${target}:${sender}`;
        const onSharerScreen =
          app.sharing && target === me && app.sharing_group === roomId && app.settings.show_screen_annotations;
        if (event.x != null && event.y != null) {
          const cx = Math.min(1, Math.max(0, event.x));
          const cy = Math.min(1, Math.max(0, event.y));
          const now = performance.now();
          const info = this.resolveStageUser(roomId, sender);
          const color = typeof event.color === 'number' ? event.color : info.color;
          const style = typeof event.style === 'number' ? event.style : (app.settings.laser_style ?? 0);
          const scale = annotationScaleOf(app.settings.annotation_size);
          const trailCfg = laserTrailConfigOf(app.settings.laser_trail_length);
          const incomingPts: [number, number][] =
            Array.isArray(event.pts) && event.pts.length > 0
              ? event.pts.map(([px, py]) => [Math.min(1, Math.max(0, px)), Math.min(1, Math.max(0, py))] as [number, number])
              : [[cx, cy]];
          if (onSharerScreen) {
            void invoke('screen_laser_update', {
              monitor: this.sharing_monitor,
              user: sender,
              name: info.display_name,
              avatarVersion: info.avatar_version,
              x: cx,
              y: cy,
              pts: incomingPts,
              color,
              style,
              scale,
              maxTrailPx: trailCfg.maxScreenPx,
              trailDuration: trailCfg.durationMs / 1000,
              showLabel: app.settings.show_annotation_labels,
            }).catch(() => {});
          }
          if (app.settings.show_stage_annotations) {
            const existing = this.stage_lasers[key];
            const spanMs = Math.min(20, incomingPts.length * 2.5);
            if (existing) {
              existing.x = cx;
              existing.y = cy;
              existing.display_name = info.display_name;
              existing.avatar_version = info.avatar_version;
              existing.avatar_animated = info.avatar_animated;
              existing.color = color;
              existing.style = style;
              existing.updated = now;
              for (let i = 0; i < incomingPts.length; i++) {
                const [px, py] = incomingPts[i];
                const ptAt = now - ((incomingPts.length - 1 - i) / Math.max(1, incomingPts.length - 1)) * spanMs;
                const last = existing.trail[existing.trail.length - 1];
                if (!last || Math.hypot(px - last.x, py - last.y) >= 0.001) {
                  existing.trail.push({ x: px, y: py, at: ptAt });
                }
              }
              clampNormalizedTrail(existing.trail, trailCfg.maxNormLen, trailCfg.maxPoints);
            } else {
              const trail = incomingPts.map(([px, py], i) => ({
                x: px,
                y: py,
                at: now - ((incomingPts.length - 1 - i) / Math.max(1, incomingPts.length - 1)) * spanMs,
              }));
              clampNormalizedTrail(trail, trailCfg.maxNormLen, trailCfg.maxPoints);
              this.stage_lasers[key] = {
                user_id: sender,
                display_name: info.display_name,
                avatar_version: info.avatar_version,
                avatar_animated: info.avatar_animated,
                color,
                style,
                x: cx,
                y: cy,
                trail,
                updated: now,
              };
            }
          }
        } else {
          delete this.stage_lasers[key];
          if (onSharerScreen) {
            void invoke('screen_laser_update', {
              monitor: this.sharing_monitor,
              user: sender,
              x: null,
              y: null,
              color: 0,
            }).catch(() => {});
          }
        }
        animating();
        break;
      }
      case 'stage.draw.lock': {
        const sender = event.user_id;
        const target = event.target;
        if (!sender || !target || sender !== target || sender === me) return;
        const locked = !!event.draw_locked;
        const was = this.isDrawLocked(target);
        if (locked) {
          this.draw_locked[target] = true;
          this.drawAllowed[target] = Array.isArray(event.allowed) ? event.allowed : [];
          this.dropLockedStrokes(target);
          if (this.draw_mode === target && this.isDrawLocked(target)) {
            this.endOwnStroke(target);
            this.draw_mode = null;
            toast('info', 'Quem está transmitindo bloqueou novos desenhos.');
          }
        } else {
          delete this.draw_locked[target];
          delete this.drawAllowed[target];
        }
        if (was && !this.isDrawLocked(target) && app.watching.has(target)) toast('info', 'Você pode desenhar nesta tela agora.');
        animating();
        break;
      }
      case 'stage.draw': {
        const sender = event.user_id;
        const target = event.target;
        const strokeId = event.stroke_id;
        if (!sender || !target || !strokeId || sender === me) return;
        if (this.draw_locked[target] && sender !== target && !this.drawAllowed[target]?.includes(sender)) return;
        const incomingPts: [number, number][] = Array.isArray(event.pts)
          ? event.pts.map(([px, py]) => [Math.min(1, Math.max(0, px)), Math.min(1, Math.max(0, py))] as [number, number])
          : [];
        const done = !!event.done;
        if (incomingPts.length === 0 && !done) return;

        const now = performance.now();
        const info = this.resolveStageUser(roomId, sender);
        const color = typeof event.color === 'number' ? event.color : info.color;
        const width = typeof event.width === 'number' ? Math.min(2, Math.max(0, event.width)) : 1;
        const scale = annotationScaleOf(app.settings.annotation_size);

        const list = [...(this.stage_drawings[target] ?? [])];
        let stroke = list.find((s) => s.stroke_id === strokeId && s.user_id === sender);
        if (!stroke) {
          if (incomingPts.length === 0) return;
          if (list.length >= MAX_STAGE_STROKES) list.shift();
          stroke = {
            stroke_id: strokeId,
            user_id: sender,
            display_name: info.display_name,
            avatar_version: info.avatar_version,
            color,
            width,
            pts: [],
            done,
            updated: now,
          };
          list.push(stroke);
        } else {
          stroke.display_name = info.display_name;
          stroke.avatar_version = info.avatar_version;
          stroke.color = color;
          stroke.width = width;
          if (done) stroke.done = true;
          stroke.updated = now;
        }
        if (incomingPts.length > 0) {
          const room = MAX_STROKE_PTS - stroke.pts.length;
          if (room > 0) stroke.pts.push(...incomingPts.slice(0, room));
        }
        this.stage_drawings[target] = list;
        this.watchStrokes();

        const onSharerScreen =
          app.sharing && target === me && app.sharing_group === roomId && app.settings.show_screen_annotations;
        if (onSharerScreen && incomingPts.length > 0) {
          void invoke('screen_draw_update', {
            monitor: this.sharing_monitor,
            user: sender,
            strokeId,
            pts: incomingPts,
            color,
            width,
            scale,
          }).catch(() => {});
        }
        animating();
        break;
      }
      case 'stage.draw.clear': {
        const sender = event.user_id;
        const target = event.target;
        if (!sender || !target || sender === me) return;
        const strokeId = event.stroke_id ?? undefined;
        const clearAll = !!event.clear_all && sender === target;
        if (clearAll) {
          delete this.stage_drawings[target];
          delete this.stageGifs[target];
        } else if (this.stage_drawings[target]) {
          const rest = strokeId
            ? this.stage_drawings[target].filter((s) => !(s.stroke_id === strokeId && s.user_id === sender))
            : this.stage_drawings[target].filter((s) => s.user_id !== sender);
          if (rest.length === 0) delete this.stage_drawings[target];
          else this.stage_drawings[target] = rest;
        }
        if (app.sharing && target === me && app.sharing_group === roomId) {
          void invoke('screen_draw_clear', {
            user: sender,
            strokeId: strokeId ?? null,
            clearAll,
          }).catch(() => {});
        }
        animating();
        break;
      }
      case 'stage.react': {
        const sender = event.user_id;
        const target = event.target;
        const emoji = event.emoji;
        if (!sender || !target || !emoji || sender === me) return;
        this.spawnReaction(target, sender, emoji, roomId);
        break;
      }
      case 'stage.gif': {
        const sender = event.user_id;
        const target = event.target;
        const gif = event.gif;
        if (!sender || !target || !gif?.url || sender === me) return;
        if (this.draw_locked[target] && sender !== target && !this.drawAllowed[target]?.includes(sender)) return;
        const within = (value: number | null | undefined, low: number, high: number, fallback: number) => (typeof value === 'number' && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : fallback);
        const style = { cover: within(event.cover, 0.1, 1, 0.4), cutout: event.cutout === true, seconds: within(event.seconds, gifSeconds.min, gifSeconds.max, gifSeconds.fallback), speed: within(event.speed, gifSpeed.min, gifSpeed.max, gifSpeed.fallback) };
        this.spawnGif(target, sender, gif, style, { x: within(event.x, 0, 1, 0.5), y: within(event.y, 0, 1, 0.5) }, roomId);
        break;
      }
      case 'stream.stopped': {
        const uid = event.user_id;
        if (!uid) return;
        delete this.stage_pings[uid];
        delete this.stage_drawings[uid];
        delete this.stage_reactions[uid];
        delete this.stage_combos[uid];
        delete this.stageGifs[uid];
        if (this.gifPlacing?.target === uid) this.gifPlacing = null;
        delete this.draw_locked[uid];
        delete this.drawAllowed[uid];
        if (this.moreMenu?.stream === uid) this.moreMenu = null;
        if (this.pipReturn === uid) this.pipReturn = null;
        if (this.reaction_bar_stream === uid) this.reaction_bar_stream = null;
        if (this.filter_menu_stream === uid) this.filter_menu_stream = null;
        for (const k of Object.keys(this.stage_lasers)) {
          if (k.startsWith(`${uid}:`)) delete this.stage_lasers[k];
        }
        if (this.laser_mode === uid) this.laser_mode = null;
        if (this.draw_mode === uid) {
          this.active_own_stroke = null;
          this.pending_draw_pts = null;
          this.draw_mode = null;
        }
        break;
      }
      case 'member.offline': {
        const uid = event.user_id;
        if (!uid) return;
        for (const k of Object.keys(this.stage_lasers)) {
          if (k.endsWith(`:${uid}`)) delete this.stage_lasers[k];
        }
        if (app.sharing && app.sharing_group === roomId) {
          void invoke('screen_laser_update', {
            monitor: this.sharing_monitor,
            user: uid,
            x: null,
            y: null,
            color: 0,
          }).catch(() => {});
        }
        break;
      }
    }
  }

  /** What the picture-in-picture window shows. */
  pipState(): PipState | null {
    const pip = this.pip;
    if (!pip) return null;
    const stream = Object.values(app.room_streams).flat().find((s) => s.user_id === pip.user_id);
    const pings = (this.stage_pings[pip.user_id] ?? []).map((p) => $state.snapshot(p));
    const lasers = Object.entries(this.stage_lasers)
      .filter(([k]) => k.startsWith(`${pip.user_id}:`))
      .map(([, v]) => $state.snapshot(v));
    const drawings = (this.stage_drawings[pip.user_id] ?? []).map((d) => $state.snapshot(d));
    const reactions = (this.stage_reactions[pip.user_id] ?? []).map((r) => $state.snapshot(r));
    const gifs = (this.stageGifs[pip.user_id] ?? []).map((g) => $state.snapshot(g));
    return {
      settings: $state.snapshot(app.settings),
      name: stream?.display_name ?? '',
      muted: this.isMuted(pip.user_id),
      watching: app.watching.has(pip.user_id),
      pings,
      lasers,
      drawings,
      reactions,
      gifs,
    };
  }
}

export const stage = new Stage();

/** The name of the channel a person's stream is live in, in a room (`stream_place`). */
export function streamPlace(room: string, userId: string): string | null {
  const group = app.selected?.id === room ? app.selected : app.group_cache[room];
  const stream = app.room_streams[room]?.find((s) => s.user_id === userId);
  if (!group || !stream) return null;
  const channel = streamChannelOf(group, stream);
  return group.channels.find((c) => c.id === channel)?.name ?? null;
}

/** The avatar picture version of a person in the open room (or you, or a friend). */
export function avatarVersion(userId: string): number {
  return (
    app.selected?.members.find((m) => m.id === userId)?.avatar_version ??
    (app.me() === userId ? app.user?.avatar_version : app.friend(userId)?.user.avatar_version) ??
    0
  );
}

/** The decoration a stream's person wears (members of the open group only). */
export function decorationOf(userId: string): string | null {
  return app.selected?.members.find((m) => m.id === userId)?.decoration ?? null;
}

export function fontOf(userId: string): string | null {
  return (
    app.selected?.members.find((m) => m.id === userId)?.name_font ??
    (app.me() === userId ? app.user?.name_font : app.friend(userId)?.user.name_font) ??
    null
  );
}

export function themeOf(userId: string): string | null {
  return (
    app.selected?.members.find((m) => m.id === userId)?.profile_theme ??
    (app.me() === userId ? app.user?.profile_theme : app.friend(userId)?.user.profile_theme) ??
    null
  );
}

/** The shortcut of an action, as written on the keyboard. */
export const keysShown = (id: string) => shortcutShown(app.settings, id);

// ---- wiring --------------------------------------------------------------------------

/** Starts what the stage needs besides its views: its frames, the events of the engine,
 *  the keys it hands out, and the rules `SealScreenApp` applies as the room changes.
 *  Call it once after `app.start()` (e.g. from `App.svelte`'s `onMount`); returns what stops it. */
export function installStage(): () => void {
  appHooks.dmLive = () => stage.dmLive();
  appHooks.stageRoomEvent = (room, event) => stage.handleRoomEvent(room, event);
  const stops: (() => void)[] = [];
  const unlisten: Promise<UnlistenFn>[] = [];

  stops.push(onFrame((dt) => stage.step(dt)));

  const visibility = () => stage.setWindowHidden(document.hidden, document.hidden);
  document.addEventListener('visibilitychange', visibility);
  stops.push(() => document.removeEventListener('visibilitychange', visibility));
  unlisten.push(listen<boolean>('window-minimized', ({ payload }) => stage.setWindowHidden(payload)));

  if (!app.mobile) {
    try {
      const win = getCurrentWindow();
      const hiddenCheck = () => {
        if (stage.pipWaiting()) void Promise.all([win.isMinimized(), win.isVisible()]).then(([min, visible]) => (min || !visible) && stage.windowHidden()).catch(() => {});
      };
      unlisten.push(
        win.onFocusChanged(({ payload }) => {
          if (payload) stage.windowFocused();
          else setTimeout(hiddenCheck, 300);
        }),
        win.onResized(hiddenCheck),
        listen('hidden-to-tray', () => stage.windowHidden()),
      );
    } catch {}
  }

  hooks.watchStream = (id) => stage.watchStream(id);
  hooks.toggleShare = () => stage.toggleShare();

  // The engine's news: our stream (`Message::Stream`, `StreamStopped`) and the streams we watch.
  unlisten.push(
    listen<{ kind: 'started'; stream: StreamInfo } | { kind: 'failed'; error: string } | { kind: 'stopped'; error?: string | null }>(
      'share',
      ({ payload }) => {
        if (payload.kind === 'started') stage.shareStarted(payload.stream);
        else if (payload.kind === 'failed') stage.shareFailed(payload.error);
        else stage.shareStopped(payload.error ?? null);
      },
    ),
    listen<{ user: string; error?: string | null }>('watch', ({ payload }) => stage.watchEnded(payload.user, payload.error ?? null)),
    listen('tray-clear-drawings', () => stage.clearDrawingsOnSharedScreen()),
    listen<string>('hotkey', ({ payload }) => stage.runHotkey(payload)),
    // The picture-in-picture window's buttons, and its asking for what to show.
    listen<{ kind: 'mute' | 'back' | 'close' }>('pip-action', ({ payload }) => {
      const user = stage.pipUser();
      if (!user) return;
      if (payload.kind === 'mute') stage.toggleStreamMute(user);
      else if (payload.kind === 'back') {
        void getCurrentWindow().unminimize().catch(() => {});
        void getCurrentWindow().setFocus().catch(() => {});
        stage.bringStreamBack(user);
      } else void stage.togglePip(user);
    }),
    listen<{ label: string }>('pip-ready', ({ payload }) => {
      void [stage.stage_pings, stage.stage_lasers, stage.stage_drawings];
      const state = stage.pipState();
      if (state && stage.pip?.window.label === payload.label) void emitTo(payload.label, 'pip-state', state).catch(() => {});
    }),
  );

  const root = $effect.root(() => {
    // A room is left: what was pinned or open in the stage goes (`select_group`, `go_home`).
    let room: string | null | undefined;
    $effect(() => {
      const id = app.selected?.id ?? null;
      untrack(() => {
        if (room !== undefined && id !== room) {
          stage.focused = null;
          stage.cinema_mode = false;
          stage.moreMenu = null;
          stage.filter_menu_stream = null;
          stage.reaction_bar_stream = null;
          stage.closeStreamMenu();
        }
        room = id;
      });
    });

    // A watched stream ends when it is gone from the room it was in, whatever room is open.
    $effect(() => {
      const ended: string[] = [];
      for (const user of app.watching) {
        const streams = app.room_streams[app.watch_rooms[user]];
        if (!streams?.some((s) => s.user_id === user)) ended.push(user);
      }
      if (ended.length) untrack(() => ended.forEach((user) => stage.stopWatching(user)));
    });

    // The settings open over the stage (`toggle_settings`), or you sign out (`Message::LoggedOut`).
    $effect(() => {
      if (app.settings_open) untrack(() => stage.closeStreamMenu());
    });
    $effect(() => {
      if (!app.user) untrack(() => stage.clearFrames());
    });

    // The lookup for the share dialog stops once the dialog is gone.
    $effect(() => {
      if (!app.share_open && app.share_modal_anim === 0) untrack(() => stage.cancelShareSources());
    });

    // Where each stream is shown (`update_watch_visibility`, run on every render there).
    $effect(() => {
      void [app.watching, app.watch_rooms, app.selected?.id, app.chat.stage_view, app.streams, stage.focused, stage.pip];
      untrack(() => stage.updateWatchVisibility());
    });

    $effect(() => {
      const on = app.sharing && !app.mobile && !stage.hotkeysPaused;
      const bindings = on ? globalActions.map((id): [string, string] => [id, keysOf(app.settings, id)]).filter(([, keys]) => keys !== '') : [];
      untrack(() => stage.setHotkeys(bindings));
    });

    $effect(() => {
      const level = Number(app.settings.share_quality ?? 0);
      untrack(() => void invoke('share_quality', { level }).catch(() => {}));
    });

    // What the picture-in-picture window shows follows the app.
    $effect(() => {
      const state = stage.pipState();
      if (!state) return;
      untrack(() => {
        const label = stage.pip?.window.label;
        if (label) void emitTo(label, 'pip-state', state).catch(() => {});
        // The stream ended or you stopped watching it.
        if (!state.watching) void stage.togglePip(stage.pipUser()!);
      });
    });
  });
  stops.push(root);

  return () => {
    stops.forEach((stop) => stop());
    unlisten.forEach((u) => void u.then((fn) => fn()));
  };
}

/*
 * docs: the Rust side this module asks for (see the report for signatures)
 *
 *  invoke('share_sources', { onEvent: Channel<ShareSourceEvent> })    refresh_share_sources
 *  invoke('share_sources_cancel')                                      (drops the lookup)
 *  invoke('share_start', { group, monitor, width, height, fps, audioProcesses, channelId, userId, displayName })
 *  invoke('share_stop')                                                stream_stop.send(())
 *  invoke('rtc_session', { room }) -> sessionId                        (watched streams: see `rtcViewer.ts`)
 *  invoke('rtc_subscribe', { room, sessionId, publisherId, owner }) -> { sdp, subscription_id, mids }
 *  invoke('rtc_subscribe_audio', { room, sessionId, publisherId }) -> { sdp, subscription_id, mids } | null
 *  invoke('rtc_renegotiate', { room, sessionId, sdp })
 *  invoke('rtc_close_subscriber', { room, sessionId, mids, subscriptionId, publisherId, paused })
 *  invoke('watch_self', { user, monitor, fps, onFrame })
 *  invoke('watch_stop', { user })
 *  invoke('watch_ready', { room, user })                               (first frame of a connection)
 *  invoke('watch_volume', { user, volume })
 *  invoke('watch_visibility', { user, bits })
 *  invoke('pip_frames', { user, onFrame }) -> 'h264' | 'jpeg'          (picture-in-picture window's own channel)
 *  invoke('pip_release', { user })                                     (the window is gone)
 *  invoke('streams_stop_all')                                          (logging out)
 *  events: 'share' { kind: 'started' | 'failed' | 'stopped' }, 'watch' { user, error }, 'window-minimized' boolean
 */
