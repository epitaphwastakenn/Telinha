//! Vector painting for the animated profile art: nameplates, avatar borders and profile
//! themes. Shapes are paths or quads filled with a solid color or a linear gradient; GPUI
//! has no radial gradient, so soft light is a blurred shadow (`glow`).
//!
//! The art repaints every frame, so paths are made cheap to repeat: lyon tessellates them
//! in local coordinates with state kept between calls, shapes that come back unchanged are
//! served from a cache, convex ones skip lyon altogether, and solid shapes of one color
//! painted in a row share a path.

use crate::ui::theme::{mix, with_alpha};
use gpui::{Background, Bounds, BoxShadow, Corners, Path, Pixels, Point, Window, point, px, size};
use lyon::path::PathEvent;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, LineCap, LineJoin, StrokeOptions, StrokeTessellator,
    StrokeVertex, VertexBuffers,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::hash::{BuildHasherDefault, Hasher};
use std::time::{Duration, Instant};

/// Deterministic pseudo-random in 0..1 for particle `i`.
pub fn hash(i: usize, salt: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.
}

/// 0..1..0 over a particle's life, quick to appear and slow to fade.
pub fn fade(life: f32) -> f32 {
    ((life * 5.).min(1.) * (1. - life) * 1.4).clamp(0., 1.)
}

/// `sin` remapped to 0..1.
pub fn wave(x: f32) -> f32 {
    x.sin() * 0.5 + 0.5
}

/// Eases 0..1 in and out (clamped outside).
pub fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// CSS angle (degrees) of the direction (dx, dy): 0 points up, 90 right.
pub fn css_angle(dx: f32, dy: f32) -> f32 {
    dx.atan2(-dy).to_degrees()
}

/// Point at angle `a` (radians, clockwise from the right) and distance `r` from (cx, cy).
pub fn polar(cx: f32, cy: f32, a: f32, r: f32) -> (f32, f32) {
    (cx + a.cos() * r, cy + a.sin() * r)
}

/// Closed loop of points around a circle.
pub fn circle_points(cx: f32, cy: f32, r: f32, n: usize) -> Vec<(f32, f32)> {
    (0..=n).map(|i| polar(cx, cy, i as f32 / n as f32 * TAU, r)).collect()
}

/// Whether a color this transparent changes any pixel: under half an 8-bit step it cannot
/// (`with_alpha` even truncates anything under a whole step to nothing).
pub fn shows(alpha: f32) -> bool {
    alpha * 255. >= 0.5
}

/// What a shape is filled with. GPUI maps a gradient onto each shape's own bounds, so
/// only solid shapes may share a path; `alpha`, the strongest in it, tells when nothing
/// would show.
#[derive(Clone, Copy, PartialEq)]
pub struct Paint {
    bg: Background,
    solid: bool,
    alpha: f32,
}

impl From<Paint> for Background {
    fn from(paint: Paint) -> Self {
        paint.bg
    }
}

/// Linear gradient between two translucent colors. `angle` follows CSS: 0 points up
/// (first color at the bottom), 90 points right, 180 points down.
pub fn grad(angle: f32, from: u32, from_alpha: f32, to: u32, to_alpha: f32) -> Paint {
    let bg = gpui::linear_gradient(
        angle,
        gpui::linear_color_stop(with_alpha(from, from_alpha), 0.),
        gpui::linear_color_stop(with_alpha(to, to_alpha), 1.),
    );
    Paint { bg, solid: false, alpha: from_alpha.max(to_alpha) }
}

pub fn solid(color: u32, alpha: f32) -> Paint {
    Paint { bg: with_alpha(color, alpha).into(), solid: true, alpha }
}

/// Paints in local coordinates (0,0 is the top-left of the area it was made for).
pub struct Pen<'a> {
    /// `None` only tessellates (tests check every scene builds valid shapes).
    window: Option<&'a mut Window>,
    origin: Point<Pixels>,
    pub w: f32,
    pub h: f32,
    /// Rounded shapes keep square lower corners (the area continues below).
    flat_bottom: bool,
    /// Set when a point came out NaN or infinite (say, from a zero-sized area): the
    /// quad being placed is dropped.
    broken: Cell<bool>,
    /// The last solid path, still open for the next shapes if they have its color. GPUI
    /// blends every triangle of a batch of paths into one layer, so one path paints what
    /// several in a row would, for a fraction of the work.
    pending: Option<(Path<Pixels>, Background)>,
    /// Paths a test pen keeps instead of painting.
    #[cfg(test)]
    painted: Option<Vec<(Path<Pixels>, Background)>>,
}

impl<'a> Pen<'a> {
    pub fn new(window: &'a mut Window, bounds: Bounds<Pixels>) -> Self {
        with_work(|work| work.cache.tick(Instant::now()));
        Self {
            window: Some(window),
            origin: bounds.origin,
            w: f32::from(bounds.size.width),
            h: f32::from(bounds.size.height),
            flat_bottom: false,
            broken: Default::default(),
            pending: None,
            #[cfg(test)]
            painted: None,
        }
    }

