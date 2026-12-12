import { animating, approach } from '../anim.svelte';
import { streamZoomMax, streamZoomMin } from './constants';
import type { StreamZoom } from './types';

export class ZoomStore {
  /** Local smooth zoom & pan per stream user_id. */
  zooms = $state<Record<string, StreamZoom>>({});
  gestureOwned = false;

  step(dt: number, m: number | null): boolean {
    let active = false;
    for (const [id, z] of Object.entries(this.zooms)) {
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
        active = true;
      } else if (z.targetScale <= 1.001) {
        delete this.zooms[id];
      } else {
        z.scale = z.targetScale;
        z.panX = z.targetPanX;
        z.panY = z.targetPanY;
      }
    }
    return active;
  }

  clear() {
    this.zooms = {};
  }

  /** Current visual zoom scale of `target` (`1` when unzoomed). */
  scaleOf(target: string): number {
    return this.zooms[target]?.scale ?? 1;
  }

  /** Resets local zoom on `target` smoothly back to `1x`. */
  reset(target: string) {
    const z = this.zooms[target];
    if (!z) return;
    z.targetScale = 1;
    z.targetPanX = 0;
    z.targetPanY = 0;
    animating();
  }

  /** Zooms `target` in or out anchored at normalized fitted-box coordinates `(fx, fy)` in `[0..1]`. */
  zoomAt(target: string, deltaY: number, fx: number, fy: number) {
    const cur = this.zooms[target] ?? { scale: 1, targetScale: 1, panX: 0, panY: 0, targetPanX: 0, targetPanY: 0 };
    const clampedFx = Math.min(1, Math.max(0, fx));
    const clampedFy = Math.min(1, Math.max(0, fy));
    // Video coordinate currently under the cursor (using the current target so rapid wheel ticks accumulate seamlessly)
    const vx = cur.targetPanX + clampedFx / cur.targetScale;
    const vy = cur.targetPanY + clampedFy / cur.targetScale;

    // Exponential zoom factor so trackpads and mouse wheels both feel natural and seamless
    const factor = Math.exp(-deltaY * 0.0018);
    let nextScale = Math.min(streamZoomMax, Math.max(streamZoomMin, cur.targetScale * factor));
    if (nextScale < 1.03 && deltaY > 0) nextScale = 1;

    if (nextScale <= 1) {
      if (this.zooms[target]) {
        this.zooms[target].targetScale = 1;
        this.zooms[target].targetPanX = 0;
        this.zooms[target].targetPanY = 0;
        animating();
      }
      return;
    }

    const maxPan = Math.max(0, 1 - 1 / nextScale);
    const nextPanX = Math.min(maxPan, Math.max(0, vx - clampedFx / nextScale));
    const nextPanY = Math.min(maxPan, Math.max(0, vy - clampedFy / nextScale));

    if (!this.zooms[target]) {
      this.zooms[target] = { scale: cur.scale, targetScale: nextScale, panX: cur.panX, panY: cur.panY, targetPanX: nextPanX, targetPanY: nextPanY };
    } else {
      const z = this.zooms[target];
      z.targetScale = nextScale;
      z.targetPanX = nextPanX;
      z.targetPanY = nextPanY;
    }
    animating();
  }

  pinch(target: string, factor: number, fx: number, fy: number, pfx: number, pfy: number) {
    const cur = this.zooms[target];
    const scale = cur?.targetScale ?? 1;
    const next = Math.min(streamZoomMax, Math.max(streamZoomMin, scale * factor));
    const maxPan = Math.max(0, 1 - 1 / next);
    const panX = Math.min(maxPan, Math.max(0, (cur?.targetPanX ?? 0) + pfx / scale - fx / next));
    const panY = Math.min(maxPan, Math.max(0, (cur?.targetPanY ?? 0) + pfy / scale - fy / next));
    this.zooms[target] = { scale: next, targetScale: next, panX, panY, targetPanX: panX, targetPanY: panY };
    animating();
  }

  settle(target: string) {
    const z = this.zooms[target];
    if (z && z.targetScale < 1.06) this.reset(target);
  }

  /** Pans an already-zoomed stream by `(dfx, dfy)` in normalized fitted-box units. */
  pan(target: string, dfx: number, dfy: number) {
    const z = this.zooms[target];
    if (!z || z.targetScale <= 1.001) return;
    const maxPan = Math.max(0, 1 - 1 / z.targetScale);
    z.targetPanX = Math.min(maxPan, Math.max(0, z.targetPanX - dfx / z.targetScale));
    z.targetPanY = Math.min(maxPan, Math.max(0, z.targetPanY - dfy / z.targetScale));
    z.panX = z.targetPanX;
    z.panY = z.targetPanY;
    animating();
  }
}
