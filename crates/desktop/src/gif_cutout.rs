use image::RgbaImage;
use std::collections::HashMap;

fn ring(width: usize, height: usize) -> Vec<usize> {
    let mut edge = Vec::with_capacity(2 * (width + height));
    for x in 0..width {
        edge.push(x);
        if height > 1 {
            edge.push((height - 1) * width + x);
        }
    }
    for y in 1..height.saturating_sub(1) {
        edge.push(y * width);
        if width > 1 {
            edge.push(y * width + width - 1);
        }
    }
    edge
}

fn gap(pixels: &[u8], pixel: usize, color: [u8; 3]) -> i32 {
    let at = pixel * 4;
    (0..3).map(|c| (pixels[at + c] as i32 - color[c] as i32).pow(2)).sum()
}

pub fn solid_backdrop(frames: &[RgbaImage]) -> Option<[u8; 3]> {
    let stride = frames.len().div_ceil(8).max(1);
    let mut bins: HashMap<u16, [u32; 4]> = HashMap::new();
    let (mut total, mut clear) = (0u32, 0u32);
    for frame in frames.iter().step_by(stride) {
        let pixels = frame.as_raw();
        for pixel in ring(frame.width() as usize, frame.height() as usize) {
            let at = pixel * 4;
            total += 1;
            if pixels[at + 3] < 128 {
                clear += 1;
                continue;
            }
            let key = ((pixels[at] as u16 >> 3) << 10) | ((pixels[at + 1] as u16 >> 3) << 5) | (pixels[at + 2] as u16 >> 3);
            let bin = bins.entry(key).or_default();
            bin[0] += 1;
            for c in 0..3 {
                bin[c + 1] += pixels[at + c] as u32;
            }
        }
    }
    if total == 0 || clear * 2 > total {
        return None;
    }
    let best = bins.iter().max_by_key(|(key, bin)| (bin[0], **key))?.1;
    let color = [1, 2, 3].map(|c| (best[c] as f32 / best[0] as f32).round() as u8);
    let mut hits = 0u32;
    for frame in frames.iter().step_by(stride) {
        let pixels = frame.as_raw();
        hits += ring(frame.width() as usize, frame.height() as usize).into_iter().filter(|&pixel| pixels[pixel * 4 + 3] >= 128 && gap(pixels, pixel, color) <= 48 * 48).count() as u32;
    }
    (hits as f32 >= total as f32 * 0.55).then_some(color)
}

fn reach(pixel: usize, pixels: &[u8], color: [u8; 3], gone: &mut [bool], stack: &mut Vec<usize>) {
    if gone[pixel] || (pixels[pixel * 4 + 3] >= 8 && gap(pixels, pixel, color) > 48 * 48) {
        return;
    }
    gone[pixel] = true;
    stack.push(pixel);
}

pub fn cut_backdrop(frame: &mut RgbaImage, color: [u8; 3]) {
    let (width, height) = (frame.width() as usize, frame.height() as usize);
    let count = width * height;
    if count == 0 {
        return;
    }
    let pixels: &mut [u8] = frame;
    let mut gone = vec![false; count];
    let mut stack = Vec::new();
    for pixel in ring(width, height) {
        reach(pixel, pixels, color, &mut gone, &mut stack);
    }
    while let Some(pixel) = stack.pop() {
        let x = pixel % width;
        if x > 0 {
            reach(pixel - 1, pixels, color, &mut gone, &mut stack);
        }
        if x < width - 1 {
            reach(pixel + 1, pixels, color, &mut gone, &mut stack);
        }
        if pixel >= width {
            reach(pixel - width, pixels, color, &mut gone, &mut stack);
        }
        if pixel < count - width {
            reach(pixel + width, pixels, color, &mut gone, &mut stack);
        }
    }
    for pixel in 0..count {
        let alpha = pixel * 4 + 3;
        if gone[pixel] {
            pixels[alpha] = 0;
            continue;
        }
        let x = pixel % width;
        let edge = (x > 0 && gone[pixel - 1]) || (x < width - 1 && gone[pixel + 1]) || (pixel >= width && gone[pixel - width]) || (pixel < count - width && gone[pixel + width]);
        if !edge {
            continue;
        }
        let away = (gap(pixels, pixel, color) as f32).sqrt();
        if away < 110.0 {
            pixels[alpha] = (pixels[alpha] as f32 * (away - 48.0) / (110.0 - 48.0)).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn gif_backdrop_is_found_and_cut_around_the_subject() {
        let inside = |x: u32, y: u32| (6..14).contains(&x) && (6..20).contains(&y);
        let hole = |x: u32, y: u32| (9..11).contains(&x) && (9..11).contains(&y);
        let mut picture = RgbaImage::from_fn(20, 20, |x, y| {
            if hole(x, y) {
                Rgba([0, 255, 0, 255])
            } else if inside(x, y) {
                Rgba([200, 40, 40, 255])
            } else {
                Rgba([((x * 7 + y * 3) % 12) as u8, (250 - (x + y) % 9) as u8, ((x * 5) % 10) as u8, 255])
            }
        });
        let color = solid_backdrop(std::slice::from_ref(&picture)).expect("a solid backdrop");
        assert!(color[1] > 236 && color[0] < 16 && color[2] < 16);
        cut_backdrop(&mut picture, color);
        assert_eq!(picture.get_pixel(0, 0)[3], 0);
        assert_eq!(picture.get_pixel(5, 10)[3], 0);
        assert_eq!(picture.get_pixel(8, 8)[3], 255);
        assert_eq!(picture.get_pixel(9, 9)[3], 255);
    }

    #[test]
    fn gif_without_a_solid_backdrop_is_left_alone() {
        let busy = RgbaImage::from_fn(16, 16, |x, y| Rgba([((x * 37) % 256) as u8, ((y * 53) % 256) as u8, (((x + y) * 29) % 256) as u8, 255]));
        assert_eq!(solid_backdrop(&[busy]), None);
        let clear = RgbaImage::from_fn(16, 16, |x, y| if (5..12).contains(&x) && (5..12).contains(&y) { Rgba([255, 255, 255, 255]) } else { Rgba([0, 0, 0, 0]) });
        assert_eq!(solid_backdrop(&[clear]), None);
        assert_eq!(solid_backdrop(&[]), None);
    }
}