    /// A pen that draws nothing, for tests.
    #[cfg(test)]
    pub fn offscreen(x: f32, y: f32, w: f32, h: f32) -> Pen<'static> {
        Pen {
            window: None,
            origin: point(px(x), px(y)),
            w,
            h,
            flat_bottom: false,
            broken: Default::default(),
            pending: None,
            painted: None,
        }
    }

    /// Only the top corners are rounded: `band` stops clipping the lower ones.
    pub fn flat_bottom(mut self) -> Self {
        self.flat_bottom = true;
        self
    }

    /// How far a corner of `radius` pushes the edge in at `x`.
    pub fn inset(&self, x: f32, radius: f32) -> f32 {
        let d = if x < radius {
            radius - x
        } else if x > self.w - radius {
            x - (self.w - radius)
        } else {
            return 0.;
        };
        radius - (radius * radius - d.min(radius).powi(2)).max(0.).sqrt()
    }

    /// Moves the local origin by (dx, dy).
    pub fn shift(&mut self, dx: f32, dy: f32) {
        self.origin = point(self.origin.x + px(dx), self.origin.y + px(dy));
    }

    /// Draws with the local origin moved to (x, y): a shape that only moves around is then
    /// the same shape every frame, and comes from the cache.
    pub fn translated(&mut self, x: f32, y: f32, draw: impl FnOnce(&mut Self)) {
        if !(x.is_finite() && y.is_finite()) {
            return;
        }
        let origin = self.origin;
        self.shift(x, y);
        draw(self);
        self.origin = origin;
    }

    fn pt(&self, x: f32, y: f32) -> Point<Pixels> {
        if !x.is_finite() || !y.is_finite() {
            self.broken.set(true);
        }
        point(self.origin.x + px(x), self.origin.y + px(y))
    }

    fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds {
            origin: self.pt(x, y),
            size: size(px(w.max(0.)), px(h.max(0.))),
        }
    }

    fn quad(&mut self, quad: gpui::PaintQuad) {
        self.flush();
        if let Some(window) = self.window.as_mut() {
            window.paint_quad(quad);
        }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, bg: Paint) {
        if !(w > 0. && h > 0. && radius.is_finite()) || !shows(bg.alpha) {
            return;
        }
        let bounds = self.area(x, y, w, h);
        if self.broken.replace(false) {
            return;
        }
        self.quad(gpui::fill(bounds, bg.bg).corner_radii(px(radius.min(w / 2.).min(h / 2.))));
    }

    /// The whole area, rounded by `radius` like `band` clips (only at the top on a
    /// `flat_bottom` pen).
    pub fn plate(&mut self, radius: f32, bg: Paint) {
        let (w, h) = (self.w, self.h);
        if !(w > 0. && h > 0. && radius.is_finite()) || !shows(bg.alpha) {
            return;
        }
        let r = px(radius.min(h / 2.).min(w / 2.).max(0.));
        let lower = if self.flat_bottom { px(0.) } else { r };
        let bounds = self.area(0., 0., w, h);
        self.quad(gpui::fill(bounds, bg.bg).corner_radii(Corners { top_left: r, top_right: r, bottom_right: lower, bottom_left: lower }));
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, bg: Paint) {
        self.rect(cx - r, cy - r, r * 2., r * 2., r, bg);
    }

    /// Circle outline `width` thick, drawn inside radius `r`.
    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, width: f32, color: u32, alpha: f32) {
        if !(r > 0. && width > 0. && shows(alpha)) {
            return;
        }
        let bounds = self.area(cx - r, cy - r, r * 2., r * 2.);
        if self.broken.replace(false) {
            return;
        }
        self.quad(gpui::quad(
            bounds,
            px(r),
            gpui::transparent_black(),
            px(width.min(r)),
            with_alpha(color, alpha),
            gpui::BorderStyle::Solid,
        ));
    }

    /// Soft round light that fades out about `r` away from (cx, cy).
    pub fn glow(&mut self, cx: f32, cy: f32, r: f32, color: u32, alpha: f32) {
        self.glow_box(cx, cy, r, r, color, alpha);
    }

    /// Soft elliptical light with radii (rx, ry).
    pub fn glow_box(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: u32, alpha: f32) {
        if !(shows(alpha) && rx > 0. && ry > 0.) {
            return;
        }
        // GPUI blurs shadows with a gaussian of sigma `blur`: a core of half the radius
        // plus two sigmas of falloff ends near the requested radius.
        let blur = (rx * ry).sqrt() * 0.38;
        let (hx, hy) = ((rx * 0.45).max(0.5), (ry * 0.45).max(0.5));
        let bounds = self.area(cx - hx, cy - hy, hx * 2., hy * 2.);
        if self.broken.replace(false) || !blur.is_finite() {
            return;
        }
        let shadow = [BoxShadow {
            color: with_alpha(color, alpha).into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(blur),
            spread_radius: px(0.),
        }];
        self.flush();
        if let Some(window) = self.window.as_mut() {
            window.paint_shadows(bounds, Corners::all(px(hx.min(hy))), &shadow);
        }
    }

    /// Whether this pen builds paths (one that only tessellates skips them).
    fn builds(&self) -> bool {
        #[cfg(test)]
        if self.painted.is_some() {
            return true;
        }
        self.window.is_some()
    }

    fn paint_path(&mut self, path: Path<Pixels>, bg: Background) {
        #[cfg(test)]
        if let Some(painted) = self.painted.as_mut() {
            painted.push((path, bg));
            return;
        }
        if let Some(window) = self.window.as_mut() {
            window.paint_path(path, bg);
        }
    }

    /// Paints the solid path still open.
    fn flush(&mut self) {
        if let Some((path, bg)) = self.pending.take() {
            self.paint_path(path, bg);
        }
    }

    /// Paints triangles given in local coordinates, the way GPUI's `PathBuilder` makes a
    /// path of lyon's output (`first` is lyon's first vertex, where the bounds start).
    fn emit(&mut self, first: [f32; 2], triangles: impl Iterator<Item = [[f32; 2]; 3]>, bg: Paint) {
        #[cfg(test)]
        count(|stats| stats.pieces += 1);
        let merge = bg.solid && self.pending.as_ref().is_some_and(|(_, open)| *open == bg.bg);
        if !merge {
            self.flush();
        }
        if !self.builds() {
            return;
        }
        let origin = (f32::from(self.origin.x), f32::from(self.origin.y));
        let mut path = match self.pending.take() {
            Some((path, _)) if merge => path,
            _ => Path::new(pixel(origin, first)),
        };
        append(&mut path, origin, triangles);
        if bg.solid {
            self.pending = Some((path, bg.bg));
        } else {
            self.paint_path(path, bg.bg);
        }
    }

    /// Fills or strokes the shape `describe` lays out in local coordinates: from the
    /// cache when it was drawn before, else through lyon.
    fn shape(&mut self, kind: Kind, bg: Paint, describe: impl FnOnce(&mut Shape)) {
        if !shows(bg.alpha) {
            return;
        }
        with_work(|work| {
            work.shape.start(kind);
            describe(&mut work.shape);
            work.shape.end();
            if work.shape.broken {
                return;
            }
            let (first, triangles) = work.triangles(kind);
            if !triangles.is_empty() {
                self.emit(first, triangles.chunks_exact(3).map(|t| [t[0], t[1], t[2]]), bg);
            }
        });
    }

    /// Fills a convex polygon with a fan of triangles from its first corner: the area
    /// lyon would cover, without running it.
    fn fan(&mut self, points: &[(f32, f32)], bg: Paint) {
        let p = |i: usize| [points[i].0, points[i].1];
        self.emit(p(0), (1..points.len() - 1).map(|i| [p(0), p(i), p(i + 1)]), bg);
    }

    pub fn poly(&mut self, points: &[(f32, f32)], bg: Paint) {
        if points.len() < 3 || !shows(bg.alpha) {
            return;
        }
        if convex(points) {
            self.fan(points, bg);
        } else {
            self.shape(Kind::Fill, bg, |shape| shape.polygon(points, true));
        }
    }

    /// Open polyline with round caps and joins.
    pub fn line(&mut self, points: &[(f32, f32)], width: f32, bg: Paint) {
        self.stroke(points, width, LineCap::Round, bg);
    }

    fn stroke(&mut self, points: &[(f32, f32)], width: f32, cap: LineCap, bg: Paint) {
        if points.len() < 2 || !(width > 0.) {
            return;
        }
        self.shape(Kind::Stroke(width, cap), bg, |shape| shape.polygon(points, false));
    }

    /// Fading tail behind a point moving along a circle: `len` radians ending at `head`,
    /// thinning and fading towards the end.
    pub fn trail(&mut self, cx: f32, cy: f32, r: f32, head: f32, len: f32, width: f32, color: u32, alpha: f32) {
        let pieces = 8;
        for k in 0..pieces {
            let (f0, f1) = (k as f32 / pieces as f32, (k + 1) as f32 / pieces as f32);
            let (a0, a1) = (head - len * f0, head - len * f1);
            let steps = ((len / pieces as f32 * r / 2.5).ceil() as usize).clamp(2, 12);
            let mut points = [(0., 0.); 13];
            for (i, at) in points.iter_mut().enumerate().take(steps + 1) {
                let a = a0 + (a1 - a0) * i as f32 / steps as f32;
                *at = (cx + r * a.cos(), cy + r * a.sin());
            }
            let fall = 1. - f0;
            self.stroke(&points[..=steps], width * (0.35 + 0.65 * fall), LineCap::Butt, solid(color, alpha * fall * fall));
        }
    }

    /// Ring whose color changes around it (a conic gradient): `color_at` gets the
    /// fraction 0..1 of the turn, starting at the top and going clockwise.
    pub fn conic_ring(&mut self, cx: f32, cy: f32, r: f32, width: f32, color_at: impl Fn(f32) -> (u32, f32)) {
        let segments = ((r * TAU / 4.).ceil() as usize).clamp(24, 72);
        let (inner, outer) = (r - width / 2., r + width / 2.);
        let step = TAU / segments as f32;
        // A hair of overlap hides the seams between segments.
        let overlap = 0.4 / r.max(1.);
        for i in 0..segments {
            let a0 = -FRAC_PI_2 + i as f32 * step - overlap;
            let a1 = a0 + step + overlap * 2.;
            let mid = (a0 + a1) / 2.;
            let (color, alpha) = color_at((i as f32 + 0.5) / segments as f32);
            let at = |a: f32, rr: f32| (cx + rr * a.cos(), cy + rr * a.sin());
            let segment = [at(a0, outer), at(mid, outer), at(a1, outer), at(a1, inner), at(mid, inner), at(a0, inner)];
            let bg = solid(color, alpha);
            if !shows(alpha) {
                continue;
            }
            if inner.min(outer) > 0. && segment.iter().all(|(x, y)| x.is_finite() && y.is_finite()) {
                // The segment bends in at its inner middle corner, but cut along its middle
                // radius it is two convex quads.
                let [o0, om, o1, i1, im, i0] = segment.map(|(x, y)| [x, y]);
                self.emit(o0, [[o0, om, im], [o0, im, i0], [om, o1, i1], [om, i1, im]].into_iter(), bg);
            } else {
                self.poly(&segment, bg);
            }
        }
    }

    /// Flame tongue from its base at (x, y) towards the unit direction (dx, dy).
    pub fn flame(&mut self, x: f32, y: f32, dx: f32, dy: f32, len: f32, width: f32, bg: Paint) {
        if !finite(&[x, y, dx, dy, width]) || !(len >= 1.) {
            return;
        }
        let (nx, ny) = (-dy, dx);
        let b = width / 2.;
        let p = |u: f32, v: f32| (x + dx * u + nx * v, y + dy * u + ny * v);
        self.shape(Kind::Fill, bg, |shape| {
            shape.move_to(p(0., b));
            shape.cubic_to(p(len * 0.45, b * 1.05), p(len * 0.7, b * 0.25), p(len, 0.));
            shape.cubic_to(p(len * 0.7, -b * 0.25), p(len * 0.45, -b * 1.05), p(0., -b));
            shape.cubic_to(p(-b * 0.8, -b), p(-b * 0.8, b), p(0., b));
            shape.close();
        });
    }

    /// Arc of radius `r` from angle `from` to `to` (radians, clockwise from the right).
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, from: f32, to: f32, width: f32, bg: Paint) {
        let steps = (((to - from).abs() * r / 2.5).ceil() as usize).clamp(3, 120);
        let points: Vec<_> = (0..=steps)
            .map(|i| {
                let a = from + (to - from) * i as f32 / steps as f32;
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.line(&points, width, bg);
    }

    /// Point at angle `a` on an ellipse rotated by `tilt`.
    pub fn ellipse_point(cx: f32, cy: f32, rx: f32, ry: f32, tilt: f32, a: f32) -> (f32, f32) {
        let (s, c) = tilt.sin_cos();
        let (x, y) = (rx * a.cos(), ry * a.sin());
        (cx + x * c - y * s, cy + x * s + y * c)
    }

    /// Ellipse outline points, rotated by `tilt`, from angle `from` to `to`.
    pub fn ellipse_points(cx: f32, cy: f32, rx: f32, ry: f32, tilt: f32, from: f32, to: f32, steps: usize) -> Vec<(f32, f32)> {
        (0..=steps).map(|i| Pen::ellipse_point(cx, cy, rx, ry, tilt, from + (to - from) * i as f32 / steps as f32)).collect()
    }

    /// Region between `top(x)` and `bottom(x)` for x in x0..x1, clipped to this area
    /// rounded by `radius` (so it never leaks past rounded corners).
    pub fn band(&mut self, x0: f32, x1: f32, radius: f32, top: impl Fn(f32) -> f32, bottom: impl Fn(f32) -> f32, bg: Paint) {
        let (x0, x1) = (x0.max(0.), x1.min(self.w));
        if x1 - x0 < 1. || !shows(bg.alpha) {
            return;
        }
        let steps = ((x1 - x0) / 3.).ceil().clamp(4., 160.) as usize;
        let h = self.h;
        let radius = radius.min(h / 2.).min(self.w / 2.).max(0.);
        // Along the top, then back along the bottom.
        let mut outline = vec![(0., 0.); (steps + 1) * 2];
        for i in 0..=steps {
            let x = x0 + (x1 - x0) * i as f32 / steps as f32;
            let lo = self.inset(x, radius);
            let hi = if self.flat_bottom { h } else { h - lo };
            let y0 = top(x).max(lo).min(hi);
            let y1 = bottom(x).max(lo).min(hi).max(y0);
            outline[i] = (x, y0);
            outline[(steps + 1) * 2 - 1 - i] = (x, y1);
        }
        self.poly(&outline, bg);
    }

    /// `band` between the heights y0 and y1: where the corners leave it alone that is a
    /// plain rectangle, filled as one.
    pub fn strip(&mut self, x0: f32, x1: f32, y0: f32, y1: f32, radius: f32, bg: Paint) {
        let (a, b) = (x0.max(0.), x1.min(self.w));
        let r = radius.min(self.h / 2.).min(self.w / 2.).max(0.);
        let lo = self.inset(a, r).max(self.inset(b, r));
        let hi = if self.flat_bottom { self.h } else { self.h - lo };
        if b - a >= 1. && lo <= y0 && y0 <= y1 && y1 <= hi {
            self.poly(&[(a, y0), (b, y0), (b, y1), (a, y1)], bg);
        } else {
            self.band(x0, x1, radius, move |_| y0, move |_| y1, bg);
        }
    }

    /// Star with `n` points; `inner` is the inner radius as a fraction of `r`.
    pub fn star(&mut self, cx: f32, cy: f32, r: f32, inner: f32, n: usize, rot: f32, bg: Paint) {
        let points: Vec<_> = (0..n * 2)
            .map(|i| {
                let rr = if i % 2 == 0 { r } else { r * inner };
                let a = rot - FRAC_PI_2 + i as f32 * PI / n as f32;
                (cx + rr * a.cos(), cy + rr * a.sin())
            })
            .collect();
        if n >= 2 && r > 0. && inner > 0. && finite(&[cx, cy]) && points.iter().all(|(x, y)| x.is_finite() && y.is_finite()) {
            if !shows(bg.alpha) {
                return;
            }
            // Every corner can be seen from the middle, so a fan from there covers it.
            let corner = |i: usize| [points[i % points.len()].0, points[i % points.len()].1];
            self.emit([cx, cy], (0..points.len()).map(|i| [[cx, cy], corner(i), corner(i + 1)]), bg);
        } else {
            self.poly(&points, bg);
        }
    }

    /// Four-point twinkle with curved sides.
    pub fn sparkle(&mut self, cx: f32, cy: f32, r: f32, rot: f32, bg: Paint) {
        if !finite(&[cx, cy, rot]) || !(r >= 0.3) {
            return;
        }
        let (s, c) = rot.sin_cos();
        let at = |x: f32, y: f32| (cx + x * c - y * s, cy + x * s + y * c);
        let tips = [(0., -r), (r, 0.), (0., r), (-r, 0.)];
        self.shape(Kind::Fill, bg, |shape| {
            shape.move_to(at(tips[0].0, tips[0].1));
            for i in 0..4 {
                let (a, b) = (tips[i], tips[(i + 1) % 4]);
                let k = 0.13;
                shape.quad_to(at((a.0 + b.0) * k, (a.1 + b.1) * k), at(b.0, b.1));
            }
            shape.close();
        });
    }

    /// Heart about `s` wide, rotated by `rot`.
    pub fn heart(&mut self, cx: f32, cy: f32, s: f32, rot: f32, bg: Paint) {
        if !finite(&[cx, cy, rot]) || !(s >= 1.) {
            return;
        }
        let k = s / 20.;
        let (sn, cs) = rot.sin_cos();
        // Material "favorite" outline on a 24-unit grid, centered on (12, 12.2).
        let at = |x: f32, y: f32| {
            let (x, y) = ((x - 12.) * k, (y - 12.2) * k);
            (cx + x * cs - y * sn, cy + x * sn + y * cs)
        };
        self.shape(Kind::Fill, bg, |shape| {
            shape.move_to(at(12., 21.35));
            shape.line_to(at(10.55, 20.03));
            shape.cubic_to(at(5.4, 15.36), at(2., 12.28), at(2., 8.5));
            shape.cubic_to(at(2., 5.42), at(4.42, 3.), at(7.5, 3.));
            shape.cubic_to(at(9.24, 3.), at(10.91, 3.81), at(12., 5.09));
            shape.cubic_to(at(13.09, 3.81), at(14.76, 3.), at(16.5, 3.));
            shape.cubic_to(at(19.58, 3.), at(22., 5.42), at(22., 8.5));
            shape.cubic_to(at(22., 12.28), at(18.6, 15.36), at(13.45, 20.04));
            shape.close();
        });
    }

    /// Cherry-blossom petal `len` long, pointing along `rot` from its base at (x, y).
    pub fn petal(&mut self, x: f32, y: f32, len: f32, rot: f32, bg: Paint) {
        if !finite(&[x, y, rot]) || !(len >= 0.8) {
            return;
        }
        let (s, c) = (rot + FRAC_PI_2).sin_cos();
        // Unit petal pointing up (-y) from the origin, with a notch at the tip.
        let at = |u: f32, v: f32| {
            let (u, v) = (u * len, v * len);
            (x + u * c - v * s, y + u * s + v * c)
        };
        self.shape(Kind::Fill, bg, |shape| {
            shape.move_to(at(0., 0.));
            shape.cubic_to(at(-0.55, -0.25), at(-0.5, -0.85), at(-0.14, -1.));
            shape.line_to(at(0., -0.86));
            shape.line_to(at(0.14, -1.));
            shape.cubic_to(at(0.5, -0.85), at(0.55, -0.25), at(0., 0.));
            shape.close();
        });
    }

    /// Leaf `len` long pointing along `rot` from its stem at (x, y).
    pub fn leaf(&mut self, x: f32, y: f32, len: f32, width: f32, rot: f32, bg: Paint) {
        if !finite(&[x, y, width, rot]) || !(len >= 0.8) {
            return;
        }
        let (s, c) = rot.sin_cos();
        let at = |u: f32, v: f32| (x + u * c - v * s, y + u * s + v * c);
        self.shape(Kind::Fill, bg, |shape| {
            shape.move_to(at(0., 0.));
            shape.cubic_to(at(len * 0.3, -width), at(len * 0.75, -width * 0.8), at(len, 0.));
            shape.cubic_to(at(len * 0.75, width * 0.8), at(len * 0.3, width), at(0., 0.));
            shape.close();
        });
    }

    /// Filled strip along `points`, `width(u)` wide at fraction `u` of the way.
    pub fn ribbon(&mut self, points: &[(f32, f32)], width: impl Fn(f32) -> f32, bg: Paint) {
        let n = points.len();
        if n < 2 {
            return;
        }
        // Along one side, then back along the other.
        let mut outline = vec![(0., 0.); n * 2];
        for i in 0..n {
            let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(n - 1)]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt().max(1e-3);
            let half = width(i as f32 / (n - 1) as f32) * 0.5;
            let (nx, ny) = (-dy / len * half, dx / len * half);
            outline[i] = (points[i].0 + nx, points[i].1 + ny);
            outline[n * 2 - 1 - i] = (points[i].0 - nx, points[i].1 - ny);
        }
        self.poly(&outline, bg);
    }

    /// A stroke along `points` that tapers from `w0` wide to `w1`.
    pub fn taper(&mut self, points: &[(f32, f32)], w0: f32, w1: f32, bg: Paint) {
        self.ribbon(points, |u| w0 + (w1 - w0) * u, bg);
    }

    /// Six-armed snowflake.
    pub fn snowflake(&mut self, cx: f32, cy: f32, r: f32, rot: f32, width: f32, color: u32, alpha: f32) {
        for i in 0..6 {
            let a = rot + i as f32 * TAU / 6.;
            let (s, c) = a.sin_cos();
            let at = |d: f32| (cx + c * d, cy + s * d);
            self.line(&[at(0.), at(r)], width, solid(color, alpha));
            let (bx, by) = at(r * 0.55);
            for side in [-1., 1.] {
                let b = a + side * 0.75;
                self.line(&[(bx, by), (bx + b.cos() * r * 0.32, by + b.sin() * r * 0.32)], width * 0.85, solid(color, alpha));
            }
        }
    }

    /// Crown `s` wide with its base centered at (cx, base_y): five points ending in
    /// pearls, a jeweled band, an outline and a shine down its left side.
    pub fn crown(&mut self, cx: f32, base_y: f32, s: f32, rot: f32, body: Paint, jewel: u32) {
        if !finite(&[cx, base_y, s, rot]) || !(s >= 2.) {
            return;
        }
        // Laid out around its base, so a crown that only bobs comes from the cache.
        self.translated(cx, base_y, |p| p.crown_at_origin(s, rot, body, jewel));
    }

    fn crown_at_origin(&mut self, s: f32, rot: f32, body: Paint, jewel: u32) {
        let (sn, cs) = rot.sin_cos();
        let at = |u: f32, v: f32| {
            let (u, v) = (u * s, v * s);
            (u * cs - v * sn, u * sn + v * cs)
        };
        // Points and the curved dips between them, left to right.
        let tips = [(-0.5, -0.8), (-0.25, -0.64), (0., -0.98), (0.25, -0.64), (0.5, -0.8)];
        let mut outline = vec![at(-0.46, -0.15)];
        for (k, &(u, v)) in tips.iter().enumerate() {
            outline.push(at(u, v));
            if let Some(&(nu, nv)) = tips.get(k + 1) {
                let dip = bezier(at(u, v), at(u + 0.02, -0.36), at(nu - 0.02, -0.36), at(nu, nv), 6);
                outline.extend(dip.into_iter().skip(1).take(5));
            }
        }
        outline.push(at(0.46, -0.15));
        let edge = (s * 0.022).max(0.5);
        self.poly(&outline, body);
        // Shade the right half, light the left edge and the middle point.
        let right = [(0.03, -0.15), (0.01, -0.92), (0.25, -0.64), (0.5, -0.8), (0.46, -0.15)].map(|(u, v)| at(u, v));
        self.poly(&right, solid(0x92400E, 0.14));
        self.line(&[at(-0.45, -0.2), at(-0.48, -0.72)], edge * 1.4, solid(0xFFFBEB, 0.8));
        self.line(&[at(-0.05, -0.2), at(-0.03, -0.86)], edge * 1.2, solid(0xFFFBEB, 0.55));
        let mut closed = outline.clone();
        closed.push(outline[0]);
        self.line(&closed, edge, solid(0xB45309, 0.9));
        // The band, curved as if seen from a little below, with pearls and gems.
        let top = bezier(at(-0.52, -0.22), at(-0.2, -0.17), at(0.2, -0.17), at(0.52, -0.22), 10);
        let bottom = bezier(at(0.52, 0.), at(0.2, 0.05), at(-0.2, 0.05), at(-0.52, 0.), 10);
        let band: Vec<_> = top.iter().chain(bottom.iter()).copied().collect();
        self.poly(&band, grad(180., 0xFEF3C7, 1., 0xD97706, 1.));
        let mut rim = band.clone();
        rim.push(band[0]);
        self.line(&rim, edge, solid(0xB45309, 0.95));
        if s >= 24. {
            for k in 1..10 {
                let (x, y) = top[k];
                self.circle(x, y + s * 0.012, s * 0.016, solid(0xFFFBEB, 0.9));
            }
        }
        let (gx, gy) = at(0., -0.08);
        let g = s * 0.085;
        self.poly(&[(gx, gy - g), (gx + g * 0.75, gy), (gx, gy + g), (gx - g * 0.75, gy)], solid(jewel, 1.));
        self.poly(&[(gx, gy - g), (gx + g * 0.75, gy), (gx, gy)], solid(0xFFFFFF, 0.3));
        for u in [-0.3, 0.3] {
            let (x, y) = at(u, -0.08);
            self.circle(x, y, s * 0.05, solid(0x38BDF8, 1.));
            self.circle(x - s * 0.015, y - s * 0.017, s * 0.017, solid(0xFFFFFF, 0.85));
        }
        // Pearls on the points; the middle one is a jewel.
        for (k, &(u, v)) in tips.iter().enumerate() {
            let (x, y) = at(u, v - 0.04);
            let r = s * if k == 2 { 0.085 } else { 0.06 };
            let color = if k == 2 { jewel } else { 0xFFFBEB };
            self.circle(x, y, r, solid(color, 1.));
            self.ring(x, y, r, edge * 0.8, 0xB45309, 0.6);
            self.circle(x - r * 0.3, y - r * 0.3, r * 0.32, solid(0xFFFFFF, 0.9));
        }
    }

    /// Sunburst of `rays` tapered beams around (cx, cy), `len` long, turning slowly; a
    /// shine runs around it. Long and short beams alternate.
    pub fn beams(&mut self, cx: f32, cy: f32, len: f32, rays: usize, t: f32, color: u32, alpha: f32) {
        if !finite(&[cx, cy, len, t]) || !(len >= 2.) || rays == 0 {
            return;
        }
        for i in 0..rays {
            let long = i % 2 == 0;
            let a = -FRAC_PI_2 + i as f32 / rays as f32 * TAU + t * 0.1;
            let reach = len * if long { 1. } else { 0.62 } * (0.92 + 0.08 * wave(t * 1.3 + i as f32 * 2.1));
            let half = if long { 0.075 } else { 0.05 };
            let shine = wave(t * 1.4 - i as f32 * TAU / rays as f32 * 2.).powi(4);
            let a_alpha = alpha * (if long { 0.42 } else { 0.26 } + shine * 0.5);
            let start = len * 0.06;
            let (s0, c0) = (a - half * 0.35).sin_cos();
            let (s1, c1) = (a + half * 0.35).sin_cos();
            let (s2, c2) = (a + half).sin_cos();
            let (s3, c3) = (a - half).sin_cos();
            self.poly(
                &[
                    (cx + c0 * start, cy + s0 * start),
                    (cx + c1 * start, cy + s1 * start),
                    (cx + c2 * reach, cy + s2 * reach),
                    (cx + c3 * reach, cy + s3 * reach),
                ],
                grad(css_angle(a.cos(), a.sin()), color, a_alpha, color, 0.),
            );
        }
    }

    /// Neon tubes along `tubes`: a wide soft halo, the colored glass and a hot core. Each
    /// layer goes over all the tubes before the next, so the tubes share its path.
    pub fn neon(&mut self, tubes: &[&[(f32, f32)]], width: f32, color: u32, alpha: f32) {
        if !shows(alpha) {
            return;
        }
        let hot = mix(color, 0xFFFFFF, 0.75);
        for (scale, color, alpha) in [(5., color, alpha * 0.08), (2.6, color, alpha * 0.2), (1., color, alpha), (0.4, hot, alpha)] {
            for tube in tubes {
                self.line(tube, width * scale, solid(color, alpha));
            }
        }
    }

    /// Rounded rectangle outline `width` thick, drawn inside (x, y, w, h).
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, width: f32, color: u32, alpha: f32) {
        if !(w > 0. && h > 0. && width > 0. && shows(alpha)) {
            return;
        }
        let bounds = self.area(x, y, w, h);
        if self.broken.replace(false) {
            return;
        }
        self.quad(gpui::quad(
            bounds,
            px(radius.min(w / 2.).min(h / 2.).max(0.)),
            gpui::transparent_black(),
            px(width.min(w / 2.).min(h / 2.)),
            with_alpha(color, alpha),
            gpui::BorderStyle::Solid,
        ));
    }

    /// Little fish `len` long at (x, y), facing right when `dir` > 0, its tail beating
    /// with `t`.
    pub fn fish(&mut self, x: f32, y: f32, len: f32, dir: f32, t: f32, body: u32, fin: u32, alpha: f32) {
        if !finite(&[x, y, dir, t]) || !(len >= 1.5) || !shows(alpha) {
            return;
        }
        // Laid out around its middle, so all of it but the beating tail comes from the cache.
        self.translated(x, y, |p| {
            let d = if dir < 0. { -1. } else { 1. };
            let beat = (t * 9.).sin() * 0.12;
            let at = |u: f32, v: f32| (d * u * len, v * len);
            let tail = [at(-0.32, 0.), at(-0.62, -0.2 + beat), at(-0.56, 0. + beat * 0.5), at(-0.62, 0.2 + beat)];
            p.poly(&tail, solid(fin, alpha));
            let body_points = Pen::ellipse_points(0., 0., len * 0.42, len * 0.2, 0., 0., TAU, 18);
            p.poly(&body_points, grad(180., mix(body, 0xFFFFFF, 0.25), alpha, body, alpha));
            p.poly(&[at(-0.05, -0.17), at(0.12, -0.3), at(0.18, -0.15)], solid(fin, alpha));
            if len >= 6. {
                p.line(&[at(0.04, -0.18), at(0.0, 0.18)], (len * 0.06).max(0.5), solid(0xFFFFFF, alpha * 0.55));
            }
            let (ex, ey) = at(0.24, -0.04);
            p.circle(ex, ey, (len * 0.05).max(0.45), solid(0x0B1020, alpha));
        });
    }

    /// Jellyfish with its bell (`s` wide) centered at (x, y): it pulses with `t` and
    /// trails wavy tentacles.
    pub fn jelly(&mut self, x: f32, y: f32, s: f32, t: f32, color: u32, alpha: f32) {
        if !finite(&[x, y, t]) || !(s >= 2.) || !shows(alpha) {
            return;
        }
        let pulse = (t * 2.2).sin();
        let (rx, ry) = (s * (0.5 + pulse * 0.05), s * (0.42 - pulse * 0.05));
        self.glow(x, y, s * 1.1, color, alpha * 0.45);
        for k in 0..4 {
            let base = x + (k as f32 - 1.5) * s * 0.2;
            let tentacle: Vec<_> = (0..=10)
                .map(|i| {
                    let f = i as f32 / 10.;
                    (base + (f * 5. - t * 3. + k as f32).sin() * s * 0.1 * f, y + s * 0.05 + f * s * (1.1 + k as f32 % 2. * 0.25))
                })
                .collect();
            self.line(&tentacle, (s * 0.045).max(0.5), grad(180., color, alpha * 0.8, color, 0.));
        }
        let mut bell = Pen::ellipse_points(x, y + s * 0.05, rx, ry, 0., PI, TAU, 20);
        bell.push((x + rx * 0.7, y + s * 0.12));
        bell.push((x, y + s * 0.06));
        bell.push((x - rx * 0.7, y + s * 0.12));
        self.poly(&bell, grad(180., mix(color, 0xFFFFFF, 0.55), alpha * 0.95, color, alpha * 0.55));
        self.circle(x - rx * 0.35, y - ry * 0.35, s * 0.08, solid(0xFFFFFF, alpha * 0.6));
    }

    /// A strand of kelp `height` tall rising from (x, base_y), swaying with `t`.
    pub fn kelp(&mut self, x: f32, base_y: f32, height: f32, width: f32, t: f32, color: u32, alpha: f32) {
        if !finite(&[x, base_y, width, t]) || !(height >= 2.) || !shows(alpha) {
            return;
        }
        let stem: Vec<_> = (0..=14)
            .map(|i| {
                let f = i as f32 / 14.;
                (x + (t * 1.1 + f * 2.6 + x * 0.05).sin() * height * 0.12 * f, base_y - f * height)
            })
            .collect();
        self.line(&stem, width, solid(color, alpha));
        for (k, &(lx, ly)) in stem.iter().enumerate().skip(3).step_by(3) {
            let side = if k % 2 == 0 { 1. } else { -1. };
            let rot = -FRAC_PI_2 + side * (0.9 + (t * 1.4 + k as f32).sin() * 0.15);
            self.leaf(lx, ly, height * 0.22, width * 1.4, rot, solid(color, alpha));
        }
    }

    /// Cat paw print about `s` wide.
    pub fn paw(&mut self, cx: f32, cy: f32, s: f32, rot: f32, color: u32, alpha: f32) {
        if !shows(alpha) {
            return;
        }
        let (sn, cs) = rot.sin_cos();
        let at = |u: f32, v: f32| (cx + (u * cs - v * sn) * s, cy + (u * sn + v * cs) * s);
        let (x, y) = at(0., 0.12);
        self.rect(x - 0.24 * s, y - 0.2 * s, 0.48 * s, 0.4 * s, 0.2 * s, solid(color, alpha));
        for (u, v) in [(-0.36, -0.12), (-0.13, -0.34), (0.13, -0.34), (0.36, -0.12)] {
            let (x, y) = at(u, v);
            self.circle(x, y, 0.11 * s, solid(color, alpha));
        }
    }

    /// Dark CRT scanlines from `from` to the right edge, kept inside the rounded corners.
    pub fn scanlines(&mut self, from: f32, r: f32, alpha: f32) {
        let (w, h) = (self.w, self.h);
        let r = r.min(h / 2.).min(w / 2.).max(0.);
        let thick = (h * 0.012).max(0.8);
        let gap = (h * 0.045).max(2.5);
        let cut = |y: f32| {
            let d = if y < r { r - y } else if y > h - r { y - (h - r) } else { 0. };
            r - (r * r - d * d).max(0.).sqrt()
        };
        let mut y = gap * 0.4;
        while y + thick < h {
            let right = w - cut(y).max(cut(y + thick));
            if right > from + 1. {
                self.rect(from, y, right - from, thick, 0., grad(90., 0x000000, 0., 0x000000, alpha));
            }
            y += gap;
        }
    }

    /// `count` four-point twinkles coming and going, each with a halo: x from `from` (a
    /// fraction of the width) to at most `right`, y at `top` + `span` (fractions of the
    /// height).
    #[allow(clippy::too_many_arguments)]
    pub fn sparkles(&mut self, count: usize, from: f32, right: f32, (top, span): (f32, f32), salt: u32, t: f32, color: u32, halo: u32) {
        let (w, h) = (self.w, self.h);
        for i in 0..count {
            let phase = (t * (0.5 + hash(i, salt) * 0.4) + hash(i, salt + 1) * 3.) % 2.;
            let life = if phase < 1. { (phase * PI).sin() } else { continue };
            let x = (w * (from + hash(i + (t * 0.25 + hash(i, salt + 2) * 7.) as usize * 7, salt + 3) * (0.97 - from))).min(right);
            let y = h * (top + hash(i, salt + 4) * span);
            let s = h * (0.08 + hash(i, salt + 5) * 0.06) * life;
            self.glow(x, y, s * 2.4, halo, life * 0.45);
            self.sparkle(x, y, s, phase * 0.6, solid(color, life));
        }
    }
}

