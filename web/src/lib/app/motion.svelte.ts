import { animating, approach, spring } from '../anim.svelte';
import { motionSpeed } from '../theme';
import type { App } from './app.svelte';
import type { RailPill, RailTarget } from './types';

export const parallaxReach = 0.06;
const finestDrift = 0.12;

export class MotionStore {
  photoFade = $state(1);
  parallax = $state.raw<[number, number]>([0, 0]);
  parallaxTarget: [number, number] = [0, 0];
  private drift: [number, number] = [0, 0];
  railPop = $state<{ key: string; at: number } | null>(null);
  groupDir = 1;
  artHover = $state<string | null>(null);
  /** The rail's tall pill: where its edges have got to, relative to the rail list. */
  railPill = $state.raw<RailPill | null>(null);
  railTarget: RailTarget | null = null;

  constructor(private app: App) {}

  /** Follows the mouse for the photo's drift (`track_parallax`). */
  trackParallax(x: number, y: number) {
    const b = this.app.settings.backdrop;
    if (!b || !b.parallax || !this.app.window.active || this.app.window.fullscreen) return;
    // Where the mouse is, -1 to 1 across the window.
    const target: [number, number] = [
      Math.min(1, Math.max(-1, (x / Math.max(this.app.layout.viewportW, 1)) * 2 - 1)),
      Math.min(1, Math.max(-1, (y / Math.max(this.app.layout.viewportH, 1)) * 2 - 1)),
    ];
    if (Math.abs(target[0] - this.parallaxTarget[0]) + Math.abs(target[1] - this.parallaxTarget[1]) > 0.004) {
      this.parallaxTarget = target;
      animating();
    }
  }

  updateAnimations(dt: number) {
    const { dialogs, layout, boot, updates } = this.app;
    const m = motionSpeed(this.app.settings);
    const on = (b: boolean) => (b ? 1 : 0);
    dialogs.shareModalAnim = approach(dialogs.shareModalAnim, on(dialogs.shareOpen), dialogs.shareOpen ? 16 : 20, dt, m);
    dialogs.settingsAnim = approach(dialogs.settingsAnim, on(dialogs.settingsOpen), 16, dt, m);
    dialogs.profileAnim = approach(dialogs.profileAnim, on(dialogs.profileOpen), 16, dt, m);
    layout.membersAnim = approach(layout.membersAnim, on(layout.membersOpen), layout.resizingMembers ? 60 : 15, dt, m);
    dialogs.inviteAnim = approach(dialogs.inviteAnim, on(dialogs.inviteMenuOpen), 18, dt, m);
    dialogs.memberMenuAnim = approach(dialogs.memberMenuAnim, on(dialogs.memberMenu != null), 20, dt, m);
    if (dialogs.groupSettingsOpen) dialogs.groupSettingsAnim = approach(dialogs.groupSettingsAnim, 1, 14, dt, m);
    dialogs.createGroupAnim = approach(dialogs.createGroupAnim, on(dialogs.createGroupOpen), 16, dt, m);
    dialogs.friendMenuAnim = approach(dialogs.friendMenuAnim, on(dialogs.friendMenu != null), 20, dt, m);
    this.app.chat.step(dt, m);
    this.stepRailPill(dt, m);
    const elapsed = (performance.now() - boot.started) / 1000;
    // The splash stays while an update downloads (it restarts the app when done).
    const downloading = updates.downloading();
    if (boot.booting && !downloading && (boot.done || elapsed > 30)) boot.booting = false;
    boot.splashAnim = approach(boot.splashAnim, on(boot.booting || downloading), 8, dt, m);
    this.photoFade = approach(this.photoFade, 1, 5, dt, m);
    if (boot.booting) animating();
    this.stepParallax(dt, m);
    if (this.railPop && (performance.now() - this.railPop.at) / 1000 * (m ?? 1) < 0.5) animating();
  }

  /** The photo drifts after the mouse, moved again only once it is worth a fraction of a pixel. */
  private stepParallax(dt: number, m: number | null) {
    const [to, from, shown] = [this.parallaxTarget, this.drift, this.parallax];
    if (to[0] === from[0] && to[1] === from[1] && shown === from) return;
    const { viewportW, viewportH } = this.app.layout;
    const reach = (parallaxReach * Math.min(this.app.settings.backdrop?.parallax_amount ?? 0, 100)) / 100;
    const pixels = (a: [number, number], b: [number, number]) => Math.max(Math.abs(a[0] - b[0]) * viewportW, Math.abs(a[1] - b[1]) * viewportH) * reach;
    const settled = pixels(from, to) < finestDrift;
    this.drift = settled ? [to[0], to[1]] : [approach(from[0], to[0], 4, dt, m), approach(from[1], to[1], 4, dt, m)];
    if (settled || pixels(this.drift, shown) >= finestDrift) this.parallax = this.drift;
  }

  /** The rail's pill springs to the selected tile (`Slider::step` at 900/300). */
  private stepRailPill(dt: number, m: number | null) {
    const to = this.railTarget;
    if (!to) {
      if (this.railPill) this.railPill = null;
      return;
    }
    const p = this.railPill;
    if (!p) {
      this.railPill = { top: to.top, bottom: to.bottom, vtop: 0, vbottom: 0 };
      return;
    }
    const forward = to.top + to.bottom > p.top + p.bottom;
    const [lowK, highK] = forward ? [300, 900] : [900, 300];
    const [top, vtop] = spring(p.top, p.vtop, to.top, lowK, 1, dt, m);
    const [bottom, vbottom] = spring(p.bottom, p.vbottom, to.bottom, highK, 1, dt, m);
    if (top !== p.top || bottom !== p.bottom || vtop !== p.vtop || vbottom !== p.vbottom) {
      this.railPill = { top, bottom, vtop, vbottom };
    }
  }

  setRailTarget(target: RailTarget | null) {
    const was = this.railTarget;
    if (was?.top === target?.top && was?.bottom === target?.bottom) return;
    this.railTarget = target;
    animating();
  }

  /** Time for the borders and nameplates of an area: the clock, or still (-1). */
  artT(hovered: boolean, t: number): number {
    return hovered || !this.app.settings.still_art ? t : -1;
  }
}
