import { invoke } from '../api';
import { createRtcViewer, type RtcViewer } from '../rtcViewer';
import { app, isDm, playSound } from '../state.svelte';
import type { StreamInfo } from '../types';
import { frameRates, inPipBit, onStageBit, watchingEveryMs } from './constants';
import type { Stage } from './stage.svelte';

export class WatchStore {
  viewers: Record<string, RtcViewer> = {};
  away = $state(false);
  low = $state<Record<string, boolean>>({});
  began = $state<Record<string, number>>({});
  private visibleBits: Record<string, number> = {};
  private sayTimer: ReturnType<typeof setInterval> | null = null;
  private said = new Set<string>();
  private live = new Set<string>();
  private windowHidden = false;
  private fastPollRooms: Record<string, boolean> = {};

  constructor(private stage: Stage) {}

  notifyFirstFrame(user: string) {
    this.viewers[user]?.notifyFirstFrame();
  }

  setWatching(user: string, on: boolean) {
    if (app.rooms.watching.has(user) === on) return;
    const next = new Set(app.rooms.watching);
    if (on) next.add(user);
    else next.delete(user);
    app.rooms.watching = next;
  }

  start(userId: string, again = false) {
    if (app.rooms.watching.has(userId)) return;
    this.stage.tiles.showStreamChannel(userId);
    if (!again) this.began[userId] = performance.now();
    if (this.stage.camera.watchSelf(userId)) return;
    if (app.rooms.sharing && app.account.me() === userId) {
      if (!app.layout.mobile) this.startSelf(userId);
      return;
    }
    // The stream's own room: watching goes on when you open another one.
    const room =
      Object.entries(app.rooms.streams).find(([, streams]) => streams.some((s) => s.user_id === userId))?.[0] ??
      app.rooms.selected?.id;
    if (!room) return;
    app.rooms.watchRooms[userId] = room;
    this.setWatching(userId, true);
    this.viewers[userId]?.stop(true);
    this.live.delete(userId);
    let sounded = false;
    const viewer = createRtcViewer({
      room,
      user: userId,
      volume: this.stage.volume.value(userId),
      owner: 'main',
      onStream: (stream) => {
        if (this.viewers[userId] !== viewer) return;
        if (stream) this.stage.video.setFrame(userId, stream);
        else this.stage.video.removeFrame(userId);
      },
      onFirstFrame: () => {
        if (this.viewers[userId] !== viewer) return;
        if (!sounded) {
          sounded = true;
          playSound('SomeoneStartedWatchingYourStream.mp3', app.settings);
        }
        void invoke('watch_ready', { room, user: userId }).catch(() => {});
        if (!this.live.has(userId)) {
          this.live.add(userId);
          this.say();
        }
      },
      onEnded: (error) => {
        if (this.viewers[userId] === viewer) this.ended(userId, error);
      },
      quality: () => app.settings.stream_quality ?? 0,
      hasLow: () => !!this.lowLayer(userId),
      onQuality: (low) => {
        if (this.viewers[userId] === viewer) this.low[userId] = low;
      },
    });
    this.viewers[userId] = viewer;
    this.stage.video.startStats();
    this.updateVisibility();
  }

  lowLayer(user: string) {
    const room = app.rooms.watchRooms[user];
    return (room ? app.rooms.streams[room] : undefined)?.find((s) => s.user_id === user)?.low ?? null;
  }

  setQuality(mode: number) {
    app.settings.stream_quality = mode;
    app.saveSettings();
    for (const viewer of Object.values(this.viewers)) viewer.syncQuality();
  }

  say(only?: string) {
    const rooms: Record<string, string[]> = {};
    for (const user of this.live) {
      const room = app.rooms.watchRooms[user];
      if (room) (rooms[room] ??= []).push(user);
    }
    for (const room of only ? [only] : new Set([...Object.keys(rooms), ...this.said])) {
      const targets = rooms[room] ?? [];
      if (!targets.length && !this.said.has(room)) continue;
      void invoke('room_signal', { room, payload: JSON.stringify({ type: 'stream.watching', targets }) }).catch(() => {});
      if (targets.length) this.said.add(room);
      else this.said.delete(room);
    }
    const any = Object.keys(rooms).length > 0;
    if (any && !this.sayTimer) this.sayTimer = setInterval(() => this.say(), watchingEveryMs);
    if (!any && this.sayTimer) {
      clearInterval(this.sayTimer);
      this.sayTimer = null;
    }
  }

  /** Mirrors the monitor being shared straight from a local capture: no network, no
   *  audio and practically no delay, so you see what the group sees. */
  startSelf(userId: string) {
    const fps = frameRates[this.stage.share.fps] ?? Math.min(Math.max(app.rooms.selectedStreams.find((s) => s.user_id === userId)?.fps ?? 30, 15), 60);
    this.setWatching(userId, true);
    const room = app.rooms.sharingGroup ?? app.rooms.selected?.id;
    if (room) app.rooms.watchRooms[userId] = room;
    void invoke('watch_self', {
      user: userId,
      monitor: this.stage.share.sharingMonitor,
      fps,
      onFrame: this.stage.video.frameChannel(userId),
    }).catch((e) => this.ended(userId, String(e)));
    this.visibleBits[userId] = onStageBit;
    this.updateVisibility();
  }

  restartSelfPreviewIfWatching() {
    const me = app.account.me();
    if (me && app.rooms.watching.has(me)) {
      this.startSelf(me);
    }
  }

