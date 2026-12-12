// Port of crates/app/src/ui/reveal.rs: a theme change revealed as a circle growing from
// where it was picked (the idea comes from Omarchy's theme switch).
//
// GPUI keeps a snapshot of the frame drawn with the old colours and lays it over the new
// ones with a circle cut out of it that grows until the old colours are gone. Here the
// View Transitions API takes that snapshot: `::view-transition-old(root)` is laid over the
// live page (`::view-transition-new`) with the same hole (a radial mask, feathered by 56 px)
// and the same `ease_out_cubic` growth over 0.6 s / motion speed.

import { getCurrentWindow } from '@tauri-apps/api/window';
import { tick } from 'svelte';
import { easeOutCubic } from './anim.svelte';
import { app } from './state.svelte';
import { motionSpeed } from './theme';

/** How long the circle takes to pass the farthest corner at normal motion, in seconds. */
const DURATION = 0.6;
/** Width of the circle's soft edge, in points. */
const FEATHER = 56;
/** Keyframes sampled from the easing, so the browser interpolates it linearly in between. */
const SAMPLES = 40;

let styled = false;
function installStyle() {
  if (styled) return;
  styled = true;
  try {
    CSS.registerProperty({ name: '--reveal-r', syntax: '<length>', inherits: false, initialValue: '0px' });
  } catch {
    // Already registered.
  }
  const style = document.createElement('style');
  style.textContent = `
::view-transition-group(root),
::view-transition-image-pair(root),
::view-transition-old(root),
::view-transition-new(root) {
  animation: none;
  mix-blend-mode: normal;
}
::view-transition-old(root) {
  z-index: 1;
  -webkit-mask-image: radial-gradient(circle at var(--reveal-x) var(--reveal-y), transparent var(--reveal-r), #000 calc(var(--reveal-r) + ${FEATHER}px));
  mask-image: radial-gradient(circle at var(--reveal-x) var(--reveal-y), transparent var(--reveal-r), #000 calc(var(--reveal-r) + ${FEATHER}px));
}`;
  document.head.appendChild(style);
}

type Point = { x: number; y: number };

/** The centre of the window (where the automatic theme reveals from). */
export const windowCenter = (): Point => ({ x: innerWidth / 2, y: innerHeight / 2 });

/** Where a click happened, as the point to reveal from. */
export const clickPoint = (e: MouseEvent): Point => ({ x: e.clientX, y: e.clientY });

/**
 * Reveals the colour change that `change` makes, as a circle growing from `origin` (where it
 * was picked; the window's centre when omitted). With motion off the change is instant.
 */
export function revealTheme(change: () => void, origin: Point = windowCenter()): void {
  const speed = motionSpeed(app.settings);
  if (speed == null || typeof document.startViewTransition !== 'function') {
    change();
    return;
  }
  installStyle();
  const root = document.documentElement;
  const { x, y } = origin;
  const farthest = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  root.style.setProperty('--reveal-x', `${x}px`);
  root.style.setProperty('--reveal-y', `${y}px`);
  root.style.setProperty('--reveal-r', `${-FEATHER}px`);
  const transition = document.startViewTransition(async () => {
    change();
    await tick();
  });
  void transition.ready.then(() => {
    // Closed at the start (the edge still outside the window), past the farthest corner at the end.
    const frames = Array.from({ length: SAMPLES + 1 }, (_, i) => ({
      '--reveal-r': `${easeOutCubic(i / SAMPLES) * (farthest + FEATHER) - FEATHER}px`,
    }));
    root.animate(frames, {
      duration: (DURATION / speed) * 1000,
      easing: 'linear',
      fill: 'forwards',
      pseudoElement: '::view-transition-old(root)',
    });
  }).catch(() => {});
  void transition.finished.finally(() => {
    root.style.removeProperty('--reveal-x');
    root.style.removeProperty('--reveal-y');
    root.style.removeProperty('--reveal-r');
  });
}

/** With the automatic theme on, light or dark as Windows is now (`follow_windows_theme`). */
export async function followWindowsTheme(): Promise<void> {
  if (!app.settings.auto_theme) return;
  const theme = await systemTheme();
  const mode = theme === 'light' ? 'Light' : app.settings.theme === 'Oled' ? 'Oled' : 'Dark';
  if (mode !== app.settings.theme) {
    revealTheme(() => {
      app.settings.theme = mode;
      app.saveSettings();
    });
  }
}

/** The system's light or dark: Windows's (the window's theme), or a phone's (the page's). */
async function systemTheme(): Promise<'light' | 'dark' | null> {
  if (app.layout.mobile) return matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark';
  return getCurrentWindow().theme();
}

/** Follows Windows's light/dark switch while the automatic theme is on; returns the stop. */
export function watchWindowsTheme(): () => void {
  void followWindowsTheme();
  if (app.layout.mobile) {
    const query = matchMedia('(prefers-color-scheme: light)');
    const changed = () => void followWindowsTheme();
    query.addEventListener('change', changed);
    return () => query.removeEventListener('change', changed);
  }
  let stop = () => {};
  void getCurrentWindow()
    .onThemeChanged(() => void followWindowsTheme())
    .then((un) => (stop = un));
  return () => stop();
}
