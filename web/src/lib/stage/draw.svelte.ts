import { animating } from '../anim.svelte';
import { invoke } from '../api';
import { app } from '../state.svelte';
import { toast } from '../toasts.svelte';
import type { RoomEvent } from '../types';
import { annotationScaleOf } from './annotationMath';
import { drawSendMs, maxStageStrokes, maxStrokePts, strokeFadeMs, strokeLifetimeMs } from './constants';
import { resolveStageUser } from './lookup';
import type { Stage } from './stage.svelte';
import type { StageStroke } from './types';

export class DrawStore {
  /** Persistent freehand drawings per target stream user_id. */
  strokes = $state.raw<Record<string, StageStroke[]>>({});
  /** Streams where the screensharer locked viewer drawings (`target` -> `true`). */
  locked = $state<Record<string, boolean>>({});
  allowed = $state<Record<string, string[]>>({});
  /** Stream user_id where persistent pen/draw mode is toggled on. */
  mode = $state<string | null>(null);
  /** Brush thickness in draw mode: 0 = Fino, 1 = Médio, 2 = Grosso. */
  width = $state<number>(1);
  /** Optional quick-picked color in draw mode (`null` uses profile/annotation color). */
  color = $state<number | null>(null);
  private activeOwn: { target: string; strokeId: string; color: number; width: number } | null = null;
  private pendingPts: { target: string; strokeId: string; pts: [number, number][] } | null = null;
  private lastSent = 0;
  private strokeSeq = 0;
  private sweep: ReturnType<typeof setInterval> | null = null;

  constructor(private stage: Stage) {}

  private putList(target: string, list: StageStroke[]) {
    this.strokes = { ...this.strokes, [target]: list };
  }

  dropTarget(target: string) {
    if (!(target in this.strokes)) return;
    const { [target]: _gone, ...rest } = this.strokes;
    this.strokes = rest;
  }

  private replaceStroke(target: string, index: number, stroke: StageStroke) {
    const list = this.strokes[target].slice();
    list[index] = stroke;
    this.putList(target, list);
  }

  step(now: number): boolean {
    let active = false;
    let next: Record<string, StageStroke[]> | null = null;
    for (const [target, list] of Object.entries(this.strokes)) {
      let copy: StageStroke[] | null = null;
      for (let i = 0; i < list.length; i++) {
        const s = list[i];
        if (!s.done) {
          if (now - s.updated >= 3000) (copy ??= list.slice())[i] = { ...s, done: true };
          else if (now - s.updated < 1400) active = true;
        }
        if (now - s.updated >= strokeLifetimeMs - strokeFadeMs) active = true;
      }
      if (copy) (next ??= { ...this.strokes })[target] = copy;
    }
    if (next) this.strokes = next;
    return active;
  }

  clear() {
    this.strokes = {};
    this.mode = null;
    this.activeOwn = null;
    this.pendingPts = null;
  }

  dropSharerStrokes(me: string) {
    this.dropTarget(me);
    if (this.mode === me) this.mode = null;
  }

  /** Re-renders any active persistent strokes onto the sharer's physical monitor (e.g. after re-enabling screen annotations). */
  syncScreen() {
    const me = app.account.me();
    if (!app.rooms.sharing || !me || !app.settings.show_screen_annotations) return;
    const strokes = this.strokes[me] ?? [];
    if (strokes.length === 0) return;
    const scale = annotationScaleOf(app.settings.annotation_size);
    for (const s of strokes) {
      if (s.pts.length === 0) continue;
      void invoke('screen_draw_update', {
        monitor: this.stage.share.sharingMonitor,
        user: s.user_id,
        strokeId: s.stroke_id,
        pts: s.pts,
        color: s.color,
        width: s.width,
        scale,
      }).catch(() => {});
    }
  }

  /** Total persistent strokes currently on `target`. */
  count(target: string): number {
    return this.strokes[target]?.length ?? 0;
  }

  /** Number of persistent strokes drawn by the current user on `target`. */
  ownCount(target: string): number {
    const me = app.account.me();
    if (!me) return 0;
    return (this.strokes[target] ?? []).filter((s) => s.user_id === me).length;
  }

  /** Number of persistent strokes currently on the sharer's own live screen. */
  sharerCount(): number {
    const me = app.account.me();
    return app.rooms.sharing && me ? (this.strokes[me]?.length ?? 0) : 0;
  }

  /** Active brush color for drawing on `target`. */
  effectiveColor(target: string): number {
    if (this.color !== null) return this.color;
    if (app.settings.annotation_color !== null) return app.settings.annotation_color;
    const groupId = app.rooms.watchRooms[target] ?? app.rooms.selected?.id ?? '';
    return resolveStageUser(groupId, app.account.me() ?? '').color;
  }

