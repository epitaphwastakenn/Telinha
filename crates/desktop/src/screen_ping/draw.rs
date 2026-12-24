use super::raster::{Rect, blend_premul, byte, clear_rect};

pub(super) const MAX_ACTIVE_STROKES: usize = 160;
pub(super) const MAX_STROKE_POINTS: usize = 1500;

#[derive(Clone)]
pub(super) struct DrawStroke {
    pub(super) user_id: String,
    pub(super) stroke_id: String,
    pub(super) monitor: isize,
    pub(super) color: u32,
    pub(super) width: u8,
    pub(super) scale: f32,
    pub(super) points_px: Vec<(f32, f32)>,
    pub(super) bbox: (i32, i32, i32, i32),
}

#[inline]
pub(super) fn union_rect(slot: &mut Option<(i32, i32, i32, i32)>, r: (i32, i32, i32, i32)) {
    if r.0 > r.2 || r.1 > r.3 {
        return;
    }
    *slot = Some(match *slot {
        Some((x0, y0, x1, y1)) => (x0.min(r.0), y0.min(r.1), x1.max(r.2), y1.max(r.3)),
        None => r,
    });
}

pub(super) fn add_dirty(dirty: &mut Vec<Rect>, rect: Rect) {
    if rect.0 > rect.2 || rect.1 > rect.3 {
        return;
    }
    let area = |rect: Rect| (rect.2 - rect.0 + 1) as i64 * (rect.3 - rect.1 + 1) as i64;
    let joined = |a: Rect, b: Rect| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3));
    let mut rect = rect;
    while let Some(at) = dirty.iter().position(|&held| area(joined(held, rect)) <= area(held) + area(rect) + 40_000) {
        rect = joined(dirty.swap_remove(at), rect);
    }
    dirty.push(rect);
}

pub(super) fn draw_area(held: Option<Rect>, strokes: &[DrawStroke], width: i32, height: i32) -> Rect {
    let mut area = held;
    strokes.iter().for_each(|stroke| union_rect(&mut area, stroke.bbox));
    let (x0, y0, x1, y1) = area.unwrap_or((0, 0, 0, 0));
    (x0 & !255, y0 & !255, (x1 | 255).min(width - 1), (y1 | 255).min(height - 1))
}

#[inline]
pub(super) fn stroke_radii(width: u8, scale: f32, res_scale: f32) -> (f32, f32) {
    let base = match width {
        0 => 2.0,
        2 => 6.2,
        _ => 3.6,
    };
    let radius = (base * scale * res_scale).max(1.2);
    let outline_r = radius + (1.6 * res_scale).max(1.0);
    (radius, outline_r)
}

#[derive(Clone, Copy)]
struct Segment {
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
}

impl Segment {
    fn columns(&self, fy: f32, reach: f32, first: usize, last: usize) -> Option<(usize, usize)> {
        let (low, high) = (self.ay.min(self.by), self.ay.max(self.by));
        if fy < low - reach || fy > high + reach {
            return None;
        }
        let vy = self.by - self.ay;
        let (t0, t1) = if vy.abs() > 0.5 {
            let (a, b) = ((fy - reach - self.ay) / vy, (fy + reach - self.ay) / vy);
            (a.min(b).clamp(0.0, 1.0), a.max(b).clamp(0.0, 1.0))
        } else {
            (0.0, 1.0)
        };
        let (x0, x1) = (self.ax + (self.bx - self.ax) * t0, self.ax + (self.bx - self.ax) * t1);
        let start = (x0.min(x1) - reach - 0.5).floor().max(first as f32);
        let end = (x0.max(x1) + reach - 0.5).ceil().min(last as f32);
        (start <= end).then_some((start as usize, end as usize))
    }

    fn add_span(&self, nearest: &mut [f32], first: usize, fy: f32) {
        let (vx, vy) = (self.bx - self.ax, self.by - self.ay);
        let len_sq = vx * vx + vy * vy;
        let (divisor, along) = if len_sq > 1e-4 { (len_sq, 1.0) } else { (1.0, 0.0) };
        let mut column = first as i32;
        for nearest in nearest {
            let fx = column as f32 + 0.5;
            let t = (((fx - self.ax) * vx + (fy - self.ay) * vy) / divisor * along).clamp(0.0, 1.0);
            let dist_sq = (fx - (self.ax + t * vx)).powi(2) + (fy - (self.ay + t * vy)).powi(2);
            *nearest = nearest.min(dist_sq);
            column += 1;
        }
    }
}