impl Drop for Pen<'_> {
    fn drop(&mut self) {
        self.flush();
    }
}

/// The point at local (x, y) moved by `origin`.
fn pixel(origin: (f32, f32), [x, y]: [f32; 2]) -> Point<Pixels> {
    point(px(origin.0 + x), px(origin.1 + y))
}

/// Adds triangles in local coordinates to `path`, as GPUI's `PathBuilder` does.
fn append(path: &mut Path<Pixels>, origin: (f32, f32), triangles: impl Iterator<Item = [[f32; 2]; 3]>) {
    for [a, b, c] in triangles {
        #[cfg(test)]
        count(|stats| stats.triangles += 1);
        path.push_triangle((pixel(origin, a), pixel(origin, b), pixel(origin, c)), (point(0., 1.), point(0., 1.), point(0., 1.)));
    }
}

/// Whether every value is a real number (not NaN or infinite).
fn finite(values: &[f32]) -> bool {
    values.iter().all(|v| v.is_finite())
}

/// Whether `points` go once round a convex polygon, either way: then a fan from any
/// corner covers exactly what lyon's tessellation does. Edges under a ten-thousandth of
/// a pixel (a loop's closing point landing on its first) are passed over; anything not
/// finite is not convex.
fn convex(points: &[(f32, f32)]) -> bool {
    let n = points.len();
    let edge = |i: usize| {
        let ((ax, ay), (bx, by)) = (points[i % n], points[(i + 1) % n]);
        (bx - ax, by - ay)
    };
    let tiny = |(x, y): (f32, f32)| x * x + y * y < 1e-8;
    let Some(start) = (0..n).find(|&i| !tiny(edge(i))) else {
        return false;
    };
    let mut turn = 0f32;
    let mut last: Option<(f32, f32)> = None;
    // The last non-zero sign of each coordinate of the edges, and how often it changed.
    let (mut sx, mut sy, mut flips) = (0f32, 0f32, 0);
    // Every edge, then the first again to close the loop.
    for i in start..=start + n {
        let edge = edge(i);
        if !(edge.0.is_finite() && edge.1.is_finite()) {
            return false;
        }
        if tiny(edge) {
            continue;
        }
        if let Some(prev) = last {
            let cross = prev.0 * edge.1 - prev.1 * edge.0;
            if cross * turn < 0. || (cross == 0. && prev.0 * edge.0 + prev.1 * edge.1 < 0.) {
                return false;
            }
            if cross != 0. {
                turn = cross;
            }
        }
        for (d, sign) in [(edge.0, &mut sx), (edge.1, &mut sy)] {
            if d != 0. {
                if *sign != 0. && d.signum() != *sign {
                    flips += 1;
                }
                *sign = d.signum();
            }
        }
        last = Some(edge);
    }
    // Round once, the edges' x and y each change sign twice.
    turn != 0. && flips <= 4
}

