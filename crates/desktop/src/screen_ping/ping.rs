use super::badge::blit_badge;
use super::draw::union_rect;
use super::raster::{BadgeSprite, Rect, tint_span};
use std::time::Instant;

pub(super) const PING_SIDE: i32 = 320;
pub(super) const MAX_ACTIVE_PINGS: usize = 16;

#[derive(Clone)]
pub(super) struct ActivePing {
    pub(super) user_id: String,
    pub(super) display_name: String,
    pub(super) avatar_version: i64,
    pub(super) screen_x: i32,
    pub(super) screen_y: i32,
    pub(super) color: u32,
    pub(super) style: u8,
    pub(super) scale: f32,
    pub(super) duration: f32,
    pub(super) show_label: bool,
    pub(super) started: Instant,
}

/// Renders an anti-aliased ping beacon (style 0=Sonar, 1=Crosshair/Alvo, 2=Pulse/Halo, 3=Star/Spark)
/// + user avatar & display name badge into premultiplied BGRA.
pub(super) fn paint_ping_frame(
    pixels: &mut [u32],
    side: usize,
    t: f32,
    ping: &ActivePing,
    badge: Option<&BadgeSprite>,
) -> Option<Rect> {
    let color = ping.color;
    let scale = ping.scale;
    let style = ping.style;

    let center = side as f32 * 0.5;
    let max_radius = (86.0 * scale).min(center - 12.0);

    let master_fade = (1.0 - ((t - 0.72) / 0.28).clamp(0.0, 1.0)).powi(2);
    let pop = if t < 0.12 {
        let u = t / 0.12;
        1.0 + 0.35 * (u * std::f32::consts::PI).sin()
    } else {
        1.0 + 0.08 * (t * 14.0).sin()
    };
    let core_r = 6.5 * scale * pop;

    // Precompute expanding rings: (radius, thickness, alpha)
    let mut rings = [(0.0f32, 0.0f32, 0.0f32); 3];
    let ring_count = if style == 2 { 2 } else { 3 };
    for (idx, slot) in rings.iter_mut().take(ring_count).enumerate() {
        let delay = idx as f32 * (if style == 2 { 0.24 } else { 0.16 });
        let rt = ((t - delay) / (1.0 - delay)).clamp(0.0, 1.0);
        if t > delay && rt < 1.0 {
            let ease = 1.0 - (1.0 - rt).powi(3);
            let radius = 8.0 * scale + ease * (max_radius - 8.0 * scale);
            let alpha = (1.0 - rt).powi(2) * master_fade * 0.92;
            let width = (if style == 2 { 4.2 } else { 3.2 }) * scale * (1.0 - 0.45 * rt);
            *slot = (radius, width, alpha);
        }
    }

    let half = side / 2;
    let limit = max_radius + 6.0;
    let target_r = 24.0 * scale * pop;
    let ray_len = 36.0 * scale * (0.75 + 0.25 * pop);
    let mut reach = core_r + 18.0 * scale;
    for &(radius, width, alpha) in &rings {
        if alpha > 0.0 {
            reach = reach.max(radius + width + 4.5);
        }
    }
    reach = match style {
        1 => reach.max(target_r + 2.2 * scale).max(35.0 * scale),
        3 => reach.max(ray_len + 3.2 * scale),
        _ => reach,
    };
    let reach = reach.min(limit);

    let mut painted = None;
    let mut dist = vec![0.0f32; half];
    let mut color_a = vec![0.0f32; half];
    let mut white_mix = vec![0.0f32; half];
    let mut shadow_a = vec![0.0f32; half];
    for step in 0..half {
        let dy = step as f32 + 0.5;
        if dy > reach {
            break;
        }
        let span = |radius: f32| (((radius * radius - dy * dy).max(0.0).sqrt() + 1.5) as usize).min(half);
        let end = span(reach);
        for (qx, dist) in dist[..end].iter_mut().enumerate() {
            let dx = qx as i32 as f32 + 0.5;
            *dist = (dx * dx + dy * dy).sqrt();
        }
        color_a[..end].fill(0.0);
        white_mix[..end].fill(0.0);

        for (shadow, &dist) in shadow_a[..end].iter_mut().zip(&dist) {
            *shadow = (1.0 - (dist / (core_r + 14.0 * scale)).min(1.0)).powi(2) * 0.38 * master_fade;
        }

        // Style 2 (Pulso): soft radial fill inside the first expanding wave
        if style == 2 && rings[0].2 > 0.0 {
            for (color, &dist) in color_a[..span(rings[0].0).min(end)].iter_mut().zip(&dist) {
                let fill_u = (dist / rings[0].0.max(1.0)).min(1.0);
                let fill_a = fill_u.powi(2) * 0.28 * rings[0].2;
                *color = color.max(if dist < rings[0].0 { fill_a } else { 0.0 });
            }
        }

        // Expanding rings
        for &(radius, width, alpha) in &rings {
            if alpha > 0.0 && dy < radius + width + 4.5 {
                let to = span(radius + width + 4.5).min(end);
                let from = span((radius - width - 4.5).max(0.0)).saturating_sub(3).min(to);
                for (((color, white), shadow), &dist) in color_a[from..to].iter_mut().zip(&mut white_mix[from..to]).zip(&mut shadow_a[from..to]).zip(&dist[from..to]) {
                    let d = (dist - radius).abs();
                    let ring_cov = (1.0 - (d / (width + 1.2)).min(1.0)).powi(2);
                    *color = color.max(ring_cov * alpha);
                    *white = white.max(if d < width * 0.45 { 0.45 * ring_cov * alpha } else { 0.0 });
                    *shadow = shadow.max((1.0 - (d / (width + 4.5)).min(1.0)) * 0.25 * alpha);
                }
            }
        }

        // Style 1 (Alvo / Crosshair): tactical target ring + 4 crosshair ticks
        if style == 1 {
            for (color, &dist) in color_a[..end].iter_mut().zip(&dist) {
                let td = (dist - target_r).abs();
                *color = color.max((1.0 - (td / (2.2 * scale)).min(1.0)) * 0.9 * master_fade);
            }
            for (qx, (color, white)) in color_a[..end].iter_mut().zip(&mut white_mix).enumerate() {
                let ax = qx as f32 + 0.5;
                let in_tick = (ax < 1.6 * scale && dy >= 11.0 * scale && dy <= 33.0 * scale)
                    || (dy < 1.6 * scale && ax >= 11.0 * scale && ax <= 33.0 * scale);
                if in_tick {
                    let tc = (1.0 - (ax.min(dy) / (1.6 * scale)).min(1.0)) * 0.92 * master_fade;
                    *color = color.max(tc);
                    *white = white.max(tc * 0.45);
                }
            }
        }

        // Style 3 (Estrela / Spark): 4-point glowing star rays
        if style == 3 && dy < ray_len {
            for (qx, (color, white)) in color_a[..end].iter_mut().zip(&mut white_mix).enumerate() {
                let ax = qx as i32 as f32 + 0.5;
                let along = (1.0 - (ax / ray_len).min(1.0)) * (1.0 - (dy / (3.2 * scale)).min(1.0));
                let across = (1.0 - (dy / ray_len).min(1.0)) * (1.0 - (ax / (3.2 * scale)).min(1.0));
                let spike = along.max(across);
                let spike = if ax < ray_len && spike > 0.01 { spike } else { 0.0 };
                *color = color.max(spike * 0.95 * master_fade);
                *white = white.max(spike * 0.7 * master_fade);
            }
        }

        // Outer ambient glow around core
        for (color, &dist) in color_a[..end].iter_mut().zip(&dist) {
            let glow = (1.0 - (dist / (core_r + 18.0 * scale)).min(1.0)).powi(2) * 0.48 * master_fade;
            *color = color.max(glow);
        }

        // Crisp bright core + white inner highlight
        if dy <= core_r + 1.5 {
            for ((color, white), &dist) in color_a[..end].iter_mut().zip(&mut white_mix).zip(&dist) {
                let cov = (core_r + 1.0 - dist).clamp(0.0, 1.0) * master_fade;
                *color = color.max(cov);
                let inner = (core_r * 0.55 + 0.8 - dist).clamp(0.0, 1.0) * master_fade;
                *white = white.max(inner * 0.85);
            }
        }

        for ((color, shadow), &dist) in color_a[..end].iter_mut().zip(&mut shadow_a).zip(&dist) {
            *color = if dist > limit { 0.0 } else { *color };
            *shadow = if dist > limit { 0.0 } else { *shadow };
        }

        let row = (half + step) * side + half;
        tint_span(&mut pixels[row..row + end], &color_a, &white_mix, &shadow_a, color, 0.003);
        for qx in 0..end {
            pixels[row - 1 - qx] = pixels[row + qx];
        }
        pixels.copy_within(row - end..row + end, (half - 1 - step) * side + half - end);
        union_rect(&mut painted, ((half - end) as i32, (half - 1 - step) as i32, (half + end) as i32 - 1, (half + step) as i32));
    }

    // Blit user avatar + display name badge centered above the ping beacon
    if let Some(badge) = badge {
        let bx = (center as isize - (badge.width as isize) / 2)
            .clamp(4, (side - badge.width - 4).max(4) as isize);
        let offset_y = (22.0 * scale).round() as isize + badge.height as isize;
        let by = (center as isize - offset_y).clamp(4, (side - badge.height - 4).max(4) as isize);
        if let Some(rect) = blit_badge(pixels, side, badge, bx, by, master_fade) {
            union_rect(&mut painted, rect);
        }
    }
    painted
}

