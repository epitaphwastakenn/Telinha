pub(super) type Rect = (i32, i32, i32, i32);

#[derive(PartialEq, Eq)]
pub(super) struct BadgeSprite {
    pub(super) width: usize,
    pub(super) height: usize,
    /// Premultiplied BGRA pixels
    pub(super) pixels: Vec<u32>,
}

#[inline(always)]
pub(super) fn byte(value: f32) -> i32 {
    let value = value.max(0.0).min(255.0);
    let whole = unsafe { value.to_int_unchecked::<i32>() };
    whole + (value - whole as f32 >= 0.5) as i32
}

#[inline(always)]
pub(super) fn tint_span(pixels: &mut [u32], color: &[f32], white: &[f32], shadow: &[f32], tint: u32, least: f32) {
    let r_col = ((tint >> 16) & 0xFF) as f32;
    let g_col = ((tint >> 8) & 0xFF) as f32;
    let b_col = (tint & 0xFF) as f32;
    for (((pixel, &color_a), &white_mix), &shadow_a) in pixels.iter_mut().zip(color).zip(white).zip(shadow) {
        let total_a = (color_a + shadow_a * (1.0 - color_a)).clamp(0.0, 1.0);
        let pr = byte((r_col + (255.0 - r_col) * white_mix) * color_a);
        let pg = byte((g_col + (255.0 - g_col) * white_mix) * color_a);
        let pb = byte((b_col + (255.0 - b_col) * white_mix) * color_a);
        let packed = (byte(total_a * 255.0) << 24) | (pr << 16) | (pg << 8) | pb;
        *pixel = if total_a <= least { 0 } else { packed as u32 };
    }
}

#[inline(always)]
pub(super) fn blend_premul(dst: u32, src: u32, opacity: f32) -> u32 {
    let channel = |pixel: u32, shift: u32| ((pixel >> shift) & 0xFF) as i32 as f32;
    let sa = channel(src, 24) * opacity;
    let inv = 1.0 - (sa / 255.0);
    let mix = |shift: u32| byte(channel(src, shift) * opacity + channel(dst, shift) * inv) << shift;
    if sa <= 0.5 { dst } else { (mix(24) | mix(16) | mix(8) | mix(0)) as u32 }
}

pub(super) fn overlaps(a: Rect, b: Rect) -> bool {
    a.0 <= b.2 && b.0 <= a.2 && a.1 <= b.3 && b.1 <= a.3
}

pub(super) fn clear_rect(pixels: &mut [u32], width: usize, rect: Rect) {
    let (left, right) = (rect.0 as usize, rect.2 as usize);
    for y in rect.1 as usize..=rect.3 as usize {
        pixels[y * width + left..=y * width + right].fill(0);
    }
}

pub(super) fn blend_span(dst: &mut [u32], src: &[u32], opacity: f32) {
    for (dst, &src) in dst.iter_mut().zip(src) {
        *dst = blend_premul(*dst, src, opacity);
    }
}

pub(super) fn blit_sprite(canvas: &mut [u32], width: usize, height: usize, sprite: &BadgeSprite, x: usize, y: usize) {
    if x + sprite.width > width || y + sprite.height > height || canvas.len() < width * height {
        return;
    }
    for (sy, line) in sprite.pixels.chunks_exact(sprite.width).enumerate() {
        let row = (y + sy) * width + x;
        blend_span(&mut canvas[row..row + sprite.width], line, 1.0);
    }
}

/// Decodes a PNG sprite into a premultiplied BGRA `BadgeSprite` capped to `max_side`.
pub(super) fn decode_rgba_sprite(bytes: &[u8], max_side: u32) -> Option<BadgeSprite> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let rgba = if w > max_side || h > max_side {
        let ratio = (max_side as f32 / w.max(h) as f32).min(1.0);
        let nw = ((w as f32 * ratio).round() as u32).max(1);
        let nh = ((h as f32 * ratio).round() as u32).max(1);
        image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let (rw, rh) = rgba.dimensions();
    let mut pixels = vec![0u32; (rw * rh) as usize];
    for (idx, p) in rgba.pixels().enumerate() {
        let a = p[3] as f32 / 255.0;
        let pr = (p[0] as f32 * a).round().clamp(0.0, 255.0) as u32;
        let pg = (p[1] as f32 * a).round().clamp(0.0, 255.0) as u32;
        let pb = (p[2] as f32 * a).round().clamp(0.0, 255.0) as u32;
        let pa = p[3] as u32;
        pixels[idx] = (pa << 24) | (pr << 16) | (pg << 8) | pb;
    }
    Some(BadgeSprite {
        width: rw as usize,
        height: rh as usize,
        pixels,
    })
}

/// Distance from point `(px, py)` to segment `(ax, ay) -> (bx, by)`, plus normalized projection `t`.
#[inline]
pub(super) fn dist_and_t_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let len_sq = vx * vx + vy * vy;
    let t = if len_sq > 1e-4 {
        ((wx * vx + wy * vy) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = ax + t * vx;
    let cy = ay + t * vy;
    (((px - cx).powi(2) + (py - cy).powi(2)).sqrt(), t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_blend(dst: u32, src: u32, opacity: f32) -> u32 {
        let sa = (((src >> 24) & 0xFF) as f32 * opacity).clamp(0.0, 255.0);
        if sa <= 0.5 {
            return dst;
        }
        let sr = ((src >> 16) & 0xFF) as f32 * opacity;
        let sg = ((src >> 8) & 0xFF) as f32 * opacity;
        let sb = (src & 0xFF) as f32 * opacity;

        let inv = 1.0 - (sa / 255.0);
        let da = ((dst >> 24) & 0xFF) as f32;
        let dr = ((dst >> 16) & 0xFF) as f32;
        let dg = ((dst >> 8) & 0xFF) as f32;
        let db = (dst & 0xFF) as f32;

        let oa = (sa + da * inv).round().clamp(0.0, 255.0) as u32;
        let or = (sr + dr * inv).round().clamp(0.0, 255.0) as u32;
        let og = (sg + dg * inv).round().clamp(0.0, 255.0) as u32;
        let ob = (sb + db * inv).round().clamp(0.0, 255.0) as u32;
        (oa << 24) | (or << 16) | (og << 8) | ob
    }

    #[test]
    fn blending_matches_the_reference() {
        let mut seed = 7u64;
        for step in 0..400_000u32 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let (dst, raw) = ((seed >> 32) as u32, (seed >> 16) as u32);
            let alpha = raw >> 24;
            let channel = |shift: u32| ((raw >> shift) & 0xFF).min(alpha) << shift;
            let src = (alpha << 24) | channel(16) | channel(8) | channel(0);
            let opacity = if step % 4 == 0 { 1.0 } else { (step % 1000) as f32 / 999.0 };
            assert_eq!(blend_premul(dst, src, opacity), reference_blend(dst, src, opacity), "{dst:08x} {src:08x} {opacity}");
        }
    }
}
