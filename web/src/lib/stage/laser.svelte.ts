import { animating } from '../anim.svelte';
import { invoke } from '../api';
import { app } from '../state.svelte';
import type { RoomEvent } from '../types';
import { annotationScaleOf, clampNormalizedTrail, laserTrailConfigOf } from './annotationMath';
import { laserSendMs, stageLaserTtlMs, sweepMs } from './constants';
import { resolveStageUser } from './lookup';
import type { Stage } from './stage.svelte';
import type { StageLaser } from './types';

export class LaserStore {
  /** Active laser pointers keyed by `${target}:${user_id}`. */
  lasers = $state.raw<Record<string, StageLaser>>({});
  /** Stream user_id where hands-free laser pointer mode is toggled on. */
  mode = $state<string | null>(null);
  private lastSent: { target: string; x: number; y: number; at: number } | null = null;
  private pendingPts: { target: string; pts: [number, number][] } | null = null;
  private sweep: ReturnType<typeof setTimeout> | null = null;

  constructor(private stage: Stage) {}

  private put(key: string, laser: StageLaser) {
    this.lasers = { ...this.lasers, [key]: laser };
    this.expireLater();
  }

  private expireLater() {
    this.sweep ??= setTimeout(() => {
      this.sweep = null;
      if (this.step(performance.now())) this.expireLater();
    }, sweepMs);
  }

  private remove(key: string) {
    if (!(key in this.lasers)) return;
    const { [key]: _gone, ...rest } = this.lasers;
    this.lasers = rest;
  }

  private removeWhere(match: (key: string) => boolean) {
    const entries = Object.entries(this.lasers);
    const kept = entries.filter(([key]) => !match(key));
    if (kept.length !== entries.length) this.lasers = Object.fromEntries(kept);
  }

  dropTarget(target: string) {
    this.removeWhere((key) => key.startsWith(`${target}:`));
  }

  clear() {
    this.lasers = {};
    this.mode = null;
  }

  step(now: number): boolean {
    let active = false;
    let next: Record<string, StageLaser> | null = null;
    for (const [key, laser] of Object.entries(this.lasers)) {
      next ??= { ...this.lasers };
      if (now - laser.updated >= stageLaserTtlMs) {
        delete next[key];
      } else {
        const cfg = laserTrailConfigOf(app.settings.laser_trail_length);
        const trail = laser.trail.filter((pt) => now - pt.at < cfg.durationMs);
        clampNormalizedTrail(trail, cfg.maxNormLen, cfg.maxPoints);
        next[key] = { ...laser, trail };
        active = true;
      }
    }
    if (next) this.lasers = next;
    return active;
  }