  setColor(color: number | null) {
    this.color = color;
    animating();
  }

  setWidth(width: number) {
    this.width = Math.min(2, Math.max(0, Math.round(width)));
    animating();
  }

  /** Whether viewer drawings are currently locked by `target` (the sharer themselves can still draw). */
  isLocked(target: string): boolean {
    const me = app.account.me();
    return !!this.locked[target] && me !== target && !(me && this.allowed[target]?.includes(me));
  }

  accepts(target: string, sender: string): boolean {
    return !(this.locked[target] && sender !== target && !this.allowed[target]?.includes(sender));
  }

  access(): number {
    const mode = Number(app.settings.draw_access ?? 0);
    return mode === 1 || mode === 2 ? mode : 0;
  }

  allowedList(): string[] {
    const list = app.settings.draw_allowed;
    return Array.isArray(list) ? list : [];
  }

  setAccess(mode: number) {
    app.settings.draw_access = mode;
    app.saveSettings();
    this.sendAccess();
    animating();
  }

  toggleAllowed(userId: string) {
    const list = this.allowedList();
    app.settings.draw_allowed = list.includes(userId) ? list.filter((u) => u !== userId) : [...list, userId].slice(-64);
    app.saveSettings();
    this.sendAccess();
    animating();
  }

  sendAccess() {
    const me = app.account.me();
    const room = app.rooms.sharingGroup;
    if (!app.rooms.sharing || !me || !room) return;
    const mode = this.access();
    const allowed = mode === 1 ? this.allowedList() : [];
    if (mode === 0) {
      delete this.locked[me];
      delete this.allowed[me];
    } else {
      this.locked[me] = true;
      this.allowed[me] = allowed;
      this.dropLockedStrokes(me);
    }
    void invoke('room_signal', { room, payload: JSON.stringify({ type: 'stage.draw.lock', target: me, draw_locked: mode !== 0, allowed }) }).catch(() => {});
  }

  private dropLockedStrokes(target: string) {
    const list = this.strokes[target];
    if (!list) return;
    const allowed = this.allowed[target] ?? [];
    const kept = list.filter((s) => s.user_id === target || allowed.includes(s.user_id));
    if (kept.length === list.length) return;
    if (app.rooms.sharing && target === app.account.me()) {
      const dropped = new Set(list.filter((s) => s.user_id !== target && !allowed.includes(s.user_id)).map((s) => s.user_id));
      for (const user of dropped) void invoke('screen_draw_clear', { user, clearAll: false }).catch(() => {});
    }
    if (kept.length === 0) this.dropTarget(target);
    else this.putList(target, kept);
  }

  private watchStrokes() {
    if (this.sweep) return;
    this.sweep = setInterval(() => this.sweepStrokes(), 400);
  }

  private sweepStrokes() {
    const now = performance.now();
    const me = app.account.me();
    const held = this.activeOwn?.strokeId;
    let left = 0;
    let fading = false;
    for (const [target, list] of Object.entries(this.strokes)) {
      const expired = list.filter((s) => s.stroke_id !== held && now - s.updated >= strokeLifetimeMs);
      if (expired.length > 0) {
        if (app.rooms.sharing && target === me) {
          for (const s of expired) void invoke('screen_draw_clear', { user: s.user_id, strokeId: s.stroke_id, clearAll: false }).catch(() => {});
        }
        const kept = list.filter((s) => s.stroke_id === held || now - s.updated < strokeLifetimeMs);
        if (kept.length === 0) this.dropTarget(target);
        else this.putList(target, kept);
      }
      left += list.length - expired.length;
      if (list.some((s) => now - s.updated >= strokeLifetimeMs - strokeFadeMs)) fading = true;
    }
    if (left === 0 && this.sweep) {
      clearInterval(this.sweep);
      this.sweep = null;
    }
    if (fading) animating();
  }

  toggleSharerLock() {
    const locked = this.access() === 0;
    this.setAccess(locked ? 2 : 0);
    toast('info', locked ? 'Desenhos e GIFs bloqueados na sua tela.' : 'Desenhos e GIFs liberados na sua tela.');
  }