  /** `Message::Watching`: the thread of a watched stream ended (`error` when it failed). */
  ended(user: string, error: string | null) {
    this.dropViewer(user, false);
    this.setWatching(user, false);
    delete app.rooms.watchRooms[user];
    delete this.began[user];
    this.stage.video.dropDecoder(user);
    this.stage.video.removeFrame(user);
    delete this.visibleBits[user];
    delete this.stage.video.dims[user];
    delete this.stage.zoom.zooms[user];
    if (app.rooms.watching.size === 0) this.stage.video.stopStats();
    if (error) app.account.error = error;
    app.account.loading = false;
  }

  streamChanged(room: string, before: StreamInfo, stream: StreamInfo) {
    const user = stream.user_id;
    if (before.session_id === stream.session_id && before.video_track === stream.video_track) return;
    if (!this.viewers[user] || app.rooms.watchRooms[user] !== room) return;
    this.dropViewer(user, true);
    this.stage.video.removeFrame(user);
    delete this.stage.video.dims[user];
    delete this.stage.zoom.zooms[user];
    this.setWatching(user, false);
    this.start(user, true);
  }

  private dropViewer(user: string, paused: boolean) {
    const viewer = this.viewers[user];
    if (!viewer) return false;
    delete this.viewers[user];
    delete this.low[user];
    this.live.delete(user);
    this.say();
    viewer.stop(paused);
    return true;
  }

  /** The main window was minimized, hidden to the tray or put in the background (and back). */
  setWindowHidden(hidden: boolean, immediate = false) {
    if (this.windowHidden === hidden && !immediate) return;
    if (this.windowHidden !== hidden) this.stage.camera.windowHidden(hidden);
    this.windowHidden = hidden;
    this.away = hidden;
    this.updateVisibility(immediate);
  }

  /** Tells each watching thread whether its stream is on screen right now. */
  updateVisibility(immediate = false) {
    const group = app.rooms.selected;
    const open = group?.id ?? null;
    const onStageView = !!group && (isDm(group) || app.rooms.stageView);
    const focused = this.stage.tiles.focused;
    const pinned = focused && app.rooms.selectedStreams.some((s) => s.user_id === focused) ? focused : null;
    const pip = this.stage.pip.current?.userId ?? null;
    for (const [id, viewer] of Object.entries(this.viewers)) {
      if (!app.rooms.watching.has(id)) continue;
      const here = (app.rooms.watchRooms[id] ?? null) === open;
      const onStage = here && onStageView && app.rooms.selectedStreams.some((s) => s.user_id === id) && (pinned == null || pinned === id);
      viewer.setVisible(onStage && !this.windowHidden, immediate);
    }
    for (const id of Object.keys(this.visibleBits)) {
      if (!app.rooms.watching.has(id)) {
        delete this.visibleBits[id];
        continue;
      }
      const here = (app.rooms.watchRooms[id] ?? null) === open;
      const onStage = here && onStageView && app.rooms.selectedStreams.some((s) => s.user_id === id) && (pinned == null || pinned === id);
      const bits = (onStage ? onStageBit : 0) | (pip === id ? inPipBit : 0);
      if (bits !== this.visibleBits[id]) {
        this.visibleBits[id] = bits;
        void invoke('watch_visibility', { user: id, bits }).catch(() => {});
      }
    }
    const fastRooms = new Set<string>();
    if (app.rooms.sharing && app.rooms.sharingGroup) fastRooms.add(app.rooms.sharingGroup);
    for (const uid of app.rooms.watching) {
      const r = app.rooms.watchRooms[uid];
      if (r) fastRooms.add(r);
    }
    for (const r of app.rooms.watched) {
      const want = fastRooms.has(r);
      if (this.fastPollRooms[r] !== want) {
        this.fastPollRooms[r] = want;
        void invoke('room_fast_poll', { room: r, fast: want }).catch(() => {});
      }
    }
  }

  stop(userId: string) {
    const { video, pings, laser, draw, zoom, tiles, volume, controls, pip } = this.stage;
    if (!this.stage.camera.unwatchSelf(userId) && !this.dropViewer(userId, false)) void invoke('watch_stop', { user: userId }).catch(() => {});
    this.setWatching(userId, false);
    delete app.rooms.watchRooms[userId];
    delete this.began[userId];
    video.dropDecoder(userId);
    video.removeFrame(userId);
    delete this.visibleBits[userId];
    delete video.dims[userId];
    if (app.rooms.watching.size === 0) video.stopStats();
    delete pings.items[userId];
    laser.dropTarget(userId);
    if (laser.mode === userId) laser.mode = null;
    if (draw.mode === userId) {
      draw.endOwnStroke(userId);
      draw.mode = null;
    }
    delete zoom.zooms[userId];
    if (tiles.focused === userId) {
      tiles.focused = null;
      if (app.window.fullscreen) void tiles.toggleFullscreen();
    }
    if (volume.menu === userId) volume.closeMenu();
    if (controls.moreMenu?.stream === userId) controls.moreMenu = null;
    pip.forgetReturn(userId);
  }

  /** Logging out (`Message::LoggedOut`): every watch ends, and so does your own stream
   *  (waited for a moment, so the capture is released before the page starts over). */
  async stopAll() {
    const share = this.stage.share;
    this.stage.camera.loggedOut();
    this.stage.pip.close();
    for (const user of Object.keys(this.viewers)) this.dropViewer(user, false);
    for (const user of [...app.rooms.watching]) this.stop(user);
    const sharing = share.running;
    void invoke('streams_stop_all').catch(() => {});
    for (let i = 0; sharing && share.running && i < 60; i++) await new Promise((r) => setTimeout(r, 50));
  }
}