/// `n + 1` points along the cubic Bézier p0 → p3.
pub fn bezier(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), n: usize) -> Vec<(f32, f32)> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1. - t;
            let (a, b, c, d) = (u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t);
            (
                a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
                a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
            )
        })
        .collect()
}

/// Color at fraction `u` of a looping list of colors.
pub fn cycle(colors: &[u32], u: f32) -> u32 {
    let n = colors.len();
    let x = u.rem_euclid(1.) * n as f32;
    let i = x.floor() as usize % n;
    mix(colors[i], colors[(i + 1) % n], x.fract())
}

/// What lyon does with a shape: fill it, or stroke it `width` wide with these caps (and
/// round joins).
#[derive(Clone, Copy)]
enum Kind {
    Fill,
    Stroke(f32, LineCap),
}

/// A shape laid out in local coordinates: the events lyon reads, exactly as GPUI's
/// `PathBuilder` hands them over, and the bits that tell it apart in the cache.
struct Shape {
    events: Vec<PathEvent>,
    key: Vec<u32>,
    first: lyon::math::Point,
    last: lyon::math::Point,
    /// A sub-path is under way (lyon ends it, open, at the next move or the end).
    open: bool,
    /// A point came out NaN or infinite: lyon aborts on those, so nothing is drawn.
    broken: bool,
}

