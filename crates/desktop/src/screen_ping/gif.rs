use super::canvas::{MonitorCanvas, idle_keep};
use super::draw::union_rect;
use super::overlay::CommandSender;
use super::raster::{BadgeSprite, Rect};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(super) struct GifFrames {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) frames: Vec<Vec<u32>>,
    pub(super) ends: Vec<f32>,
    changes: Vec<Option<Rect>>,
}

impl GifFrames {
    pub(super) fn new(width: usize, height: usize, frames: Vec<Vec<u32>>, ends: Vec<f32>) -> Self {
        let changes = frames.windows(2).map(|pair| changed_rect(&pair[0], &pair[1], width)).collect();
        Self { width, height, frames, ends, changes }
    }

    pub(super) fn changed(&self, painted: usize, index: usize) -> Option<Rect> {
        let mut changed = None;
        for rect in self.changes[painted.min(index)..painted.max(index)].iter().flatten() {
            union_rect(&mut changed, *rect);
        }
        changed
    }

    pub(super) fn index_at(&self, seconds: f32) -> usize {
        self.ends.partition_point(|&end| end <= seconds).min(self.frames.len() - 1)
    }

    pub(super) fn span(&self, speed: f32, seconds: f32) -> f32 {
        if self.frames.len() <= 1 {
            return seconds.min(3.0);
        }
        (self.ends.last().copied().unwrap_or(0.0) / speed).clamp(0.1, seconds)
    }
}

fn changed_rect(before: &[u32], after: &[u32], width: usize) -> Option<Rect> {
    let mut changed = None;
    for (y, (before, after)) in before.chunks_exact(width).zip(after.chunks_exact(width)).enumerate() {
        if before != after {
            let first = before.iter().zip(after).position(|(a, b)| a != b)?;
            let last = before.iter().zip(after).rposition(|(a, b)| a != b)?;
            union_rect(&mut changed, (first as i32, y as i32, last as i32, y as i32));
        }
    }
    changed
}

pub(super) struct ActiveGif {
    pub(super) monitor: isize,
    pub(super) user_id: String,
    pub(super) display_name: String,
    pub(super) avatar_version: i64,
    pub(super) color: u32,
    pub(super) show_label: bool,
    pub(super) key: String,
    pub(super) cover: f32,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) seconds: f32,
    pub(super) speed: f32,
    pub(super) duration: f32,
    pub(super) requested: Instant,
    pub(super) started: Option<Instant>,
    pub(super) frames: Option<Arc<GifFrames>>,
    pub(super) canvas: Option<(MonitorCanvas, GifScale)>,
    pub(super) painted: Option<(usize, Option<Arc<BadgeSprite>>)>,
}

impl ActiveGif {
    fn rest(&self, now: Instant) -> Option<f32> {
        let (frames, started) = (self.frames.as_ref()?, self.started?);
        let elapsed = now.duration_since(started).as_secs_f32();
        let left = self.duration - elapsed;
        if elapsed < 0.12 || left < 0.2 {
            return Some(0.014);
        }
        let index = frames.index_at(elapsed * self.speed);
        let change = if index + 1 < frames.frames.len() { frames.ends[index] / self.speed - elapsed } else { left };
        Some(change.min(left - 0.2).max(0.0) + 0.0005)
    }
}

pub(super) struct GifState {
    pub(super) active: Vec<ActiveGif>,
    pub(super) cache: Vec<(String, Arc<GifFrames>, Instant)>,
    pub(super) loading: HashSet<String>,
    pub(super) tx: CommandSender,
}

impl GifState {
    pub(super) fn forget_unused(&mut self) -> Option<Duration> {
        self.cache.retain_mut(|(_, frames, used)| {
            if Arc::strong_count(frames) > 1 {
                *used = Instant::now();
            }
            used.elapsed() < idle_keep()
        });
        self.cache.iter().map(|(_, _, used)| idle_keep().saturating_sub(used.elapsed())).min()
    }

    pub(super) fn rest(&self, now: Instant) -> Option<Duration> {
        let rest = self.active.iter().filter_map(|gif| gif.rest(now)).min_by(f32::total_cmp)?;
        Some((now + Duration::from_secs_f32(rest)).saturating_duration_since(Instant::now()))
    }
}