  /** Toggles persistent freehand draw mode on a watched stream tile. */
  toggleMode(target: string) {
    const laser = this.stage.laser;
    if (this.mode === target) {
      this.endOwnStroke(target);
      this.mode = null;
    } else {
      if (this.isLocked(target)) {
        toast('info', 'Quem está transmitindo não liberou desenhos para você nesta tela.');
        return;
      }
      if (this.mode) this.endOwnStroke(this.mode);
      if (laser.mode) {
        laser.update(laser.mode, null);
        laser.mode = null;
      }
      this.mode = target;
    }
    animating();
  }

  /** Begins a new persistent stroke at normalized `(x, y)` on `target`. */
  startOwnStroke(target: string, x: number, y: number) {
    const groupId = app.rooms.watchRooms[target] ?? app.rooms.selected?.id;
    const me = app.account.me();
    if (!groupId || !me) return;
    if (this.activeOwn) this.endOwnStroke(this.activeOwn.target);

    const cx = Math.min(1, Math.max(0, x));
    const cy = Math.min(1, Math.max(0, y));
    const rx = Math.round(cx * 10000) / 10000;
    const ry = Math.round(cy * 10000) / 10000;
    const cleanUid = me.replace(/[^a-zA-Z0-9_-]/g, '').slice(0, 10) || 'u';
    const strokeId = `${cleanUid}-${Date.now().toString(36)}-${(++this.strokeSeq).toString(36)}`;
    const info = resolveStageUser(groupId, me);
    const color = this.effectiveColor(target);
    const width = this.width;
    const scale = annotationScaleOf(app.settings.annotation_size);
    const now = performance.now();

    const list = [...(this.strokes[target] ?? [])];
    if (list.length >= maxStageStrokes) list.shift();
    list.push({
      stroke_id: strokeId,
      user_id: me,
      display_name: info.display_name,
      avatar_version: info.avatar_version,
      color,
      width,
      pts: [[rx, ry]],
      done: false,
      updated: now,
    });
    this.putList(target, list);
    this.watchStrokes();

    this.activeOwn = { target, strokeId, color, width };
    this.pendingPts = { target, strokeId, pts: [] };
    this.lastSent = now;

    if (app.rooms.sharing && target === me && app.settings.show_screen_annotations) {
      void invoke('screen_draw_update', { monitor: this.stage.share.sharingMonitor, user: me, strokeId, pts: [[rx, ry]], color, width, scale }).catch(() => {});
    }

    void invoke('room_signal', {
      room: groupId,
      payload: JSON.stringify({ type: 'stage.draw', target, stroke_id: strokeId, pts: [[rx, ry]], color, width }),
    }).catch(() => {});
    animating();
  }

  /** Appends a normalized point `(x, y)` to the viewer's active stroke on `target`. */
  appendOwnStroke(target: string, x: number, y: number) {
    const active = this.activeOwn;
    if (!active || active.target !== target) return;
    const groupId = app.rooms.watchRooms[target] ?? app.rooms.selected?.id;
    const me = app.account.me();
    if (!groupId || !me) return;

    const list = this.strokes[target];
    const index = list ? list.findIndex((s) => s.stroke_id === active.strokeId) : -1;
    if (!list || index < 0) return;
    const stroke = list[index];

    const cx = Math.min(1, Math.max(0, x));
    const cy = Math.min(1, Math.max(0, y));
    const rx = Math.round(cx * 10000) / 10000;
    const ry = Math.round(cy * 10000) / 10000;
    const last = stroke.pts[stroke.pts.length - 1];
    if (last && Math.hypot(rx - last[0], ry - last[1]) < 0.0006) return;

    // Seamless continuation if a single continuous scribble exceeds MAX_STROKE_PTS
    if (stroke.pts.length >= maxStrokePts) {
      this.endOwnStroke(target);
      this.startOwnStroke(target, rx, ry);
      return;
    }

    const now = performance.now();
    stroke.pts.push([rx, ry]);
    this.replaceStroke(target, index, { ...stroke, updated: now });

    if (app.rooms.sharing && target === me && app.settings.show_screen_annotations) {
      const scale = annotationScaleOf(app.settings.annotation_size);
      void invoke('screen_draw_update', {
        monitor: this.stage.share.sharingMonitor,
        user: me,
        strokeId: active.strokeId,
        pts: [[rx, ry]],
        color: active.color,
        width: active.width,
        scale,
      }).catch(() => {});
    }

    if (!this.pendingPts || this.pendingPts.strokeId !== active.strokeId) {
      this.pendingPts = { target, strokeId: active.strokeId, pts: [[rx, ry]] };
    } else {
      this.pendingPts.pts.push([rx, ry]);
    }

    if (now - this.lastSent >= drawSendMs || this.pendingPts.pts.length >= 28) {
      const pts = this.pendingPts.pts.splice(0, 64);
      this.lastSent = now;
      if (pts.length > 0) {
        void invoke('room_signal', {
          room: groupId,
          payload: JSON.stringify({ type: 'stage.draw', target, stroke_id: active.strokeId, pts, color: active.color, width: active.width }),
        }).catch(() => {});
      }
    }
    animating();
  }

