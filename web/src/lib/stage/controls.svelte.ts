import { animating } from '../anim.svelte';
import { app, isDm } from '../state.svelte';
import { controlsIdleMs } from './constants';
import type { Stage } from './stage.svelte';

export class ControlsStore {
  /** Lights-off Theater / Cinema mode on the stage. */
  cinemaMode = $state(false);
  moreMenu = $state<{ stream: string; x: number; y: number; up: boolean } | null>(null);
  idle = $state(false);
  private timer: ReturnType<typeof setTimeout> | null = null;
  private held = false;

  constructor(private stage: Stage) {}

  cinemaActive(): boolean {
    const group = app.rooms.selected;
    return !app.layout.mobile && !app.window.fullscreen && this.cinemaMode && !!group && ((!isDm(group) && app.rooms.stageView) || this.stage.dm.live());
  }

  toggleCinemaMode() {
    this.cinemaMode = !this.cinemaMode;
    this.moreMenu = null;
    this.poke();
    animating();
  }

  toggleMoreMenu(userId: string, x: number, y: number, up = false) {
    if (this.moreMenu?.stream === userId) {
      this.moreMenu = null;
      return;
    }
    this.stage.volume.menu = null;
    this.stage.filters.menuStream = null;
    this.stage.reactions.barStream = null;
    this.moreMenu = { stream: userId, x, y, up };
    animating();
  }

  closeMoreMenu() {
    this.moreMenu = null;
    animating();
  }

  poke() {
    if (this.idle) {
      this.idle = false;
      animating();
    }
    if (this.timer) clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.timer = null;
      if (this.held || this.stage.draw.mode != null || this.stage.reactions.barStream != null) return;
      this.idle = true;
      animating();
    }, controlsIdleMs);
  }

  hold(held: boolean) {
    this.held = held;
    this.poke();
  }
}
