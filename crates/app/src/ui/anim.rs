//! Frame-rate independent easing helpers used by every animated surface, and the
//! redraw scheduling that lets the window sit idle when nothing on it moves.
//!
//! The window draws only when something changed. Whatever is drawn from the clock
//! says when it needs its next frame:
//! - `approach` / `animating`: transitions, drawn at the display's rate until they settle;
//! - `pulse` / `ambient`: looping decorative motion, capped at `AMBIENT`;
//! - `redraw_at` / `redraw_in`: a change due at a known time (caret blink, toast expiry);
//! - `schedule` / `art_frame` (paint code): GIF frames and vector art, while on screen.
//!
//! Requests made while building the view are collected here and turned into a frame
//! request or a timer by `flush` at the end of `render`.

use gpui::{App, Bounds, Pixels, RenderImage, Task, Window, WindowId};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    time::{Duration, Instant},
};

/// Timed redraws land on this grid (a display frame at 60 Hz), so animations whose
/// frames fall close together share one redraw instead of drawing one each.
const GRID: Duration = Duration::from_nanos(16_666_667);
/// Frame interval of looping decorative motion (glows, avatar decorations, loaders):
/// every other grid tick, 30 fps.
pub const AMBIENT: Duration = Duration::from_nanos(2 * 16_666_667);

thread_local! {
    /// "Animações discretas": no overshoot, gentler pulses and slower art.
    static CALM: Cell<bool> = const { Cell::new(false) };
    /// The settings' motion speed, for widgets drawn without the app at hand.
    static MOTION: Cell<Option<f32>> = const { Cell::new(Some(1.)) };
    static NEXT: Cell<Option<Instant>> = const { Cell::new(None) };
    /// Last time looping art asked for a frame (see `schedule`).
    static LOOPING: Cell<Option<Instant>> = const { Cell::new(None) };
    static TIMERS: RefCell<HashMap<WindowId, (Instant, Task<()>)>> = RefCell::default();
    /// Per animated image: when it was first drawn (on `play_time`) and when it was
    /// drawn last.
    static GIF_CLOCKS: RefCell<HashMap<usize, (Duration, Instant)>> = RefCell::default();
    /// Pause of looping art and GIFs while the window is in the back: since when, and
    /// how long all earlier pauses lasted (see `paused`).
    static PAUSE: RefCell<(Option<Instant>, Duration)> = RefCell::default();
}

/// Turns the calm style of motion on or off (set from the settings every frame).
pub fn set_calm(on: bool) {
    CALM.with(|calm| calm.set(on));
}

pub fn calm() -> bool {
    CALM.with(Cell::get)
}

/// Publishes the motion speed (`None`: motion off), from the settings every frame.
pub fn set_motion(speed: Option<f32>) {
    MOTION.with(|motion| motion.set(speed));
}

pub fn motion() -> Option<f32> {
    MOTION.with(Cell::get)
}

/// Moves `value` toward `target` with exponential smoothing and snaps once close.
pub fn approach(value: &mut f32, target: f32, rate: f32, dt: f32, motion: Option<f32>) {
    let Some(speed) = motion else {
        *value = target;
        return;
    };
    *value += (target - *value) * (1.0 - (-rate * speed * dt).exp());
    if (*value - target).abs() < 0.002 {
        *value = target;
    } else {
        animating();
    }
}

/// Moves `value` toward `target` like a spring of `stiffness`, carrying `velocity`;
/// `damping` under 1 lets it overshoot and settle back. Snaps once at rest.
pub fn spring(
    value: &mut f32,
    velocity: &mut f32,
    target: f32,
    stiffness: f32,
    damping: f32,
    dt: f32,
    motion: Option<f32>,
) {
    let Some(speed) = motion else {
        *value = target;
        *velocity = 0.;
        return;
    };
    // Calm motion never overshoots.
    let damping = if calm() { damping.max(1.) } else { damping };
    let friction = 2. * stiffness.sqrt() * damping;
    // Small steps keep a stiff spring stable however long the frame took.
    let mut left = dt * speed;
    while left > 0. {
        let step = left.min(1. / 240.);
        *velocity += (stiffness * (target - *value) - friction * *velocity) * step;
        *value += *velocity * step;
        left -= step;
    }
    if (*value - target).abs() < 0.25 && velocity.abs() < 6. {
        *value = target;
        *velocity = 0.;
    } else {
        animating();
    }
}

/// Seconds since `start` at the motion's speed (`None`: motion off).
pub fn elapsed(start: Instant, motion: Option<f32>) -> Option<f32> {
    motion.map(|speed| start.elapsed().as_secs_f32() * speed)
}

