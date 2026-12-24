use super::draw::union_rect;
use super::raster::{BadgeSprite, Rect, blend_span};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

pub(super) const MAX_ACTIVE_REACTIONS: usize = 18;
pub(super) const REACTION_DURATION: f32 = 2.35;
pub(super) const REACTION_BOX_W: i32 = 184;
pub(super) const REACTION_BOX_H: i32 = 340;

#[derive(Clone)]
pub(super) struct ActiveReaction {
    pub(super) monitor: isize,
    pub(super) emoji: String,
    pub(super) scale: f32,
    pub(super) lane_x: f32,
    pub(super) sway_amp: f32,
    pub(super) sway_freq: f32,
    pub(super) phase: f32,
    pub(super) started: Instant,
}

/// Blits active floating emoji reactions into the compact `width x height` bottom-right window.
pub(super) fn paint_reactions_frame(
    pixels: &mut [u32],
    width: usize,
    height: usize,
    now: Instant,
    reactions: &[ActiveReaction],
    sprites: &HashMap<String, Arc<BadgeSprite>>,
) -> Option<Rect> {
    let mut painted = None;
    for r in reactions {
        let Some(sprite) = sprites.get(&r.emoji) else {
            continue;
        };
        let t = (now.duration_since(r.started).as_secs_f32() / REACTION_DURATION).clamp(0.0, 1.0);
        // Smooth ease-out rise from bottom to top
        let rise = 1.0 - (1.0 - t).powi(2);
        let cy = (height as f32 - 36.0) - rise * (height as f32 - 74.0);
        let cx = r.lane_x + (t * r.sway_freq + r.phase).sin() * r.sway_amp * (0.35 + 0.65 * rise);
        let pop = if t < 0.14 {
            let u = t / 0.14;
            0.45 + 0.72 * (u * std::f32::consts::FRAC_PI_2).sin()
        } else {
            1.0 - 0.12 * ((t - 0.14) / 0.86)
        };
        let alpha = if t < 0.08 {
            t / 0.08
        } else if t > 0.68 {
            (1.0 - (t - 0.68) / 0.32).powi(2)
        } else {
            1.0
        };
        if alpha <= 0.01 {
            continue;
        }
        let scale = (r.scale * pop).clamp(0.35, 1.6);
        let dst_w = ((sprite.width as f32 * scale).round() as isize).max(4);
        let dst_h = ((sprite.height as f32 * scale).round() as isize).max(4);
        let x0 = (cx.round() as isize) - dst_w / 2;
        let y0 = (cy.round() as isize) - dst_h / 2;
        let inv_x = sprite.width as f32 / dst_w as f32;
        let inv_y = sprite.height as f32 / dst_h as f32;

        let left = x0.clamp(0, width as isize);
        let right = (x0 + dst_w).clamp(0, width as isize);
        if left >= right {
            continue;
        }
        let mut line = [0u32; REACTION_BOX_W as usize];
        for dy in 0..dst_h {
            let py = y0 + dy;
            if py < 0 || py >= height as isize {
                continue;
            }
            let sy = (((dy as f32 + 0.5) * inv_y) as usize).min(sprite.height - 1);
            let source = &sprite.pixels[sy * sprite.width..(sy + 1) * sprite.width];
            for (out, dx) in line.iter_mut().zip(left - x0..right - x0) {
                *out = source[(((dx as f32 + 0.5) * inv_x) as usize).min(sprite.width - 1)];
            }
            let row = (py as usize) * width;
            blend_span(&mut pixels[row + left as usize..row + right as usize], &line, alpha);
            union_rect(&mut painted, (left as i32, py as i32, right as i32 - 1, py as i32));
        }
    }
    painted
}

#[cfg(test)]
mod tests {
    use super::super::raster::{blend_premul, clear_rect};
    use super::*;
    use std::time::Duration;

