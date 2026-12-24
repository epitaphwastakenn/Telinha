//! The photo behind the glass, styled exactly as the GPUI app does it
//! (crates/app/src/ui/backdrop.rs, its pixel work copied as is), plus the fade and
//! vignette pictures laid over it. The Svelte side shows the results as images.

use image::RgbaImage;
use serde::Deserialize;
use std::path::PathBuf;

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn shrunk(w: u32, h: u32, side: u32) -> (u32, u32) {
    let scale = side as f32 / w.max(h) as f32;
    if scale >= 1. {
        return (w, h);
    }
    (((w as f32 * scale) as u32).max(1), ((h as f32 * scale) as u32).max(1))
}

fn shrink(image: RgbaImage, side: u32) -> RgbaImage {
    let (w, h) = shrunk(image.width(), image.height(), side);
    if (w, h) == image.dimensions() {
        return image;
    }
    image::imageops::resize(&image, w, h, image::imageops::FilterType::Triangle)
}

pub fn backdrop_dir() -> PathBuf {
    sealscreen_cloud::data_dir().join("backdrops")
}

/// What is done to a photo's pixels (the fade, the vignette and the drift are drawn
/// over it, live).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct PhotoLook {
    pub blur: u8,
    pub pixel: u8,
    pub dither: u8,
    pub grain: u8,
    pub saturation: u8,
    pub brightness: u8,
    pub duotone: u8,
    pub duo: [u32; 2],
    pub halftone: u8,
    pub scanlines: u8,
    pub posterize: u8,
    pub chroma: u8,
    pub glitch: u8,
    pub edges: u8,
    pub bloom: u8,
    pub hue: u8,
    pub invert: u8,
}

/// Longest side a photo is kept at, in pixels: enough for a large window.
const PHOTO_MAX: u32 = 2560;


/// Cells across the grid a styled photo is dotted on, at a pixel size of 1: about one
/// cell per point of a common window.
const DOT_GRID: u32 = 1280;
/// Width small styled stills grow to, so the GPU does not smooth their dots away.
const STYLED_WIDTH: u32 = 1920;

/// Width of the fade's picture (its height follows the window's shape), stretched
/// smoothly over the window by the GPU.
const FADE_WIDTH: u32 = 192;
/// Side of the vignette's picture, stretched over the window.
const VIGNETTE_SIDE: u32 = 128;
/// The most the photo drifts against the mouse, as a share of the window.
#[allow(dead_code)]
const PARALLAX_MAX: f32 = 0.06;

/// Bayer's 8×8 ordered-dithering matrix: each cell's threshold, 0 to 63.
const BAYER: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

fn blur_sigma(blur: u8, width: u32) -> f32 {
    (f32::from(blur) * width as f32 / 1600.).max(0.5)
}

fn fast_blur(image: &RgbaImage, sigma: f32) -> RgbaImage {
    use image::imageops;
    let (w, h) = image.dimensions();
    let margin = (sigma * 3.).ceil() as u32 + 4;
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    let bands = if w * h < 1_000_000 { 1 } else { cores.min(8).min(h / (margin * 2)).max(1) };
    if bands == 1 {
        return imageops::fast_blur(image, sigma);
    }
    let height = h.div_ceil(bands);
    let mut out = RgbaImage::new(w, h);
    let rows = out.as_flat_samples_mut().samples.chunks_mut((w * height * 4) as usize);
    std::thread::scope(|scope| {
        for (band, rows) in rows.enumerate() {
            scope.spawn(move || {
                let top = band as u32 * height;
                let from = top.saturating_sub(margin);
                let to = (top + height + margin).min(h);
                let part = imageops::fast_blur(&imageops::crop_imm(image, 0, from, w, to - from).to_image(), sigma);
                let start = ((top - from) * w * 4) as usize;
                rows.copy_from_slice(&part.as_raw()[start..start + rows.len()]);
            });
        }
    });
    out
}

/// Blurs by `blur` points, as if the picture spanned a window 1600 points wide.
fn blurred(image: RgbaImage, blur: u8) -> RgbaImage {
    if blur == 0 {
        return image;
    }
    fast_blur(&image, blur_sigma(blur, image.width()))
}

fn blurred_size(look: PhotoLook, (w, h): (u32, u32)) -> (u32, u32) {
    let smooth = PhotoLook { blur: 0, saturation: 100, brightness: 100, duotone: 0, invert: 0, ..look };
    let gentle = look.saturation <= 100 && look.brightness <= 100;
    let factor = blur_sigma(look.blur, w) / 6.;
    if look.blur == 0 || !gentle || !untouched(smooth) || factor < 1.25 {
        return (w, h);
    }
    let side = |full: u32| ((full as f32 / factor).round() as u32).max(1);
    (side(w), side(h))
}

/// Saturation and brightness, in percent, then the duotone: each pixel moved toward
/// `duo`'s dark-to-light ramp, at its own lightness, by `duotone` percent.
fn recolored(mut image: RgbaImage, saturation: u8, brightness: u8, duotone: u8, duo: [u32; 2]) -> RgbaImage {
    if saturation == 100 && brightness == 100 && duotone == 0 {
        return image;
    }
    let (saturation, brightness) = (f32::from(saturation) / 100., f32::from(brightness) / 100.);
    let strength = f32::from(duotone.min(100)) / 100.;
    let channels = |color: u32| [16, 8, 0].map(|shift| ((color >> shift) & 0xFF) as f32);
    let (dark, light) = (channels(duo[0]), channels(duo[1]));
    for pixel in image.pixels_mut() {
        let [r, g, b, _] = pixel.0.map(f32::from);
        let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let mut rgb = [r, g, b].map(|value| ((gray + (value - gray) * saturation) * brightness).clamp(0., 255.));
        if strength > 0. {
            let light_share = ((0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) / 255.).clamp(0., 1.);
            for (i, value) in rgb.iter_mut().enumerate() {
                let toned = dark[i] + (light[i] - dark[i]) * light_share;
                *value += (toned - *value) * strength;
            }
        }
        for (channel, value) in pixel.0.iter_mut().take(3).zip(rgb) {
            *channel = value.round() as u8;
        }
    }
    image
}

