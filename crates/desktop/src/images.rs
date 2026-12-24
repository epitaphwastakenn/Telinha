//! Picture helpers shared with the GPUI app (`crates/app/src/assets.rs`): animated
#![allow(dead_code)]
//! GIF/WebP read one frame at a time, sizes, and frame timing.

use anyhow::{Context as _, Result, ensure};
use image::RgbaImage;
use std::sync::{Condvar, Mutex, PoisonError};

/// The size of a `w`×`h` image made no larger than `side` on its longest side.
pub fn shrunk(w: u32, h: u32, side: u32) -> (u32, u32) {
    let scale = side as f32 / w.max(h) as f32;
    if scale >= 1. {
        return (w, h);
    }
    (((w as f32 * scale) as u32).max(1), ((h as f32 * scale) as u32).max(1))
}

/// `image` no larger than `side` on its longest side.
pub fn shrink(image: RgbaImage, side: u32) -> RgbaImage {
    let (w, h) = shrunk(image.width(), image.height(), side);
    if (w, h) == image.dimensions() {
        return image;
    }
    image::imageops::resize(&image, w, h, image::imageops::FilterType::Triangle)
}

/// Frame time as chat GIFs and the profile editor count it: never under 20 ms.
pub fn at_least_20ms(delay: image::Delay) -> u32 {
    let (n, d) = delay.numer_denom_ms();
    (n / d.max(1)).max(20)
}

/// Frame time as browsers play it: 10 ms or less means 100 ms.
pub fn browser_ms(delay: image::Delay) -> u32 {
    let (n, d) = delay.numer_denom_ms();
    match n / d.max(1) {
        0..=10 => 100,
        ms => ms,
    }
}


/// Frames in a GIF, counted without decoding their pixels.
fn gif_frame_count(bytes: &[u8]) -> Result<usize> {
    let mut options = gif::DecodeOptions::new();
    options.skip_frame_decoding(true);
    let mut decoder = options.read_info(bytes)?;
    let mut count = 0;
    while decoder.next_frame_info()?.is_some() {
        count += 1;
    }
    Ok(count)
}

/// Frames in an animated WebP: its ANMF chunks.
fn webp_frame_count(bytes: &[u8]) -> usize {
    let riff = bytes.get(4..8).map_or(0, |size| u32::from_le_bytes([size[0], size[1], size[2], size[3]]) as usize);
    let bytes = &bytes[..bytes.len().min(riff.saturating_add(8))];
    let (mut count, mut at) = (0, 12usize);
    while let Some(head) = bytes.get(at..at.saturating_add(8)) {
        let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        count += usize::from(&head[..4] == b"ANMF");
        at = at.saturating_add(8 + size + size % 2);
    }
    count
}


/// An animated GIF or WebP read one frame at a time, so only the frames kept are ever
/// held: composited whole at full size first, a long GIF took hundreds of MB.
pub struct Animation<'a> {
    frames: image::Frames<'a>,
    /// How many frames it has, and its size in pixels.
    pub count: usize,
    pub size: (u32, u32),
}

impl<'a> Animation<'a> {
    pub fn gif(bytes: &'a [u8]) -> Result<Self> {
        use image::{AnimationDecoder, ImageDecoder};
        let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes))?;
        let size = decoder.dimensions();
        Ok(Self { count: gif_frame_count(bytes)?, size, frames: decoder.into_frames() })
    }

    /// An animated WebP (as Klipy serves GIFs); `None` for a still one or another format.
    pub fn webp(bytes: &'a [u8]) -> Option<Self> {
        use image::{AnimationDecoder, ImageDecoder};
        let webp = bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
        let decoder = webp.then(|| image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()).flatten()?;
        if !decoder.has_animation() {
            return None;
        }
        let size = decoder.dimensions();
        Some(Self { count: webp_frame_count(bytes), size, frames: decoder.into_frames() })
    }

    /// Reads the frames, keeping every `step`-th: each goes through `keep` as soon as it
    /// is read, and shows for the time of the frames it stands for (itself and the ones
    /// skipped after it), each timed by `ms`.
    pub fn read<T>(
        self,
        step: usize,
        ms: impl Fn(image::Delay) -> u32,
        mut keep: impl FnMut(RgbaImage) -> T,
    ) -> Result<Vec<(T, u32)>> {
        let step = step.max(1);
        let mut kept: Vec<(T, u32)> = Vec::with_capacity(self.count.div_ceil(step));
        for (index, frame) in self.frames.enumerate() {
            let frame = frame?;
            let time = ms(frame.delay());
            if index % step == 0 {
                kept.push((keep(frame.into_buffer()), time));
            } else if let Some(last) = kept.last_mut() {
                last.1 += time;
            }
        }
        ensure!(!kept.is_empty(), "o GIF não tem quadros");
        Ok(kept)
    }

    pub fn read_start<T>(
        self,
        limit: u32,
        room: usize,
        ms: impl Fn(image::Delay) -> u32,
        mut keep: impl FnMut(RgbaImage) -> T,
    ) -> Result<Vec<(T, u32)>> {
        let count = self.count;
        let room = room.max(1);
        let mut kept: Vec<(T, u32)> = Vec::new();
        let mut step = 1;
        let mut total = 0u32;
        for (index, frame) in self.frames.enumerate() {
            let frame = frame?;
            let time = ms(frame.delay());
            if index == 0 {
                step = count.min((limit / time.max(1)) as usize + 1).div_ceil(room).max(1);
            }
            if index % step == 0 {
                kept.push((keep(frame.into_buffer()), time));
            } else if let Some(last) = kept.last_mut() {
                last.1 += time;
            }
            total = total.saturating_add(time);
            if total >= limit || kept.len() > room {
                break;
            }
        }
        ensure!(!kept.is_empty(), "o GIF não tem quadros");
        Ok(kept)
    }

    /// The first frame alone.
    pub fn first(mut self) -> Result<RgbaImage> {
        Ok(self.frames.next().context("o GIF não tem quadros")??.into_buffer())
    }
}