impl Shape {
    const MOVE: u32 = 1;
    const LINE: u32 = 2;
    const QUAD: u32 = 3;
    const CUBIC: u32 = 4;
    const CLOSE: u32 = 5;

    fn start(&mut self, kind: Kind) {
        self.events.clear();
        self.key.clear();
        self.open = false;
        self.broken = false;
        match kind {
            Kind::Fill => self.key.push(0),
            Kind::Stroke(width, cap) => self.key.extend([1, width.to_bits(), cap as u32]),
        }
    }

    fn point(&mut self, (x, y): (f32, f32)) -> lyon::math::Point {
        self.broken |= !(x.is_finite() && y.is_finite());
        self.key.extend([x.to_bits(), y.to_bits()]);
        lyon::math::point(x, y)
    }

    fn move_to(&mut self, at: (f32, f32)) {
        self.end();
        self.key.push(Self::MOVE);
        let at = self.point(at);
        self.events.push(PathEvent::Begin { at });
        (self.first, self.last, self.open) = (at, at, true);
    }

    fn line_to(&mut self, to: (f32, f32)) {
        self.key.push(Self::LINE);
        let to = self.point(to);
        self.events.push(PathEvent::Line { from: self.last, to });
        self.last = to;
    }

    fn quad_to(&mut self, ctrl: (f32, f32), to: (f32, f32)) {
        self.key.push(Self::QUAD);
        let (ctrl, to) = (self.point(ctrl), self.point(to));
        self.events.push(PathEvent::Quadratic { from: self.last, ctrl, to });
        self.last = to;
    }