/// Rasterizes all persistent strokes overlapping `rect` (`(x0, y0, x1, y1)` inclusive)
/// with anti-aliased round caps/joins and a crisp dark contrast outline.
pub(super) fn paint_draw_rect(
    pixels: &mut [u32],
    width: usize,
    height: usize,
    area: Rect,
    rect: (i32, i32, i32, i32),
    strokes: &[DrawStroke],
) -> Option<Rect> {
    let stride = (area.2 - area.0 + 1).max(0) as usize;
    let lines = (area.3 - area.1 + 1).max(0) as usize;
    if width == 0 || height == 0 || pixels.len() < stride * lines {
        return None;
    }
    let part = (rect.0.max(area.0).max(0), rect.1.max(area.1).max(0), rect.2.min(area.2), rect.3.min(area.3));
    if part.0 > part.2 || part.1 > part.3 {
        return None;
    }
    let (x0, y0, x1, y1) = (part.0 as usize, part.1 as usize, part.2 as usize, part.3 as usize);
    let (left_x, top_y) = (area.0 as usize, area.1 as usize);
    let shown = (part.0 - area.0, part.1 - area.1, part.2 - area.0, part.3 - area.1);
    clear_rect(pixels, stride, shown);

    let res_scale = (height.min(width) as f32 / 1080.0).clamp(0.75, 2.5);
    let mut segs: Vec<Segment> = Vec::new();
    let mut band: Vec<Segment> = Vec::new();
    let mut nearest = vec![f32::INFINITY; x1 - x0 + 1];

    for stroke in strokes {
        if stroke.points_px.is_empty() {
            continue;
        }
        if stroke.bbox.2 < x0 as i32
            || stroke.bbox.0 > x1 as i32
            || stroke.bbox.3 < y0 as i32
            || stroke.bbox.1 > y1 as i32
        {
            continue;
        }
        let (radius, outline_r) = stroke_radii(stroke.width, stroke.scale, res_scale);
        let reach = outline_r + 1.6;

        let sx0 = (stroke.bbox.0.max(x0 as i32)) as usize;
        let sy0 = (stroke.bbox.1.max(y0 as i32)) as usize;
        let sx1 = (stroke.bbox.2.min(x1 as i32)) as usize;
        let sy1 = (stroke.bbox.3.min(y1 as i32)) as usize;
        if sx0 > sx1 || sy0 > sy1 {
            continue;
        }

        let rx0_f = sx0 as f32;
        let ry0_f = sy0 as f32;
        let rx1_f = sx1 as f32 + 1.0;
        let ry1_f = sy1 as f32 + 1.0;

        segs.clear();
        if stroke.points_px.len() == 1 {
            let (px, py) = stroke.points_px[0];
            let smin_x = px - reach;
            let smax_x = px + reach;
            let smin_y = py - reach;
            let smax_y = py + reach;
            if smax_x >= rx0_f && smin_x <= rx1_f && smax_y >= ry0_f && smin_y <= ry1_f {
                segs.push(Segment { ax: px, ay: py, bx: px, by: py });
            }
        } else {
            for w in stroke.points_px.windows(2) {
                let (ax, ay) = w[0];
                let (bx, by) = w[1];
                let smin_x = ax.min(bx) - reach;
                let smax_x = ax.max(bx) + reach;
                let smin_y = ay.min(by) - reach;
                let smax_y = ay.max(by) + reach;
                if smax_x >= rx0_f && smin_x <= rx1_f && smax_y >= ry0_f && smin_y <= ry1_f {
                    segs.push(Segment { ax, ay, bx, by });
                }
            }
        }
        if segs.is_empty() {
            continue;
        }

        let r_col = ((stroke.color >> 16) & 0xFF) as f32;
        let g_col = ((stroke.color >> 8) & 0xFF) as f32;
        let b_col = (stroke.color & 0xFF) as f32;

        for top in (sy0..=sy1).step_by(16) {
            let bottom = (top + 15).min(sy1);
            band.clear();
            band.extend(segs.iter().filter(|seg| seg.ay.max(seg.by) + reach >= top as f32 && seg.ay.min(seg.by) - reach <= bottom as f32 + 1.0));
            for py in top..=bottom {
                let fy = py as f32 + 0.5;
                let (mut left, mut right) = (sx1 + 1, sx0);
                for seg in &band {
                    let Some((first, last)) = seg.columns(fy, reach, sx0, sx1) else {
                        continue;
                    };
                    seg.add_span(&mut nearest[first - x0..=last - x0], first, fy);
                    left = left.min(first);
                    right = right.max(last + 1);
                }
                if left >= right {
                    continue;
                }
                let row = (py - top_y) * stride;
                let nearest = &mut nearest[left - x0..right - x0];
                for (pixel, &dist_sq) in pixels[row + left - left_x..row + right - left_x].iter_mut().zip(nearest.iter()) {
                    let min_d = dist_sq.sqrt();
                    let ink_a = ((radius + 0.55 - min_d) / 1.1).clamp(0.0, 1.0) * 0.96;
                    let out_a = ((outline_r + 0.65 - min_d) / 1.3).clamp(0.0, 1.0) * 0.52;
                    let rem = out_a * (1.0 - ink_a);
                    let total_a = (ink_a + rem).clamp(0.0, 1.0);
                    let sheen = ((radius * 0.35 - min_d) / (radius * 0.5).max(0.8)).clamp(0.0, 1.0) * 0.16;
                    let pr = byte((r_col + (255.0 - r_col) * sheen) * ink_a + 10.0 * rem);
                    let pg = byte((g_col + (255.0 - g_col) * sheen) * ink_a + 12.0 * rem);
                    let pb = byte((b_col + (255.0 - b_col) * sheen) * ink_a + 18.0 * rem);
                    let packed = ((byte(total_a * 255.0) << 24) | (pr << 16) | (pg << 8) | pb) as u32;
                    *pixel = blend_premul(*pixel, if total_a <= 0.004 { 0 } else { packed }, 1.0);
                }
                nearest.fill(f32::INFINITY);
            }
        }
    }
    Some(shown)
}