/// A steady pseudo-random number in 0..1 for the pixel at (x, y).
fn noise(x: u32, y: u32) -> f32 {
    let mut n = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
    n ^= n >> 15;
    n = n.wrapping_mul(0x2C1B_3C6D);
    n ^= n >> 12;
    (n & 0xFFFF) as f32 / 65_536.
}

/// Ordered dithering (fewer shades per color the higher `dither` goes, the in-between
/// ones drawn as a pattern of dots) and film grain, pixel by pixel.
fn dotted(image: &mut RgbaImage, dither: u8, grain: u8) {
    // Shades per color fall fast: past the middle of the slider it is pixel-art few.
    let steps = (dither > 0).then(|| (1. + (1. - f32::from(dither) / 100.).powi(2) * 15.).round());
    let grain = f32::from(grain) / 100. * 0.3;
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let shift = if grain > 0. { (noise(x, y) - 0.5) * 2. * grain } else { 0. };
        let threshold = (f32::from(BAYER[(y % 8) as usize][(x % 8) as usize]) + 0.5) / 64.;
        for channel in pixel.0.iter_mut().take(3) {
            let mut value = f32::from(*channel) / 255. + shift;
            if let Some(steps) = steps {
                value = (value.clamp(0., 1.) * steps + threshold).floor() / steps;
            }
            *channel = (value.clamp(0., 1.) * 255.).round() as u8;
        }
    }
}

/// How light a pixel is, 0 to 1.
fn luma(pixel: [u8; 4]) -> f32 {
    (0.2126 * f32::from(pixel[0]) + 0.7152 * f32::from(pixel[1]) + 0.0722 * f32::from(pixel[2])) / 255.
}

/// The hue turned by `hue` percent of a full turn, then the colors inverted by
/// `invert` percent.
fn turned(image: &mut RgbaImage, hue: u8, invert: u8) {
    if hue == 0 && invert == 0 {
        return;
    }
    let (s, c) = (f32::from(hue) / 100. * std::f32::consts::TAU).sin_cos();
    let turn = [
        [0.213 + 0.787 * c - 0.213 * s, 0.715 - 0.715 * c - 0.715 * s, 0.072 - 0.072 * c + 0.928 * s],
        [0.213 - 0.213 * c + 0.143 * s, 0.715 + 0.285 * c + 0.140 * s, 0.072 - 0.072 * c - 0.283 * s],
        [0.213 - 0.213 * c - 0.787 * s, 0.715 - 0.715 * c + 0.715 * s, 0.072 + 0.928 * c + 0.072 * s],
    ];
    let inverted = f32::from(invert.min(100)) / 100.;
    for pixel in image.pixels_mut() {
        let [r, g, b, _] = pixel.0.map(f32::from);
        for (channel, row) in pixel.0.iter_mut().zip(turn) {
            let value = row[0] * r + row[1] * g + row[2] * b;
            *channel = (value + (255. - 2. * value) * inverted).clamp(0., 255.).round() as u8;
        }
    }
}

/// Highlights glowing past their edges, by `bloom` percent.
fn bloomed(image: RgbaImage, bloom: u8) -> RgbaImage {
    if bloom == 0 {
        return image;
    }
    let strength = f32::from(bloom) / 100. * 1.6;
    let mut bright = image.clone();
    for pixel in bright.pixels_mut() {
        let keep = smoothstep(0.5, 0.95, luma(pixel.0));
        for channel in pixel.0.iter_mut().take(3) {
            *channel = (f32::from(*channel) * keep).round() as u8;
        }
    }
    let glow = fast_blur(&bright, (image.width() as f32 / 1600. * 18.).max(2.));
    let mut image = image;
    for (pixel, light) in image.pixels_mut().zip(glow.pixels()) {
        for (channel, added) in pixel.0.iter_mut().zip(light.0).take(3) {
            // Screen blend: light only ever brightens.
            let (base, added) = (f32::from(*channel) / 255., (f32::from(added) / 255. * strength).min(1.));
            *channel = ((1. - (1. - base) * (1. - added)) * 255.).round() as u8;
        }
    }
    image
}

/// Dark ink outlines where the picture changes sharply, by `edges` percent.
fn outlined(image: &mut RgbaImage, edges: u8) {
    let (w, h) = image.dimensions();
    if edges == 0 || w < 3 || h < 3 {
        return;
    }
    let light: Vec<f32> = image.pixels().map(|pixel| luma(pixel.0)).collect();
    let at = |x: u32, y: u32| light[(y * w + x) as usize];
    // Lines about as thick on screen whatever the picture's size.
    let step = ((w as f32 / 1100.).round() as u32).max(1);
    let strength = f32::from(edges) / 100.;
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let (x0, x1) = (x.saturating_sub(step), (x + step).min(w - 1));
        let (y0, y1) = (y.saturating_sub(step), (y + step).min(h - 1));
        let gx = at(x1, y0) + 2. * at(x1, y) + at(x1, y1) - at(x0, y0) - 2. * at(x0, y) - at(x0, y1);
        let gy = at(x0, y1) + 2. * at(x, y1) + at(x1, y1) - at(x0, y0) - 2. * at(x, y0) - at(x1, y0);
        let ink = smoothstep(0.22, 0.85, (gx * gx + gy * gy).sqrt()) * strength * 0.92;
        for channel in pixel.0.iter_mut().take(3) {
            *channel = (f32::from(*channel) * (1. - ink)).round() as u8;
        }
    }
}

/// Fewer shades per color (no dots between them), by `posterize` percent.
fn posterized(image: &mut RgbaImage, posterize: u8) {
    if posterize == 0 {
        return;
    }
    let levels = (2. + (1. - f32::from(posterize) / 100.).powf(1.5) * 22.).round();
    for pixel in image.pixels_mut() {
        for channel in pixel.0.iter_mut().take(3) {
            let value = f32::from(*channel) / 255.;
            *channel = ((value * (levels - 1.)).round() / (levels - 1.) * 255.).round() as u8;
        }
    }
}