  /** Completes the viewer's active stroke and flushes any remaining buffered points. */
  endOwnStroke(target?: string) {
    const active = this.activeOwn;
    if (!active || (target && active.target !== target)) return;
    this.activeOwn = null;
    const pending = this.pendingPts;
    this.pendingPts = null;

    const list = this.strokes[active.target];
    const index = list ? list.findIndex((s) => s.stroke_id === active.strokeId) : -1;
    if (list && index >= 0) this.replaceStroke(active.target, index, { ...list[index], done: true, updated: performance.now() });

    const groupId = app.rooms.watchRooms[active.target] ?? app.rooms.selected?.id;
    if (groupId) {
      const pts = pending?.strokeId === active.strokeId ? pending.pts.slice(0, 64) : [];
      void invoke('room_signal', {
        room: groupId,
        payload: JSON.stringify({
          type: 'stage.draw',
          target: active.target,
          stroke_id: active.strokeId,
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
  undoOwn(target: string): boolean {
    const me = app.account.me();
    if (!me) return false;
    if (this.activeOwn?.target === target) this.endOwnStroke(target);
    const list = this.strokes[target];
    if (!list || list.length === 0) return false;
    let idx = -1;
    for (let i = list.length - 1; i >= 0; i--) {
      if (list[i].user_id === me) {
        idx = i;
        break;
      }
    }
    if (idx < 0) return false;
    const removed = list[idx];
    const rest = list.filter((_, i) => i !== idx);
    if (rest.length === 0) this.dropTarget(target);
    else this.putList(target, rest);

    if (app.rooms.sharing && target === me) {
      void invoke('screen_draw_clear', { user: me, strokeId: removed.stroke_id, clearAll: false }).catch(() => {});
    }
    const groupId = app.rooms.watchRooms[target] ?? (target === me ? app.rooms.sharingGroup : null) ?? app.rooms.selected?.id;
    if (groupId) {
      void invoke('room_signal', { room: groupId, payload: JSON.stringify({ type: 'stage.draw.clear', target, stroke_id: removed.stroke_id }) }).catch(() => {});
    }
    animating();
    return true;
  }

  /** Clears all strokes drawn by the current user on `target`. */
  clearOwn(target: string) {
    const me = app.account.me();
    if (!me) return;
    if (this.activeOwn?.target === target) this.endOwnStroke(target);
    const list = this.strokes[target];
    if (list) {
      const rest = list.filter((s) => s.user_id !== me);
      if (rest.length === 0) this.dropTarget(target);
      else this.putList(target, rest);
    }
    if (app.rooms.sharing && target === me) {
      void invoke('screen_draw_clear', { user: me, clearAll: false }).catch(() => {});
    }
    const groupId = app.rooms.watchRooms[target] ?? (target === me ? app.rooms.sharingGroup : null) ?? app.rooms.selected?.id;
    if (groupId) {
      void invoke('room_signal', { room: groupId, payload: JSON.stringify({ type: 'stage.draw.clear', target }) }).catch(() => {});
    }
    animating();
  }

  /** Clears ALL strokes from everyone on `target` (only allowed when `target === me`, the screensharer!). */
  clearAll(target: string, notify = true) {
    const me = app.account.me();
    if (!me) return;
    if (target !== me) {
      this.clearOwn(target);
      return;
    }
    if (this.activeOwn?.target === target) this.endOwnStroke(target);
    const had = (this.strokes[target]?.length ?? 0) > 0;
    this.dropTarget(target);
    void invoke('screen_draw_clear', { clearAll: true }).catch(() => {});
    const groupId = app.rooms.sharingGroup ?? app.rooms.watchRooms[target] ?? app.rooms.selected?.id;
    if (groupId) {
      void invoke('room_signal', { room: groupId, payload: JSON.stringify({ type: 'stage.draw.clear', target, clear_all: true }) }).catch(() => {});
    }
    if (notify && had) toast('info', 'Desenhos da tela limpos.');
    animating();
  }

  /** Shortcut/StatusBar/Tray helper: clears all drawings on the sharer's screen (if sharing),
   *  or clears the viewer's own drawings on the currently focused/watched stream. */
  clearOnSharedScreen() {
    const me = app.account.me();
    if (!me) return;
    if (app.rooms.sharing) {
      this.clearAll(me, false);
      this.stage.screen.clearAnnotations();
      delete this.stage.gifs.items[me];
      toast('info', 'Tela limpa.');
      return;
    }
    const target =
      this.mode ??
      this.stage.tiles.focused ??
      app.rooms.selectedStreams.find((s) => app.rooms.watching.has(s.user_id) && this.ownCount(s.user_id) > 0)?.user_id;
    if (target && this.ownCount(target) > 0) {
      this.clearOwn(target);
      toast('info', 'Seus desenhos foram apagados.');
    }
  }

  onLock(event: RoomEvent, me: string | null) {
    const sender = event.user_id;
    const target = event.target;
    if (!sender || !target || sender !== target || sender === me) return;
    const locked = !!event.draw_locked;
    const was = this.isLocked(target);
    if (locked) {
      this.locked[target] = true;
      this.allowed[target] = Array.isArray(event.allowed) ? event.allowed : [];
      this.dropLockedStrokes(target);
      if (this.mode === target && this.isLocked(target)) {
        this.endOwnStroke(target);
        this.mode = null;
        toast('info', 'Quem está transmitindo bloqueou novos desenhos.');
      }
    } else {
      delete this.locked[target];
      delete this.allowed[target];
    }
    if (was && !this.isLocked(target) && app.rooms.watching.has(target)) toast('info', 'Você pode desenhar nesta tela agora.');
    animating();
  }

  onDraw(roomId: string, event: RoomEvent, me: string | null) {
    const sender = event.user_id;
    const target = event.target;
    const strokeId = event.stroke_id;
    if (!sender || !target || !strokeId || sender === me) return;
    if (!this.accepts(target, sender)) return;
    const incomingPts: [number, number][] = Array.isArray(event.pts)
      ? event.pts.map(([px, py]) => [Math.min(1, Math.max(0, px)), Math.min(1, Math.max(0, py))] as [number, number])
      : [];
    const done = !!event.done;
    if (incomingPts.length === 0 && !done) return;

    const now = performance.now();
    const info = resolveStageUser(roomId, sender);
    const color = typeof event.color === 'number' ? event.color : info.color;
    const width = typeof event.width === 'number' ? Math.min(2, Math.max(0, event.width)) : 1;
    const scale = annotationScaleOf(app.settings.annotation_size);

    const list = [...(this.strokes[target] ?? [])];
    const index = list.findIndex((s) => s.stroke_id === strokeId && s.user_id === sender);
    let stroke: StageStroke;
    if (index < 0) {
      if (incomingPts.length === 0) return;
      if (list.length >= maxStageStrokes) list.shift();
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
      const old = list[index];
      stroke = { ...old, display_name: info.display_name, avatar_version: info.avatar_version, color, width, done: done ? true : old.done, updated: now };
      list[index] = stroke;
    }
    if (incomingPts.length > 0) {
      const room = maxStrokePts - stroke.pts.length;
      if (room > 0) stroke.pts.push(...incomingPts.slice(0, room));
    }
    this.putList(target, list);
    this.watchStrokes();

    const onSharerScreen =
      app.rooms.sharing && target === me && app.rooms.sharingGroup === roomId && app.settings.show_screen_annotations;
    if (onSharerScreen && incomingPts.length > 0) {
      void invoke('screen_draw_update', { monitor: this.stage.share.sharingMonitor, user: sender, strokeId, pts: incomingPts, color, width, scale }).catch(() => {});
    }
    animating();
  }

  onClear(roomId: string, event: RoomEvent, me: string | null) {
    const sender = event.user_id;
    const target = event.target;
    if (!sender || !target || sender === me) return;
    const strokeId = event.stroke_id ?? undefined;
    const clearAll = !!event.clear_all && sender === target;
    const list = this.strokes[target];
    if (clearAll) {
      this.dropTarget(target);
      delete this.stage.gifs.items[target];
    } else if (list) {
      const rest = strokeId
        ? list.filter((s) => !(s.stroke_id === strokeId && s.user_id === sender))
        : list.filter((s) => s.user_id !== sender);
      if (rest.length === 0) this.dropTarget(target);
      else this.putList(target, rest);
    }
    if (app.rooms.sharing && target === me && app.rooms.sharingGroup === roomId) {
      void invoke('screen_draw_clear', { user: sender, strokeId: strokeId ?? null, clearAll }).catch(() => {});
    }
    animating();
  }

  streamStopped(uid: string) {
    if (this.mode === uid) {
      this.activeOwn = null;
      this.pendingPts = null;
      this.mode = null;
    }
  }
}