#[cfg(test)]
mod tests {
    use super::super::raster::dist_and_t_to_segment;
    use super::*;

    fn reference_draw_rect(pixels: &mut [u32], width: usize, height: usize, rect: (i32, i32, i32, i32), strokes: &[DrawStroke]) {
        if width == 0 || height == 0 || pixels.len() < width * height {
            return;
        }
        let x0 = rect.0.clamp(0, width as i32 - 1) as usize;
        let y0 = rect.1.clamp(0, height as i32 - 1) as usize;
        let x1 = rect.2.clamp(0, width as i32 - 1) as usize;
        let y1 = rect.3.clamp(0, height as i32 - 1) as usize;
        if x0 > x1 || y0 > y1 {
            return;
        }

        for py in y0..=y1 {
            let row = py * width;
            pixels[row + x0..=row + x1].fill(0);
        }

        let res_scale = (height.min(width) as f32 / 1080.0).clamp(0.75, 2.5);
        let mut segs: Vec<(f32, f32, f32, f32, f32, f32, f32, f32)> = Vec::new();

        for stroke in strokes {
            if stroke.points_px.is_empty() {
                continue;
            }
            if stroke.bbox.2 < x0 as i32
                || stroke.bbox.0 > x1 as i32
                || stroke.bbox.3 < y0 as i32
                || stroke.bbox.1 > y1 as i32
            {
                continue;
            }
            let (radius, outline_r) = stroke_radii(stroke.width, stroke.scale, res_scale);
            let reach = outline_r + 1.6;

            let sx0 = (stroke.bbox.0.max(x0 as i32)) as usize;
            let sy0 = (stroke.bbox.1.max(y0 as i32)) as usize;
            let sx1 = (stroke.bbox.2.min(x1 as i32)) as usize;
            let sy1 = (stroke.bbox.3.min(y1 as i32)) as usize;
            if sx0 > sx1 || sy0 > sy1 {
                continue;
            }

            let rx0_f = sx0 as f32;
            let ry0_f = sy0 as f32;
            let rx1_f = sx1 as f32 + 1.0;
            let ry1_f = sy1 as f32 + 1.0;

            segs.clear();
            if stroke.points_px.len() == 1 {
                let (px, py) = stroke.points_px[0];
                let smin_x = px - reach;
                let smax_x = px + reach;
                let smin_y = py - reach;
                let smax_y = py + reach;
                if smax_x >= rx0_f && smin_x <= rx1_f && smax_y >= ry0_f && smin_y <= ry1_f {
                    segs.push((px, py, px, py, smin_x, smin_y, smax_x, smax_y));
                }
            } else {
                for w in stroke.points_px.windows(2) {
                    let (ax, ay) = w[0];
                    let (bx, by) = w[1];
                    let smin_x = ax.min(bx) - reach;
                    let smax_x = ax.max(bx) + reach;
                    let smin_y = ay.min(by) - reach;
                    let smax_y = ay.max(by) + reach;
                    if smax_x >= rx0_f && smin_x <= rx1_f && smax_y >= ry0_f && smin_y <= ry1_f {
                        segs.push((ax, ay, bx, by, smin_x, smin_y, smax_x, smax_y));
                    }
                }
            }
            if segs.is_empty() {
                continue;
            }

            let r_col = ((stroke.color >> 16) & 0xFF) as f32;
            let g_col = ((stroke.color >> 8) & 0xFF) as f32;
            let b_col = (stroke.color & 0xFF) as f32;

            for py in sy0..=sy1 {
                let fy = py as f32 + 0.5;
                let row = py * width;
                for px in sx0..=sx1 {
                    let fx = px as f32 + 0.5;
                    let mut min_d = reach;
                    for &(ax, ay, bx, by, smin_x, smin_y, smax_x, smax_y) in &segs {
                        if fx < smin_x || fx > smax_x || fy < smin_y || fy > smax_y {
                            continue;
                        }
                        let (d, _) = dist_and_t_to_segment(fx, fy, ax, ay, bx, by);
                        if d < min_d {
                            min_d = d;
                        }
                    }
                    if min_d >= reach {
                        continue;
                    }

                    let ink_a = ((radius + 0.55 - min_d) / 1.1).clamp(0.0, 1.0) * 0.96;
                    let out_a = ((outline_r + 0.65 - min_d) / 1.3).clamp(0.0, 1.0) * 0.52;
                    let total_a = (ink_a + out_a * (1.0 - ink_a)).clamp(0.0, 1.0);
                    if total_a <= 0.004 {
                        continue;
                    }
                    let sheen = ((radius * 0.35 - min_d) / (radius * 0.5).max(0.8)).clamp(0.0, 1.0) * 0.16;
                    let cr = r_col + (255.0 - r_col) * sheen;
                    let cg = g_col + (255.0 - g_col) * sheen;
                    let cb = b_col + (255.0 - b_col) * sheen;

                    let rem = out_a * (1.0 - ink_a);
                    let pr = (cr * ink_a + 10.0 * rem).round().clamp(0.0, 255.0) as u32;
                    let pg = (cg * ink_a + 12.0 * rem).round().clamp(0.0, 255.0) as u32;
                    let pb = (cb * ink_a + 18.0 * rem).round().clamp(0.0, 255.0) as u32;
                    let pa = (total_a * 255.0).round().clamp(0.0, 255.0) as u32;
                    let src_px = (pa << 24) | (pr << 16) | (pg << 8) | pb;
                    pixels[row + px] = blend_premul(pixels[row + px], src_px, 1.0);
                }
            }
        }
    }

