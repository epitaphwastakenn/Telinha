use super::raster::{BadgeSprite, blend_premul};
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
) {
    pixels.fill(0);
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
