//! What lies behind the app's glass: the theme's gradient, or a photo the user picked.
//!
//! Every surface is the theme's color at the glass opacity (`Palette::glass`), so
//! whatever is drawn back here shows through all of them: darkened in Escuro and OLED,
//! lightened in Claro, tinted by the theme, and as much as the glass lets through.
//!
//! A photo can be styled: its pixels are blurred, recolored, enlarged, dotted (ordered
//! dithering, like pixel art), grained, printed in comic dots, outlined, glowed, split,
//! glitched and lined like an old TV once, off the UI thread; over it, the window fades
//! into a color toward any side and darkens in the corners, and the photo can drift
//! against the mouse. A look can be saved under a name and picked again later.

use crate::SealScreenApp;
use crate::assets::{Picture, Reel, shrink};
use crate::ui::anim::{ease_out_cubic, smoothstep};
use crate::ui::settings::SliderKind;
use crate::ui::theme::{Palette, PhotoBackdrop, SavedPhotoStyle, Theme, ThemeGradient, backdrop_dir, mix};
use crate::ui::toast::ToastKind;
use gpui::{Context, PathPromptOptions, Pixels, RenderImage, Size, div, prelude::*, px, rgb};
use image::RgbaImage;
use std::{path::Path, sync::Arc, thread};

/// A gradient as it is painted: its colors in the mode shown and where it goes.
#[derive(Clone, Copy, PartialEq)]
pub struct GradientPaint {
    pub colors: [u32; 2],
    pub angle: f32,
    pub start: f32,
    pub end: f32,
    pub strength: f32,
}

impl GradientPaint {
    pub fn of(gradient: &ThemeGradient, mode: Theme) -> Self {
        Self {
            colors: gradient.colors(mode),
            angle: gradient.angle,
            start: gradient.start,
            end: gradient.end,
            strength: gradient.strength,
        }
    }

    /// The gradient filling its parent.
    pub fn fill(self) -> gpui::Div {
        div().absolute().inset_0().opacity(self.strength).bg(gpui::linear_gradient(
            self.angle,
            gpui::linear_color_stop(rgb(self.colors[0]), self.start),
            gpui::linear_color_stop(rgb(self.colors[1]), self.end),
        ))
    }
}

/// What is done to a photo's pixels (the fade, the vignette and the drift are drawn
/// over it, live).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhotoLook {
    pub blur: u8,
    pub pixel: u8,
    pub dither: u8,
    pub grain: u8,
    pub saturation: u8,
    pub brightness: u8,
    /// Duotone strength, and its dark and light colors (the theme's, while it is on).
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

impl PhotoLook {
    pub fn of(backdrop: &PhotoBackdrop, p: Palette) -> Self {
        Self {
            blur: backdrop.blur,
            pixel: backdrop.pixel,
            dither: backdrop.dither,
            grain: backdrop.grain,
            saturation: backdrop.saturation,
            brightness: backdrop.brightness,
            duotone: backdrop.duotone,
            // Only a duotone depends on the theme: nothing else is redone when it changes.
            duo: if backdrop.duotone > 0 { [mix(p.base, 0x000000, 0.35), mix(p.accent, 0xFFFFFF, 0.15)] } else { [0, 0] },
            halftone: backdrop.halftone,
            scanlines: backdrop.scanlines,
            posterize: backdrop.posterize,
            chroma: backdrop.chroma,
            glitch: backdrop.glitch,
            edges: backdrop.edges,
            bloom: backdrop.bloom,
            hue: backdrop.hue,
            invert: backdrop.invert,
        }
    }
}

/// A photo decoded and styled for the screen.
pub struct Decoded {
    pub image: Picture,
    /// Its size in pixels.
    pub size: (f32, f32),
    /// The average color along each edge (bottom, top, left, right), for a fade that
    /// melts into the image's own color.
    pub edges: [u32; 4],
    /// A still as decoded, before its look, so a new look skips reading the file.
    pub base: Option<Arc<RgbaImage>>,
}

/// A photo on screen.
pub struct LoadedPhoto {
    pub file: String,
    /// The look it was styled with.
    pub look: PhotoLook,
    pub image: Picture,
    pub size: (f32, f32),
    pub edges: [u32; 4],
    pub base: Option<Arc<RgbaImage>>,
}

