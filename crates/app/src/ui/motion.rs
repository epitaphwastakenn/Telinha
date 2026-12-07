//! Motion that follows the layout: highlights that spring to whatever is selected, an
//! area whose old content slides away while the new one comes in, and whole pages that
//! fall back while the next one rises in their place.
//!
//! Where things are is only known once they are laid out, so `Probe`s record it while
//! a frame is painted and the next render reads it back. Old content is the window's
//! snapshot (`Window::capture_snapshot`, in our copy of GPUI), laid over the new frame
//! with `Window::paint_snapshot`.

use crate::ui::anim::{
    animating, ease_out_cubic, ease_out_overshoot, elapsed, progress, smoothstep, spring,
};
use gpui::{Bounds, Pixels, SnapshotPaint, Window, canvas, div, point, prelude::*, px};
use std::{cell::Cell, rc::Rc, time::Instant};

/// Where an element was laid out last, read back on the next render.
#[derive(Clone, Default)]
pub struct Probe(Rc<Cell<Option<Bounds<Pixels>>>>);

impl Probe {
    pub fn get(&self) -> Option<Bounds<Pixels>> {
        self.0.get()
    }

    fn recorder(&self) -> gpui::Canvas<()> {
        let cell = self.0.clone();
        canvas(
            move |bounds, window, _| {
                // Whoever reads it follows on the next frame.
                if cell.get() != Some(bounds) {
                    cell.set(Some(bounds));
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
    }

    /// An invisible element covering its parent, recording where it lands.
    pub fn cover(&self) -> impl IntoElement {
        self.recorder().absolute().top_0().left_0().size_full()
    }

    /// An invisible point at its parent's top-left corner: in a scrolling parent, where
    /// the scrolled content starts.
    pub fn corner(&self) -> impl IntoElement {
        self.recorder().absolute().top_0().left_0().size_0()
    }
}

/// One side of a highlight, sprung on its own.
#[derive(Clone, Copy)]
struct Edge {
    at: f32,
    speed: f32,
}

impl Edge {
    fn new(at: f32) -> Self {
        Self { at, speed: 0. }
    }
}

/// How bouncy the highlights are: under 1 they overshoot and settle back.
const SLIDER_DAMPING: f32 = 0.58;

/// Springs a pair of opposite edges towards `to`, the one in front of the move at
/// `leading` stiffness and the one behind at `trailing`.
fn spring_pair(
    (low, high): (&mut Edge, &mut Edge),
    to: (f32, f32),
    leading: f32,
    trailing: f32,
    dt: f32,
    motion: Option<f32>,
) {
    let forward = to.0 + to.1 > low.at + high.at;
    let (low_k, high_k) = if forward { (trailing, leading) } else { (leading, trailing) };
    spring(&mut low.at, &mut low.speed, to.0, low_k, SLIDER_DAMPING, dt, motion);
    spring(&mut high.at, &mut high.speed, to.1, high_k, SLIDER_DAMPING, dt, motion);
}

/// A highlight that springs to the selected item of a list or a row of tabs. Its front
/// edge is stiffer than its back one, so it stretches on the way, overshoots and snaps
/// back together.
#[derive(Default)]
pub struct Slider {
    /// The selected item: give it `target.cover()`.
    pub target: Probe,
    /// The list: give it `origin.corner()`.
    pub origin: Probe,
    /// Whether the last render had an item selected (see `mark`).
    present: Cell<bool>,
    /// Where the highlight's left, right, top and bottom have got to, relative to the
    /// origin.
    place: Option<[Edge; 4]>,
}

impl Slider {
    /// Says, while rendering the list, whether one of its items is selected.
    pub fn mark(&self, present: bool) {
        self.present.set(present);
    }

    /// Springs the highlight towards the selected item, its front edges at `leading`
    /// stiffness and its back edges at `trailing`.
    pub fn step(&mut self, dt: f32, motion: Option<f32>, leading: f32, trailing: f32) {
        let target = self.present.get().then(|| self.target.get().zip(self.origin.get())).flatten().map(
            |(item, origin)| {
                let (left, top) = (f32::from(item.origin.x - origin.origin.x), f32::from(item.origin.y - origin.origin.y));
                [left, left + f32::from(item.size.width), top, top + f32::from(item.size.height)]
            },
        );
        let Some(to) = target else {
            self.place = None;
            return;
        };
        match &mut self.place {
            // Nothing to slide from: it appears in place.
            place @ None => *place = Some(to.map(Edge::new)),
            Some([left, right, top, bottom]) => {
                spring_pair((left, right), (to[0], to[1]), leading, trailing, dt, motion);
                spring_pair((top, bottom), (to[2], to[3]), leading, trailing, dt, motion);
            }
        }
    }

    /// A box where the highlight has got to, placed absolutely in the list. Put it
    /// first, so the items draw over it.
    pub fn highlight(&self) -> Option<gpui::Div> {
        let [left, right, top, bottom] = self.place?;
        Some(
            div()
                .absolute()
                .left(px(left.at))
                .top(px(top.at))
                .w(px((right.at - left.at).max(0.)))
                .h(px((bottom.at - top.at).max(0.))),
        )
    }
}

/// How long a swap takes, at normal motion, in seconds.
const SWAP_SECONDS: f32 = 0.32;

#[derive(Clone, Copy)]
struct Slide {
    start: Instant,
    /// 1 when the new content comes from the right, -1 from the left.
    dir: f32,
    bounds: Bounds<Pixels>,
}

impl Slide {
    /// Lays the old content over the frame: it slides away, shrinks, blurs and fades.
    /// False once it is gone.
    fn paint(&self, window: &mut Window, motion: Option<f32>) -> bool {
        let t = progress(self.start, SWAP_SECONDS, motion);
        if t >= 1. {
            return false;
        }
        let e = ease_out_cubic(t);
        let width = f32::from(self.bounds.size.width);
        window.paint_snapshot(SnapshotPaint {
            offset: point(px(-self.dir * width * 0.12 * e), px(0.)),
            scale: 1. - 0.08 * e,
            opacity: 1. - smoothstep(0., 0.8, t),
            blur: px(18. * e),
            ..SnapshotPaint::new(self.bounds)
        });
        true
    }

    /// Where the new content is, sliding in from a fifth of the way across and
    /// overshooting a little.
    fn incoming(&self, motion: Option<f32>) -> f32 {
        let t = progress(self.start, SWAP_SECONDS, motion);
        self.dir * f32::from(self.bounds.size.width) * 0.22 * (1. - ease_out_overshoot(t, 0.05))
    }
}

#[derive(Default)]
enum SwapState {
    #[default]
    Idle,
    /// The old view is drawn once more, to be captured.
    Holding { shown: bool, dir: f32, under: Option<Slide> },
    /// Captured: slides from the next frame.
    Captured { dir: f32, bounds: Bounds<Pixels> },
    Sliding(Slide),
}

/// An area that switches between two views (a group's chat and its stage) with a slide:
/// the old view, kept as the window's snapshot, slides away while the new one comes in
/// from the other side.
#[derive(Default)]
pub struct Swap {
    /// The area: give it `area.cover()`.
    pub area: Probe,
    /// What the area showed: the room and which of the two views.
    drawn: Option<(String, bool)>,
    state: SwapState,
}

impl Swap {
    /// Before the area is built, with what it shows now (`None` where it does not swap).
    /// A change of view in the same room starts a swap, if `allowed`.
    pub fn begin(&mut self, now: Option<(&str, bool)>, allowed: bool) {
        if let SwapState::Captured { dir, bounds } = self.state {
            self.state = SwapState::Sliding(Slide { start: Instant::now(), dir, bounds });
        }
        let Some((room, view)) = now else { return };
        let changed = self.drawn.as_ref().is_some_and(|(was_room, was)| was_room == room && *was != view);
        if changed && allowed && self.area.get().is_some() {
            let under = match self.state {
                SwapState::Sliding(slide) => Some(slide),
                _ => None,
            };
            self.state = SwapState::Holding { shown: !view, dir: if view { 1. } else { -1. }, under };
        }
    }

    /// Whether a swap is under way (it holds the snapshot).
    pub fn busy(&self) -> bool {
        !matches!(self.state, SwapState::Idle)
    }

    /// The view the area draws this frame: the old one while it is captured.
    pub fn shown(&self, view: bool) -> bool {
        match self.state {
            SwapState::Holding { shown, .. } => shown,
            _ => view,
        }
    }

    /// Horizontal offset of the content sliding in.
    pub fn incoming(&self, motion: Option<f32>) -> f32 {
        match self.state {
            SwapState::Sliding(slide) | SwapState::Holding { under: Some(slide), .. } => slide.incoming(motion),
            _ => 0.,
        }
    }

    /// After the area is built: captures the old view, or lays it over the new one as it
    /// slides away. `allowed` false lets go of a swap under way (the snapshot is needed
    /// elsewhere).
    pub fn finish(&mut self, window: &mut Window, now: Option<(&str, bool)>, motion: Option<f32>, allowed: bool) {
        self.drawn = now.map(|(room, view)| (room.to_string(), view));
        if !allowed {
            self.state = SwapState::Idle;
            return;
        }
        match self.state {
            SwapState::Holding { dir, under, .. } => {
                if let Some(under) = under {
                    under.paint(window, motion);
                }
                window.capture_snapshot();
                animating();
                self.state = match self.area.get() {
                    Some(bounds) => SwapState::Captured { dir, bounds },
                    None => SwapState::Idle,
                };
            }
            SwapState::Sliding(slide) => {
                if !slide.paint(window, motion) {
                    self.state = SwapState::Idle;
                }
            }
            SwapState::Idle | SwapState::Captured { .. } => {}
        }
    }
}

/// How long the old page takes to fall away, at normal motion, in seconds.
const PAGE_OUT: f32 = 0.26;
/// How long each part of the new page takes to come in.
const PAGE_IN: f32 = 0.32;
/// How much later each part of the new page starts than the one before it.
const PAGE_STAGGER: f32 = 0.035;

struct PageMove {
    start: Instant,
    /// 1 when the new page rises from below, -1 when it comes down from above.
    dir: f32,
    /// Whether the channel column changed too (not between two private conversations).
    column: bool,
    /// Where the old page's picture is laid: the column (if it changed) and the rest.
    old: Vec<Bounds<Pixels>>,
}

/// The page right of the rail (a room, or Home), changing with a flourish: the old one,
/// from the snapshot taken while the click was held, falls back, blurs and fades, while
/// the new one rises in from the rail's side, column first, then the content, then the
/// right panel. A column that stays the same (Home's, between private conversations)
/// stays still.
#[derive(Default)]
pub struct Page {
    /// The channel column, above the profile card: give it `column.cover()`.
    pub column: Probe,
    /// Everything right of the column: give it `main.cover()`.
    pub main: Probe,
    /// The page and column drawn last.
    drawn: Option<(String, String)>,
    moving: Option<PageMove>,
}

impl Page {
    /// Before the window is built, with the page it shows now and its column (`None`
    /// where pages do not change, like full screen), the side the new one comes from,
    /// and whether the last frame was captured (its picture is then the old page).
    pub fn begin(&mut self, now: Option<(&str, &str)>, dir: f32, captured: bool, allowed: bool) {
        let changed = match (&self.drawn, now) {
            (Some((page, column)), Some((now_page, now_column))) if page != now_page => {
                Some(column != now_column)
            }
            _ => None,
        };
        self.drawn = now.map(|(page, column)| (page.to_string(), column.to_string()));
        let (Some(column), true) = (changed, allowed) else { return };
        let old = if captured {
            [column.then(|| self.column.get()).flatten(), self.main.get()].into_iter().flatten().collect()
        } else {
            Vec::new()
        };
        self.moving = Some(PageMove { start: Instant::now(), dir, column, old });
    }

    /// Whether a page is coming in.
    pub fn moving(&self) -> bool {
        self.moving.is_some()
    }

    /// How far part `index` of the new page (0 the column, 1 the content, 2 the right
    /// panel) has come in: its vertical offset and opacity.
    pub fn entrance(&self, index: usize, motion: Option<f32>) -> (f32, f32) {
        let Some(moving) = self.moving.as_ref().filter(|m| index > 0 || m.column) else {
            return (0., 1.);
        };
        let Some(elapsed) = elapsed(moving.start, motion) else { return (0., 1.) };
        // Without the column, the content leads.
        let order = if moving.column { index } else { index - 1 };
        let t = ((elapsed - order as f32 * PAGE_STAGGER) / PAGE_IN).clamp(0., 1.);
        let travel = self.main.get().map_or(600., |main| f32::from(main.size.height)) * 0.16;
        (moving.dir * travel * (1. - ease_out_overshoot(t, 0.05)), smoothstep(0., 0.35, t))
    }

    /// After the window is built: lays the old page over the new one as it falls away,
    /// and lets go once every part of the new one is in. `allowed` false lets go at once.
    pub fn finish(&mut self, window: &mut Window, motion: Option<f32>, allowed: bool) {
        let Some(moving) = &self.moving else { return };
        let elapsed = elapsed(moving.start, motion).filter(|_| allowed);
        let Some(elapsed) = elapsed.filter(|e| *e < PAGE_IN + 2. * PAGE_STAGGER) else {
            self.moving = None;
            return;
        };
        animating();
        let t = elapsed / PAGE_OUT;
        if t >= 1. {
            return;
        }
        let e = ease_out_cubic(t);
        for bounds in &moving.old {
            window.paint_snapshot(SnapshotPaint {
                offset: point(px(0.), px(-moving.dir * f32::from(bounds.size.height) * 0.08 * e)),
                scale: 1. - 0.08 * e,
                opacity: 1. - smoothstep(0., 0.85, t),
                blur: px(18. * e),
                ..SnapshotPaint::new(*bounds)
            });
        }
    }
}

/// How long a tab's content takes to change, at normal motion, in seconds.
const TAB_SECONDS: f32 = 0.3;

struct TabMove {
    start: Instant,
    /// 1 when the tab picked is right of the old one, -1 when it is left of it.
    dir: f32,
    /// Where the old content's picture is laid, when it was taken.
    old: Option<Bounds<Pixels>>,
}

/// An area whose content follows a row of tabs: the old content, from the snapshot taken
/// while the click was held, slides away and fades while the new one comes in from the
/// side of the tab picked.
#[derive(Default)]
pub struct TabSlide {
    /// The area: give it `area.cover()`.
    pub area: Probe,
    /// The tab shown last.
    drawn: Option<usize>,
    moving: Option<TabMove>,
}

impl TabSlide {
    /// Before the area is built, with the tab it shows now (`None` while it is not
    /// shown) and whether the last frame was captured (its picture is then the old
    /// content).
    pub fn begin(&mut self, now: Option<usize>, captured: bool, allowed: bool) {
        let was = std::mem::replace(&mut self.drawn, now);
        let (Some(was), Some(now), true) = (was, now, allowed) else { return };
        if was != now {
            let dir = if now < was { -1. } else { 1. };
            let old = captured.then(|| self.area.get()).flatten();
            self.moving = Some(TabMove { start: Instant::now(), dir, old });
        }
    }

    /// Whether new content is coming in.
    pub fn busy(&self) -> bool {
        self.moving.is_some()
    }

    /// Horizontal offset and opacity of the new content coming in.
    pub fn incoming(&self, motion: Option<f32>) -> (f32, f32) {
        let Some(moving) = &self.moving else { return (0., 1.) };
        let t = progress(moving.start, TAB_SECONDS, motion);
        let width = self.area.get().map_or(400., |area| f32::from(area.size.width));
        (moving.dir * width * 0.12 * (1. - ease_out_overshoot(t, 0.05)), smoothstep(0., 0.4, t))
    }

    /// After the area is built: lays the old content over the new one as it slides away,
    /// and lets go once the new one is in. `allowed` false lets go at once.
    pub fn finish(&mut self, window: &mut Window, motion: Option<f32>, allowed: bool) {
        let Some(moving) = &self.moving else { return };
        let t = progress(moving.start, TAB_SECONDS, motion);
        if t >= 1. || !allowed {
            self.moving = None;
            return;
        }
        let Some(bounds) = moving.old else { return };
        let e = ease_out_cubic(t);
        window.paint_snapshot(SnapshotPaint {
            offset: point(px(-moving.dir * f32::from(bounds.size.width) * 0.08 * e), px(0.)),
            scale: 1. - 0.05 * e,
            opacity: 1. - smoothstep(0., 0.75, t),
            blur: px(12. * e),
            ..SnapshotPaint::new(bounds)
        });
    }
}