    #[test]
    fn dirty_rects_join_only_when_they_are_close() {
        let mut dirty = Vec::new();
        add_dirty(&mut dirty, (10, 10, 60, 60));
        add_dirty(&mut dirty, (9, 5, 3, 5));
        add_dirty(&mut dirty, (50, 50, 110, 90));
        assert_eq!(dirty, [(10, 10, 110, 90)]);
        add_dirty(&mut dirty, (2000, 1200, 2060, 1260));
        assert_eq!(dirty.len(), 2);
        add_dirty(&mut dirty, (0, 0, 2559, 1439));
        assert_eq!(dirty, [(0, 0, 2559, 1439)]);
    }

    #[test]
    fn the_drawing_window_covers_the_strokes_and_only_grows() {
        let stroke = |bbox: Rect| DrawStroke { user_id: String::new(), stroke_id: String::new(), monitor: 1, color: 0, width: 1, scale: 1.0, points_px: Vec::new(), bbox };
        let first = draw_area(None, &[stroke((300, 300, 340, 320))], 1920, 1080);
        assert_eq!(first, (256, 256, 511, 511));
        assert_eq!(draw_area(Some(first), &[stroke((300, 300, 340, 320))], 1920, 1080), first);
        let grown = draw_area(Some(first), &[stroke((300, 300, 340, 320)), stroke((1800, 100, 1919, 1079))], 1920, 1080);
        assert_eq!(grown, (256, 0, 1919, 1079));
        assert_eq!(draw_area(Some(grown), &[stroke((300, 300, 340, 320))], 1920, 1080), grown);
    }

