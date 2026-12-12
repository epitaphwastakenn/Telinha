use super::raster::{blend_premul, dist_and_t_to_segment};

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

/// Rasterizes all persistent strokes overlapping `rect` (`(x0, y0, x1, y1)` inclusive)
/// with anti-aliased round caps/joins and a crisp dark contrast outline.
pub(super) fn paint_draw_rect(
    pixels: &mut [u32],
    width: usize,
    height: usize,
    rect: (i32, i32, i32, i32),
    strokes: &[DrawStroke],
) {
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

#[cfg(test)]
mod tests {
    use super::*;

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
        paint_draw_rect(&mut buf, w, h, (0, 0, w as i32 - 1, h as i32 - 1), &[dot.clone(), line.clone()]);
        assert!((buf[30 * w + 40] >> 24) > 200, "dot center should be opaque");
        assert!((buf[60 * w + 110] >> 24) > 200, "line midpoint should be opaque");
        assert_eq!(buf[5 * w + 5], 0, "untouched corner remains transparent");

        // Undoing `dot` by repainting only `dot.bbox` with remaining `[line]` clears `dot` while preserving `line`.
        paint_draw_rect(&mut buf, w, h, dot.bbox, &[line]);
        assert_eq!(buf[30 * w + 40], 0, "undone dot is cleared");
        assert!((buf[60 * w + 110] >> 24) > 200, "other stroke stays intact");
    }
}
