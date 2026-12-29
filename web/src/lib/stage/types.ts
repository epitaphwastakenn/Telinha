import type { WebviewWindow } from '@tauri-apps/api/webviewWindow';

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
  userId: string;
  window: WebviewWindow;
}

export interface PipBounds {
  x: number;
  y: number;
  width: number;
  height: number;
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
  session?: string;
  pings: StagePing[];
  lasers: StageLaser[];
  drawings: StageStroke[];
  reactions: StageReaction[];
  gifs: StageGif[];
}

export interface StageUser {
  display_name: string;
  avatar_version: number;
  avatar_animated: boolean;
  color: number;
}
