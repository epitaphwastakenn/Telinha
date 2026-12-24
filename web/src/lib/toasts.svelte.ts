// Port of crates/app/src/ui/toast.rs: transient notifications that slide in at the
// bottom-right corner. `toast(kind, text)` is the app's `SealScreenApp::toast`.

import { animating, approach, onFrame } from './anim.svelte';
import { motionSpeed } from './theme';
import { app } from './state.svelte';

export type ToastKind = 'info' | 'success' | 'error';

export interface Toast {
  id: number;
  kind: ToastKind;
  text: string;
  /** When it came (ms, `performance.now()`): the bar shows the time left from here. */
  born: number;
  anim: number;
  closing: boolean;
}

/** How long a toast stays, in ms. */
export const lifetime = (kind: ToastKind) => (kind === 'error' ? 7000 : 3800);

class Toasts {
  list = $state<Toast[]>([]);
  seq = 0;
}

export const toasts = new Toasts();

export function toast(kind: ToastKind, text: string) {
  const existing = toasts.list.find((t) => t.text === text && !t.closing);
  if (existing) {
    existing.born = performance.now();
    animating();
    expire(kind);
    return;
  }
  toasts.seq += 1;
  toasts.list.push({ id: toasts.seq, kind, text, born: performance.now(), anim: 0, closing: false });
  while (toasts.list.filter((t) => !t.closing).length > 4) {
    const oldest = toasts.list.find((t) => !t.closing);
    if (oldest) oldest.closing = true;
  }
  animating();
  expire(kind);
}

function expire(kind: ToastKind) {
  setTimeout(animating, lifetime(kind) + 20);
}

/** A toast was clicked: it leaves. */
export function dismissToast(id: number) {
  const t = toasts.list.find((t) => t.id === id);
  if (t) t.closing = true;
  animating();
}

export function updateToasts(dt: number) {
  if (toasts.list.length === 0) return;
  const motion = motionSpeed(app.settings);
  const now = performance.now();
  for (const t of toasts.list) {
    if (now - t.born > lifetime(t.kind)) t.closing = true;
    t.anim = approach(t.anim, t.closing ? 0 : 1, 14, dt, motion);
  }
  if (toasts.list.some((t) => t.closing && t.anim <= 0.01)) {
    toasts.list = toasts.list.filter((t) => !(t.closing && t.anim <= 0.01));
  }
}

onFrame(updateToasts);