  /** Updates (or clears when `pos == null`) the viewer's own live laser pointer on `target`. */
  update(target: string, pos: [number, number] | null) {
    const groupId = app.rooms.watchRooms[target] ?? app.rooms.selected?.id;
    const me = app.account.me();
    if (!groupId || !me) return;
    const now = performance.now();
    const key = `${target}:${me}`;
    const monitor = this.stage.share.sharingMonitor;

    if (pos) {
      const cx = Math.min(1, Math.max(0, pos[0]));
      const cy = Math.min(1, Math.max(0, pos[1]));
      const info = resolveStageUser(groupId, me);
      const color = app.settings.annotation_color ?? info.color;
      const style = app.settings.laser_style ?? 0;
      const scale = annotationScaleOf(app.settings.annotation_size);
      const existing = this.lasers[key];
      if (existing) {
        const last = existing.trail[existing.trail.length - 1];
        const trailCfg = laserTrailConfigOf(app.settings.laser_trail_length);
        if (!last || Math.hypot(cx - last.x, cy - last.y) >= 0.001) {
          existing.trail.push({ x: cx, y: cy, at: now });
          clampNormalizedTrail(existing.trail, trailCfg.maxNormLen, trailCfg.maxPoints);
        }
        this.put(key, { ...existing, x: cx, y: cy, color, style, updated: now });
      } else {
        this.put(key, {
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
        });
      }
      const trailCfg2 = laserTrailConfigOf(app.settings.laser_trail_length);
      if (!this.pendingPts || this.pendingPts.target !== target) {
        this.pendingPts = { target, pts: [[cx, cy]] };
      } else {
        const ppts = this.pendingPts.pts;
        const plast = ppts[ppts.length - 1];
        if (!plast || Math.hypot(cx - plast[0], cy - plast[1]) >= 0.001) {
          ppts.push([cx, cy]);
          if (ppts.length > 24) ppts.shift();
        }
      }
      const prev = this.lastSent;
      const shouldSend =
        !prev ||
        prev.target !== target ||
        (now - prev.at >= laserSendMs && Math.hypot(cx - prev.x, cy - prev.y) >= 0.0008);
      if (app.rooms.sharing && target === me && app.settings.show_screen_annotations) {
        void invoke('screen_laser_update', {
          monitor,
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
        const pts = (this.pendingPts?.target === target && this.pendingPts.pts.length > 0 ? this.pendingPts.pts : [[cx, cy]]).map(([px, py]) => [Math.round(px * 10000) / 10000, Math.round(py * 10000) / 10000] as [number, number]);
        this.pendingPts = { target, pts: [] };
        this.lastSent = { target, x: cx, y: cy, at: now };
        void invoke('room_signal', { room: groupId, payload: JSON.stringify({ type: 'stage.laser', target, x: cx, y: cy, color, style, pts }) }).catch(() => {});
      }
      animating();
    } else {
      const had = key in this.lasers;
      this.remove(key);
      const wasSending = this.lastSent?.target === target;
      if (wasSending) this.lastSent = null;
      if (this.pendingPts?.target === target) this.pendingPts = null;
      if (app.rooms.sharing && target === me) {
        void invoke('screen_laser_update', { monitor, user: me, x: null, y: null, color: 0 }).catch(() => {});
      }
      if (had || wasSending) {
        void invoke('room_signal', { room: groupId, payload: JSON.stringify({ type: 'stage.laser', target }) }).catch(() => {});
        animating();
      }
    }
  }

  /** Toggles hands-free laser pointer mode on a watched stream tile. */
  toggleMode(target: string) {
    const draw = this.stage.draw;
    if (this.mode === target) {
      this.mode = null;
      this.update(target, null);
    } else {
      if (draw.mode) {
        draw.endOwnStroke(draw.mode);
        draw.mode = null;
      }
      if (this.mode) this.update(this.mode, null);
      this.mode = target;
    }
    animating();
  }

  onLaser(roomId: string, event: RoomEvent, me: string | null) {
    const sender = event.user_id;
    const target = event.target;
    if (!sender || !target || sender === me) return;
    const key = `${target}:${sender}`;
    const monitor = this.stage.share.sharingMonitor;
    const onSharerScreen =
      app.rooms.sharing && target === me && app.rooms.sharingGroup === roomId && app.settings.show_screen_annotations;
    if (event.x != null && event.y != null) {
      const cx = Math.min(1, Math.max(0, event.x));
      const cy = Math.min(1, Math.max(0, event.y));
      const now = performance.now();
      const info = resolveStageUser(roomId, sender);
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
          monitor,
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
        const existing = this.lasers[key];
        const spanMs = Math.min(20, incomingPts.length * 2.5);
        if (existing) {
          for (let i = 0; i < incomingPts.length; i++) {
            const [px, py] = incomingPts[i];
            const ptAt = now - ((incomingPts.length - 1 - i) / Math.max(1, incomingPts.length - 1)) * spanMs;
            const last = existing.trail[existing.trail.length - 1];
            if (!last || Math.hypot(px - last.x, py - last.y) >= 0.001) {
              existing.trail.push({ x: px, y: py, at: ptAt });
            }
          }
          clampNormalizedTrail(existing.trail, trailCfg.maxNormLen, trailCfg.maxPoints);
          this.put(key, {
            ...existing,
            x: cx,
            y: cy,
            display_name: info.display_name,
            avatar_version: info.avatar_version,
            avatar_animated: info.avatar_animated,
            color,
            style,
            updated: now,
          });
        } else {
          const trail = incomingPts.map(([px, py], i) => ({
            x: px,
            y: py,
            at: now - ((incomingPts.length - 1 - i) / Math.max(1, incomingPts.length - 1)) * spanMs,
          }));
          clampNormalizedTrail(trail, trailCfg.maxNormLen, trailCfg.maxPoints);
          this.put(key, {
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
          });
        }
      }
    } else {
      this.remove(key);
      if (onSharerScreen) {
        void invoke('screen_laser_update', { monitor, user: sender, x: null, y: null, color: 0 }).catch(() => {});
      }
    }
    animating();
  }

  streamStopped(uid: string) {
    this.dropTarget(uid);
    if (this.mode === uid) this.mode = null;
  }

  memberOffline(roomId: string, event: RoomEvent) {
    const uid = event.user_id;
    if (!uid) return;
    this.removeWhere((key) => key.endsWith(`:${uid}`));
    if (app.rooms.sharing && app.rooms.sharingGroup === roomId) {
      void invoke('screen_laser_update', { monitor: this.stage.share.sharingMonitor, user: uid, x: null, y: null, color: 0 }).catch(() => {});
    }
  }
}