/// Comic-book printing, by `halftone` percent: each cell of the picture becomes a dot
/// of ink, bigger where it is darker, on paper of its own color; every other row of
/// dots is shifted half a cell, as in print.
fn halftoned(image: RgbaImage, halftone: u8) -> RgbaImage {
    if halftone == 0 {
        return image;
    }
    let (w, h) = image.dimensions();
    let cell = (w as f32 / 1600. * 10.).max(3.);
    let cols = (w as f32 / cell).ceil() as u32 + 1;
    let rows = (h as f32 / cell).ceil() as u32 + 1;
    let cells = image::imageops::resize(&image, cols, rows, image::imageops::FilterType::Triangle);
    let strength = f32::from(halftone) / 100.;
    let mut image = image;
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let row = (y as f32 / cell).floor();
        let shift = if row as u32 % 2 == 1 { 0.5 } else { 0. };
        let col = (x as f32 / cell - shift).floor();
        let (cx, cy) = ((col + 0.5 + shift) * cell, (row + 0.5) * cell);
        let source = cells.get_pixel((col.max(0.) as u32).min(cols - 1), (row as u32).min(rows - 1)).0;
        let radius = cell * 0.54 * (1. - luma(source)).max(0.).sqrt();
        let distance = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
        let ink = (radius - distance + 0.5).clamp(0., 1.);
        for (channel, color) in pixel.0.iter_mut().zip(source).take(3) {
            let color = f32::from(color);
            let paper = color + (255. - color) * 0.55;
            let printed = paper + (color * 0.22 - paper) * ink;
            *channel = (f32::from(*channel) + (printed - f32::from(*channel)) * strength).round() as u8;
        }
    }
    image
}

/// Red and blue pulled apart sideways, by `chroma` percent, like a cheap lens.
fn split_colors(image: RgbaImage, chroma: u8) -> RgbaImage {
    let (w, _) = image.dimensions();
    let shift = (f32::from(chroma) / 100. * w as f32 * 0.008).round() as i64;
    if shift == 0 {
        return image;
    }
    let mut out = image.clone();
    for (x, y, pixel) in out.enumerate_pixels_mut() {
        let from = |dx: i64| (x as i64 + dx).clamp(0, w as i64 - 1) as u32;
        pixel.0[0] = image.get_pixel(from(shift), y).0[0];
        pixel.0[2] = image.get_pixel(from(-shift), y).0[2];
    }
    out
}

/// Bands of the picture slid sideways (some with red and blue swapped), more and
/// farther with `glitch` percent.
fn glitched(image: RgbaImage, glitch: u8) -> RgbaImage {
    if glitch == 0 {
        return image;
    }
    let (w, h) = image.dimensions();
    let strength = f32::from(glitch) / 100.;
    let mut out = image.clone();
    for band in 0..4 + (strength * 14.) as u32 {
        let top = (noise(band, 11) * h as f32) as u32;
        let height = (((0.006 + noise(band, 12) * 0.04) * h as f32 * (0.6 + strength)) as u32).max(1);
        let dx = ((noise(band, 13) - 0.5) * 2. * strength * w as f32 * 0.09) as i64;
        let swap = noise(band, 14) > 0.55;
        for y in top..(top + height).min(h) {
            for x in 0..w {
                let mut color = image.get_pixel((x as i64 - dx).rem_euclid(w as i64) as u32, y).0;
                if swap {
                    color.swap(0, 2);
                }
                out.put_pixel(x, y, image::Rgba(color));
            }
        }
    }
    out
}

/// Dark lines across, like an old TV, by `scanlines` percent.
fn scanned(image: &mut RgbaImage, scanlines: u8) {
    if scanlines == 0 {
        return;
    }
    let period = (image.width() as f32 / 1600. * 3.).max(2.);
    let strength = f32::from(scanlines) / 100. * 0.55;
    for (_, y, pixel) in image.enumerate_pixels_mut() {
        let dark = (0.5 - 0.5 * (y as f32 / period * std::f32::consts::TAU).cos()) * strength;
        for channel in pixel.0.iter_mut().take(3) {
            *channel = (f32::from(*channel) * (1. - dark)).round() as u8;
        }
    }
}

