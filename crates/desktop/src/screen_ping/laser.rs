use super::badge::blit_badge;
use super::raster::{BadgeSprite, dist_and_t_to_segment};
use std::collections::VecDeque;
use std::time::Instant;

pub(super) const LASER_SIDE: i32 = 640;
pub(super) const LASER_TTL: f32 = 0.52;
pub(super) const LASER_TRAIL_DURATION: f32 = 0.36;
pub(super) const MAX_ACTIVE_LASERS: usize = 16;

pub(super) struct ActiveLaser {
    pub(super) user_id: String,
    pub(super) display_name: String,
    pub(super) avatar_version: i64,
    pub(super) screen_x: i32,
    pub(super) screen_y: i32,
    pub(super) color: u32,
    pub(super) style: u8,
    pub(super) scale: f32,
    pub(super) max_trail_px: f32,
    pub(super) trail_duration: f32,
    pub(super) show_label: bool,
    pub(super) updated: Instant,
    pub(super) trail: VecDeque<(i32, i32, Instant)>,
}

pub(super) fn clamp_screen_trail(trail: &mut VecDeque<(i32, i32, Instant)>, max_px: f32) {
    while trail.len() > 80 {
        trail.pop_front();
    }
    let mut total = 0.0f32;
    let mut cut_before = 0usize;
    for i in (1..trail.len()).rev() {
        let (x1, y1, _) = trail[i];
        let (x0, y0, t0) = trail[i - 1];
        let seg = (((x1 - x0) as f32).powi(2) + ((y1 - y0) as f32).powi(2)).sqrt();
        if total + seg > max_px {
            let remain = (max_px - total).max(0.0);
            if seg > 1e-3 && remain > 0.5 {
                let frac = remain / seg;
                let nx = (x1 as f32 + (x0 - x1) as f32 * frac).round() as i32;
                let ny = (y1 as f32 + (y0 - y1) as f32 * frac).round() as i32;
                trail[i - 1] = (nx, ny, t0);
                cut_before = i - 1;
            } else {
                cut_before = i;
            }
            break;
        }
        total += seg;
    }
    for _ in 0..cut_before {
        trail.pop_front();
    }
}

