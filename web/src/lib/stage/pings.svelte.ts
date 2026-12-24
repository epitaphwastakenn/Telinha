import { animating } from '../anim.svelte';
import { invoke } from '../api';
import { app, playPingSound } from '../state.svelte';
import type { RoomEvent } from '../types';
import { annotationScaleOf, pingDurationMsOf } from './annotationMath';
import { pingCooldownMs, sweepMs } from './constants';
import { resolveStageUser } from './lookup';
import type { Stage } from './stage.svelte';
import type { StagePing } from './types';

export class PingStore {
  /** Active pings per target stream user_id (multiple concurrent pings allowed). */
  items = $state<Record<string, StagePing[]>>({});
  private nextId = 1;
  private lastSent = 0;
  private sweep: ReturnType<typeof setTimeout> | null = null;

  constructor(private stage: Stage) {}

  step(now: number): boolean {
    let active = false;
    const pingDuration = pingDurationMsOf(app.settings.ping_duration);
    for (const [target, list] of Object.entries(this.items)) {
      const alive = list.filter((p) => now - p.at < pingDuration);
      if (alive.length === 0) {
        delete this.items[target];
      } else {
        if (alive.length !== list.length) this.items[target] = alive;
        active = true;
      }
    }
    return active;
  }

  private expireLater() {
    this.sweep ??= setTimeout(() => {
      this.sweep = null;
      if (this.step(performance.now())) this.expireLater();
    }, sweepMs);
  }

  clear() {
    this.items = {};
  }

  /** Triggers a ping at normalized `(x, y)` on `target`'s stream.
   *  Multiple pings can be active concurrently on the stream and on the sharer's physical screen. */
  trigger(target: string, x: number, y: number) {
    const groupId = app.rooms.watchRooms[target] ?? app.rooms.selected?.id;
    const me = app.account.me();
    if (!groupId || !me) return;
    const now = performance.now();
    if (now - this.lastSent < pingCooldownMs) return;
    this.lastSent = now;

    const cx = Math.min(1, Math.max(0, x));
    const cy = Math.min(1, Math.max(0, y));
    const info = resolveStageUser(groupId, me);
    const color = app.settings.annotation_color ?? info.color;
    const style = app.settings.ping_style ?? 0;
    const pingDuration = pingDurationMsOf(app.settings.ping_duration);
    const scale = annotationScaleOf(app.settings.annotation_size);

    if (app.settings.show_stage_annotations) {
      const list = (this.items[target] ?? []).filter((p) => now - p.at < pingDuration);
      if (list.length >= 16) list.shift();
      this.items[target] = [
        ...list,
        {
          id: this.nextId++,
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
      this.expireLater();
      if (app.settings.ping_sound) playPingSound(app.settings);
    }
    if (app.rooms.sharing && target === me && app.settings.show_screen_annotations) {
      void invoke('screen_ping_trigger', {
        monitor: this.stage.share.sharingMonitor,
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
    void invoke('room_signal', { room: groupId, payload: JSON.stringify({ type: 'stage.ping', target, x: cx, y: cy, color, style }) }).catch(() => {});
    animating();
  }

  onPing(roomId: string, event: RoomEvent, me: string | null) {
    const sender = event.user_id;
    const target = event.target;
    if (!sender || !target || event.x == null || event.y == null) return;
    if (sender === me) return;
    const cx = Math.min(1, Math.max(0, event.x));
    const cy = Math.min(1, Math.max(0, event.y));
    const info = resolveStageUser(roomId, sender);
    const color = typeof event.color === 'number' ? event.color : info.color;
    const style = typeof event.style === 'number' ? event.style : (app.settings.ping_style ?? 0);
    const pingDuration = pingDurationMsOf(app.settings.ping_duration);
    const scale = annotationScaleOf(app.settings.annotation_size);
    const onSharerScreen =
      app.rooms.sharing && target === me && app.rooms.sharingGroup === roomId && app.settings.show_screen_annotations;
    if (onSharerScreen) {
      void invoke('screen_ping_trigger', {
        monitor: this.stage.share.sharingMonitor,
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
      (app.rooms.selected?.id === roomId || app.rooms.watchRooms[target] === roomId) &&
      app.settings.show_stage_annotations;
    if (inRoom) {
      const now = performance.now();
      const list = (this.items[target] ?? []).filter((p) => now - p.at < pingDuration);
      if (list.length >= 16) list.shift();
      this.items[target] = [
        ...list,
        {
          id: this.nextId++,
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
      this.expireLater();
    }
    if (app.settings.ping_sound && (onSharerScreen || (inRoom && app.rooms.watching.has(target)))) {
      playPingSound(app.settings);
    }
    animating();
  }
}