pub(super) fn load_gif_frames(url: &str, cutout: bool, limit: u32) -> Option<GifFrames> {
    let bytes = sealscreen_cloud::media::fetch_media(url, 16_000_000).ok()?;
    crate::images::limited(|| decode_gif_frames(&bytes, cutout, limit))
}

fn premultiplied(image: &image::RgbaImage) -> Vec<u32> {
    image
        .pixels()
        .map(|p| {
            let a = p[3] as u32;
            let r = (p[0] as u32 * a + 127) / 255;
            let g = (p[1] as u32 * a + 127) / 255;
            let b = (p[2] as u32 * a + 127) / 255;
            (a << 24) | (r << 16) | (g << 8) | b
        })
        .collect()
}

fn decode_gif_frames(bytes: &[u8], cutout: bool, limit: u32) -> Option<GifFrames> {
    use crate::gif_cutout::{cut_backdrop, solid_backdrop};
    use crate::images::{Animation, browser_ms, shrink, shrunk};
    let side = 512;
    let animation = match Animation::webp(bytes) {
        Some(animation) => Some(animation),
        None if bytes.starts_with(b"GIF8") => Some(Animation::gif(bytes).ok()?),
        None => None,
    };
    let Some(animation) = animation else {
        let mut still = shrink(image::load_from_memory(bytes).ok()?.to_rgba8(), side);
        if let Some(color) = solid_backdrop(std::slice::from_ref(&still)).filter(|_| cutout) {
            cut_backdrop(&mut still, color);
        }
        let (width, height) = (still.width() as usize, still.height() as usize);
        return (width > 0 && height > 0).then(|| GifFrames::new(width, height, vec![premultiplied(&still)], vec![3.0]));
    };
    let (width, height) = shrunk(animation.size.0, animation.size.1, side);
    let (width, height) = (width as usize, height as usize);
    if width == 0 || height == 0 {
        return None;
    }
    let read = animation.read_start(limit, 8_000_000 / (width * height), browser_ms, |frame| shrink(frame, side)).ok()?;
    let (mut images, times): (Vec<_>, Vec<_>) = read.into_iter().unzip();
    if let Some(color) = solid_backdrop(&images).filter(|_| cutout) {
        images.iter_mut().for_each(|image| cut_backdrop(image, color));
    }
    let mut frames = Vec::with_capacity(images.len());
    let mut ends = Vec::with_capacity(images.len());
    let mut total = 0.0f32;
    for (image, ms) in images.into_iter().zip(times) {
        let pixels = premultiplied(&image);
        if pixels.len() != width * height {
            return None;
        }
        total += ms as f32 / 1000.0;
        frames.push(pixels);
        ends.push(total);
    }
    Some(GifFrames::new(width, height, frames, ends))
}

pub(super) fn gif_placement(mw: i32, mh: i32, fw: usize, fh: usize, cover: f32, center: (f32, f32)) -> (i32, i32, i32, i32, (f32, f32, f32, f32)) {
    let (fw, fh) = (fw as f32, fh as f32);
    if cover >= 0.995 {
        let scale = (mw as f32 / fw).max(mh as f32 / fh);
        let (cw, ch) = (mw as f32 / scale, mh as f32 / scale);
        return (0, 0, mw, mh, ((fw - cw) * 0.5, (fh - ch) * 0.5, cw, ch));
    }
    let scale = (mw as f32 * cover / fw).min(mh as f32 * cover / fh);
    let w = ((fw * scale).round() as i32).clamp(1, mw.max(1));
    let h = ((fh * scale).round() as i32).clamp(1, mh.max(1));
    let x = ((mw as f32 * center.0).round() as i32 - w / 2).clamp(0, (mw - w).max(0));
    let y = ((mh as f32 * center.1).round() as i32 - h / 2).clamp(0, (mh - h).max(0));
    (x, y, w, h, (0.0, 0.0, fw, fh))
}

