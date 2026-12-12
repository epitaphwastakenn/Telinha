import { animating, approach, easeOutCubic, progress } from '../anim.svelte';
import { invoke } from '../api';
import { app, isDm, playSound, streamChannelOf } from '../state.svelte';
import { motionSpeed } from '../theme';
import { focusSeconds } from './constants';
import type { Stage } from './stage.svelte';
import type { FocusMotion } from './types';

export class TileStore {
  /** The pinned stream. */
  focused = $state<string | null>(null);
  focusMotion = $state.raw<FocusMotion | null>(null);
  hovered = $state<string | null>(null);
  hoverAnim = $state(0);
  hoverVisual = $state<string | null>(null);
  private restoreMaximized = false;

  constructor(private stage: Stage) {}

  step(dt: number, m: number | null) {
    const { controls, volume } = this.stage;
    const lit = (this.hovered != null && !controls.idle) || volume.menu != null || controls.moreMenu != null;
    this.hoverAnim = approach(this.hoverAnim, lit ? 1 : 0, 22, dt, m);
    if (this.hoverAnim < 0.01 && this.hovered == null) this.hoverVisual = null;
    const motion = this.focusMotion;
    if (motion && (m == null || ((performance.now() - motion.start) / 1000) * m >= focusSeconds)) {
      this.focusMotion = null;
    }
  }

  /** The stream being pinned or unpinned, how far it has grown out of its place in the
   *  grid (0) towards the whole stage (1), overshooting a little, and how far along
   *  (0 to 1) the move is. */
  focusGrowth(fullscreen: boolean): [number, number, number] | null {
    const motion = this.focusMotion;
    if (!motion || fullscreen) return null;
    // Still the state it set out for.
    if ((this.focused === motion.id) !== motion.pin) return null;
    const index = app.rooms.selectedStreams.findIndex((s) => s.user_id === motion.id);
    if (index < 0) return null;
    const t = progress(motion.start, focusSeconds, motionSpeed(app.settings));
    if (t >= 1) return null;
    const e = easeOutCubic(t);
    return [index, motion.pin ? e : 1 - e, t];
  }

  /** The mouse came onto (`true`) or left a stream's tile. */
  hover(id: string, hovered: boolean) {
    if (hovered) {
      if (this.hoverVisual !== id) this.hoverAnim = 0;
      this.hovered = id;
      this.hoverVisual = id;
      this.stage.controls.poke();
    } else if (this.hovered === id) {
      this.hovered = null;
    }
    animating();
  }

  /** The viewers of a stream in the open room. */
  viewersOf(id: string): number {
    const group = app.rooms.selected;
    const viewers = group ? app.rooms.viewers[group.id] : undefined;
    return viewers ? Object.values(viewers).filter((targets) => targets.includes(id)).length : 0;
  }

  viewerNames(id: string): string[] {
    const group = app.rooms.selected;
    const viewers = group ? app.rooms.viewers[group.id] : undefined;
    if (!viewers) return [];
    return Object.entries(viewers).filter(([, targets]) => targets.includes(id)).map(([viewer]) => app.account.displayName(viewer));
  }

  /** A tile's pin button. */
  togglePin(id: string) {
    const pin = this.focused !== id;
    this.focused = pin ? id : null;
    if (!app.window.fullscreen && app.rooms.selectedStreams.length > 1) {
      this.focusMotion = { id, pin, start: performance.now() };
    }
    if (pin) playSound('FixedAStream.mp3', app.settings);
    animating();
  }

  /** A tile's full screen button (also a double click on the video). */
  async toggleFullscreen() {
    const next = !app.window.fullscreen;
    app.window.fullscreen = next;
    app.window.fullscreenPending = true;
    this.stage.controls.moreMenu = null;
    this.stage.controls.poke();
    animating();
    try {
      // A phone's app is full screen already: the stage just takes all of it.
      if (!app.layout.mobile) {
        const wasMaximized = await invoke<boolean>('window_fullscreen', { on: next, maximize: !next && this.restoreMaximized });
        if (next) this.restoreMaximized = wasMaximized;
      }
    } catch (e) {
      app.window.fullscreen = !next;
      console.error('fullscreen', e);
    } finally {
      app.window.fullscreenPending = false;
      animating();
    }
  }

  /** "tela-cheia" shortcut: the pinned stream, or one with video, fills the window. */
  fullscreenShortcut() {
    const target = this.focused ?? Object.keys(this.stage.video.frames)[0] ?? null;
    if (app.window.fullscreen || target) {
      if (!app.window.fullscreen) this.focused = target;
      void this.toggleFullscreen();
    }
  }

  /** Opens the stage where `user` is live (in the open group). */
  showStreamChannel(userId: string) {
    const group = app.rooms.selected;
    if (!group || isDm(group)) return;
    const stream = app.rooms.streams[group.id]?.find((s) => s.user_id === userId);
    const channel = stream ? streamChannelOf(group, stream) : null;
    if (channel && group.channels.some((c) => c.id === channel)) {
      this.stage.volume.menu = null;
      app.chat.picker = null;
      app.rooms.openChannel(channel);
      this.stage.watch.updateVisibility();
    } else if (channel) {
      // The channel list has not arrived yet: remember it for when it does.
      app.rooms.streamChannel[group.id] = channel;
      app.rooms.showStage(true);
      app.rooms.refreshStreams();
    } else {
      app.rooms.showStage(true);
    }
  }
}