    fn cubic_to(&mut self, ctrl1: (f32, f32), ctrl2: (f32, f32), to: (f32, f32)) {
        self.key.push(Self::CUBIC);
        let (ctrl1, ctrl2, to) = (self.point(ctrl1), self.point(ctrl2), self.point(to));
        self.events.push(PathEvent::Cubic { from: self.last, ctrl1, ctrl2, to });
        self.last = to;
    }

    fn close(&mut self) {
        self.key.push(Self::CLOSE);
        self.events.push(PathEvent::End { last: self.last, first: self.first, close: true });
        self.open = false;
    }

    /// Ends the sub-path under way, open.
    fn end(&mut self) {
        if self.open {
            self.events.push(PathEvent::End { last: self.last, first: self.first, close: false });
            self.open = false;
        }
    }

    fn polygon(&mut self, points: &[(f32, f32)], closed: bool) {
        self.move_to(points[0]);
        for &to in &points[1..] {
            self.line_to(to);
        }
        if closed {
            self.close();
        }
    }
}

/// Tessellation state kept between shapes (one per thread): lyon's tessellators and
/// buffers, the shape being laid out and the cache.
struct Work {
    fill: FillTessellator,
    stroke: StrokeTessellator,
    buffers: VertexBuffers<lyon::math::Point, u16>,
    shape: Shape,
    /// The last shape lyon tessellated: its first vertex and triangles (three points each).
    first: [f32; 2],
    fresh: Vec<[f32; 2]>,
    cache: Cache,
}

thread_local! {
    static WORK: RefCell<Option<Box<Work>>> = const { RefCell::new(None) };
}

/// Runs `f` with this thread's tessellation state. Should lyon panic, the state is
/// dropped with it and the next shape starts afresh.
fn with_work<R>(f: impl FnOnce(&mut Work) -> R) -> R {
    let mut work = WORK.with_borrow_mut(Option::take).unwrap_or_else(Work::new);
    let out = f(&mut work);
    WORK.with_borrow_mut(|slot| *slot = Some(work));
    out
}

impl Work {
    fn new() -> Box<Self> {
        Box::new(Self {
            fill: FillTessellator::new(),
            stroke: StrokeTessellator::new(),
            buffers: VertexBuffers::new(),
            shape: Shape {
                events: Vec::new(),
                key: Vec::new(),
                first: lyon::math::point(0., 0.),
                last: lyon::math::point(0., 0.),
                open: false,
                broken: false,
            },
            first: [0.; 2],
            fresh: Vec::new(),
            cache: Cache::default(),
        })
    }

    /// The shape's first vertex and triangles, from the cache or from lyon.
    fn triangles(&mut self, kind: Kind) -> ([f32; 2], &[[f32; 2]]) {
        let hash = fx(&self.shape.key);
        if !self.cache.touch(hash, &self.shape.key) {
            self.tessellate(kind);
            self.cache.offer(hash, &self.shape.key, self.first, &self.fresh);
            return (self.first, &self.fresh);
        }
        #[cfg(test)]
        count(|stats| stats.cached += 1);
        let entry = &self.cache.shapes[&hash];
        (entry.first, &entry.triangles)
    }

    /// Runs lyon on the shape with the options GPUI's `PathBuilder` uses. A shape lyon
    /// rejects has no triangles (GPUI paints nothing for it either).
    fn tessellate(&mut self, kind: Kind) {
        #[cfg(test)]
        count(|stats| stats.lyon += 1);
        self.buffers.clear();
        self.fresh.clear();
        let events = self.shape.events.iter().copied();
        let done = match kind {
            Kind::Fill => self.fill.tessellate(
                events,
                &FillOptions::default(),
                &mut BuffersBuilder::new(&mut self.buffers, |vertex: FillVertex| vertex.position()),
            ),
            Kind::Stroke(width, cap) => self.stroke.tessellate(
                events,
                &StrokeOptions::default().with_line_width(width).with_line_cap(cap).with_line_join(LineJoin::Round),
                &mut BuffersBuilder::new(&mut self.buffers, |vertex: StrokeVertex| vertex.position()),
            ),
        };
        let VertexBuffers { vertices, indices } = &self.buffers;
        if done.is_err() || vertices.is_empty() {
            return;
        }
        self.first = [vertices[0].x, vertices[0].y];
        let whole = indices.len() / 3 * 3;
        self.fresh.extend(indices[..whole].iter().map(|&i| [vertices[i as usize].x, vertices[i as usize].y]));
    }
}

/// Triangles of shapes painted again and again (most of the art stands still or only
/// moves), so lyon runs once per shape instead of every frame.
struct Cache {
    shapes: HashMap<u64, Entry, BuildHasherDefault<Prehashed>>,
    /// Shapes seen once: one is kept when it comes back, so the ones that change every
    /// frame never fill the cache.
    seen: HashSet<u64, BuildHasherDefault<Prehashed>>,
    /// Points held in all the entries, kept under `limit`.
    vertices: usize,
    limit: usize,
    frame: u32,
    tick: Option<Instant>,
}

struct Entry {
    key: Box<[u32]>,
    first: [f32; 2],
    triangles: Box<[[f32; 2]]>,
    used: u32,
}

impl Default for Cache {
    fn default() -> Self {
        Self {
            shapes: Default::default(),
            seen: Default::default(),
            vertices: 0,
            limit: 400_000,
            frame: 0,
            tick: None,
        }
    }
}

impl Cache {
    /// Frames a shape stays without being painted.
    const KEEP: u32 = 30;
    /// Every this many frames the old shapes go.
    const SWEEP: u32 = 32;

    /// Counts a frame when this paint comes a frame's time after the last one counted.
    fn tick(&mut self, now: Instant) {
        if self.tick.is_none_or(|last| now - last >= Duration::from_millis(8)) {
            self.tick = Some(now);
            self.next_frame();
        }
    }

    fn next_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        if self.frame % Self::SWEEP == 0 {
            self.evict(Self::KEEP);
            self.seen.clear();
        }
    }

    /// Drops the shapes not painted in the last `keep` frames.
    fn evict(&mut self, keep: u32) {
        let (frame, vertices) = (self.frame, &mut self.vertices);
        self.shapes.retain(|_, entry| {
            let kept = frame.wrapping_sub(entry.used) <= keep;
            if !kept {
                *vertices -= entry.triangles.len();
            }
            kept
        });
    }

    /// Whether the shape is cached (marking it used).
    fn touch(&mut self, hash: u64, key: &[u32]) -> bool {
        match self.shapes.get_mut(&hash) {
            Some(entry) if *entry.key == *key => {
                entry.used = self.frame;
                true
            }
            _ => false,
        }
    }

    /// Keeps a shape lyon just tessellated, if it was seen before and there is room.
    fn offer(&mut self, hash: u64, key: &[u32], first: [f32; 2], triangles: &[[f32; 2]]) {
        if self.seen.insert(hash) {
            if self.seen.len() > 65_536 {
                self.seen.clear();
            }
            return;
        }
        if self.vertices + triangles.len() > self.limit {
            self.evict(0);
            if self.vertices + triangles.len() > self.limit {
                return;
            }
        }
        let entry = Entry { key: key.into(), first, triangles: triangles.into(), used: self.frame };
        self.vertices += triangles.len();
        if let Some(old) = self.shapes.insert(hash, entry) {
            self.vertices -= old.triangles.len();
        }
    }
}

/// 64-bit hash of a shape's key (FxHash's mix).
fn fx(words: &[u32]) -> u64 {
    words.iter().fold(words.len() as u64, |hash, &word| (hash.rotate_left(5) ^ u64::from(word)).wrapping_mul(0x517C_C1B7_2722_0A95))
}

/// Hasher for keys that are hashes already.
#[derive(Default)]
struct Prehashed(u64);

impl Hasher for Prehashed {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, _: &[u8]) {
        unreachable!("only u64 keys")
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }
}

/// What the painting cost, counted per thread for the tests.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    /// Shapes lyon tessellated.
    pub lyon: usize,
    /// Shapes the cache served.
    pub cached: usize,
    /// Shapes painted (each was a path of its own, from lyon, before).
    pub pieces: usize,
    /// Triangles added to paths.
    pub triangles: usize,
}

#[cfg(test)]
thread_local! {
    static STATS: Cell<Stats> = Cell::new(Stats::default());
}

#[cfg(test)]
fn count(f: impl FnOnce(&mut Stats)) {
    STATS.with(|cell| {
        let mut stats = cell.get();
        f(&mut stats);
        cell.set(stats);
    });
}

/// Window positions the geometry tests paint at: layout often lands on fractions of a
/// pixel.
#[cfg(test)]
pub const TEST_ORIGINS: [(f32, f32); 8] = [
    (0., 0.),
    (17.5, 3.25),
    (301.37, 188.9),
    (652.0, 411.5),
    (1033.61, 97.12),
    (1287.25, 713.75),
    (1742.8, 1203.3),
    (2311.13, 1377.66),
];