/// Overshoots by about `amount` (0.1 is a tenth) before settling at 1.
pub fn ease_out_overshoot(t: f32, amount: f32) -> f32 {
    if calm() {
        return ease_out_cubic(t);
    }
    let t = t.clamp(0., 1.);
    // `ease_out_back`'s curve, with the constant that gives this overshoot.
    let c1 = 1.70158 * amount / 0.1;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

pub fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// How far, 0 to 1, a transition of `seconds` (at normal motion) begun at `start` has
/// got, booking the next frame until it ends.
pub fn progress(start: Instant, seconds: f32, motion: Option<f32>) -> f32 {
    let Some(speed) = motion else { return 1. };
    let t = start.elapsed().as_secs_f32() * speed / seconds;
    if t < 1. {
        animating();
        t
    } else {
        1.
    }
}

pub fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0., 1.)).powi(3)
}

pub fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

/// Overshoots slightly before settling; good for popovers and toasts.
pub fn ease_out_back(t: f32) -> f32 {
    if calm() {
        return ease_out_cubic(t);
    }
    let t = t.clamp(0., 1.);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// 0..1 sine pulse with the given frequency in Hz. Keeps the window redrawing while
/// it is drawn, less often for slow pulses (a 20 s drift needs no 30 fps).
pub fn pulse(seconds: f32, hz: f32) -> f32 {
    redraw_at(pulse_tick(hz));
    pulse_value(seconds, hz)
}

/// `pulse` without booking its next frame: for what something else keeps redrawing,
/// or what books its frames from paint code (see `pulse_frame`).
pub fn pulse_value(seconds: f32, hz: f32) -> f32 {
    let wave = (seconds * hz * std::f32::consts::TAU).sin();
    // Calm motion breathes instead of blinking.
    wave * if calm() { 0.18 } else { 0.5 } + 0.5
}

/// For a pulse of `hz` painted in `bounds`: books its next frame while it is on screen.
pub fn pulse_frame(window: &mut Window, cx: &mut App, bounds: Bounds<Pixels>, hz: f32) {
    if visible(window, bounds) {
        schedule(window, cx, pulse_tick(hz));
    }
}

/// When a pulse of `hz` needs its next frame.
fn pulse_tick(hz: f32) -> Instant {
    let step = (1. / (hz.max(0.01) * 40.)).clamp(AMBIENT.as_secs_f32(), 0.1);
    ambient_tick((step / AMBIENT.as_secs_f32()).round() as u32)
}

/// Hard caret blink: whether the caret shows `elapsed` in, booking the next toggle.
pub fn blink(elapsed: Duration) -> bool {
    const HALF_MS: u128 = 530;
    let ms = elapsed.as_millis();
    redraw_in(Duration::from_millis((HALF_MS - ms % HALF_MS) as u64));
    (ms / HALF_MS) % 2 == 0
}

/// Soft caret blink of text fields: its opacity `seconds` in. Redraws at the ambient
/// rate only while it fades, and sleeps while fully shown or hidden.
pub fn caret_fade(seconds: f32) -> f32 {
    use std::f32::consts::TAU;
    const PERIOD: f32 = 1.1;
    let alpha = ((seconds * TAU / PERIOD).cos() * 1.6 + 0.6).clamp(0., 1.);
    // Fractions of the period where the fade out starts (cos = 0.25) and ends (-0.375).
    let (shown_until, hidden_from) = ((0.25f32).acos() / TAU, (-0.375f32).acos() / TAU);
    let phase = (seconds / PERIOD).rem_euclid(1.);
    let wait = if alpha <= 0. {
        Some(1. - hidden_from - phase)
    } else if alpha >= 1. {
        Some(if phase < 0.5 { shown_until - phase } else { 1. + shown_until - phase })
    } else {
        None
    };
    match wait {
        Some(wait) if wait > 0. => redraw_in(Duration::from_secs_f32(wait * PERIOD)),
        _ => ambient(),
    }
    alpha
}

/// Seconds since the first call, for art drawn where no elapsed time is passed in.
pub fn clock() -> f32 {
    epoch().elapsed().as_secs_f32()
}

fn epoch() -> Instant {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *START.get_or_init(Instant::now)
}

/// First tick of a `step` grid at or after `at` (grids share one origin).
fn tick(at: Instant, step: Duration) -> Instant {
    let (origin, step) = (epoch(), step.as_nanos());
    let ticks = at.saturating_duration_since(origin).as_nanos().div_ceil(step);
    origin + Duration::from_nanos((ticks * step) as u64)
}

/// The `n`-th ambient tick from now (at least the next one).
fn ambient_tick(n: u32) -> Instant {
    let now = Instant::now();
    LOOPING.set(Some(now));
    tick(now + AMBIENT * (n.max(1) - 1) + Duration::from_nanos(1), AMBIENT)
}

/// A transition is under way: draw the very next frame.
pub fn animating() {
    redraw_at(Instant::now());
}

/// Something on screen loops by itself: draw again at the ambient rate.
pub fn ambient() {
    redraw_at(ambient_tick(1));
}

pub fn redraw_in(delay: Duration) {
    redraw_at(Instant::now() + delay);
}

/// Something on screen changes at `at` (only the earliest request counts).
pub fn redraw_at(at: Instant) {
    NEXT.with(|next| next.set(Some(next.get().map_or(at, |current| current.min(at)))));
}

/// Turns what this render asked for into the next frame: at once for transitions,
/// on a timer for everything else. Call at the end of the root view's `render`.
/// Returns true when the very next frame was requested.
pub fn flush(window: &mut Window, cx: &mut App) -> bool {
    let Some(at) = NEXT.with(Cell::take) else { return false };
    if at <= Instant::now() + Duration::from_millis(2) {
        window.request_animation_frame();
        true
    } else {
        schedule(window, cx, at);
        false
    }
}

/// Redraws `window` at the first grid tick from `at`, keeping one timer per window
/// (the earliest wins). Usable from paint code, which runs after `flush`.
pub fn schedule(window: &mut Window, cx: &mut App, at: Instant) {
    let id = window.window_handle().window_id();
    let now = Instant::now();
    // While looping art redraws at 30 fps anyway, everything else (GIF frames) waits
    // for those redraws too: a frame up to 33 ms late, but never more than 30 redraws
    // a second.
    let looping = LOOPING.get().is_some_and(|seen| now.duration_since(seen) < Duration::from_millis(100));
    let at = tick(at, if looping { AMBIENT } else { GRID });
    TIMERS.with_borrow_mut(|timers| {
        if let Some((pending, _)) = timers.get(&id)
            && *pending > now
            && *pending <= at
        {
            return;
        }
        // A hair late rather than early: an early wake would draw the same frame again.
        let delay = at.saturating_duration_since(now) + Duration::from_millis(1);
        let task = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(delay).await;
            let _ = cx.update(|window, _| window.refresh());
        });
        timers.insert(id, (at, task));
    });
}