#[inline]
fn lerp_pixel(a: u32, b: u32, weight: u32) -> u32 {
    let spread = |pixel: u32| (pixel as u64 | (pixel as u64) << 24) & 0x00FF_00FF_00FF_00FF;
    let mixed = ((spread(a) * (256 - weight) as u64 + spread(b) * weight as u64) >> 8) & 0x00FF_00FF_00FF_00FF;
    (mixed | mixed >> 24) as u32
}

fn sample_axis(len: usize, origin: f32, span: f32, count: usize) -> Vec<(usize, usize, u32)> {
    let step = span / count as f32;
    (0..count)
        .map(|i| {
            let at = (origin + (i as f32 + 0.5) * step - 0.5).clamp(0.0, (len - 1) as f32);
            let low = at.floor() as usize;
            (low, (low + 1).min(len - 1), ((at - low as f32) * 256.0) as u32)
        })
        .collect()
}

fn stretch_row(out: &mut [u32], line: &[u32], cols: &[(usize, usize, u32)]) {
    for (out, &(x0, x1, wx)) in out.iter_mut().zip(cols) {
        *out = lerp_pixel(line[x0], line[x1], wx);
    }
}

fn mix_rows(out: &mut [u32], top: &[u32], bottom: &[u32], weight: u32) {
    let (rest, weight) = (256 - weight as u16, weight as u16);
    let bytes = |row: &[u32]| unsafe { std::slice::from_raw_parts(row.as_ptr() as *const u8, row.len() * 4) };
    let out = unsafe { std::slice::from_raw_parts_mut(out.as_mut_ptr() as *mut u8, out.len() * 4) };
    for ((out, &a), &b) in out.iter_mut().zip(bytes(top)).zip(bytes(bottom)) {
        *out = ((a as u16 * rest + b as u16 * weight) >> 8) as u8;
    }
}

pub(super) struct GifScale {
    cols: Vec<(usize, usize, u32)>,
    rows: Vec<(usize, usize, u32)>,
    stride: usize,
}

impl GifScale {
    pub(super) fn new(dw: usize, dh: usize, sw: usize, sh: usize, crop: (f32, f32, f32, f32)) -> Self {
        Self { cols: sample_axis(sw, crop.0, crop.2, dw), rows: sample_axis(sh, crop.1, crop.3, dh), stride: sw }
    }

    pub(super) fn whole(&self) -> Rect {
        (0, 0, self.cols.len() as i32 - 1, self.rows.len() as i32 - 1)
    }

    pub(super) fn part(&self, changed: Rect) -> Option<Rect> {
        let start = |axis: &[(usize, usize, u32)], low: i32| axis.partition_point(|at| at.1 < low as usize) as i32;
        let end = |axis: &[(usize, usize, u32)], high: i32| axis.partition_point(|at| at.0 <= high as usize) as i32 - 1;
        let part = (start(&self.cols, changed.0), start(&self.rows, changed.1), end(&self.cols, changed.2), end(&self.rows, changed.3));
        (part.0 <= part.2 && part.1 <= part.3).then_some(part)
    }