/// The photo with `look` applied: blurred, recolored, turned and inverted, glowed and
/// outlined; then laid on a grid `DOT_GRID / look.pixel` cells wide, dotted and grained
/// cell by cell, and enlarged back without smoothing so each cell stays a crisp block
/// on screen; then posterized, printed in dots, split, glitched and lined. Small stills
/// grow to `width` first, so their dots and lines are not smoothed away by the window. A
/// photo that is only blurred and recolored comes out smaller, at the size its blur needs.
fn styled(image: RgbaImage, look: PhotoLook, width: u32) -> RgbaImage {
    let small = blurred_size(look, image.dimensions());
    let mut image = blurred(image, look.blur);
    if small != image.dimensions() {
        image = image::imageops::resize(&image, small.0, small.1, image::imageops::FilterType::Triangle);
    }
    let mut image = recolored(image, look.saturation, look.brightness, look.duotone, look.duo);
    turned(&mut image, look.hue, look.invert);
    let mut image = bloomed(image, look.bloom);
    outlined(&mut image, look.edges);
    let gridded = look.pixel > 1 || look.dither > 0 || look.grain > 0;
    let on_screen = look.halftone > 0 || look.scanlines > 0 || look.chroma > 0 || look.glitch > 0;
    let (w, h) = image.dimensions();
    let target = if gridded || on_screen { w.max(width) } else { w };
    let out = (target, ((h as f32 * target as f32 / w as f32).round() as u32).max(1));
    let mut image = if gridded {
        let cells_w = (DOT_GRID / u32::from(look.pixel.max(1))).max(1);
        let cells = (cells_w, ((cells_w as f32 * h as f32 / w as f32).round() as u32).max(1));
        let mut grid = image::imageops::resize(&image, cells.0, cells.1, image::imageops::FilterType::Triangle);
        dotted(&mut grid, look.dither, look.grain);
        image::imageops::resize(&grid, out.0, out.1, image::imageops::FilterType::Nearest)
    } else if out.0 != w {
        image::imageops::resize(&image, out.0, out.1, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    posterized(&mut image, look.posterize);
    let image = split_colors(halftoned(image, look.halftone), look.chroma);
    let mut image = glitched(image, look.glitch);
    scanned(&mut image, look.scanlines);
    image
}

/// The average color of a strip along each edge: bottom, top, left, right.
fn edge_colors(image: &RgbaImage) -> [u32; 4] {
    let (w, h) = image.dimensions();
    let (band_w, band_h) = ((w / 16).max(1), (h / 16).max(1));
    let average = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| {
        let (mut sum, mut count) = ([0u64; 3], 0u64);
        for y in ys.step_by(2) {
            for x in xs.clone().step_by(2) {
                let pixel = image.get_pixel(x, y).0;
                for (total, value) in sum.iter_mut().zip(pixel) {
                    *total += u64::from(value);
                }
                count += 1;
            }
        }
        let [r, g, b] = sum.map(|total| (total / count.max(1)) as u32);
        (r << 16) | (g << 8) | b
    };
    [
        average(0..w, h - band_h..h),
        average(0..w, 0..band_h),
        average(0..band_w, 0..h),
        average(w - band_w..w, 0..h),
    ]
}

/// The alpha of the fade at `toward` (0 at the far side, 1 at the faded edge), for a
/// fade reaching `size` (0..1) into the window: eased, so no line shows where it
/// starts, and solid over its last stretch.
fn fade_alpha(size: f32, toward: f32) -> f32 {
    smoothstep(1. - size, 1. - size * 0.18, toward)
}

/// How far along the fade's direction a point of the window is: 0 at the far side, 1 at
/// the edge it melts toward. `(x, y)` from the window's middle, the window `width` by
/// `height`, `degrees` like a CSS gradient's.
fn fade_toward(x: f32, y: f32, width: f32, height: f32, degrees: u16) -> f32 {
    let radians = f32::from(degrees % 360).to_radians();
    let (dx, dy) = (radians.sin(), -radians.cos());
    let reach = (width * dx.abs() + height * dy.abs()) / 2.;
    ((x * dx + y * dy) / reach.max(1.) + 1.) / 2.
}

/// The fade into `color` toward `degrees`, drawn in the window's shape
/// (`width` by `height`) so its angle looks right once the GPU stretches it over it.
pub fn fade_picture(degrees: u16, size: f32, color: u32, (width, height): (f32, f32)) -> RgbaImage {
    let [r, g, b] = [16, 8, 0].map(|shift| ((color >> shift) & 0xFF) as u8);
    let rows = ((FADE_WIDTH as f32 * height / width.max(1.)).round() as u32).clamp(16, 400);
    let image = RgbaImage::from_fn(FADE_WIDTH, rows, |px_x, px_y| {
        let x = (px_x as f32 + 0.5) / FADE_WIDTH as f32 * width - width / 2.;
        let y = (px_y as f32 + 0.5) / rows as f32 * height - height / 2.;
        let toward = fade_toward(x, y, width, height, degrees);
        image::Rgba([r, g, b, (fade_alpha(size, toward) * 255.).round() as u8])
    });
    image
}

/// Darkened corners: black, see-through in the middle.
pub fn vignette_picture() -> RgbaImage {
    let side = VIGNETTE_SIDE as f32;
    let image = RgbaImage::from_fn(VIGNETTE_SIDE, VIGNETTE_SIDE, |x, y| {
        let (dx, dy) = ((x as f32 + 0.5) / side * 2. - 1., (y as f32 + 0.5) / side * 2. - 1.);
        let alpha = smoothstep(0.35, 1.45, (dx * dx + dy * dy).sqrt()) * 0.9;
        image::Rgba([0, 0, 0, (alpha * 255.).round() as u8])
    });
    image
}

/// A photo styled for the screen, encoded for the web view: a PNG, or an animated PNG
/// (which the web view plays by itself) for an animated GIF. A look that changes nothing
/// keeps the file as it came.
pub struct Styled {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
    pub size: (u32, u32),
    /// The average color along each edge: bottom, top, left, right.
    pub edges: [u32; 4],
    pub animated: bool,
}

fn opaque(image: &RgbaImage) -> bool {
    image.as_raw().chunks_exact(4).all(|pixel| pixel[3] == 255)
}

fn without_alpha(pixels: &[u8]) -> Vec<u8> {
    pixels.chunks_exact(4).flat_map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect()
}

pub fn png(image: &RgbaImage) -> Vec<u8> {
    use image::ImageEncoder;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let mut out = Vec::new();
    let solid = opaque(image).then(|| without_alpha(image.as_raw()));
    let color = if solid.is_some() { image::ExtendedColorType::Rgb8 } else { image::ExtendedColorType::Rgba8 };
    let _ = PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Adaptive).write_image(
        solid.as_deref().unwrap_or(image.as_raw()),
        image.width(),
        image.height(),
        color,
    );
    out
}

fn shown_size(base: (u32, u32), look: PhotoLook, styled: (u32, u32)) -> (u32, u32) {
    if blurred_size(look, base) == base { styled } else { base }
}

fn untouched(look: PhotoLook) -> bool {
    let plain = PhotoLook {
        blur: 0,
        pixel: look.pixel.min(1),
        dither: 0,
        grain: 0,
        saturation: 100,
        brightness: 100,
        duotone: 0,
        duo: look.duo,
        halftone: 0,
        scanlines: 0,
        posterize: 0,
        chroma: 0,
        glitch: 0,
        edges: 0,
        bloom: 0,
        hue: 0,
        invert: 0,
    };
    look == plain
}

fn endless_gif(bytes: &[u8]) -> Option<Vec<u8>> {
    let byte = |at: usize| bytes.get(at).copied();
    let word = |at: usize| Some(u32::from(byte(at)?) | u32::from(byte(at + 1)?) << 8);
    let table = |flags: u8| if flags & 0x80 == 0 { 0 } else { 6usize << (flags & 7) };
    let skip = |mut at: usize| loop {
        match byte(at)? {
            0 => return Some(at + 1),
            size => at += usize::from(size) + 1,
        }
    };
    let (width, height) = (word(6)?, word(8)?);
    let start = 13 + table(byte(10)?);
    let (mut out, mut at, mut counted) = (bytes.to_vec(), start, false);
    loop {
        match byte(at) {
            Some(0x21) => {
                let name = bytes.get(at + 1..at + 16);
                if name == Some(b"\xFF\x0BNETSCAPE2.0\x03\x01") || name == Some(b"\xFF\x0BANIMEXTS1.0\x03\x01") {
                    out.get_mut(at + 16..at + 18)?.fill(0);
                    counted = true;
                }
                at = skip(at + 2)?;
            }
            Some(0x2C) => {
                if word(at + 1)? + word(at + 5)? > width || word(at + 3)? + word(at + 7)? > height {
                    return None;
                }
                at = skip(at + 11 + table(byte(at + 9)?))?;
            }
            Some(0x3B) | None => break,
            _ => return None,
        }
    }
    if !counted {
        out.splice(start..start, *b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00");
    }
    Some(out)
}

fn endless_webp(bytes: &[u8]) -> Option<Vec<u8>> {
    let (icc, exif) = (0x20, 0x08);
    if bytes.get(12..16)? != b"VP8X" || bytes.get(20)? & (icc | exif) != 0 {
        return None;
    }
    let mut at = 12;
    while bytes.get(at..at + 4)? != b"ANIM" {
        let size = u32::from_le_bytes(bytes.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        at = at.checked_add(8 + size + size % 2)?;
    }
    let mut out = bytes.to_vec();
    out.get_mut(at + 12..at + 14)?.fill(0);
    Some(out)
}

fn plain_png(bytes: &[u8]) -> bool {
    let (mut at, mut tuned, mut standard) = (8, false, false);
    while let Some(head) = bytes.get(at..at + 8) {
        match &head[4..] {
            b"IDAT" => return bytes[24] <= 8 && (standard || !tuned),
            b"acTL" | b"cICP" | b"iCCP" => return false,
            b"gAMA" | b"cHRM" => tuned = true,
            b"sRGB" => standard = true,
            _ => {}
        }
        at = at.saturating_add(12 + u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize);
    }
    false
}

fn plain_jpeg(bytes: &[u8]) -> bool {
    let mut at = 2;
    while let Some(&[0xFF, kind, high, low]) = bytes.get(at..at + 4) {
        if matches!(kind, 0xC0..=0xCF) && !matches!(kind, 0xC4 | 0xC8 | 0xCC) {
            return bytes.get(at + 9).is_some_and(|&channels| channels <= 3);
        }
        at += 2 + usize::from(u16::from_be_bytes([high, low]));
    }
    false
}

fn plain_photo(bytes: &[u8]) -> Option<&'static str> {
    use image::ImageDecoder;
    let mime = crate::media::sniff(bytes);
    let plain = match mime {
        "image/png" => plain_png(bytes),
        "image/jpeg" => plain_jpeg(bytes),
        "image/webp" => bytes.get(12..16)? != b"VP8X" || bytes.get(20)? & 0x02 == 0,
        _ => false,
    };
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_decoder().ok()?;
    let upright = decoder.orientation().ok()? == image::metadata::Orientation::NoTransforms;
    (plain && upright && decoder.icc_profile().ok()?.is_none()).then_some(mime)
}

/// Longest side of an animated backdrop's frames, in pixels.
const GIF_MAX: u32 = 1280;
/// Memory an animated backdrop's frames may take: past it, every other frame goes.
const GIF_BUDGET: usize = 192 << 20;

fn unreadable_gif(error: impl std::fmt::Display) -> String {
    format!("Não foi possível ler o GIF: {error}")
}

/// One frame kept in `step` (a power of two) so `count` frames of `frame` bytes fit in
/// `budget`, as halving them until they did.
fn halving_step(count: usize, frame: usize, budget: usize) -> usize {
    let mut step = 1;
    while count.div_ceil(step) > 1 && count.div_ceil(step) * frame > budget {
        step *= 2;
    }
    step
}

/// The frames (with their times in ms) packed into an animated PNG, played forever. Each
/// one after the first holds only the part that changed.
fn apng(frames: &[(RgbaImage, u32)]) -> Result<Vec<u8>, String> {
    let (w, h) = frames[0].0.dimensions();
    let mut out = Vec::new();
    let delay = |ms: u32| ms.clamp(1, u32::from(u16::MAX)) as u16;
    let solid = frames.iter().all(|(frame, _)| opaque(frame));
    let packed = |frame: &RgbaImage| if solid { without_alpha(frame.as_raw()) } else { frame.as_raw().clone() };
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(if solid { png::ColorType::Rgb } else { png::ColorType::Rgba });
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder.set_animated(frames.len() as u32, 0).map_err(unreadable_gif)?;
    encoder.set_frame_delay(delay(frames[0].1), 1000).map_err(unreadable_gif)?;
    let mut writer = encoder.write_header().map_err(unreadable_gif)?;
    writer.write_image_data(&packed(&frames[0].0)).map_err(unreadable_gif)?;
    for pair in frames.windows(2) {
        let (before, (frame, ms)) = (&pair[0].0, &pair[1]);
        let (x, y, width, height) = crate::images::changed(before, frame);
        writer.set_frame_delay(delay(*ms), 1000).map_err(unreadable_gif)?;
        writer.reset_frame_position().map_err(unreadable_gif)?;
        writer.set_frame_dimension(width, height).map_err(unreadable_gif)?;
        writer.set_frame_position(x, y).map_err(unreadable_gif)?;
        let part = image::imageops::crop_imm(frame, x, y, width, height).to_image();
        writer.write_image_data(&packed(&part)).map_err(unreadable_gif)?;
    }
    writer.finish().map_err(unreadable_gif)?;
    Ok(out)
}

/// An animated GIF or animated WebP styled with `look`, as GPUI does it: the frames are
/// `GIF_MAX` at most, one kept in as many as fit `GIF_BUDGET` (its time going to the one
/// before), each shown for its delay (10 ms or less meaning 100 ms, as in browsers). The
/// frames are styled on every core, then packed into an animated PNG. One that fits and
/// that `look` does not change plays from its own bytes.
fn load_animation(bytes: &[u8], animation: crate::images::Animation<'_>, look: PhotoLook) -> Result<Styled, String> {
    if animation.count == 0 {
        return Err("O GIF não tem quadros.".into());
    }
    let size = animation.size;
    if animation.count > 1 && size.0.max(size.1) <= GIF_MAX && untouched(look) {
        let mime = crate::media::sniff(bytes);
        let endless = if mime == "image/gif" { endless_gif(bytes) } else { endless_webp(bytes) };
        if let Some(bytes) = endless {
            let edges = edge_colors(&animation.first().map_err(unreadable_gif)?);
            return Ok(Styled { mime, bytes, size, edges, animated: true });
        }
    }
    // Every frame is shrunk to the same size.
    let (w, h) = shrunk(animation.size.0, animation.size.1, GIF_MAX);
    let step = halving_step(animation.count, w as usize * h as usize * 4, GIF_BUDGET);
    let mut frames = animation
        .read(step, crate::images::browser_ms, |image| shrink(image, GIF_MAX))
        .map_err(unreadable_gif)?;
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(frames.len()).max(1);
    let per_worker = frames.len().div_ceil(workers);
    std::thread::scope(|scope| {
        for chunk in frames.chunks_mut(per_worker) {
            scope.spawn(move || {
                for (frame, _) in chunk {
                    *frame = styled(std::mem::replace(frame, RgbaImage::new(0, 0)), look, 0);
                }
            });
        }
    });
    let size = shown_size((w, h), look, frames[0].0.dimensions());
    let edges = edge_colors(&frames[0].0);
    if frames.len() == 1 {
        return Ok(Styled { mime: "image/png", bytes: png(&frames[0].0), size, edges, animated: false });
    }
    Ok(Styled { mime: "image/png", bytes: apng(&frames)?, size, edges, animated: true })
}

/// Decodes the photo, GIF, or animated WebP `file` and styles it with `look`. Slow: run it
/// off the UI thread.
pub fn load_photo(file: &str, look: PhotoLook) -> Result<Styled, String> {
    let bytes = std::fs::read(backdrop_dir().join(file))
        .map_err(|error| format!("Não foi possível abrir o fundo: {error}"))?;
    style_photo(bytes, look)
}

fn style_photo(bytes: Vec<u8>, look: PhotoLook) -> Result<Styled, String> {
    if bytes.starts_with(b"GIF8") {
        let animation = crate::images::Animation::gif(&bytes).map_err(unreadable_gif)?;
        return load_animation(&bytes, animation, look);
    }
    if let Some(animation) = crate::images::Animation::webp(&bytes).filter(|a| a.count > 1)
        && let Ok(styled) = load_animation(&bytes, animation, look)
    {
        return Ok(styled);
    }
    let image = crate::images::load_upright(&bytes)
        .map_err(|error| format!("Não foi possível ler a foto de fundo: {error}"))?;
    let fits = image.width().max(image.height()) <= PHOTO_MAX;
    let base = shrink(image.into_rgba8(), PHOTO_MAX);
    if fits && untouched(look) && let Some(mime) = plain_photo(&bytes) {
        return Ok(Styled { mime, size: base.dimensions(), edges: edge_colors(&base), bytes, animated: false });
    }
    let full = base.dimensions();
    let rgba = styled(base, look, STYLED_WIDTH);
    Ok(Styled { mime: "image/png", size: shown_size(full, look, rgba.dimensions()), edges: edge_colors(&rgba), bytes: png(&rgba), animated: false })
}


/// A name for a kept photo: the time, and the extension it came with.
fn photo_name(extension: &str) -> String {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    format!("fundo-{stamp}.{extension}")
}

/// Keeps a copy of the photo at `source` beside the settings, once it reads as an
/// image, and returns the copy's name (`import_photo`).
#[cfg(windows)]
fn import_photo(source: &std::path::Path) -> Result<String, String> {
    image::ImageReader::open(source)
        .and_then(|reader| reader.with_guessed_format())
        .map_err(|error| error.to_string())
        .and_then(|reader| reader.into_dimensions().map_err(|error| error.to_string()))
        .map_err(|error| format!("Esse arquivo não é uma imagem que o Telinha lê: {error}"))?;
    let extension = source
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "png".into());
    let name = photo_name(&extension);
    let dir = backdrop_dir();
    std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::copy(source, dir.join(&name)))
        .map_err(|error| format!("Não foi possível guardar a foto: {error}"))?;
    Ok(name)
}