/// Renders the live laser pointer tip + glowing trail (in style 0=Comet, 1=Neon, 2=Dashed, 3=Dot)
/// + user avatar & display name badge into the layered canvas centered on `(laser.screen_x, laser.screen_y)`.
pub(super) fn paint_laser_frame(
    pixels: &mut [u32],
    side: usize,
    laser: &ActiveLaser,
    now: Instant,
    age: f32,
    badge: Option<&BadgeSprite>,
) {
    pixels.fill(0);
    let r_col = ((laser.color >> 16) & 0xFF) as f32;
    let g_col = ((laser.color >> 8) & 0xFF) as f32;
    let b_col = (laser.color & 0xFF) as f32;

    let fade = if age < LASER_TTL * 0.65 {
        1.0
    } else {
        (1.0 - (age - LASER_TTL * 0.65) / (LASER_TTL * 0.35)).clamp(0.0, 1.0)
    };
    if fade <= 0.005 {
        return;
    }

    let center = side as f32 * 0.5;
    let scale = laser.scale;
    let style = laser.style;

    // Convert trail points into local canvas coordinates (unless style == 3: Dot only)
    let mut segs: Vec<(f32, f32, f32, f32, f32, f32, f32, f32)> = Vec::with_capacity(laser.trail.len());
    let pad = 32.0 * scale;
    let mut min_x = center - pad;
    let mut max_x = center + pad;
    let mut min_y = center - pad;
    let mut max_y = center + pad;

    if style != 3 && laser.trail.len() >= 2 {
        let trail_dur = laser.trail_duration.max(0.12);
        let n_segs = (laser.trail.len() - 1).max(1) as f32;
        let mut cum_len = 0.0f32;
        for i in (1..laser.trail.len()).rev() {
            let (x0, y0, _) = laser.trail[i - 1];
            let (x1, y1, t1) = laser.trail[i];
            let lx0 = center + (x0 - laser.screen_x) as f32;
            let ly0 = center + (y0 - laser.screen_y) as f32;
            let lx1 = center + (x1 - laser.screen_x) as f32;
            let ly1 = center + (y1 - laser.screen_y) as f32;
            let seg_len = ((lx1 - lx0).powi(2) + (ly1 - ly0).powi(2)).sqrt();
            let s_end = cum_len;
            cum_len += seg_len;
            let seg_age = (now.duration_since(t1).as_secs_f32() / trail_dur).clamp(0.0, 1.0);
            let pos_frac = i as f32 / n_segs;
            let seg_alpha = (1.0 - seg_age).powf(1.35) * (0.22 + 0.78 * pos_frac) * fade;
            if seg_alpha <= 0.02 {
                continue;
            }
            let reach = (if style == 1 { 20.0 } else { 14.0 }) * scale;
            min_x = min_x.min(lx0.min(lx1) - reach);
            max_x = max_x.max(lx0.max(lx1) + reach);
            min_y = min_y.min(ly0.min(ly1) - reach);
            max_y = max_y.max(ly0.max(ly1) + reach);
            segs.push((lx0, ly0, lx1, ly1, seg_alpha, pos_frac, s_end, seg_len));
        }
    }

    let x_start = (min_x.floor() as isize).clamp(0, side as isize - 1) as usize;
    let x_end = (max_x.ceil() as isize).clamp(0, side as isize - 1) as usize;
    let y_start = (min_y.floor() as isize).clamp(0, side as isize - 1) as usize;
    let y_end = (max_y.ceil() as isize).clamp(0, side as isize - 1) as usize;

    let tip_r = (if style == 1 { 8.5 } else { 6.8 }) * scale;
    let halo_r = (if style == 1 { 28.0 } else { 21.0 }) * scale;
    let dash_len = (11.0 * scale).max(4.0);
    let gap_len = (8.5 * scale).max(3.5);
    let period = dash_len + gap_len;

    for py in y_start..=y_end {
        let fy = py as f32 + 0.5;
        let dy = fy - center;
        let row = py * side;
        for px in x_start..=x_end {
            let fx = px as f32 + 0.5;
            let dx = fx - center;
            let dist_tip = (dx * dx + dy * dy).sqrt();

            let mut color_a = 0.0f32;
            let mut white_mix = 0.0f32;
            let mut shadow_a = 0.0f32;

            // Tip halo + bright white core
            if dist_tip < halo_r + 2.0 {
                let halo_strength = if style == 1 { 0.92 } else { 0.72 };
                let halo =
                    (1.0 - (dist_tip / halo_r).clamp(0.0, 1.0)).powi(2) * halo_strength * fade;
                color_a = color_a.max(halo);
                shadow_a = shadow_a.max(
                    (1.0 - (dist_tip / (15.0 * scale)).clamp(0.0, 1.0)).powi(2) * 0.38 * fade,
                );
                if dist_tip <= tip_r + 1.5 {
                    let cov = (tip_r + 1.0 - dist_tip).clamp(0.0, 1.0) * fade;
                    color_a = color_a.max(cov);
                    let inner = (tip_r * 0.64 + 0.8 - dist_tip).clamp(0.0, 1.0) * fade;
                    white_mix = white_mix.max(inner * 0.95);
                }
                // Precision ring for style 3 (Ponto Preciso)
                if style == 3 {
                    let ring_d = (dist_tip - 12.5 * scale).abs();
                    if ring_d < 2.2 {
                        let r_cov = (1.0 - (ring_d / 2.2).clamp(0.0, 1.0)) * 0.88 * fade;
                        color_a = color_a.max(r_cov);
                    }
                }
            }

            // Trail segments
            for &(ax, ay, bx, by, seg_alpha, pos_frac, s_end, seg_len) in &segs {
                let (d, t_proj) = dist_and_t_to_segment(fx, fy, ax, ay, bx, by);
                let max_d = (if style == 1 { 18.0 } else { 11.5 }) * scale;
                if d < max_d {
                    let mut dash_mask = 1.0f32;
                    if style == 2 {
                        let dist_from_tip = s_end + (1.0 - t_proj) * seg_len;
                        let phase = dist_from_tip % period;
                        if phase > dash_len + 1.4 {
                            continue;
                        } else if phase > dash_len - 1.2 {
                            dash_mask = ((dash_len + 1.4 - phase) / 2.6).clamp(0.0, 1.0);
                        } else if phase < 1.2 && dist_from_tip > 1.5 {
                            dash_mask = ((phase + 0.6) / 1.8).clamp(0.0, 1.0);
                        }
                    }
                    let eff_alpha = seg_alpha * dash_mask;
                    let taper = 0.4 + 0.6 * pos_frac;
                    if style == 1 {
                        let wide_w = 13.5 * scale * (0.55 + 0.45 * pos_frac);
                        if d < wide_w {
                            let ambient = (1.0 - (d / wide_w).clamp(0.0, 1.0)).powi(2) * 0.45 * eff_alpha;
                            color_a = color_a.max(ambient);
                        }
                    }
                    let outer_w = (if style == 1 { 8.2 } else { 5.2 }) * scale * taper;
                    if d < outer_w + 3.2 * scale {
                        let glow = (1.0 - (d / (outer_w + 3.2 * scale)).clamp(0.0, 1.0)).powi(2)
                            * (if style == 1 { 0.88 } else { 0.65 })
                            * eff_alpha;
                        color_a = color_a.max(glow);
                    }
                    let core_w = (if style == 1 { 3.2 } else { 2.1 }) * scale * (0.48 + 0.52 * pos_frac);
                    if d < core_w + 1.3 * scale {
                        let core = (1.0 - (d / (core_w + 1.3 * scale)).clamp(0.0, 1.0))
                            * 0.96
                            * eff_alpha;
                        color_a = color_a.max(core);
                        white_mix = white_mix.max(core * (if style == 1 { 0.94 } else { 0.86 }));
                    }
                }
            }

            let total_a = (color_a + shadow_a * (1.0 - color_a)).clamp(0.0, 1.0);
            if total_a <= 0.004 {
                continue;
            }

            let cr = r_col + (255.0 - r_col) * white_mix;
            let cg = g_col + (255.0 - g_col) * white_mix;
            let cb = b_col + (255.0 - b_col) * white_mix;

            let pr = (cr * color_a).round().clamp(0.0, 255.0) as u32;
            let pg = (cg * color_a).round().clamp(0.0, 255.0) as u32;
            let pb = (cb * color_a).round().clamp(0.0, 255.0) as u32;
            let pa = (total_a * 255.0).round().clamp(0.0, 255.0) as u32;

            pixels[row + px] = (pa << 24) | (pr << 16) | (pg << 8) | pb;
        }
    }

    // Blit user avatar + display name badge next to laser tip
    if let Some(badge) = badge {
        let bx = (center as isize + (14.0 * scale) as isize)
            .clamp(4, (side - badge.width - 4).max(4) as isize);
        let by = (center as isize + (10.0 * scale) as isize)
            .clamp(4, (side - badge.height - 4).max(4) as isize);
        blit_badge(pixels, side, badge, bx, by, fade);
    }
}