    fn reference_reactions_frame(pixels: &mut [u32], width: usize, height: usize, now: Instant, reactions: &[ActiveReaction], sprites: &HashMap<String, Arc<BadgeSprite>>) {
        pixels.fill(0);
        for r in reactions {
            let Some(sprite) = sprites.get(&r.emoji) else {
                continue;
            };
            let t = (now.duration_since(r.started).as_secs_f32() / REACTION_DURATION).clamp(0.0, 1.0);
            let rise = 1.0 - (1.0 - t).powi(2);
            let cy = (height as f32 - 36.0) - rise * (height as f32 - 74.0);
            let cx = r.lane_x + (t * r.sway_freq + r.phase).sin() * r.sway_amp * (0.35 + 0.65 * rise);
            let pop = if t < 0.14 {
                let u = t / 0.14;
                0.45 + 0.72 * (u * std::f32::consts::FRAC_PI_2).sin()
            } else {
                1.0 - 0.12 * ((t - 0.14) / 0.86)
            };
            let alpha = if t < 0.08 {
                t / 0.08
            } else if t > 0.68 {
                (1.0 - (t - 0.68) / 0.32).powi(2)
            } else {
                1.0
            };
            if alpha <= 0.01 {
                continue;
            }
            let scale = (r.scale * pop).clamp(0.35, 1.6);
            let dst_w = ((sprite.width as f32 * scale).round() as isize).max(4);
            let dst_h = ((sprite.height as f32 * scale).round() as isize).max(4);
            let x0 = (cx.round() as isize) - dst_w / 2;
            let y0 = (cy.round() as isize) - dst_h / 2;
            let inv_x = sprite.width as f32 / dst_w as f32;
            let inv_y = sprite.height as f32 / dst_h as f32;

            for dy in 0..dst_h {
                let py = y0 + dy;
                if py < 0 || py >= height as isize {
                    continue;
                }
                let sy = (((dy as f32 + 0.5) * inv_y) as usize).min(sprite.height - 1);
                let row = (py as usize) * width;
                for dx in 0..dst_w {
                    let px = x0 + dx;
                    if px < 0 || px >= width as isize {
                        continue;
                    }
                    let sx = (((dx as f32 + 0.5) * inv_x) as usize).min(sprite.width - 1);
                    let src = sprite.pixels[sy * sprite.width + sx];
                    if (src >> 24) == 0 {
                        continue;
                    }
                    let idx = row + px as usize;
                    pixels[idx] = blend_premul(pixels[idx], src, alpha);
                }
            }
        }
    }

    #[test]
    fn reaction_frames_match_the_reference_painter() {
        let (w, h) = (REACTION_BOX_W as usize, REACTION_BOX_H as usize);
        let now = Instant::now() + Duration::from_secs(5);
        let pixels = (0..56 * 50u32).map(|i| if i % 5 == 0 { 0 } else { ((i % 256) << 24) | ((i % 256) / 2 << 16) | ((i % 256) / 3 << 8) }).collect();
        let sprites = HashMap::from([("ok".to_string(), Arc::new(BadgeSprite { width: 56, height: 50, pixels }))]);
        let (mut expected, mut painted) = (vec![0u32; w * h], vec![0u32; w * h]);
        for step in 0..60u64 {
            let reactions: Vec<ActiveReaction> = (0..8u64)
                .map(|i| ActiveReaction { monitor: 1, emoji: "ok".into(), scale: 0.6 + i as f32 * 0.15, lane_x: 10.0 + i as f32 * 24.0, sway_amp: 8.0 + i as f32, sway_freq: 4.0, phase: i as f32, started: now - Duration::from_millis((step * 41 + i * 290) % 2400) })
                .collect();
            reference_reactions_frame(&mut expected, w, h, now, &reactions, &sprites);
            let rect = paint_reactions_frame(&mut painted, w, h, now, &reactions, &sprites);
            assert!(expected == painted, "step {step}");
            rect.into_iter().for_each(|rect| clear_rect(&mut painted, w, rect));
            assert!(painted.iter().all(|&pixel| pixel == 0));
        }
    }
}