    pub(super) fn paint(&self, dst: &mut [u32], src: &[u32], part: Rect) {
        let width = self.cols.len();
        let (left, right) = (part.0 as usize, part.2 as usize + 1);
        let cols = &self.cols[left..right];
        let (mut top, mut bottom) = ((usize::MAX, vec![0u32; cols.len()]), (usize::MAX, vec![0u32; cols.len()]));
        for y in part.1 as usize..=part.3 as usize {
            let (y0, y1, wy) = self.rows[y];
            if top.0 != y0 {
                std::mem::swap(&mut top, &mut bottom);
            }
            for (held, y) in [(&mut top, y0), (&mut bottom, y1)] {
                if held.0 != y {
                    stretch_row(&mut held.1, &src[y * self.stride..(y + 1) * self.stride], cols);
                    held.0 = y;
                }
            }
            mix_rows(&mut dst[y * width + left..y * width + right], &top.1, &bottom.1, wy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paint_gif_frame(dst: &mut [u32], dw: usize, dh: usize, src: &[u32], sw: usize, sh: usize, crop: (f32, f32, f32, f32)) {
        let scale = GifScale::new(dw, dh, sw, sh, crop);
        scale.paint(dst, src, scale.whole());
    }

    fn reference_lerp(a: u32, b: u32, weight: u32) -> u32 {
        let rest = 256 - weight;
        let rb = (((a & 0x00FF_00FF) * rest + (b & 0x00FF_00FF) * weight) >> 8) & 0x00FF_00FF;
        let ag = ((((a >> 8) & 0x00FF_00FF) * rest + ((b >> 8) & 0x00FF_00FF) * weight) >> 8) & 0x00FF_00FF;
        rb | (ag << 8)
    }

    fn reference_gif_frame(dst: &mut [u32], dw: usize, dh: usize, src: &[u32], sw: usize, sh: usize, crop: (f32, f32, f32, f32)) {
        let (cols, rows) = (sample_axis(sw, crop.0, crop.2, dw), sample_axis(sh, crop.1, crop.3, dh));
        for (line, &(y0, y1, wy)) in dst.chunks_exact_mut(dw).zip(&rows) {
            let (top, bottom) = (&src[y0 * sw..(y0 + 1) * sw], &src[y1 * sw..(y1 + 1) * sw]);
            for (out, &(x0, x1, wx)) in line.iter_mut().zip(&cols) {
                *out = reference_lerp(reference_lerp(top[x0], top[x1], wx), reference_lerp(bottom[x0], bottom[x1], wx), wy);
            }
        }
    }

    #[test]
    fn painting_only_what_changed_matches_whole_reference_frames() {
        let (sw, sh) = (90usize, 60usize);
        let mut frame: Vec<u32> = (0..(sw * sh) as u32).map(|i| i.wrapping_mul(2654435761)).collect();
        let mut frames = vec![frame.clone()];
        for (x, y, w, h) in [(0, 0, 1, 1), (40, 20, 9, 7), (0, 0, 0, 0), (89, 59, 1, 1), (3, 50, 80, 4), (0, 0, 90, 60)] {
            for at in (y..y + h).flat_map(|y| (x..x + w).map(move |x| y * sw + x)) {
                frame[at] = !frame[at];
            }
            frames.push(frame.clone());
        }
        let gif = GifFrames::new(sw, sh, frames, vec![0.1; 7]);
        assert_eq!(gif.changed(2, 3), None);
        assert_eq!(gif.changed(1, 3), Some((40, 20, 48, 26)));
        for (dw, dh, crop) in [(300usize, 200usize, (0.0, 0.0, 90.0, 60.0)), (41, 33, (0.0, 0.0, 90.0, 60.0)), (320, 90, (0.0, 17.3, 90.0, 25.3))] {
            let scale = GifScale::new(dw, dh, sw, sh, crop);
            for step in [1, 2, 3] {
                let (mut painted, mut expected) = (vec![0u32; dw * dh], vec![0u32; dw * dh]);
                scale.paint(&mut painted, &gif.frames[0], scale.whole());
                for index in (step..gif.frames.len()).step_by(step) {
                    if let Some(part) = gif.changed(index - step, index).and_then(|changed| scale.part(changed)) {
                        scale.paint(&mut painted, &gif.frames[index], part);
                    }
                    reference_gif_frame(&mut expected, dw, dh, &gif.frames[index], sw, sh, crop);
                    assert!(painted == expected, "{dw}x{dh}, step {step}, frame {index}");
                }
            }
        }
    }

    #[test]
    fn gif_placement_fits_inside_or_covers_the_monitor() {
        let (x, y, w, h, crop) = gif_placement(1920, 1080, 400, 400, 0.5, (0.5, 0.5));
        assert_eq!((x, y, w, h), (690, 270, 540, 540));
        assert_eq!(crop, (0.0, 0.0, 400.0, 400.0));

        let (x, y, w, h, _) = gif_placement(1920, 1080, 400, 400, 0.5, (0.0, 1.0));
        assert_eq!((x, y, w, h), (0, 540, 540, 540));

        let (x, y, w, h, crop) = gif_placement(1920, 1080, 400, 400, 1.0, (0.2, 0.9));
        assert_eq!((x, y, w, h), (0, 0, 1920, 1080));
        assert!((crop.0).abs() < 0.01 && (crop.1 - 87.5).abs() < 0.01 && (crop.2 - 400.0).abs() < 0.01 && (crop.3 - 225.0).abs() < 0.01);
    }

    #[test]
    fn unused_gifs_are_forgotten_and_playing_ones_stay() {
        let old = Instant::now() - idle_keep();
        let frames = || Arc::new(GifFrames::new(1, 1, vec![vec![0]], vec![3.0]));
        let playing = frames();
        let cache = vec![("playing".into(), playing.clone(), old), ("old".into(), frames(), old), ("recent".into(), frames(), Instant::now())];
        let mut gifs = GifState { active: Vec::new(), cache, loading: HashSet::new(), tx: CommandSender::new().0 };
        gifs.forget_unused();
        assert_eq!(gifs.cache.iter().map(|(key, _, _)| key.as_str()).collect::<Vec<_>>(), ["playing", "recent"]);
        gifs.cache[0].2 = old;
        drop(playing);
        gifs.forget_unused();
        assert_eq!(gifs.cache.len(), 1);
    }

    #[test]
    fn a_gif_rests_until_its_next_frame_or_fade_step() {
        let now = Instant::now();
        let frames = Arc::new(GifFrames::new(1, 1, vec![vec![0]; 3], vec![0.5, 1.0, 1.5]));
        let mut gif = ActiveGif { monitor: 0, user_id: String::new(), display_name: String::new(), avatar_version: 0, color: 0, show_label: false, key: String::new(), cover: 0.5, x: 0.5, y: 0.5, seconds: 5.0, speed: 1.0, duration: 1.5, requested: now, started: Some(now), frames: Some(frames), canvas: None, painted: None };
        let rest = |gif: &ActiveGif, ms: u64| gif.rest(now + Duration::from_millis(ms)).unwrap();
        assert!((rest(&gif, 50) - 0.014).abs() < 0.0001);
        assert!((rest(&gif, 200) - 0.3).abs() < 0.001);
        assert!((rest(&gif, 700) - 0.3).abs() < 0.001);
        assert!((rest(&gif, 1100) - 0.2).abs() < 0.001);
        assert!((rest(&gif, 1400) - 0.014).abs() < 0.0001);
        gif.speed = 2.0;
        assert!((rest(&gif, 200) - 0.05).abs() < 0.001);
        gif.frames = None;
        assert!(gif.rest(now).is_none());
    }

    #[test]
    fn gif_frames_scale_and_loop() {
        let src = vec![0xFF10_2030u32, 0xFF10_2030, 0xFFF0_E0D0, 0xFFF0_E0D0];
        let (dw, dh) = (1200usize, 600usize);
        let mut dst = vec![0u32; dw * dh];
        paint_gif_frame(&mut dst, dw, dh, &src, 2, 2, (0.0, 0.0, 2.0, 2.0));
        assert_eq!(dst[0], 0xFF10_2030);
        assert_eq!(dst[dw * dh - 1], 0xFFF0_E0D0);
        assert!(dst.iter().all(|p| p >> 24 == 0xFF));

        let frames = GifFrames::new(2, 2, vec![src.clone(), src], vec![0.1, 0.3]);
        assert_eq!(frames.index_at(0.05), 0);
        assert_eq!(frames.index_at(0.2), 1);
        assert_eq!(frames.index_at(0.35), 1);
        assert!((frames.span(1.0, 5.0) - 0.3).abs() < 0.001);
        assert!((frames.span(0.5, 5.0) - 0.6).abs() < 0.001);
        assert!((frames.span(1.0, 0.2) - 0.2).abs() < 0.001);
        let long = GifFrames::new(2, 2, vec![vec![0; 4], vec![0; 4]], vec![4.0, 40.0]);
        assert!((long.span(1.0, 5.0) - 5.0).abs() < 0.001);
        assert!((long.span(3.0, 5.0) - 5.0).abs() < 0.001);
        let still = GifFrames::new(2, 2, vec![vec![0; 4]], vec![3.0]);
        assert!((still.span(2.0, 1.5) - 1.5).abs() < 0.001);
    }
}
