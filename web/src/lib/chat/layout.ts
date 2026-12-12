export interface ScrollMetrics {
  top: number;
  height: number;
  view: number;
}

export function rowPadding(style: number, mine: boolean, narrow: boolean, head: boolean): number[] {
  return style === 1 ? [12, 48, head ? 4 : 1, 1] : style === 2 ? (mine ? [narrow ? 40 : 96, 14, head ? 10 : 2, 2] : [54, narrow ? 24 : 96, head ? 10 : 2, 2]) : [60, narrow ? 12 : 20, head ? 12 : 1, 1];
}

export function scrollMax(metrics: ScrollMetrics): number {
  return Math.max(metrics.height - metrics.view, 0);
}

export function thumbOf(metrics: ScrollMetrics, max: number): { size: number; top: number } | null {
  const viewport = metrics.view;
  if (max < 1 || viewport < 60) return null;
  const size = Math.min(Math.max((viewport * viewport) / (viewport + max), 36), viewport);
  const top = (viewport - size) * Math.min(Math.max(metrics.top / Math.max(max, 1), 0), 1);
  return { size, top };
}

export function pageTarget(y: number, thumbTop: number, metrics: ScrollMetrics): number {
  const page = Math.max(metrics.view - 40, 40);
  return y < thumbTop ? metrics.top - page : metrics.top + page;
}

export function dragTarget(from: number, moved: number, max: number, view: number, thumbSize: number): number {
  return Math.min(Math.max(from + (moved * max) / Math.max(view - thumbSize, 1), 0), max);
}

export function lastAtOrAbove(count: number, offsetAt: (index: number) => number, line: number): number {
  let low = 0;
  let high = count - 1;
  let found = -1;
  while (low <= high) {
    const mid = (low + high) >> 1;
    if (offsetAt(mid) <= line) {
      found = mid;
      low = mid + 1;
    } else high = mid - 1;
  }
  return found;
}

export function flashAmount(elapsed: number, flashMs: number): number {
  const x = elapsed / flashMs;
  return 1 - Math.min(Math.max((x - 0.35) / 0.65, 0), 1);
}