/// Whether `bounds` shows through the clipping of the element being painted.
pub fn visible(window: &Window, bounds: Bounds<Pixels>) -> bool {
    window.content_mask().bounds.intersects(&bounds)
}

/// Time given to looping art that holds still (borders and nameplates shown only on
/// hover, see `SealScreenApp::art_t`). Any negative time means still.
pub const STILL: f32 = -1.;
/// Moment of the loop that still art shows.
const STILL_POSE: f32 = 2.4;

/// For looping art painted in `bounds` at time `t`: `None` when it is off screen (skip
/// painting it), otherwise the time to draw it at, with the next ambient frame booked
/// unless it holds still or the window is not in front.
pub fn art_frame(window: &mut Window, cx: &mut App, bounds: Bounds<Pixels>, t: f32) -> Option<f32> {
    if !visible(window, bounds) {
        return None;
    }
    if t < 0. {
        return Some(STILL_POSE);
    }
    let (active, paused) = paused(window);
    let t = (t - paused.as_secs_f32()).max(0.);
    if active {
        schedule(window, cx, ambient_tick(1));
    }
    // Calm motion plays decorative art at half speed.
    Some(if calm() { t * 0.5 } else { t })
}

/// How long a GIF frame stays up. Like browsers, delays of 10 ms or less mean 100 ms:
/// such GIFs were made for that, and would otherwise play as fast as the screen draws.
fn frame_delay(delay: Duration) -> Duration {
    if delay <= Duration::from_millis(10) {
        Duration::from_millis(100)
    } else {
        delay
    }
}

/// Frame showing `elapsed` into an animation with these frame delays, and how long it
/// stays up from then. Frames follow the wall clock, looping forever.
pub fn frame_at(delays: &[Duration], elapsed: Duration) -> (usize, Duration) {
    let total: Duration = delays.iter().map(|d| frame_delay(*d)).sum();
    if delays.len() < 2 || total.is_zero() {
        return (0, Duration::MAX);
    }
    let mut into = Duration::from_nanos((elapsed.as_nanos() % total.as_nanos()) as u64);
    for (index, delay) in delays.iter().enumerate() {
        let delay = frame_delay(*delay);
        if into < delay {
            return (index, delay - into);
        }
        into -= delay;
    }
    (delays.len() - 1, Duration::from_millis(1))
}