/// Longest side a photo is kept at, in pixels: enough for a large window.
const PHOTO_MAX: u32 = 2560;

/// Longest side of an animated backdrop's frames, in pixels.
const GIF_MAX: u32 = 1280;
/// Memory an animated backdrop's frames may take: past it, every other frame goes.
const GIF_BUDGET: usize = 192 << 20;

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

/// Blurs by `blur` points, as if the picture spanned a window 1600 points wide.
fn blurred(image: RgbaImage, blur: u8) -> RgbaImage {
    if blur == 0 {
        return image;
    }
    let sigma = f32::from(blur) * image.width() as f32 / 1600.;
    image::imageops::fast_blur(&image, sigma.max(0.5))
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
    let glow = image::imageops::fast_blur(&bright, (image.width() as f32 / 1600. * 18.).max(2.));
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
/// grow to `width` first, so their dots and lines are not smoothed away by the window.
fn styled(image: RgbaImage, look: PhotoLook, width: u32) -> RgbaImage {
    let mut image = recolored(blurred(image, look.blur), look.saturation, look.brightness, look.duotone, look.duo);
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

fn unreadable_gif(error: anyhow::Error) -> String {
    format!("Não foi possível ler o GIF: {error}")
}

/// An animated GIF opened to be read a frame at a time (so a long one never has all its
/// full-size frames in memory at once), with one frame kept in how many: past
/// `GIF_BUDGET`, every other frame is dropped (its time going to the one before), as
/// many times as it takes. Its frames are `GIF_MAX` at most, and show for their delay
/// (10 ms or less meaning 100 ms, as in browsers).
fn open_gif(bytes: &[u8]) -> Result<(crate::assets::Animation<'_>, usize), String> {
    let animation = crate::assets::Animation::gif(bytes).map_err(unreadable_gif)?;
    if animation.count == 0 {
        return Err("O GIF não tem quadros.".into());
    }
    // Every frame is shrunk to the same size.
    let (w, h) = crate::assets::shrunk(animation.size.0, animation.size.1, GIF_MAX);
    let step = halving_step(animation.count, w as usize * h as usize * 4, GIF_BUDGET);
    Ok((animation, step))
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

/// Decodes the photo or GIF `file` for the screen, styled with `look` (from `base`,
/// the still already decoded, when given). Slow: run it off the UI thread.
pub fn load_photo(file: &str, look: PhotoLook, base: Option<Arc<RgbaImage>>) -> Result<Decoded, String> {
    if let Some(base) = base {
        let rgba = styled((*base).clone(), look, STYLED_WIDTH);
        let (size, edges) = ((rgba.width() as f32, rgba.height() as f32), edge_colors(&rgba));
        return Ok(Decoded { image: Picture::Whole(crate::assets::render_image(rgba)), size, edges, base: Some(base) });
    }
    let bytes = std::fs::read(backdrop_dir().join(file))
        .map_err(|error| format!("Não foi possível abrir o fundo: {error}"))?;
    if bytes.starts_with(b"GIF8") {
        let (animation, step) = open_gif(&bytes)?;
        let (w, h) = crate::assets::shrunk(animation.size.0, animation.size.1, GIF_MAX);
        // Styled as they are read; a large one is packed as well (see `Reel`).
        let mut edges = None;
        let mut style = |image: RgbaImage| {
            let image = styled(shrink(image, GIF_MAX), look, 0);
            edges.get_or_insert_with(|| edge_colors(&image));
            image
        };
        let image = if Reel::worth_it(animation.count.div_ceil(step), w, h) {
            let frames = animation.read(step, crate::assets::browser_ms, |image| Reel::pack(style(image)));
            Picture::Reel(frames.and_then(Reel::new).map_err(unreadable_gif)?)
        } else {
            let frames = animation.read(step, crate::assets::browser_ms, style).map_err(unreadable_gif)?;
            Picture::Whole(crate::assets::render_timed(frames))
        };
        let (w, h) = image.size();
        return Ok(Decoded { image, size: (w as f32, h as f32), edges: edges.unwrap_or_default(), base: None });
    }
    let image = image::load_from_memory(&bytes)
        .map_err(|error| format!("Não foi possível ler a foto de fundo: {error}"))?;
    let base = Arc::new(shrink(image.into_rgba8(), PHOTO_MAX));
    let rgba = styled((*base).clone(), look, STYLED_WIDTH);
    let size = (rgba.width() as f32, rgba.height() as f32);
    let edges = edge_colors(&rgba);
    Ok(Decoded { image: Picture::Whole(crate::assets::render_image(rgba)), size, edges, base: Some(base) })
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
fn fade_picture(degrees: u16, size: f32, color: u32, (width, height): (f32, f32)) -> Arc<RenderImage> {
    let [r, g, b] = [16, 8, 0].map(|shift| ((color >> shift) & 0xFF) as u8);
    let rows = ((FADE_WIDTH as f32 * height / width.max(1.)).round() as u32).clamp(16, 400);
    let image = RgbaImage::from_fn(FADE_WIDTH, rows, |px_x, px_y| {
        let x = (px_x as f32 + 0.5) / FADE_WIDTH as f32 * width - width / 2.;
        let y = (px_y as f32 + 0.5) / rows as f32 * height - height / 2.;
        let toward = fade_toward(x, y, width, height, degrees);
        image::Rgba([r, g, b, (fade_alpha(size, toward) * 255.).round() as u8])
    });
    crate::assets::render_image(image)
}

/// Darkened corners: black, see-through in the middle.
fn vignette_picture() -> Arc<RenderImage> {
    let side = VIGNETTE_SIDE as f32;
    let image = RgbaImage::from_fn(VIGNETTE_SIDE, VIGNETTE_SIDE, |x, y| {
        let (dx, dy) = ((x as f32 + 0.5) / side * 2. - 1., (y as f32 + 0.5) / side * 2. - 1.);
        let alpha = smoothstep(0.35, 1.45, (dx * dx + dy * dy).sqrt()) * 0.9;
        image::Rgba([0, 0, 0, (alpha * 255.).round() as u8])
    });
    crate::assets::render_image(image)
}

/// Keeps a copy of the photo at `source` beside the settings, once it reads as an
/// image, and returns the copy's name.
fn import_photo(source: &Path) -> Result<String, String> {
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
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let name = format!("fundo-{stamp}.{extension}");
    let dir = backdrop_dir();
    std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::copy(source, dir.join(&name)))
        .map_err(|error| format!("Não foi possível guardar a foto: {error}"))?;
    Ok(name)
}

/// The fade's angle, reach and color, and the window's shape (width/height, in
/// hundredths), to know when to draw it again.
type FadeKey = (u16, u8, u32, u32);

/// The pictures laid over a photo backdrop.
#[derive(Default)]
pub struct Overlays {
    fade: Option<(FadeKey, Arc<RenderImage>)>,
    vignette: Option<Arc<RenderImage>>,
}

impl SealScreenApp {
    /// The theme's gradient as it shows now: the draft's while the theme is edited.
    pub(crate) fn chosen_gradient(&self) -> Option<GradientPaint> {
        if self.settings_open && self.appearance_editor.editing {
            return self
                .draft_gradient()
                .map(|g| GradientPaint::of(&g, self.appearance_editor.mode));
        }
        self.settings
            .design
            .as_ref()
            .and_then(|design| design.gradient.as_ref())
            .map(|g| GradientPaint::of(g, self.settings.theme))
    }

    /// The image's own color along the edge the photo fades toward (the nearest one).
    pub(crate) fn photo_edge_color(&self) -> Option<u32> {
        let backdrop = self.settings.backdrop.as_ref()?;
        // Edges are kept bottom, top, left, right.
        let edge = match (backdrop.fade_degrees().unwrap_or(180) + 45) % 360 / 90 {
            0 => 1,
            1 => 3,
            2 => 0,
            _ => 2,
        };
        self.photo
            .as_ref()
            .filter(|photo| photo.file == backdrop.file)
            .map(|photo| photo.edges[edge])
    }

    /// Starts decoding the photo the settings name, unless it is shown or on its way,
    /// and draws the pictures laid over it.
    pub(crate) fn sync_photo(&mut self) {
        self.sync_overlays();
        let palette = self.palette();
        let wanted = self.settings.backdrop.as_ref().map(|b| (b.file.clone(), PhotoLook::of(b, palette)));
        let shown = self.photo.as_ref().map(|p| (p.file.clone(), p.look));
        if wanted == shown || self.photo_loading.is_some() {
            return;
        }
        let Some((file, look)) = wanted else {
            if let Some(photo) = self.photo.take() {
                self.stale_images.extend(photo.image.images());
            }
            return;
        };
        // A still is styled again as its sliders move (one at a time, the latest look
        // next), from its decoded copy. Every frame of a GIF waits for the slider to be
        // let go.
        let same = self.photo.as_ref().filter(|photo| photo.file == file);
        if same.is_some_and(|photo| photo.image.animated()) && self.slider_drag.is_some_and(SliderKind::restyles_photo) {
            return;
        }
        let base = same.and_then(|photo| photo.base.clone());
        self.photo_loading = Some((file.clone(), look));
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = load_photo(&file, look, base);
            let _ = tx.send(crate::Message::PhotoLoaded { file, look, result });
        });
    }

    /// Keeps a still photo as decoded (`base`, as large as the styled copy on screen) only
    /// while Configurações → Fundo is open, where the sliders restyle it from there; when
    /// the page opens, it is decoded again in the background (styled as it is, it comes
    /// back the same) before a slider is reached for.
    pub(crate) fn tend_photo_base(&mut self) {
        let editing = self.settings_open && self.settings_page == crate::ui::settings::Page::Background;
        let Some(photo) = self.photo.as_mut() else { return };
        if !editing {
            photo.base = None;
            return;
        }
        if photo.base.is_some() || photo.image.animated() || self.photo_loading.is_some() {
            return;
        }
        let (file, look) = (photo.file.clone(), photo.look);
        self.photo_loading = Some((file.clone(), look));
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = load_photo(&file, look, None);
            let _ = tx.send(crate::Message::PhotoLoaded { file, look, result });
        });
    }

    /// (bytes, pictures) the backdrop holds decoded: the photo, its original, the fade
    /// and the vignette, for `TELINHA_STATS`.
    pub(crate) fn backdrop_bytes(&self) -> (usize, usize) {
        let overlays = self.overlays.fade.iter().map(|(_, image)| image).chain(&self.overlays.vignette);
        let (bytes, count) = overlays.fold((0, 0), |(bytes, count), image| (bytes + crate::assets::image_bytes(image), count + 1));
        let Some(photo) = &self.photo else { return (bytes, count) };
        let base = photo.base.as_ref().map_or(0, |base| base.len());
        (bytes + photo.image.bytes() + base, count + 1 + usize::from(base > 0))
    }

    /// Draws the fade again when its angle, reach or color (or the window's shape)
    /// changed, and the vignette once it is first needed.
    fn sync_overlays(&mut self) {
        let backdrop = self.settings.backdrop.as_ref();
        let (width, height) = (self.viewport_w.max(1.), self.viewport_h.max(1.));
        let shape = (width / height * 100.).round() as u32;
        let key = backdrop.and_then(|b| {
            let degrees = b.fade_degrees()?;
            let color = b.fade_color.or_else(|| self.photo_edge_color())?;
            Some((degrees, b.fade_size, color, shape))
        });
        if self.overlays.fade.as_ref().map(|(key, _)| *key) != key {
            if let Some((_, old)) = self.overlays.fade.take() {
                self.stale_images.push(old);
            }
            self.overlays.fade = key.map(|key @ (degrees, size, color, _)| {
                (key, fade_picture(degrees, f32::from(size) / 100., color, (width, height)))
            });
        }
        if backdrop.is_some_and(|b| b.vignette > 0) && self.overlays.vignette.is_none() {
            self.overlays.vignette = Some(vignette_picture());
        }
    }

    pub(crate) fn photo_loaded(&mut self, file: String, look: PhotoLook, result: Result<Decoded, String>) {
        self.photo_loading = None;
        match result {
            Ok(Decoded { image, size, edges, base }) => {
                // A new photo fades in; a new look of the same one just swaps.
                if self.photo.as_ref().is_none_or(|photo| photo.file != file) {
                    self.photo_fade = 0.;
                }
                if let Some(old) = self.photo.replace(LoadedPhoto { file, look, image, size, edges, base }) {
                    self.stale_images.extend(old.image.images());
                }
            }
            Err(error) => {
                if self.settings.backdrop.as_ref().is_some_and(|b| b.file == file) {
                    self.settings.backdrop = None;
                    self.settings.save();
                }
                self.toast(ToastKind::Error, error);
            }
        }
    }

    pub(crate) fn choose_photo(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Escolher foto ou GIF de fundo".into()),
        });
        let tx = self.tx.clone();
        cx.spawn(async move |_, _| {
            if let Ok(Ok(Some(paths))) = picker.await {
                let path = paths[0].clone();
                thread::spawn(move || {
                    let _ = tx.send(crate::Message::PhotoChosen(import_photo(&path)));
                });
            }
        })
        .detach();
    }

    pub(crate) fn photo_chosen(&mut self, result: Result<String, String>) {
        match result {
            Ok(file) => {
                self.forget_photo_file();
                // A new picture keeps the look chosen for the last one, and starts framed
                // in the middle.
                let backdrop = match self.settings.backdrop.take() {
                    Some(old) => PhotoBackdrop { file: file.clone(), x: 50, y: 50, zoom: 100, ..old },
                    None => PhotoBackdrop::new(file),
                };
                self.settings.backdrop = Some(backdrop);
                self.settings.save();
            }
            Err(error) => self.toast(ToastKind::Error, error),
        }
    }

    pub(crate) fn remove_photo(&mut self) {
        self.forget_photo_file();
        self.settings.backdrop = None;
        self.settings.save();
    }

    /// Deletes the copy of the current photo.
    fn forget_photo_file(&self) {
        if let Some(backdrop) = &self.settings.backdrop {
            let _ = std::fs::remove_file(backdrop_dir().join(&backdrop.file));
        }
    }

    /// The photo as it is ("Original"): every effect off, its framing, blur, strength and
    /// drift kept.
    pub(crate) fn apply_original_style(&mut self) {
        let Some(backdrop) = &mut self.settings.backdrop else { return };
        backdrop.clear_effects();
        self.settings.save();
    }

    /// Gives the photo the look saved as `photo_styles[index]`, keeping its framing.
    pub(crate) fn apply_saved_style(&mut self, index: usize) {
        let Some(saved) = self.settings.photo_styles.get(index).cloned() else { return };
        let Some(backdrop) = &mut self.settings.backdrop else { return };
        *backdrop = PhotoBackdrop { saved_style: Some(saved.name), ..backdrop.with_look(&saved.look) };
        self.settings.save();
    }

    /// Saves the photo's current look under the name typed (replacing a style of the
    /// same name), on this computer.
    pub(crate) fn save_photo_style(&mut self) {
        let Some(backdrop) = &mut self.settings.backdrop else { return };
        let typed = self.style_name.trim().to_string();
        let name = if typed.is_empty() {
            format!("Meu estilo {}", self.settings.photo_styles.len() + 1)
        } else {
            typed
        };
        let look = backdrop.with_look(backdrop);
        backdrop.saved_style = Some(name.clone());
        let styles = &mut self.settings.photo_styles;
        match styles.iter_mut().find(|style| style.name == name) {
            Some(style) => style.look = look,
            None => styles.push(SavedPhotoStyle { name: name.clone(), look }),
        }
        self.settings.save();
        self.style_naming = false;
        self.style_name.clear();
        self.set_field(self.idle_field());
        self.toast(ToastKind::Success, format!("Estilo “{name}” salvo neste computador."));
    }

    /// Deletes the saved style `photo_styles[index]`.
    pub(crate) fn delete_photo_style(&mut self, index: usize) {
        if index >= self.settings.photo_styles.len() {
            return;
        }
        let gone = self.settings.photo_styles.remove(index);
        if let Some(backdrop) = &mut self.settings.backdrop
            && backdrop.saved_style.as_deref() == Some(gone.name.as_str())
        {
            backdrop.saved_style = None;
        }
        self.settings.save();
        self.toast(ToastKind::Info, format!("Estilo “{}” apagado.", gone.name));
    }

    /// The style the photo has: `None` for "Original", `Some(i)` for the saved style
    /// `photo_styles[i]`, with whether its settings were changed since; `Err` when it
    /// matches neither.
    pub(crate) fn photo_style(&self) -> Result<Option<(usize, bool)>, ()> {
        let Some(b) = self.settings.backdrop.as_ref() else { return Err(()) };
        let saved = b
            .saved_style
            .as_deref()
            .and_then(|name| self.settings.photo_styles.iter().position(|style| style.name == name));
        match saved {
            Some(index) => Ok(Some((index, !b.same_look(&self.settings.photo_styles[index].look)))),
            None if b.plain() => Ok(None),
            None => Err(()),
        }
    }

    /// Follows the mouse for the photo's drift; true when it moved enough to redraw.
    pub(crate) fn track_parallax(&mut self, x: f32, y: f32, viewport: Size<Pixels>) -> bool {
        if !self.settings.backdrop.as_ref().is_some_and(|b| b.parallax) {
            return false;
        }
        // Where the mouse is, -1 to 1 across the window.
        let target = (
            (x / f32::from(viewport.width).max(1.) * 2. - 1.).clamp(-1., 1.),
            (y / f32::from(viewport.height).max(1.) * 2. - 1.).clamp(-1., 1.),
        );
        let moved = (target.0 - self.parallax_target.0).abs() + (target.1 - self.parallax_target.1).abs() > 0.004;
        if moved {
            self.parallax_target = target;
        }
        moved
    }

    /// The layer behind everything, filling the window: the photo (covering it, framed
    /// as set, with its fade and vignette), else the theme's `gradient`. The gradient
    /// also shows while a new photo fades in over it.
    pub(crate) fn backdrop_view(
        &self,
        gradient: Option<GradientPaint>,
        viewport: Size<Pixels>,
    ) -> Option<gpui::Div> {
        let photo = self
            .settings
            .backdrop
            .as_ref()
            .zip(self.photo.as_ref())
            .filter(|(backdrop, photo)| backdrop.file == photo.file);
        if photo.is_none() && gradient.is_none() {
            return None;
        }
        let fade = ease_out_cubic(self.photo_fade);
        let layer = div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .children(gradient.filter(|_| photo.is_none() || fade < 1.).map(GradientPaint::fill));
        Some(match photo {
            Some((backdrop, photo)) => {
                let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
                let (photo_w, photo_h) = photo.size;
                // Drifting needs room to drift into: the photo grows a little.
                let drift = if backdrop.parallax { PARALLAX_MAX * f32::from(backdrop.parallax_amount.min(100)) / 100. } else { 0. };
                let room = 1. + drift * 2.;
                let scale = (width / photo_w).max(height / photo_h)
                    * f32::from(backdrop.zoom.clamp(100, 250))
                    / 100.
                    * room;
                let (w, h) = (photo_w * scale, photo_h * scale);
                let (drift_x, drift_y) = if backdrop.parallax { self.parallax } else { (0., 0.) };
                let x = (width - w) * f32::from(backdrop.x.min(100)) / 100. - drift_x * width * drift;
                let y = (height - h) * f32::from(backdrop.y.min(100)) / 100. - drift_y * height * drift;
                let shown = f32::from(backdrop.strength.min(100)) / 100. * fade;
                let cover = |image: Arc<RenderImage>, opacity: f32| {
                    div().absolute().inset_0().opacity(opacity).child(crate::ui::widgets::picture(
                        image,
                        gpui::ObjectFit::Fill,
                        gpui::Corners::default(),
                    ))
                };
                layer
                    .child(
                        // Animated GIFs play by the wall clock, redrawing only for their frames.
                        div()
                            .absolute()
                            .left(px(x))
                            .top(px(y))
                            .w(px(w))
                            .h(px(h))
                            .opacity(shown)
                            .child(photo.image.view(gpui::ObjectFit::Fill, gpui::Corners::default())),
                    )
                    .children(
                        self.overlays
                            .fade
                            .as_ref()
                            .filter(|((degrees, ..), _)| Some(*degrees) == backdrop.fade_degrees())
                            .map(|(_, image)| cover(image.clone(), shown)),
                    )
                    .children(
                        self.overlays
                            .vignette
                            .as_ref()
                            .filter(|_| backdrop.vignette > 0)
                            .map(|image| cover(image.clone(), f32::from(backdrop.vignette.min(100)) / 100. * fade)),
                    )
            }
            None => layer,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gif(delays_ms: &[u32]) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
            for (i, ms) in delays_ms.iter().enumerate() {
                let image = RgbaImage::from_pixel(8, 4, image::Rgba([i as u8 * 40, 0, 0, 255]));
                let frame = image::Frame::from_parts(image, 0, 0, image::Delay::from_numer_denom_ms(*ms, 1));
                encoder.encode_frame(frame).unwrap();
            }
        }
        bytes
    }

    fn look(pixel: u8, dither: u8, grain: u8) -> PhotoLook {
        PhotoLook {
            blur: 0,
            pixel,
            dither,
            grain,
            saturation: 100,
            brightness: 100,
            duotone: 0,
            duo: [0, 0],
            halftone: 0,
            scanlines: 0,
            posterize: 0,
            chroma: 0,
            glitch: 0,
            edges: 0,
            bloom: 0,
            hue: 0,
            invert: 0,
        }
    }

    #[test]
    fn every_effect_changes_the_picture_and_keeps_it_whole() {
        let photo = RgbaImage::from_fn(400, 240, |x, y| {
            image::Rgba([(x * 255 / 399) as u8, (y * 255 / 239) as u8, ((x + y) % 256) as u8, 255])
        });
        let plain = styled(photo.clone(), look(1, 0, 0), 800);
        assert_eq!(plain.dimensions(), (400, 240));
        let effects: [fn(&mut PhotoLook); 9] = [
            |l| l.halftone = 80,
            |l| l.scanlines = 80,
            |l| l.posterize = 80,
            |l| l.chroma = 80,
            |l| l.glitch = 80,
            |l| l.edges = 80,
            |l| l.bloom = 80,
            |l| l.hue = 30,
            |l| l.invert = 100,
        ];
        for (i, effect) in effects.iter().enumerate() {
            let mut with = look(1, 0, 0);
            effect(&mut with);
            let out = styled(photo.clone(), with, 800);
            let (w, h) = out.dimensions();
            assert!(w >= 400 && h == (240. * w as f32 / 400.).round() as u32, "effect {i}: {w}x{h}");
            let resized = image::imageops::resize(&plain, w, h, image::imageops::FilterType::Triangle);
            assert_ne!(out.as_raw(), resized.as_raw(), "effect {i} did nothing");
            // Tiny pictures too.
            let _ = styled(RgbaImage::new(1, 1), with, 0);
            let _ = styled(RgbaImage::new(3, 2), with, 0);
        }
        // Inverting twice is the picture again.
        let mut twice = photo.clone();
        turned(&mut twice, 0, 100);
        turned(&mut twice, 0, 100);
        assert_eq!(twice.as_raw(), photo.as_raw());
    }

    /// A horizontal ramp from black to white.
    fn ramp(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, _| {
            let v = (x * 255 / (w - 1)) as u8;
            image::Rgba([v, v, v, 255])
        })
    }

    #[test]
    fn animated_backdrops_keep_their_frames_and_timing() {
        let bytes = gif(&[50, 0, 120]);
        let (animation, step) = open_gif(&bytes).unwrap();
        let frames = animation.read(step, crate::assets::browser_ms, |image| image).unwrap();
        assert_eq!(frames.len(), 3);
        assert_eq!(frames.iter().map(|(_, ms)| *ms).collect::<Vec<_>>(), [50, 100, 120]);
        assert_eq!(frames[0].0.dimensions(), (8, 4));
        assert!(open_gif(b"GIF89a nope").is_err());
    }

    #[test]
    fn long_backdrops_drop_the_frames_halving_did() {
        // The frames as they were kept: halved (in pairs, the first staying with the
        // time of both) whenever those read so far passed the budget.
        let halved = |count: usize, frame: usize, budget: usize| {
            let (mut kept, mut step): (Vec<usize>, usize) = (Vec::new(), 1);
            for index in 0..count {
                if index % step != 0 {
                    continue;
                }
                kept.push(index);
                if kept.len() * frame > budget && kept.len() > 1 {
                    kept = kept.into_iter().step_by(2).collect();
                    step *= 2;
                }
            }
            kept
        };
        for (count, frame, budget) in [(10, 1, 100), (400, 7, 1000), (401, 7, 1000), (97, 30, 1000), (5, 2000, 1000), (1, 9, 1)] {
            let step = halving_step(count, frame, budget);
            assert_eq!((0..count).step_by(step).collect::<Vec<_>>(), halved(count, frame, budget), "{count} {frame} {budget}");
        }
    }

    #[test]
    fn big_pictures_shrink_to_fit() {
        let big = RgbaImage::new(4000, 1000);
        assert_eq!(shrink(big, 2000).dimensions(), (2000, 500));
        let small = RgbaImage::new(100, 50);
        assert_eq!(shrink(small, 2000).dimensions(), (100, 50));
    }

    #[test]
    fn dithering_draws_in_between_shades_as_dots() {
        let image = styled(ramp(1600, 64), look(1, 100, 0), 0);
        assert_eq!(image.dimensions(), (1600, 64));
        // At full strength only black and white are left…
        assert!(image.pixels().all(|p| p.0[0] == 0 || p.0[0] == 255));
        // …mixed in proportion to how light the ramp was there.
        let white = |from: u32| {
            (from..from + 64)
                .flat_map(|x| (0..64).map(move |y| (x, y)))
                .filter(|&(x, y)| image.get_pixel(x, y).0[0] == 255)
                .count()
        };
        assert!(white(200) < white(800) && white(800) < white(1400));
        // Untouched without a look.
        let plain = ramp(64, 8);
        assert_eq!(styled(plain.clone(), look(1, 0, 0), STYLED_WIDTH), plain);
    }

    #[test]
    fn pixels_grow_and_colors_change() {
        let stripes = RgbaImage::from_fn(1600, 40, |x, _| {
            let v = ((x / 4) * 37 % 256) as u8;
            image::Rgba([v, v, v, 255])
        });
        let image = styled(stripes, look(4, 0, 0), 0);
        assert_eq!(image.dimensions(), (1600, 40));
        // 320 cells across: blocks of five pixels.
        assert_eq!(image.get_pixel(0, 0), image.get_pixel(4, 4));
        assert_ne!(image.get_pixel(4, 0), image.get_pixel(5, 0));
        // A small still grows, so its blocks stay crisp on screen.
        assert_eq!(styled(RgbaImage::new(800, 400), look(2, 50, 0), STYLED_WIDTH).dimensions(), (1920, 960));
        let red = RgbaImage::from_pixel(4, 4, image::Rgba([200, 40, 40, 255]));
        let [r, g, b, _] = recolored(red.clone(), 0, 100, 0, [0, 0]).get_pixel(0, 0).0;
        assert!(r == g && g == b);
        assert_eq!(recolored(red.clone(), 100, 150, 0, [0, 0]).get_pixel(0, 0).0[0], 255);
        // A full duotone puts every pixel on the ramp: black to its dark, white to its light.
        let ends = RgbaImage::from_fn(2, 1, |x, _| if x == 0 { image::Rgba([0, 0, 0, 255]) } else { image::Rgba([255, 255, 255, 255]) });
        let toned = recolored(ends, 100, 100, 100, [0x102030, 0xF0E0D0]);
        assert_eq!(&toned.get_pixel(0, 0).0[..3], &[0x10, 0x20, 0x30]);
        assert_eq!(&toned.get_pixel(1, 0).0[..3], &[0xF0, 0xE0, 0xD0]);
        let grained = styled(RgbaImage::from_pixel(64, 64, image::Rgba([128, 128, 128, 255])), look(1, 0, 50), 0);
        assert!(grained.pixels().any(|p| p.0[0] != 128));
    }

    #[test]
    fn edges_and_fades() {
        let image = RgbaImage::from_fn(64, 64, |_, y| {
            if y < 32 { image::Rgba([0, 0, 255, 255]) } else { image::Rgba([255, 0, 0, 255]) }
        });
        let [bottom, top, ..] = edge_colors(&image);
        assert_eq!((bottom, top), (0xFF0000, 0x0000FF));
        // Nothing far from the edge, solid at it.
        assert_eq!(fade_alpha(0.5, 0.3), 0.);
        assert_eq!(fade_alpha(0.5, 1.), 1.);
        assert!(fade_alpha(0.5, 0.7) > 0. && fade_alpha(0.5, 0.7) < 1.);
        // Toward the bottom (180°): the bottom edge is reached, the top is the far side.
        assert!((fade_toward(0., 50., 200., 100., 180) - 1.).abs() < 1e-4);
        assert!(fade_toward(0., -50., 200., 100., 180).abs() < 1e-4);
        // Toward the right (90°), and a corner at 45° on a square.
        assert!((fade_toward(100., 0., 200., 100., 90) - 1.).abs() < 1e-4);
        assert!((fade_toward(50., -50., 100., 100., 45) - 1.).abs() < 1e-4);
        let picture = fade_picture(270, 0.5, 0x112233, (1600., 900.));
        assert_eq!((picture.size(0).width.0, picture.size(0).height.0), (FADE_WIDTH as i32, 108));
    }
}
