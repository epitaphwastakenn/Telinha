// Port of crates/app/src/ui/anim.rs: easing, `approach` and `spring` stepped per frame,
// and the clock that drives looping motion. Like the GPUI app, nothing redraws unless a
// transition runs or something on screen loops.

import { onDestroy } from 'svelte';
import { setAway } from './stillWhenAway';

let calmMotion = false;
let motionSpeed: number | null = 1;

export function setCalm(on: boolean) {
  calmMotion = on;
}
export const calm = () => calmMotion;
export function setMotion(speed: number | null) {
  motionSpeed = speed;
  if (speed != null && looping > 0 && !isWindowPaused()) scheduleAmbient();
}
export const motion = () => motionSpeed;

export const clamp01 = (t: number) => Math.min(1, Math.max(0, t));

/** Moves `value` toward `target` with exponential smoothing and snaps once close. */
export function approach(value: number, target: number, rate: number, dt: number, speed: number | null = motionSpeed): number {
  if (speed == null) return target;
  let v = value + (target - value) * (1 - Math.exp(-rate * speed * dt));
  if (Math.abs(v - target) < 0.00035) v = target;
  else animating();
  return v;
}

/** Spring toward `target`; returns [value, velocity]. Snaps once at rest. */
export function spring(
  value: number, velocity: number, target: number, stiffness: number, damping: number, dt: number,
  speed: number | null = motionSpeed,
): [number, number] {
  if (speed == null) return [target, 0];
  // Calm motion never overshoots.
  const d = calmMotion ? Math.max(damping, 1) : damping;
  const friction = 2 * Math.sqrt(stiffness) * d;
  let left = dt * speed;
  let [v, vel] = [value, velocity];
  while (left > 0) {
    const step = Math.min(left, 1 / 240);
    vel += (stiffness * (target - v) - friction * vel) * step;
    v += vel * step;
    left -= step;
  }
  if (Math.abs(v - target) < 0.04 && Math.abs(vel) < 1.2) return [target, 0];
  animating();
  return [v, vel];
}

export function easeOutCubic(t: number) {
  return 1 - Math.pow(1 - clamp01(t), 3);
}

export function easeOutQuint(t: number) {
  return 1 - Math.pow(1 - clamp01(t), 5);
}

/** GPU-composited Svelte enter/exit transition for modals, popovers and menus. */
export function popTransition(
  _node: Element,
  { y = -8, scale = 0.96, duration = 175 }: { y?: number; scale?: number; duration?: number } = {},
) {
  const spd = motionSpeed;
  const dur = spd == null ? 0 : Math.round(duration / spd);
  const dy = calmMotion ? 0 : y;
  const s0 = calmMotion ? 1 : scale;
  return {
    duration: dur,
    easing: easeOutQuint,
    css: (t: number) =>
      `opacity:${t};transform:translate3d(0,${((1 - t) * dy).toFixed(2)}px,0) scale(${(s0 + (1 - s0) * t).toFixed(4)})`,
  };
}

/** GPU-composited Svelte fade transition for modal scrims. */
export function fadeTransition(_node: Element, { duration = 150 }: { duration?: number } = {}) {
  const spd = motionSpeed;
  return {
    duration: spd == null ? 0 : Math.round(duration / spd),
    easing: easeOutCubic,
    css: (t: number) => `opacity:${t}`,
  };
}

/** Overshoots by about `amount` (0.1 is a tenth) before settling at 1. */
export function easeOutOvershoot(t: number, amount: number) {
  if (calmMotion) return easeOutCubic(t);
  const x = clamp01(t);
  const c1 = (1.70158 * amount) / 0.1;
  const c3 = c1 + 1;
  return 1 + c3 * Math.pow(x - 1, 3) + c1 * Math.pow(x - 1, 2);
}

export function easeOutBack(t: number) {
  if (calmMotion) return easeOutCubic(t);
  const x = clamp01(t);
  const c1 = 1.70158;
  const c3 = c1 + 1;
  return 1 + c3 * Math.pow(x - 1, 3) + c1 * Math.pow(x - 1, 2);
}

export function smoothstep(from: number, to: number, x: number) {
  const t = clamp01((x - from) / (to - from));
  return t * t * (3 - 2 * t);
}

export const lerp = (from: number, to: number, t: number) => from + (to - from) * t;

/** 0..1 sine pulse with the given frequency in Hz. */
export function pulseValue(seconds: number, hz: number) {
  const wave = Math.sin(seconds * hz * Math.PI * 2);
  // Calm motion breathes instead of blinking.
  return wave * (calmMotion ? 0.18 : 0.5) + 0.5;
}

/** Seconds since `start` (ms timestamp) at the motion's speed, or null with motion off. */
export function elapsed(start: number, speed: number | null = motionSpeed): number | null {
  return speed == null ? null : ((performance.now() - start) / 1000) * speed;
}

/** How far, 0 to 1, a transition of `seconds` begun at `start` has got. */
export function progress(start: number, seconds: number, speed: number | null = motionSpeed): number {
  if (speed == null) return 1;
  const t = (((performance.now() - start) / 1000) * speed) / seconds;
  if (t < 1) {
    animating();
    return t;
  }
  return 1;
}

