//! Theme changes revealed as a circle growing from where they were picked (the idea
//! comes from Omarchy's theme switch, by way of crmne/fastframe).
//!
//! The frame the change is asked in still draws the old colours, and the renderer keeps
//! a snapshot of it (`Window::capture_snapshot`, in our copy of GPUI). From the next
//! frame the new colours are on, and the snapshot is laid over them with a circle cut
//! out of it (`Window::paint_snapshot`) that grows from the click until the old colours
//! are gone. The interface under it is live the whole time.

use crate::ui::{anim, backdrop::GradientPaint, theme::Palette};

/// What a theme looks like on screen: its colours and its gradient.
pub type Look = (Palette, Option<GradientPaint>);
use gpui::{Bounds, Pixels, Point, SnapshotPaint, Window, px};
use std::time::Instant;

/// How long the circle takes to pass the farthest corner at normal motion, in seconds.
const DURATION: f32 = 0.6;
/// Width of the circle's soft edge, in points.
const FEATHER: f32 = 56.;

pub struct ThemeReveal {
    /// Colours drawn until the snapshot is taken: the ones on screen when the change
    /// was asked for.
    held: Option<Look>,
    origin: Point<Pixels>,
    duration: f32,
    /// When the new colours went on.
    start: Option<Instant>,
    /// A reveal still under way when this one was asked for. It is drawn once more in
    /// the frame that is captured, so the snapshot matches what was on screen.
    under: Option<Box<ThemeReveal>>,
}

impl ThemeReveal {
    /// A reveal of the colours about to be chosen, from `origin`, while `shown` are on
    /// screen. Takes over from `previous` if one is still under way. `None` with motion
    /// off: the change is then instant.
    pub fn new(
        shown: Look,
        origin: Point<Pixels>,
        motion: Option<f32>,
        previous: Option<ThemeReveal>,
    ) -> Option<Self> {
        let speed = motion?;
        let (held, under) = match previous {
            // Not captured yet: the screen still shows the colours it holds.
            Some(previous) if previous.held.is_some() => (previous.held, None),
            previous => (Some(shown), previous.map(Box::new)),
        };
        Some(Self {
            held,
            origin,
            duration: DURATION / speed,
            start: None,
            under,
        })
    }

    /// Colours to draw this frame in place of the chosen ones.
    pub fn held(&self) -> Option<Look> {
        self.held
    }

    /// Plays its part in the frame being drawn, once everything else is built, with
    /// `chosen` the colours it ends on. `None` once it is over.
    pub fn frame(mut self, window: &mut Window, chosen: Look) -> Option<Self> {
        if let Some(held) = self.held.take() {
            if held == chosen {
                // Nothing changed after all: carry on with whatever was under way.
                return self.under.and_then(|under| (*under).frame(window, chosen));
            }
            if let Some(mut under) = self.under.take() {
                under.paint(window);
            }
            window.capture_snapshot();
            anim::animating();
            return Some(self);
        }
        self.paint(window).then_some(self)
    }

    /// Lays the snapshot over this frame with the circle as far as it has grown. False
    /// once the circle has passed every corner.
    fn paint(&mut self, window: &mut Window) -> bool {
        let start = *self.start.get_or_insert_with(Instant::now);
        let t = start.elapsed().as_secs_f32() / self.duration;
        if t >= 1. {
            return false;
        }
        let size = window.viewport_size();
        let (x, y) = (f32::from(self.origin.x), f32::from(self.origin.y));
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let farthest = x.max(w - x).hypot(y.max(h - y));
        // Closed at the start (the edge still outside the window), past the farthest
        // corner at the end.
        let radius = anim::ease_out_cubic(t) * (farthest + FEATHER) - FEATHER;
        window.paint_snapshot(SnapshotPaint {
            hole: Some((self.origin, px(radius), px(FEATHER))),
            ..SnapshotPaint::new(Bounds::new(Point::default(), size))
        });
        anim::animating();
        true
    }
}