/// Keeps the photo in `bytes` beside the settings, once it reads as an image, and
/// returns its name. `extension` is the file's own (a GIF must stay one to animate); when
/// it is missing or odd, the picture's format names it.
fn import_bytes(bytes: &[u8], extension: &str) -> Result<String, String> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())
        .and_then(|reader| {
            let format = reader.format();
            reader.into_dimensions().map(|_| format).map_err(|error| error.to_string())
        })
        .map_err(|error| format!("Esse arquivo não é uma imagem que o Telinha lê: {error}"))?;
    let extension = extension.trim_start_matches('.').to_ascii_lowercase();
    let extension = if ["png", "jpg", "jpeg", "jfif", "webp", "gif", "bmp", "tif", "tiff", "ico"].contains(&extension.as_str())
    {
        extension
    } else {
        reader.and_then(|format| format.extensions_str().first().copied()).unwrap_or("png").to_string()
    };
    let name = photo_name(&extension);
    let dir = backdrop_dir();
    std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(dir.join(&name), bytes))
        .map_err(|error| format!("Não foi possível guardar a foto: {error}"))?;
    Ok(name)
}

/// Picks a photo or GIF for the backdrop and keeps a copy of it (`choose_photo`); `None`
/// when cancelled. The phone has no file dialog: it uses `backdrop_import_bytes`.
#[tauri::command]
pub async fn backdrop_choose(app: tauri::AppHandle) -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        let parent = crate::dialog::parent(&app);
        tauri::async_runtime::spawn_blocking(move || {
            let Some(path) =
                crate::dialog::open(parent, "Escolher foto ou GIF de fundo", &[crate::dialog::PICTURES], false)?
                    .into_iter()
                    .next()
            else {
                return Ok(None);
            };
            import_photo(&path).map(Some)
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        Err(crate::commands::NOT_ON_PHONE.into())
    }
}

