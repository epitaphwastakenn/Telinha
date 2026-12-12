import { animating, approach } from '../anim.svelte';
import { invoke } from '../api';
import { app } from '../state.svelte';
import type { Stage } from './stage.svelte';

export class VolumeStore {
  menu = $state<string | null>(null);
  menuX = $state(0);
  menuY = $state(0);
  menuAnim = $state(0);
  dragging = $state<string | null>(null);
  levels = $state<Record<string, number>>({});
  muted = $state<Record<string, boolean>>({});
  private levelSave: ReturnType<typeof setTimeout> | null = null;
  private dragStop: (() => void) | null = null;

  constructor(private stage: Stage) {}

  step(dt: number, m: number | null) {
    this.menuAnim = approach(this.menuAnim, this.menu != null ? 1 : 0, 18, dt, m);
  }

  openMenu(id: string, x: number, y: number) {
    this.stage.controls.moreMenu = null;
    const [width, height, gap, edge] = [296, 250, 8, 8];
    const [vw, vh] = [app.layout.viewportW, app.layout.viewportH];
    const clamp = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo), hi);
    this.menuX = clamp(x + gap + width <= vw - edge ? x + gap : x - gap - width, edge, Math.max(vw - width - edge, edge));
    this.menuY = clamp(y + gap + height <= vh - edge ? y + gap : y - gap - height, edge, Math.max(vh - height - edge, edge));
    if (this.menu !== id) this.menuAnim = 0;
    this.menu = id;
    animating();
  }

  closeMenu() {
    this.menu = null;
    this.dragging = null;
    animating();
  }

  /** The tile's right click. */
  toggleMenu(id: string, x: number, y: number) {
    if (this.menu === id) this.menu = null;
    else this.openMenu(id, x, y);
    this.dragging = null;
    animating();
  }

  of(user: string): number {
    return this.levels[user] ?? app.settings.stream_levels[user] ?? 100;
  }

  isMuted(user: string): boolean {
    return this.muted[user] ?? app.settings.stream_silenced[user] ?? false;
  }

  /** What the player gets: 0 to 2 (the level over 100), 0 while muted. */
  value(user: string): number {
    return this.isMuted(user) ? 0 : this.of(user) / 100;
  }

  private remember(user: string) {
    app.settings.stream_levels = { ...app.settings.stream_levels, [user]: this.of(user) };
    app.settings.stream_silenced = { ...app.settings.stream_silenced, [user]: this.isMuted(user) };
    if (this.levelSave) clearTimeout(this.levelSave);
    this.levelSave = setTimeout(() => app.saveSettings(), 600);
  }

  private send(user: string) {
    const viewer = this.stage.watch.viewers[user];
    if (viewer) viewer.setVolume(this.value(user));
    else if (app.rooms.watching.has(user)) void invoke('watch_volume', { user, volume: this.value(user) }).catch(() => {});
  }

  set(user: string, level: number) {
    this.levels[user] = Math.min(Math.max(Math.round(level), 0), 200);
    this.remember(user);
    this.send(user);
  }

  /** The slider is 264 wide, 16 inside the menu's edge. */
  setFromCursor(user: string, cursorX: number) {
    this.set(user, ((cursorX - this.menuX - 16) / 264) * 200);
  }

  toggleMute(user: string) {
    this.muted[user] = !this.isMuted(user);
    this.remember(user);
    this.send(user);
  }

  /** The slider was pressed: follows the mouse until it is let go (`drag_to` / `end_drags`). */
  beginDrag(user: string, event: PointerEvent) {
    if (this.isMuted(user)) this.toggleMute(user);
    this.dragging = user;
    this.setFromCursor(user, event.clientX);
    this.dragStop?.();
    const move = (e: PointerEvent) => this.setFromCursor(user, e.clientX);
    const stop = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', stop);
      removeEventListener('pointercancel', stop);
      this.dragging = null;
      this.dragStop = null;
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', stop);
    addEventListener('pointercancel', stop);
    this.dragStop = stop;
  }
}