    #[test]
    fn draw_rects_match_the_reference_painter() {
        let (w, h) = (700usize, 420usize);
        let strokes: Vec<DrawStroke> = (0..9usize)
            .map(|i| {
                let (width, scale) = ((i % 3) as u8, 0.6 + i as f32 * 0.12);
                let (mut x, mut y, mut angle) = (60.0 + i as f32 * 70.0, 40.0 + i as f32 * 41.0, i as f32);
                let pad = (stroke_radii(width, scale, 0.75).1 + 2.5).ceil() as i32;
                let mut stroke = DrawStroke { user_id: "u1".into(), stroke_id: i.to_string(), monitor: 1, color: 0x38bdf8 + i as u32 * 9000, width, scale, points_px: Vec::new(), bbox: (0, 0, 0, 0) };
                let mut bbox = None;
                for step in 0..[1, 2, 40, 160][i % 4] {
                    stroke.points_px.push((x, y));
                    let (px, py) = (x as i32, y as i32);
                    union_rect(&mut bbox, ((px - pad).max(0), (py - pad).max(0), (px + 1 + pad).min(w as i32 - 1), (py + 1 + pad).min(h as i32 - 1)));
                    angle += (step as f32 * 0.9).sin() * 0.5;
                    x = (x + angle.cos() * (1.0 + i as f32 * 2.0)).clamp(0.0, w as f32);
                    y = (y + angle.sin() * (1.0 + i as f32 * 2.0)).clamp(0.0, h as f32);
                }
                stroke.bbox = bbox.unwrap();
                stroke
            })
            .collect();
        let (mut expected, mut painted) = (vec![0x1234u32; w * h], vec![0x1234u32; w * h]);
        for rect in [(20, 30, 90, 80), (0, 0, w as i32 - 1, h as i32 - 1), strokes[3].bbox, strokes[7].bbox, (650, 380, 720, 440)] {
            reference_draw_rect(&mut expected, w, h, rect, &strokes);
            paint_draw_rect(&mut painted, w, h, (0, 0, w as i32 - 1, h as i32 - 1), rect, &strokes);
            assert!(expected == painted, "{rect:?}");
        }

        let area = draw_area(None, &strokes[2..5], w as i32, h as i32);
        let (stride, lines) = ((area.2 - area.0 + 1) as usize, (area.3 - area.1 + 1) as usize);
        let mut small = vec![0u32; stride * lines];
        expected.fill(0);
        for rect in [(0, 0, w as i32 - 1, h as i32 - 1), strokes[3].bbox] {
            reference_draw_rect(&mut expected, w, h, rect, &strokes[2..5]);
            paint_draw_rect(&mut small, w, h, area, rect, &strokes[2..5]);
            for (y, line) in expected.chunks_exact(w).enumerate() {
                for (x, &pixel) in line.iter().enumerate() {
                    let (px, py) = (x as i32 - area.0, y as i32 - area.1);
                    let held = if (0..stride as i32).contains(&px) && (0..lines as i32).contains(&py) { small[py as usize * stride + px as usize] } else { 0 };
                    assert_eq!(pixel, held, "{x}x{y} in {area:?}");
                }
            }
        }
        assert_eq!(paint_draw_rect(&mut small, w, h, area, (area.2 + 1, 0, area.2 + 9, 9), &strokes), None);
    }

    #[test]
    fn paint_draw_rect_renders_dots_and_lines_and_clears_cleanly() {
        let (w, h) = (200usize, 120usize);
        let mut buf = vec![0u32; w * h];
        let dot = DrawStroke {
            user_id: "u1".into(),
            stroke_id: "s1".into(),
            monitor: 1,
            color: 0xff4b6e,
            width: 1,
            scale: 1.0,
            points_px: vec![(40.0, 30.0)],
            bbox: (28, 18, 52, 42),
        };
        let line = DrawStroke {
            user_id: "u2".into(),
            stroke_id: "s2".into(),
            monitor: 1,
            color: 0x38bdf8,
            width: 2,
            scale: 1.0,
            points_px: vec![(80.0, 60.0), (140.0, 60.0)],
            bbox: (66, 46, 154, 74),
        };
        let whole = (0, 0, w as i32 - 1, h as i32 - 1);
        paint_draw_rect(&mut buf, w, h, whole, whole, &[dot.clone(), line.clone()]);
        assert!((buf[30 * w + 40] >> 24) > 200, "dot center should be opaque");
        assert!((buf[60 * w + 110] >> 24) > 200, "line midpoint should be opaque");
        assert_eq!(buf[5 * w + 5], 0, "untouched corner remains transparent");

        // Undoing `dot` by repainting only `dot.bbox` with remaining `[line]` clears `dot` while preserving `line`.
        paint_draw_rect(&mut buf, w, h, whole, dot.bbox, &[line]);
        assert_eq!(buf[30 * w + 40], 0, "undone dot is cleared");
        assert!((buf[60 * w + 110] >> 24) > 200, "other stroke stays intact");
    }
}