pub fn changed(before: &RgbaImage, after: &RgbaImage) -> (u32, u32, u32, u32) {
    let width = after.width() as usize;
    let rows = before.as_raw().chunks_exact(width * 4).zip(after.as_raw().chunks_exact(width * 4));
    let (mut left, mut right, mut top, mut bottom) = (width, 0, None, 0);
    for (y, (old, new)) in rows.enumerate().filter(|(_, (old, new))| old != new) {
        let differs = |x: &usize| old[x * 4..x * 4 + 4] != new[x * 4..x * 4 + 4];
        left = (0..left).find(differs).unwrap_or(left);
        right = (right..width).rev().find(differs).map_or(right, |x| x + 1);
        top.get_or_insert(y);
        bottom = y + 1;
    }
    top.map_or((0, 0, 1, 1), |top| (left as u32, top as u32, (right - left) as u32, (bottom - top) as u32))
}

/// Runs `decode` once fewer than two others run: each holds a picture and its frames
/// while it works, and many at once (six chat GIFs, a whole group's avatars) made
/// memory spike.
pub fn limited<T>(decode: impl FnOnce() -> T) -> T {
    const AT_ONCE: usize = 2;
    static RUNNING: Mutex<usize> = Mutex::new(0);
    static FREED: Condvar = Condvar::new();
    struct Slot;
    impl Drop for Slot {
        fn drop(&mut self) {
            *RUNNING.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
            FREED.notify_one();
        }
    }
    let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    while *running >= AT_ONCE {
        running = FREED.wait(running).unwrap_or_else(PoisonError::into_inner);
    }
    *running += 1;
    drop(running);
    let _slot = Slot;
    decode()
}


/// `bytes` as a `data:` URL of type `mime`.
pub fn data_url(mime: &str, bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut url = String::with_capacity(5 + mime.len() + 8 + bytes.len().div_ceil(3) * 4);
    url.push_str("data:");
    url.push_str(mime);
    url.push_str(";base64,");
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                url.push(TABLE[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                url.push('=');
            }
        }
    }
    url
}

/// The chat pictures the GPUI app kept on disk (`ui::attach::cache_dir`). This app does
/// not write there, but users updated from GPUI still have it, so it is trimmed the same.
#[cfg(windows)]
pub fn trim_old_cache() {
    const CACHE_LIMIT: u64 = 400_000_000;
    let dir = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("SealScreen\\cache\\imagens");
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, u64, std::path::PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), entry.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    // The least recently seen go first.
    files.sort();
    for (_, size, path) in files {
        if total <= CACHE_LIMIT {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
}

/// A still picture from `bytes`, turned upright: phone photos are stored sideways and say
/// which way is up (EXIF orientation).
pub fn load_upright(bytes: &[u8]) -> image::ImageResult<image::DynamicImage> {
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?.into_decoder()?;
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = image::DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(orientation);
    Ok(picture)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changed_between_frames_is_found() {
        let before = RgbaImage::new(20, 10);
        let with = |points: &[(u32, u32)]| {
            let mut after = before.clone();
            points.iter().for_each(|&(x, y)| after.put_pixel(x, y, image::Rgba([1, 0, 0, 0])));
            changed(&before, &after)
        };
        assert_eq!(with(&[]), (0, 0, 1, 1));
        assert_eq!(with(&[(7, 3)]), (7, 3, 1, 1));
        assert_eq!(with(&[(9, 2), (4, 5), (12, 6)]), (4, 2, 9, 5));
        assert_eq!(with(&[(0, 0), (19, 9)]), (0, 0, 20, 10));
    }
}