// ---- Frames ----------------------------------------------------------------------

type Step = (dt: number) => void;
const steppers = new Set<Step>();
let wanted = false;
let looping = 0;
let raf = 0;
let ambientTimer: ReturnType<typeof setTimeout> | null = null;
let last = performance.now();

/** The clock looping motion reads: seconds since the app started, at about 30 fps. */
class Clock {
  t = $state(0);
  /** Each display frame while a transition runs. */
  frame = $state(0);
}
export const clock = new Clock();
const epoch = performance.now();
let lastAmbient = 0;

function clearAmbientTimer() {
  if (ambientTimer != null) {
    clearTimeout(ambientTimer);
    ambientTimer = null;
  }
}

function ambientActive(): boolean {
  return looping > 0 && motionSpeed != null && pausedSince == null && (typeof document === 'undefined' || !document.hidden);
}

/** A transition is under way: run the next frame. */
export function animating() {
  wanted = true;
  clearAmbientTimer();
  schedule();
}

function schedule() {
  if (!raf) raf = requestAnimationFrame(tick);
}

function scheduleAmbient(now = performance.now()) {
  if (raf || ambientTimer != null || !ambientActive()) return;
  const wait = Math.max(0, 33 - (now - lastAmbient));
  if (wait <= 2) {
    schedule();
  } else {
    ambientTimer = setTimeout(() => {
      ambientTimer = null;
      if (wanted || ambientActive()) schedule();
    }, wait);
  }
}

function tick(now: number) {
  raf = 0;
  const runSteps = wanted;
  // The window sleeps between changes: a transition starting after a pause steps from
  // one display frame ago, not from whenever it last drew.
  const longest = runSteps ? 0.1 : 1 / 60;
  const dt = Math.min((now - last) / 1000, longest);
  last = now;
  wanted = false;
  if (runSteps) {
    for (const step of steppers) step(dt);
    clock.frame++;
  }
  // Looping decorative motion is capped at 30 fps (the GPUI app's `AMBIENT`), and
  // completely paused while the window is hidden/away or motion is turned off.
  if (ambientActive() && (wanted || now - lastAmbient >= 32)) {
    lastAmbient = now;
    clock.t = (now - epoch) / 1000;
  }
  if (wanted) schedule();
  else if (ambientActive()) scheduleAmbient(now);
}

// Input changes state that transitions follow: step them from the next frame (the GPUI
// app redraws on every click for the same reason).
for (const type of ['pointerdown', 'pointerup', 'touchstart', 'touchend', 'keydown', 'wheel']) {
  addEventListener(type, animating, { capture: true, passive: true });
}

/** Calls `step(dt)` every frame while anything animates; returns the unsubscribe. */
export function onFrame(step: Step): () => void {
  steppers.add(step);
  animating();
  return () => steppers.delete(step);
}

/** For a component whose look loops with `clock.t`: keeps the clock running while it lives. */
export function useClock() {
  looping++;
  scheduleAmbient();
  onDestroy(() => {
    looping = Math.max(0, looping - 1);
    if (looping === 0) clearAmbientTimer();
  });
}

/** Keeps the ambient clock running only while `active()` is true. */
export function useClockWhen(active: () => boolean) {
  $effect(() => {
    if (!active()) return;
    looping++;
    scheduleAmbient();
    return () => {
      looping = Math.max(0, looping - 1);
      if (looping === 0) clearAmbientTimer();
    };
  });
}

/** Seconds since the app started (the GPUI app's `start_time.elapsed()`). */
export const seconds = () => (performance.now() - epoch) / 1000;

/** Deterministic pseudo-random in 0..1 for particle `i` (art.rs `hash`). */
export function hash(i: number, salt: number) {
  let x = Math.imul(i >>> 0, 0x9e3779b9) ^ Math.imul(salt >>> 0, 0x85ebca6b);
  x >>>= 0;
  x ^= x >>> 15;
  x = Math.imul(x, 0x2c1b3c6d) >>> 0;
  x ^= x >>> 12;
  return (x & 0xffff) / 65535;
}

// ---- Looping art pauses while the window is in the back --------------------------

/** Pause of looping art while the window is in the back: since when, and the total so far. */
let pausedSince: number | null = null;
let pausedTotal = 0;

export const isWindowPaused = () => pausedSince != null;

export function setWindowActive(active: boolean) {
  const now = performance.now();
  if (!active && pausedSince == null) {
    pausedSince = now;
    clearAmbientTimer();
  }
  if (active && pausedSince != null) {
    pausedTotal += now - pausedSince;
    pausedSince = null;
  }
  // GIFs hold still in the background and play on from there (0.9.3).
  setAway(!active);
  if (active) animating();
}

/** Time given to looping art that holds still (shown only on hover). */
export const STILL = -1;
/** Moment of the loop that still art shows. */
const STILL_POSE = 2.4;

/** The time looping art is drawn at for clock time `t` (`anim::art_frame`). */
export function artTime(t: number): number {
  if (t < 0) return STILL_POSE;
  const paused = (pausedTotal + (pausedSince != null ? performance.now() - pausedSince : 0)) / 1000;
  const shown = Math.max(t - paused, 0);
  return calmMotion ? shown * 0.5 : shown;
}