/// The same as `backdrop_choose` for a picture the web view already has the bytes of
/// (an `<input type=file>`): the raw bytes are the body, the file's name (or just its
/// extension, like `jpg`; ASCII only, so percent-encode it) the `x-name` header. Returns
/// the kept copy's name, as `backdrop_choose` does.
#[tauri::command]
pub async fn backdrop_import_bytes(request: tauri::ipc::Request<'_>) -> Result<String, String> {
    let name = request
        .headers()
        .get("x-name")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_string();
    let Some(bytes) = crate::commands::body_bytes(&request) else {
        return Err("imagem inválida".into());
    };
    tauri::async_runtime::spawn_blocking(move || import_bytes(&bytes, &name)).await.map_err(|e| e.to_string())?
}

/// Downloads a GIF (or animated WebP) from Klipy (`link`) and saves a local backdrop copy.
#[tauri::command]
pub async fn backdrop_fetch_gif(link: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = sealscreen_cloud::media::fetch_gif(&link).map_err(|e| format!("{e:#}"))?;
        let ext = if bytes.starts_with(b"GIF8") {
            "gif"
        } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            "webp"
        } else {
            ""
        };
        import_bytes(&bytes, ext)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Deletes the copy of a photo that is no longer the backdrop.
#[tauri::command]
pub fn backdrop_forget(store: tauri::State<'_, std::sync::Arc<crate::media::Store>>, file: String) {
    crate::commands::forget_photo(&store, &file);
    if !file.contains(['/', '\\']) && !file.contains("..") {
        let _ = std::fs::remove_file(backdrop_dir().join(file));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_pack_into_an_animated_png() {
        use image::AnimationDecoder;
        let frames = vec![
            (RgbaImage::from_pixel(4, 3, image::Rgba([255, 0, 0, 255])), 100),
            (RgbaImage::from_pixel(4, 3, image::Rgba([0, 0, 255, 255])), 250),
        ];
        let bytes = apng(&frames).unwrap();
        let decoder = image::codecs::png::PngDecoder::new(std::io::Cursor::new(&bytes)).unwrap();
        assert!(decoder.is_apng().unwrap());
        let read: Vec<_> = decoder.apng().unwrap().into_frames().collect::<Result<_, _>>().unwrap();
        assert_eq!(read.len(), 2);
        let (n, d) = read[1].delay().numer_denom_ms();
        assert_eq!(n / d, 250);
        assert_eq!(read[1].buffer().get_pixel(0, 0).0, [0, 0, 255, 255]);
    }

    #[test]
    fn frames_with_only_what_changed_play_the_same() {
        let clear = |frame: &RgbaImage| {
            let mut frame = frame.clone();
            frame.pixels_mut().filter(|pixel| pixel.0[0] == 240).for_each(|pixel| pixel.0 = [9, 8, 7, 100]);
            frame
        };
        let mut frames: Vec<_> = (0..8).map(|step| (scene(160, 60, step), 40 + step * 10)).collect();
        frames.push(frames[7].clone());
        let see_through: Vec<_> = frames.iter().map(|(frame, ms)| (clear(frame), *ms)).collect();
        for frames in [frames, see_through] {
            let bytes = apng(&frames).unwrap();
            let packed = Styled { mime: "image/png", bytes, size: (160, 60), edges: [0; 4], animated: true };
            assert!(played(&packed) == frames);
        }
        let photo = scene(90, 40, 2);
        assert_eq!(image::load_from_memory(&png(&photo)).unwrap(), image::DynamicImage::ImageRgba8(photo).into_rgb8().into());
    }

    fn plain() -> PhotoLook {
        PhotoLook { blur: 0, pixel: 1, dither: 0, grain: 0, saturation: 100, brightness: 100, duotone: 0, duo: [0, 0], halftone: 0, scanlines: 0, posterize: 0, chroma: 0, glitch: 0, edges: 0, bloom: 0, hue: 0, invert: 0 }
    }

    fn scene(w: u32, h: u32, step: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| {
            let ball = (x as i32 - 20 - step as i32 * 7).pow(2) + (y as i32 - 24).pow(2) < 144;
            if ball { image::Rgba([240, 200, 40, 255]) } else { image::Rgba([(x / 8 * 8) as u8, (y / 8 * 8) as u8, 90, 255]) }
        })
    }

    fn gif_of(frames: &[RgbaImage], repeat: Option<image::codecs::gif::Repeat>) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
        if let Some(repeat) = repeat {
            encoder.set_repeat(repeat).unwrap();
        }
        let delay = image::Delay::from_numer_denom_ms(70, 1);
        encoder.encode_frames(frames.iter().map(|frame| image::Frame::from_parts(frame.clone(), 0, 0, delay))).unwrap();
        drop(encoder);
        bytes
    }

    fn played(styled: &Styled) -> Vec<(RgbaImage, u32)> {
        use crate::images::{Animation, browser_ms};
        use image::AnimationDecoder;
        if styled.mime == "image/gif" {
            return Animation::gif(&styled.bytes).unwrap().read(1, browser_ms, |frame| frame).unwrap();
        }
        let decoder = image::codecs::png::PngDecoder::new(std::io::Cursor::new(&styled.bytes)).unwrap();
        let frames = decoder.apng().unwrap().into_frames().map(Result::unwrap);
        frames.map(|frame| (browser_ms(frame.delay()), frame.into_buffer())).map(|(ms, frame)| (frame, ms)).collect()
    }

    #[test]
    fn an_untouched_gif_plays_from_its_own_bytes_forever() {
        use image::codecs::gif::Repeat;
        let frames: Vec<_> = (0..6).map(|step| scene(120, 48, step)).collect();
        for repeat in [None, Some(Repeat::Finite(3)), Some(Repeat::Infinite)] {
            let gif = gif_of(&frames, repeat);
            let kept = style_photo(gif.clone(), plain()).unwrap();
            let read = crate::images::Animation::gif(&gif).unwrap().read(1, crate::images::browser_ms, |frame| frame).unwrap();
            let edges = edge_colors(&read[0].0);
            let packed = Styled { mime: "image/png", bytes: apng(&read).unwrap(), size: (120, 48), edges, animated: true };
            assert_eq!((kept.mime, kept.size, kept.edges, kept.animated), ("image/gif", packed.size, packed.edges, true));
            assert_eq!(played(&kept), played(&packed));
            let decoder = gif::DecodeOptions::new().read_info(std::io::Cursor::new(&kept.bytes)).unwrap();
            assert_eq!(decoder.repeat(), gif::Repeat::Infinite);
        }
        assert!(endless_gif(b"GIF89a").is_none());
        assert_eq!(style_photo(gif_of(&frames, None), PhotoLook { invert: 100, ..plain() }).unwrap().mime, "image/png");
    }

    #[test]
    fn an_untouched_animated_webp_only_loses_its_loop_count() {
        let chunk = |name: &[u8], data: &[u8]| [name, &(data.len() as u32).to_le_bytes(), data].concat();
        let body = |flags: u8| [b"WEBP".to_vec(), chunk(b"VP8X", &[flags, 0, 0, 0, 9, 0, 0, 9, 0, 0]), chunk(b"ANIM", &[1, 2, 3, 4, 5, 0]), chunk(b"ANMF", &[7; 8])].concat();
        let file = |flags: u8| chunk(b"RIFF", &body(flags));
        let (before, after) = (file(0x02), endless_webp(&file(0x02)).unwrap());
        let changed: Vec<_> = (0..before.len()).filter(|&at| before[at] != after[at]).collect();
        assert_eq!((before.len(), changed), (after.len(), vec![42]));
        assert_eq!(after[42..44], [0, 0]);
        assert!(endless_webp(&file(0x02 | 0x20)).is_none() && endless_webp(&file(0x02 | 0x08)).is_none());
    }

    #[test]
    fn an_untouched_photo_keeps_its_file() {
        let photo = scene(200, 100, 3);
        let bytes = png(&photo);
        let kept = style_photo(bytes.clone(), plain()).unwrap();
        assert_eq!((kept.mime, kept.size, kept.edges, kept.animated), ("image/png", (200, 100), edge_colors(&photo), false));
        assert_eq!(kept.bytes, bytes);
        let mut jpeg = Vec::new();
        image::DynamicImage::ImageRgba8(photo.clone()).into_rgb8().write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg).unwrap();
        assert_eq!(style_photo(jpeg.clone(), plain()).unwrap().bytes, jpeg);
        assert_eq!(style_photo(jpeg, PhotoLook { hue: 10, ..plain() }).unwrap().mime, "image/png");
        let animated = apng(&[(photo.clone(), 50), (scene(200, 100, 4), 50)]).unwrap();
        let still = style_photo(animated, plain()).unwrap();
        assert_eq!(image::load_from_memory(&still.bytes).unwrap().into_rgba8(), photo);
        assert!(!image::codecs::png::PngDecoder::new(std::io::Cursor::new(&still.bytes)).unwrap().is_apng().unwrap());
        let mut tuned = bytes.clone();
        tuned.splice(33..33, *b"\x00\x00\x00\x04gAMA\x00\x00\xB1\x8F\x0B\xFC\x61\x05");
        assert!(plain_png(&bytes) && !plain_png(&tuned));
    }

    fn full_size(image: RgbaImage, look: PhotoLook) -> RgbaImage {
        recolored(blurred(image, look.blur), look.saturation, look.brightness, look.duotone, look.duo)
    }

    #[test]
    fn a_large_photo_blurred_in_bands_is_the_same() {
        let picture = RgbaImage::from_fn(1500, 900, |x, y| image::Rgba([(x * y % 251) as u8, if (x / 60 + y / 40) % 2 == 0 { 255 } else { 0 }, (y % 256) as u8, 255]));
        for sigma in [2., 9.4, 31.] {
            assert!(fast_blur(&picture, sigma) == image::imageops::fast_blur(&picture, sigma), "{sigma}");
        }
    }

    #[test]
    fn a_blurred_photo_kept_small_looks_the_same() {
        use image::imageops::{FilterType, resize};
        let look = |blur: u8| PhotoLook { blur, saturation: 70, brightness: 60, duotone: 30, duo: [0x101830, 0xE0F0FF], ..plain() };
        let mut saved = Vec::new();
        for (blur, w, h) in [(12, 1280, 720), (25, 1280, 720), (50, 960, 540), (50, 498, 280), (100, 1280, 720)] {
            let picture = RgbaImage::from_fn(w, h, |x, y| {
                let square = (x / 90 + y / 70) % 2 == 0;
                let line = x % 160 < 6 || (y > h / 2 && y < h / 2 + 9);
                if line { image::Rgba([255, 255, 255, 255]) } else if square { image::Rgba([230, 30, (x % 256) as u8, 255]) } else { image::Rgba([10, (y % 256) as u8, 200, 255]) }
            });
            let small = styled(picture.clone(), look(blur), 0);
            let reference = full_size(picture, look(blur));
            assert!(small.width() < w * 4 / 5, "{blur} at {w}");
            assert_eq!(shown_size((w, h), look(blur), small.dimensions()), (w, h));
            for (a, b) in edge_colors(&small).into_iter().zip(edge_colors(&reference)) {
                assert!([16, 8, 0].iter().all(|shift| ((a >> shift & 0xFF) as i32 - (b >> shift & 0xFF) as i32).abs() <= 2));
            }
            let shown = resize(&small, w, h, FilterType::Triangle);
            let mut gaps: Vec<u8> = shown.as_raw().iter().zip(reference.as_raw()).map(|(a, b)| a.abs_diff(*b)).collect();
            gaps.sort_unstable();
            let (most, nearly) = (gaps[gaps.len() - 1], gaps[gaps.len() * 999 / 1000]);
            assert!(most <= 3 && nearly <= 1, "{blur} at {w}: {most} at most, {nearly} for nearly all");
            saved.push(w * h / (small.width() * small.height()));
        }
        assert!(saved[0] >= 2 && saved[1] >= 9 && saved[4] >= 100, "{saved:?}");
        for other in [PhotoLook { grain: 5, ..look(50) }, PhotoLook { saturation: 130, ..look(50) }, PhotoLook { hue: 4, ..look(50) }, look(0), look(4)] {
            assert_eq!(blurred_size(other, (1280, 720)), (1280, 720));
        }
    }

    #[test]
    fn frames_are_dropped_to_fit_the_budget() {
        assert_eq!(halving_step(10, 100, 1000), 1);
        assert_eq!(halving_step(100, 100, 1000), 16);
        assert_eq!(halving_step(1, 10_000, 1), 1);
    }
}
