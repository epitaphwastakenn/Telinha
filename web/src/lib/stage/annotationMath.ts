import { stagePalette } from './constants';

export function laserTrailConfigOf(idx: number | undefined): { maxNormLen: number; maxScreenPx: number; durationMs: number; maxPoints: number } {
  return [
    { maxNormLen: 0.14, maxScreenPx: 220, durationMs: 240, maxPoints: 36 },
    { maxNormLen: 0.24, maxScreenPx: 380, durationMs: 360, maxPoints: 56 },
    { maxNormLen: 0.36, maxScreenPx: 540, durationMs: 480, maxPoints: 76 },
  ][idx ?? 1] ?? { maxNormLen: 0.24, maxScreenPx: 380, durationMs: 360, maxPoints: 56 };
}

export function clampNormalizedTrail(trail: Array<{ x: number; y: number; at: number }>, maxNormLen: number, maxPoints: number) {
  if (trail.length > maxPoints) trail.splice(0, trail.length - maxPoints);
  let total = 0;
  for (let i = trail.length - 1; i >= 1; i--) {
    const seg = Math.hypot(trail[i].x - trail[i - 1].x, trail[i].y - trail[i - 1].y);
    if (total + seg > maxNormLen) {
      const remain = Math.max(0, maxNormLen - total);
      if (seg > 1e-5 && remain > 1e-4) {
        const t = remain / seg;
        trail[i - 1] = {
          x: trail[i].x + (trail[i - 1].x - trail[i].x) * t,
          y: trail[i].y + (trail[i - 1].y - trail[i].y) * t,
          at: trail[i - 1].at,
        };
        if (i - 1 > 0) trail.splice(0, i - 1);
      } else {
        trail.splice(0, i);
      }
      break;
    }
    total += seg;
  }
}

export function annotationScaleOf(sizeIdx: number | undefined): number {
  return [0.8, 1.0, 1.28][sizeIdx ?? 1] ?? 1.0;
}

export function pingDurationMsOf(durIdx: number | undefined): number {
  return [1600, 2600, 4000][durIdx ?? 1] ?? 2600;
}

export function stageUserColor(seed: string): number {
  let h = 2166136261;
  for (let i = 0; i < seed.length; i++) h = Math.imul(h ^ seed.charCodeAt(i), 16777619);
  return stagePalette[(h >>> 0) % stagePalette.length];
}