/// Frame of `image` to draw now and when the next one is due (`None` for stills).
/// Animation starts when the image is first drawn and runs on the wall clock, so it
/// plays at its own speed however often the window happens to redraw.
pub fn gif_frame(window: &Window, image: &RenderImage) -> (usize, Option<Instant>) {
    let count = image.frame_count();
    if count < 2 {
        return (0, None);
    }
    let (active, played) = play_time(window);
    let now = Instant::now();
    let start = GIF_CLOCKS.with_borrow_mut(|clocks| {
        if clocks.len() > 512 {
            clocks.retain(|_, (_, seen)| now.duration_since(*seen) < Duration::from_secs(30));
        }
        let entry = clocks.entry(image.id.0).or_insert((played, now));
        entry.1 = now;
        entry.0
    });
    let delays: Vec<Duration> = (0..count).map(|i| Duration::from(image.delay(i))).collect();
    let (frame, left) = frame_at(&delays, played.saturating_sub(start));
    (frame, now.checked_add(left).filter(|_| active))
}

/// Whether `window` is in front, and how long animations have been paused for so far
/// in all: looping art and GIFs hold still while the window is in the back, book no
/// frames, and pick up where they stopped (not where the clock got to) when it comes
/// back.
pub fn paused(window: &Window) -> (bool, Duration) {
    let now = Instant::now();
    let active = window.is_window_active();
    let paused = PAUSE.with_borrow_mut(|(since, total)| {
        match (active, *since) {
            (true, Some(at)) => {
                *total += now - at;
                *since = None;
            }
            (false, None) => *since = Some(now),
            _ => {}
        }
        *total + since.map_or(Duration::ZERO, |at| now - at)
    });
    (active, paused)
}

/// The clock GIFs play on: time since the first call, less the pauses (see `paused`).
pub fn play_time(window: &Window) -> (bool, Duration) {
    let (active, paused) = paused(window);
    (active, epoch().elapsed().saturating_sub(paused))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    #[test]
    fn frames_follow_the_wall_clock() {
        let delays = [ms(50), ms(100), ms(50)];
        assert_eq!(frame_at(&delays, ms(0)), (0, ms(50)));
        assert_eq!(frame_at(&delays, ms(49)), (0, ms(1)));
        assert_eq!(frame_at(&delays, ms(50)), (1, ms(100)));
        assert_eq!(frame_at(&delays, ms(170)), (2, ms(30)));
        // Loops: 200 ms per turn, however long it has been playing.
        assert_eq!(frame_at(&delays, ms(200)), (0, ms(50)));
        assert_eq!(frame_at(&delays, Duration::from_secs(3600) + ms(60)), (1, ms(90)));
    }

    #[test]
    fn tiny_delays_play_like_in_browsers() {
        let delays = [ms(0), ms(10), ms(20)];
        assert_eq!(frame_at(&delays, ms(99)), (0, ms(1)));
        assert_eq!(frame_at(&delays, ms(100)), (1, ms(100)));
        assert_eq!(frame_at(&delays, ms(210)), (2, ms(10)));
        assert_eq!(frame_at(&[ms(40)], ms(500)).0, 0);
    }

    /// GPUI's `img` advances at most one frame per redraw and remembers every frame it
    /// fell behind (see `gpui::elements::img`). This replays that rule next to ours.
    fn gpui_img(renders: &[Duration], delay: Duration) -> Vec<usize> {
        let (mut frame, mut last) = (0usize, None::<Duration>);
        renders
            .iter()
            .map(|&now| {
                match last {
                    Some(at) if now - at >= delay => {
                        frame += 1;
                        last = Some(now - (now - at - delay));
                    }
                    Some(_) => {}
                    None => last = Some(now),
                }
                frame
            })
            .collect()
    }

    #[test]
    fn slow_redraws_no_longer_make_gifs_race_later() {
        // A 20 ms-per-frame GIF: a busy window draws every 30 ms for a minute, then
        // settles at 144 Hz.
        let delay = ms(20);
        let mut renders: Vec<Duration> = (0..2000).map(|i| ms(30) * i).collect();
        let settled = *renders.last().unwrap();
        renders.extend((1..=144).map(|i| settled + Duration::from_micros(6944) * i));
        let old = gpui_img(&renders, delay);
        let old_second = old[old.len() - 1] - old[1999];
        // GPUI's rule shows 144 frames in that second (7x too fast) to work off the
        // backlog; the wall clock shows the 50 the GIF asks for.
        assert_eq!(old_second, 144);
        let delays = [delay; 10];
        let shown: Vec<usize> = renders[1999..].iter().map(|&at| frame_at(&delays, at).0).collect();
        let advances = shown.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert_eq!(advances, 50);
    }
}