/// Runs `paint` over every combination, collecting the ones that panic.
#[cfg(test)]
pub fn sweep<T: std::fmt::Debug + Copy>(cases: impl IntoIterator<Item = T>, paint: impl Fn(T, f32, f32) + std::panic::RefUnwindSafe) {
    let seen = std::sync::Arc::new(std::sync::Mutex::new(std::collections::BTreeMap::<String, usize>::new()));
    let log = seen.clone();
    std::panic::set_hook(Box::new(move |info| {
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        *log.lock().unwrap().entry(format!("{at} {}", info.payload().downcast_ref::<String>().cloned().unwrap_or_default())).or_default() += 1;
    }));
    let mut failures = Vec::new();
    for case in cases {
        for (x, y) in TEST_ORIGINS {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| paint(case, x, y))).is_err() {
                failures.push(format!("{case:?} @ ({x}, {y})"));
            }
        }
    }
    let _ = std::panic::take_hook();
    assert!(failures.is_empty(), "{} falhas: {:#?}
ex.: {:#?}", failures.len(), seen.lock().unwrap(), &failures[..failures.len().min(6)]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{PathBuilder, PathStyle};

    /// A shape for the tests, laid out both through `Shape` and through GPUI's
    /// `PathBuilder` the way the pen used to.
    enum Spec {
        Polygon(Vec<(f32, f32)>, bool),
        Path(Vec<Cmd>),
    }

    #[derive(Clone, Copy)]
    enum Cmd {
        Move(f32, f32),
        Line(f32, f32),
        /// Control point, then end point.
        Quad(f32, f32, f32, f32),
        /// Two control points, then end point.
        Cubic(f32, f32, f32, f32, f32, f32),
        Close,
    }

    /// One of each kind the pen draws: a concave polygon, polylines with round and butt
    /// caps, two sub-paths, cubic curves with a line and quadratic ones.
    fn shapes() -> Vec<(Kind, Spec)> {
        let pine = [(0., -1.), (0.16, -0.68), (0.08, -0.68), (0.27, -0.36), (0.12, -0.37), (0.36, 0.), (0.04, 0.), (0.04, 0.12), (-0.04, 0.12), (-0.04, 0.), (-0.36, 0.), (-0.12, -0.37), (-0.27, -0.36), (-0.08, -0.68), (-0.16, -0.68)];
        let zigzag: Vec<_> = (0..9).map(|i| (3.3 + i as f32 * 7.1, 10. + (i % 2) as f32 * 6.4)).collect();
        let arc: Vec<_> = (0..=12).map(|i| polar(20., 20., 0.3 + i as f32 * 0.2, 13.7)).collect();
        let mut two: Vec<_> = vec![Cmd::Move(zigzag[0].0, zigzag[0].1)];
        two.extend(zigzag[1..4].iter().map(|&(x, y)| Cmd::Line(x, y)));
        two.push(Cmd::Move(zigzag[5].0, zigzag[5].1));
        two.extend(zigzag[6..].iter().map(|&(x, y)| Cmd::Line(x, y)));
        vec![
            (Kind::Fill, Spec::Polygon(pine.map(|(u, v)| (40.3 + u * 31.7, 50.1 + v * 31.7)).to_vec(), true)),
            (Kind::Stroke(2.3, LineCap::Round), Spec::Polygon(zigzag, false)),
            (Kind::Stroke(1.7, LineCap::Butt), Spec::Polygon(arc, false)),
            (Kind::Stroke(0.9, LineCap::Round), Spec::Path(two)),
            (
                Kind::Fill,
                Spec::Path(vec![
                    Cmd::Move(10., 30.7),
                    Cmd::Cubic(14.5, 31.05, 17., 30.25, 22.3, 29.9),
                    Cmd::Cubic(17., 29.75, 14.5, 26.95, 10., 27.1),
                    Cmd::Line(8.2, 28.9),
                    Cmd::Cubic(7.2, 29., 8.2, 31., 10., 30.7),
                    Cmd::Close,
                ]),
            ),
            (
                Kind::Fill,
                Spec::Path(vec![
                    Cmd::Move(30., 22.),
                    Cmd::Quad(31.04, 28.96, 38., 30.),
                    Cmd::Quad(31.04, 31.04, 30., 38.),
                    Cmd::Quad(28.96, 31.04, 22., 30.),
                    Cmd::Quad(28.96, 28.96, 30., 22.),
                    Cmd::Close,
                ]),
            ),
        ]
    }

    /// The path the pen used to build: in place, through `PathBuilder`.
    fn gpui_path(kind: Kind, spec: &Spec, (ox, oy): (f32, f32)) -> Path<Pixels> {
        let at = |x: f32, y: f32| point(px(ox + x), px(oy + y));
        let mut builder = match kind {
            Kind::Fill => PathBuilder::fill(),
            Kind::Stroke(width, cap) => PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(
                StrokeOptions::default().with_line_width(width).with_line_cap(cap).with_line_join(LineJoin::Round),
            )),
        };
        match spec {
            Spec::Polygon(points, closed) => builder.add_polygon(&points.iter().map(|&(x, y)| at(x, y)).collect::<Vec<_>>(), *closed),
            Spec::Path(cmds) => {
                for &cmd in cmds {
                    match cmd {
                        Cmd::Move(x, y) => builder.move_to(at(x, y)),
                        Cmd::Line(x, y) => builder.line_to(at(x, y)),
                        Cmd::Quad(cx, cy, x, y) => builder.curve_to(at(x, y), at(cx, cy)),
                        Cmd::Cubic(ax, ay, bx, by, x, y) => builder.cubic_bezier_to(at(x, y), at(ax, ay), at(bx, by)),
                        Cmd::Close => builder.close(),
                    }
                }
            }
        }
        builder.build().unwrap()
    }

    /// The path the pen builds now: laid out in local coordinates, through the cache, then
    /// moved to `origin`.
    fn our_path(work: &mut Work, kind: Kind, spec: &Spec, origin: (f32, f32)) -> Path<Pixels> {
        work.shape.start(kind);
        match spec {
            Spec::Polygon(points, closed) => work.shape.polygon(points, *closed),
            Spec::Path(cmds) => {
                for &cmd in cmds {
                    match cmd {
                        Cmd::Move(x, y) => work.shape.move_to((x, y)),
                        Cmd::Line(x, y) => work.shape.line_to((x, y)),
                        Cmd::Quad(cx, cy, x, y) => work.shape.quad_to((cx, cy), (x, y)),
                        Cmd::Cubic(ax, ay, bx, by, x, y) => work.shape.cubic_to((ax, ay), (bx, by), (x, y)),
                        Cmd::Close => work.shape.close(),
                    }
                }
            }
        }
        work.shape.end();
        let (first, triangles) = work.triangles(kind);
        let mut path = Path::new(pixel(origin, first));
        append(&mut path, origin, triangles.chunks_exact(3).map(|t| [t[0], t[1], t[2]]));
        path
    }

    /// Fresh from lyon, admitted to the cache and served from it, a shape makes the very
    /// path `PathBuilder` made, vertex for vertex (with tessellators reused all along).
    #[test]
    fn shapes_match_gpui_paths() {
        let mut work = Work::new();
        for round in 0..3 {
            for (kind, spec) in shapes() {
                let ours = format!("{:?}", our_path(&mut work, kind, &spec, (0., 0.)));
                assert_eq!(ours, format!("{:?}", gpui_path(kind, &spec, (0., 0.))), "round {round}");
            }
        }
        assert_eq!(work.cache.shapes.len(), shapes().len());
    }

    /// `text` with each number replaced by `#`, and the numbers.
    fn numbers(text: &str) -> (String, Vec<f64>) {
        let (mut rest, mut found) = (String::new(), Vec::new());
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let digit = |k: usize| bytes.get(k).is_some_and(u8::is_ascii_digit);
            if digit(i) || (bytes[i] == b'-' && digit(i + 1)) {
                let mut j = i + 1;
                while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                    j += 1;
                }
                found.push(text[i..j].parse().unwrap());
                rest.push('#');
                i = j;
            } else {
                rest.push(bytes[i] as char);
                i += 1;
            }
        }
        (rest, found)
    }

    /// Laid out in local coordinates and moved, a shape lands where `PathBuilder` built it
    /// in place, give or take float rounding.
    #[test]
    fn moved_shapes_match_shapes_built_in_place() {
        let mut work = Work::new();
        for origin in TEST_ORIGINS {
            for (k, (kind, spec)) in shapes().into_iter().enumerate() {
                let ours = numbers(&format!("{:?}", our_path(&mut work, kind, &spec, origin)));
                let theirs = numbers(&format!("{:?}", gpui_path(kind, &spec, origin)));
                assert_eq!(ours.0, theirs.0, "shape {k} at {origin:?}");
                for (a, b) in ours.1.iter().zip(&theirs.1) {
                    assert!((a - b).abs() < 1e-3, "shape {k} at {origin:?}: {a} vs {b}");
                }
            }
        }
    }

    /// The triangles of a path, from its debug text (three points each).
    fn triangles_of(path: &Path<Pixels>) -> Vec<[f32; 2]> {
        format!("{path:?}")
            .split("xy_position: Point { x: ")
            .skip(1)
            .map(|part| {
                let (x, rest) = part.split_once("px, y: ").unwrap();
                [x.parse().unwrap(), rest.split_once("px").unwrap().0.parse().unwrap()]
            })
            .collect()
    }

    /// lyon's triangles for the polygon `points`.
    fn lyon_triangles(points: &[(f32, f32)]) -> Vec<[f32; 2]> {
        let mut work = Work::new();
        work.shape.start(Kind::Fill);
        work.shape.polygon(points, true);
        work.shape.end();
        work.tessellate(Kind::Fill);
        work.fresh.clone()
    }

    /// How many triangles cover each point of a fine grid over 0..48.
    fn coverage(triangles: &[[f32; 2]]) -> Vec<u8> {
        let inside = |t: &[[f32; 2]], x: f64, y: f64| {
            let side = |a: [f32; 2], b: [f32; 2]| (b[0] as f64 - a[0] as f64) * (y - a[1] as f64) - (b[1] as f64 - a[1] as f64) * (x - a[0] as f64);
            let (d0, d1, d2) = (side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0]));
            (d0 > 0. && d1 > 0. && d2 > 0.) || (d0 < 0. && d1 < 0. && d2 < 0.)
        };
        let mut counts = Vec::new();
        for gy in 0..390 {
            for gx in 0..390 {
                let (x, y) = (gx as f64 * 0.1231 + 0.0371, gy as f64 * 0.1227 + 0.0213);
                counts.push(triangles.chunks_exact(3).filter(|t| inside(t, x, y)).count() as u8);
            }
        }
        counts
    }

    /// The triangles a recording pen paints with `draw`.
    fn painted(draw: impl FnOnce(&mut Pen<'static>)) -> Vec<[f32; 2]> {
        let mut pen = Pen::offscreen(0., 0., 48., 48.);
        pen.painted = Some(Vec::new());
        draw(&mut pen);
        pen.flush();
        pen.painted.take().unwrap().iter().flat_map(|(path, _)| triangles_of(path)).collect()
    }

    /// Convex polygons are told from the rest, and fans (from a corner, from a star's
    /// middle, a conic ring's split segments) cover exactly what lyon's triangles do.
    #[test]
    fn fans_cover_what_lyon_covers() {
        let hexagon: Vec<_> = (0..6).map(|i| polar(20., 20., i as f32 * TAU / 6., 9.)).collect();
        // Its last point lands a hair past the first.
        let ellipse = Pen::ellipse_points(25., 24., 14., 6., 0.4, 0., TAU, 18);
        let strip = [(2., 5.), (9., 5.), (15., 5.), (15., 6.5), (8., 6.5), (2., 6.5)];
        let kite = [(4., 30.), (12., 26.), (25., 30.), (12., 34.)];
        for points in [&hexagon[..], &ellipse, &strip, &kite] {
            assert!(convex(points), "{points:?}");
            let fan = painted(|pen| pen.poly(points, solid(0xFFFFFF, 1.)));
            assert_eq!(fan.len(), (points.len() - 2) * 3);
            assert_eq!(coverage(&fan), coverage(&lyon_triangles(points)), "{points:?}");
            assert!(coverage(&fan).iter().all(|&n| n <= 1));
        }
        let star: Vec<_> = (0..10).map(|i| polar(20., 20., -FRAC_PI_2 + i as f32 * PI / 5., if i % 2 == 0 { 15. } else { 6. })).collect();
        let pentagram: Vec<_> = (0..5).map(|i| polar(20., 20., i as f32 * 4. * PI / 5., 10.)).collect();
        let twice: Vec<_> = (0..12).map(|i| polar(20., 20., i as f32 * PI / 3., 10.)).collect();
        let bowtie = [(0., 0.), (10., 10.), (10., 0.), (0., 10.)];
        let arrow = [(0., 0.), (10., 5.), (0., 10.), (3., 5.)];
        let line = [(0., 0.), (5., 5.), (10., 10.)];
        let broken = [(0., 0.), (f32::NAN, 1.), (1., 0.)];
        for points in [&star[..], &pentagram, &twice, &bowtie, &arrow, &line, &broken] {
            assert!(!convex(points), "{points:?}");
        }
        let fan = painted(|pen| pen.star(20., 20., 15., 0.4, 5, 0., solid(0xFFFFFF, 1.)));
        assert_eq!(coverage(&fan), coverage(&lyon_triangles(&star)));
        // The ring's segments as the pen used to fill them, one by one.
        let (r, width) = (17., 5.);
        let fan = painted(|pen| pen.conic_ring(22., 23., r, width, |u| (0xFFFFFF, u)));
        let segments = 27;
        let step = TAU / segments as f32;
        let overlap = 0.4 / r;
        let lyon: Vec<_> = (0..segments)
            .flat_map(|i| {
                let a0 = -FRAC_PI_2 + i as f32 * step - overlap;
                let a1 = a0 + step + overlap * 2.;
                let mid = (a0 + a1) / 2.;
                let (inner, outer) = (r - width / 2., r + width / 2.);
                let at = |a: f32, rr: f32| (22. + rr * a.cos(), 23. + rr * a.sin());
                lyon_triangles(&[at(a0, outer), at(mid, outer), at(a1, outer), at(a1, inner), at(mid, inner), at(a0, inner)])
            })
            .collect();
        assert_eq!(coverage(&fan), coverage(&lyon));
    }

    /// Shapes are kept from their second sighting, served while painted, dropped once
    /// unpainted for a while, and never past the vertex limit.
    #[test]
    fn cache_keeps_painted_shapes_and_drops_old_ones() {
        let mut cache = Cache::default();
        let triangle = [[0., 0.], [1., 0.], [0., 1.]];
        let (a, b, c) = ([0, 1, 2], [0, 1, 3], [0, 1, 4]);
        cache.offer(fx(&a), &a, [0., 0.], &triangle);
        assert!(!cache.touch(fx(&a), &a));
        cache.offer(fx(&a), &a, [0., 0.], &triangle);
        assert!(cache.touch(fx(&a), &a));
        assert!(!cache.touch(fx(&a), &b));
        cache.offer(fx(&b), &b, [0., 0.], &triangle);
        cache.offer(fx(&b), &b, [0., 0.], &triangle);
        assert_eq!((cache.shapes.len(), cache.vertices), (2, 6));
        for _ in 0..(Cache::KEEP + Cache::SWEEP) {
            cache.next_frame();
            assert!(cache.touch(fx(&a), &a));
        }
        assert!(!cache.touch(fx(&b), &b));
        assert_eq!((cache.shapes.len(), cache.vertices), (1, 3));
        // `a`, painted this frame, stays; there is no room for `c` beside it.
        cache.limit = 5;
        cache.offer(fx(&c), &c, [0., 0.], &triangle);
        cache.offer(fx(&c), &c, [0., 0.], &triangle);
        assert!(!cache.touch(fx(&c), &c));
        assert!(cache.touch(fx(&a), &a));
        assert!(cache.vertices <= cache.limit);
    }

    type Scene = Box<dyn Fn(f32) -> (Stats, usize)>;

    /// A scene `w` x `h` painted by `draw` at a moment: what it cost and how many paths it
    /// painted.
    fn scene(w: f32, h: f32, flat: bool, draw: impl Fn(&mut Pen<'static>, f32) + 'static) -> Scene {
        Box::new(move |t| {
            STATS.with(Cell::take);
            let pen = Pen::offscreen(0., 0., w, h);
            let mut pen = if flat { pen.flat_bottom() } else { pen };
            pen.painted = Some(Vec::new());
            draw(&mut pen, t);
            pen.flush();
            (STATS.with(Cell::take), pen.painted.as_ref().map_or(0, Vec::len))
        })
    }

    /// Every theme's art as the app shows it: a nameplate in a row, on a banner, an avatar
    /// 80 wide and a card.
    fn scenes() -> Vec<(String, Scene)> {
        let mut scenes = Vec::new();
        for (id, _) in crate::ui::nameplates::NAMEPLATES {
            let art = crate::ui::themes::by_theme(id).unwrap();
            scenes.push((format!("{id} nameplate"), scene(300., 46., false, move |pen, t| crate::ui::nameplates::paint(id, pen, 10., t))));
            scenes.push((format!("{id} banner"), scene(340., 96., true, move |pen, t| crate::ui::nameplates::paint(id, pen, 16., t))));
            let avatar = move |pen: &mut Pen<'static>, t| {
                pen.shift(36., 36.);
                (art.decoration)(pen, false, 80., t);
                (art.decoration)(pen, true, 80., t);
            };
            scenes.push((format!("{id} avatar"), scene(152., 152., false, avatar)));
            scenes.push((format!("{id} card"), scene(340., 380., false, move |pen, t| (art.ambience)(pen, 16., t))));
        }
        scenes
    }

    /// Painted again at the same moment, every scene comes whole from the cache.
    #[test]
    fn still_scenes_come_from_the_cache() {
        for (name, paint) in scenes() {
            WORK.with_borrow_mut(|slot| *slot = None);
            for frame in 0..3 {
                with_work(|work| work.cache.next_frame());
                let (stats, _) = paint(7.3);
                if frame == 2 {
                    assert_eq!(stats.lyon, 0, "{name}: {stats:?}");
                }
            }
        }
    }

    /// What every scene costs per frame while it plays (30 fps, after a second to warm
    /// up): shapes painted (each was a path through lyon before), shapes lyon still
    /// tessellates, shapes from the cache, paths painted now and their triangles.
    #[test]
    #[ignore = "a report: cargo test -p sealscreen-app art::tests::cost -- --ignored --nocapture"]
    fn cost() {
        let add = |a: &mut Stats, b: Stats| {
            (a.pieces, a.lyon, a.cached, a.triangles) = (a.pieces + b.pieces, a.lyon + b.lyon, a.cached + b.cached, a.triangles + b.triangles);
        };
        let line = |name: &str, s: Stats, paths: usize| {
            println!("{name:<22} shapes {:>4}  lyon {:>4}  cached {:>4}  paths {:>4}  triangles {:>6}", s.pieces / 60, s.lyon / 60, s.cached / 60, paths / 60, s.triangles / 60);
        };
        let (mut total, mut total_paths) = (Stats::default(), 0);
        for (name, paint) in scenes() {
            WORK.with_borrow_mut(|slot| *slot = None);
            let (mut sum, mut paths) = (Stats::default(), 0);
            for frame in 0..90 {
                with_work(|work| work.cache.next_frame());
                let (stats, count) = paint(100. + frame as f32 / 30.);
                if frame >= 30 {
                    add(&mut sum, stats);
                    paths += count;
                }
            }
            line(&name, sum, paths);
            add(&mut total, sum);
            total_paths += paths;
        }
        line("all", total, total_paths);
    }
}