#[cfg(test)]
mod tests {
    use super::super::raster::clear_rect;
    use super::*;

    fn reference_ping_frame(pixels: &mut [u32], side: usize, t: f32, ping: &ActivePing, badge: Option<&BadgeSprite>) {
        pixels.fill(0);
        let color = ping.color;
        let scale = ping.scale;
        let style = ping.style;
        let r_col = ((color >> 16) & 0xFF) as f32;
        let g_col = ((color >> 8) & 0xFF) as f32;
        let b_col = (color & 0xFF) as f32;

        let center = side as f32 * 0.5;
        let max_radius = (86.0 * scale).min(center - 12.0);

        let master_fade = (1.0 - ((t - 0.72) / 0.28).clamp(0.0, 1.0)).powi(2);
        let pop = if t < 0.12 {
            let u = t / 0.12;
            1.0 + 0.35 * (u * std::f32::consts::PI).sin()
        } else {
            1.0 + 0.08 * (t * 14.0).sin()
        };
        let core_r = 6.5 * scale * pop;

        let mut rings = [(0.0f32, 0.0f32, 0.0f32); 3];
        let ring_count = if style == 2 { 2 } else { 3 };
        for (idx, slot) in rings.iter_mut().take(ring_count).enumerate() {
            let delay = idx as f32 * (if style == 2 { 0.24 } else { 0.16 });
            let rt = ((t - delay) / (1.0 - delay)).clamp(0.0, 1.0);
            if t > delay && rt < 1.0 {
                let ease = 1.0 - (1.0 - rt).powi(3);
                let radius = 8.0 * scale + ease * (max_radius - 8.0 * scale);
                let alpha = (1.0 - rt).powi(2) * master_fade * 0.92;
                let width = (if style == 2 { 4.2 } else { 3.2 }) * scale * (1.0 - 0.45 * rt);
                *slot = (radius, width, alpha);
            }
        }

        let box_r = (max_radius + 8.0).ceil() as isize;
        let c_isize = center as isize;
        let x_start = (c_isize - box_r).clamp(0, side as isize - 1) as usize;
        let x_end = (c_isize + box_r).clamp(0, side as isize - 1) as usize;
        let y_start = (c_isize - box_r).clamp(0, side as isize - 1) as usize;
        let y_end = (c_isize + box_r).clamp(0, side as isize - 1) as usize;

        for py in y_start..=y_end {
            let dy = py as f32 + 0.5 - center;
            let row = py * side;
            for px in x_start..=x_end {
                let dx = px as f32 + 0.5 - center;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > max_radius + 6.0 {
                    continue;
                }

                let mut shadow_a = ((1.0 - (dist / (core_r + 14.0 * scale)).clamp(0.0, 1.0)).powi(2))
                    * 0.38
                    * master_fade;

                let mut color_a = 0.0f32;
                let mut white_mix = 0.0f32;

                if style == 2 && rings[0].2 > 0.0 && dist < rings[0].0 {
                    let fill_u = (dist / rings[0].0.max(1.0)).clamp(0.0, 1.0);
                    let fill_a = fill_u.powi(2) * 0.28 * rings[0].2;
                    color_a = color_a.max(fill_a);
                }

                for &(radius, width, alpha) in &rings {
                    if alpha > 0.0 {
                        let d = (dist - radius).abs();
                        if d < width + 2.5 {
                            let ring_cov = (1.0 - (d / (width + 1.2)).clamp(0.0, 1.0)).powi(2);
                            color_a = color_a.max(ring_cov * alpha);
                            if d < width * 0.45 {
                                white_mix = white_mix.max(0.45 * ring_cov * alpha);
                            }
                        }
                        if d < width + 4.5 {
                            let s_cov = (1.0 - (d / (width + 4.5)).clamp(0.0, 1.0)) * 0.25 * alpha;
                            shadow_a = shadow_a.max(s_cov);
                        }
                    }
                }

                if style == 1 {
                    let target_r = 24.0 * scale * pop;
                    let td = (dist - target_r).abs();
                    if td < 2.2 * scale {
                        let tc = (1.0 - (td / (2.2 * scale)).clamp(0.0, 1.0)) * 0.9 * master_fade;
                        color_a = color_a.max(tc);
                    }
                    let ax = dx.abs();
                    let ay = dy.abs();
                    let in_tick = (ax < 1.6 * scale && ay >= 11.0 * scale && ay <= 33.0 * scale)
                        || (ay < 1.6 * scale && ax >= 11.0 * scale && ax <= 33.0 * scale);
                    if in_tick {
                        let axis_d = ax.min(ay);
                        let tc = (1.0 - (axis_d / (1.6 * scale)).clamp(0.0, 1.0)) * 0.92 * master_fade;
                        color_a = color_a.max(tc);
                        white_mix = white_mix.max(tc * 0.45);
                    }
                }

                if style == 3 {
                    let ray_len = 36.0 * scale * (0.75 + 0.25 * pop);
                    let ax = dx.abs();
                    let ay = dy.abs();
                    if ax < ray_len && ay < ray_len {
                        let spike = ((1.0 - (ax / ray_len).clamp(0.0, 1.0))
                            * (1.0 - (ay / (3.2 * scale)).clamp(0.0, 1.0)))
                        .max(
                            (1.0 - (ay / ray_len).clamp(0.0, 1.0))
                                * (1.0 - (ax / (3.2 * scale)).clamp(0.0, 1.0)),
                        );
                        if spike > 0.01 {
                            color_a = color_a.max(spike * 0.95 * master_fade);
                            white_mix = white_mix.max(spike * 0.7 * master_fade);
                        }
                    }
                }

                if dist < core_r + 18.0 * scale {
                    let glow = (1.0 - (dist / (core_r + 18.0 * scale)).clamp(0.0, 1.0)).powi(2)
                        * 0.48
                        * master_fade;
                    color_a = color_a.max(glow);
                }

                if dist <= core_r + 1.5 {
                    let cov = (core_r + 1.0 - dist).clamp(0.0, 1.0) * master_fade;
                    color_a = color_a.max(cov);
                    let inner = (core_r * 0.55 + 0.8 - dist).clamp(0.0, 1.0) * master_fade;
                    white_mix = white_mix.max(inner * 0.85);
                }

                let total_a = (color_a + shadow_a * (1.0 - color_a)).clamp(0.0, 1.0);
                if total_a <= 0.003 {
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

        if let Some(badge) = badge {
            let bx = (center as isize - (badge.width as isize) / 2)
                .clamp(4, (side - badge.width - 4).max(4) as isize);
            let offset_y = (22.0 * scale).round() as isize + badge.height as isize;
            let by = (center as isize - offset_y).clamp(4, (side - badge.height - 4).max(4) as isize);
            blit_badge(pixels, side, badge, bx, by, master_fade);
        }
    }

    #[test]
    fn ping_frames_match_the_reference_painter() {
        let side = PING_SIDE as usize;
        let badge = BadgeSprite { width: 90, height: 28, pixels: (0..90 * 28u32).map(|i| ((i % 256) << 24) | ((i % 256) / 2 << 16) | ((i % 256) / 3 << 8)).collect() };
        let (mut expected, mut painted) = (vec![0u32; side * side], vec![0u32; side * side]);
        for style in 0..4u8 {
            for scale in [0.6, 1.0, 1.37, 1.6] {
                let ping = ActivePing { user_id: "u1".into(), display_name: "Ana".into(), avatar_version: 0, screen_x: 0, screen_y: 0, color: 0xff4b6e, style, scale, duration: 2.6, show_label: true, started: Instant::now() };
                for step in 0..=24 {
                    let t = step as f32 / 24.0;
                    reference_ping_frame(&mut expected, side, t, &ping, Some(&badge));
                    let rect = paint_ping_frame(&mut painted, side, t, &ping, Some(&badge));
                    assert!(expected == painted, "style {style}, scale {scale}, t {t}");
                    rect.into_iter().for_each(|rect| clear_rect(&mut painted, side, rect));
                    assert!(painted.iter().all(|&pixel| pixel == 0));
                }
            }
        }
    }
}
