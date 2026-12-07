//! Video files and links (mp4) for the chat's previews, decoded by Media Foundation's
//! source reader: pictures as BGRA and sound as float samples, in order, as fast as the
//! receiver takes them. Links are read as they download.

use anyhow::{Context, Result};
use crossbeam_channel::Sender;
use fast_image_resize::{
    FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer,
    images::{Image, ImageRef},
};
use std::{
    sync::{
        Arc, Condvar, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicI64, Ordering},
    },
    time::Duration,
};
use windows::{
    Win32::{
        Media::MediaFoundation::*,
        System::{
            Com::{COINIT_MULTITHREADED, CoInitializeEx, StructuredStorage::PROPVARIANT},
            Variant::VT_I8,
        },
    },
    core::{GUID, HSTRING},
};

pub enum MediaEvent {
    /// What was opened: the picture's size, the sound's rate and channels (if it has
    /// sound), and how long it lasts when known.
    Opened {
        width: u32,
        height: u32,
        audio: Option<(u32, u16)>,
        duration: Option<Duration>,
    },
    /// A picture, as BGRA rows with nothing between them, shown at `at`. Its size is
    /// the video's, or smaller when it was shrunk to fit what `decode` was given.
    Frame { bgra: Vec<u8>, width: u32, height: u32, at: Duration },
    /// Interleaved samples starting at `at`.
    Audio { samples: Vec<f32>, at: Duration },
    /// After a seek everything sent before is stale; what follows starts at `at`.
    Seeked(Duration),
    Ended,
}

/// Asks a running `decode` to move or stop.
#[derive(Default)]
pub struct MediaControl {
    /// Where to seek to, in milliseconds; -1 when nothing is asked.
    seek: AtomicI64,
    stop: AtomicBool,
    /// With `wake`, lets a `decode` that reached the end sleep until a seek or a stop.
    idle: Mutex<()>,
    wake: Condvar,
}

impl MediaControl {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            seek: AtomicI64::new(-1),
            stop: AtomicBool::new(false),
            idle: Mutex::new(()),
            wake: Condvar::new(),
        })
    }
    pub fn seek(&self, to: Duration) {
        self.seek.store(to.as_millis() as i64, Ordering::Relaxed);
        self.notify();
    }
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.notify();
    }
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
    /// Taking the lock first puts the wake after the waiter's check of the flags, so
    /// it cannot slip in between that check and the wait and be lost.
    fn notify(&self) {
        drop(self.idle.lock().unwrap_or_else(PoisonError::into_inner));
        self.wake.notify_all();
    }
    /// Sleeps until a seek is asked or the decoding is stopped.
    fn wait(&self) {
        let mut idle = self.idle.lock().unwrap_or_else(PoisonError::into_inner);
        while self.seek.load(Ordering::Relaxed) < 0 && !self.stopped() {
            idle = self.wake.wait(idle).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
const ANY: u32 = MF_SOURCE_READER_ANY_STREAM.0 as u32;
const SOURCE: u32 = MF_SOURCE_READER_MEDIASOURCE.0 as u32;

fn hns(time: i64) -> Duration {
    Duration::from_nanos(time.max(0) as u64 * 100)
}

/// The picture size and the bytes from one row to the next (negative bottom-up).
unsafe fn video_format(reader: &IMFSourceReader) -> Result<(u32, u32, i32)> {
    unsafe {
        let format = reader.GetCurrentMediaType(VIDEO)?;
        let size = format.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (width, height) = ((size >> 32) as u32, size as u32);
        let stride = format.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(width as i32 * 4, |s| s as i32);
        Ok((width, height, stride))
    }
}

/// Hands `read` the bytes of a sample, joined into one buffer, straight from where the
/// decoder left them (locked meanwhile): no copy is made unless `read` makes one.
unsafe fn with_bytes<T>(sample: &IMFSample, read: impl FnOnce(&[u8]) -> T) -> Result<T> {
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer()?;
        let mut data = std::ptr::null_mut();
        let mut length = 0u32;
        buffer.Lock(&mut data, None, Some(&mut length))?;
        let result = read(std::slice::from_raw_parts(data, length as usize));
        buffer.Unlock()?;
        Ok(result)
    }
}

/// `width`×`height` shrunk to fit `max`, keeping its shape; never enlarged.
fn fit_within(width: u32, height: u32, (max_width, max_height): (u32, u32)) -> (u32, u32) {
    if width <= max_width && height <= max_height {
        return (width, height);
    }
    let scale = (max_width as f64 / width as f64).min(max_height as f64 / height as f64);
    let side = |length: u32| ((length as f64 * scale).round() as u32).max(1);
    (side(width), side(height))
}

/// The `width`×`height` picture in `bytes` (rows `step` bytes apart, in whatever vertical
/// order: it is kept) resized to `size`, as 4 bytes a pixel.
fn shrink(
    bytes: &[u8],
    (width, height): (u32, u32),
    step: usize,
    size: (u32, u32),
    resizer: &mut Resizer,
) -> Option<Vec<u8>> {
    // The alpha of RGB32 is unused (any value): it must not weigh in the average.
    let options = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(FilterType::Hamming))
        .use_alpha(false);
    let mut out = Image::new(size.0, size.1, PixelType::U8x4);
    let row = width as usize * 4;
    // Rows with nothing between them are read where they are.
    let in_place = (step == row)
        .then(|| ImageRef::new(width, height, bytes, PixelType::U8x4).ok())
        .flatten();
    match in_place {
        Some(source) => resizer.resize(&source, &mut out, &options).ok()?,
        None => {
            // Padded rows would leak into the average at the edge: gather them instead
            // (or the buffer is misaligned).
            let mut tight = Vec::with_capacity(row * height as usize);
            for y in 0..height as usize {
                tight.extend_from_slice(&bytes[y * step..y * step + row]);
            }
            let source = Image::from_vec_u8(width, height, tight, PixelType::U8x4).ok()?;
            resizer.resize(&source, &mut out, &options).ok()?;
        }
    }
    Some(out.into_vec())
}

/// Top-down BGRA rows with an opaque alpha, from RGB32 rows `stride` bytes apart,
/// shrunk to fit `max` when larger (a 1080p picture is 8 MB, and a preview shows a
/// few hundred pixels of it). Returns the rows and their size.
fn to_bgra(
    bytes: &[u8],
    width: u32,
    height: u32,
    stride: i32,
    max: (u32, u32),
    resizer: &mut Resizer,
) -> Option<(Vec<u8>, u32, u32)> {
    let (row, rows) = (width as usize * 4, height as usize);
    let step = stride.unsigned_abs() as usize;
    if row == 0 || rows == 0 || step < row || bytes.len() < step * (rows - 1) + row {
        return None;
    }
    let (out_width, out_height) = fit_within(width, height, max);
    let mut out;
    if (out_width, out_height) == (width, height) {
        out = Vec::with_capacity(row * rows);
        for y in 0..rows {
            let source = if stride < 0 { rows - 1 - y } else { y };
            out.extend_from_slice(&bytes[source * step..source * step + row]);
        }
    } else {
        out = shrink(bytes, (width, height), step, (out_width, out_height), resizer)?;
        if stride < 0 {
            // Bottom-up rows came out bottom-up: flip the small picture, not the big one.
            let row = out_width as usize * 4;
            for y in 0..out_height as usize / 2 {
                let (top, bottom) = out.split_at_mut((out_height as usize - 1 - y) * row);
                top[y * row..(y + 1) * row].swap_with_slice(&mut bottom[..row]);
            }
        }
    }
    for pixel in out.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Some((out, out_width, out_height))
}

/// Decodes the video at `url` (an https link or a file path) into `events` until it
/// ends, the receiver goes away or `control` stops it. Pictures larger than `max_size`
/// (width, height) are shrunk to fit it. Run it on its own thread.
pub fn decode(
    url: &str,
    events: Sender<MediaEvent>,
    control: Arc<MediaControl>,
    max_size: (u32, u32),
) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let result = run(url, &events, &control, max_size);
        let _ = MFShutdown();
        result
    }
}

unsafe fn run(
    url: &str,
    events: &Sender<MediaEvent>,
    control: &MediaControl,
    max_size: (u32, u32),
) -> Result<()> {
    unsafe {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 2)?;
        let attributes = attributes.context("sem atributos")?;
        // Lets the reader convert the decoder's YUV into RGB.
        attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(url), &attributes)
            .context("não foi possível abrir o vídeo")?;
        let video = MFCreateMediaType()?;
        video.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        video.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        reader.SetCurrentMediaType(VIDEO, None, &video).context("formato de vídeo não suportado")?;
        let audio = MFCreateMediaType()?;
        audio.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        audio.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
        let has_audio = reader.SetCurrentMediaType(AUDIO, None, &audio).is_ok();
        if !has_audio {
            let _ = reader.SetStreamSelection(AUDIO, false);
        }
        let audio_format = if has_audio {
            let format = reader.GetCurrentMediaType(AUDIO)?;
            Some((
                format.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?,
                format.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)? as u16,
            ))
        } else {
            None
        };
        let (mut width, mut height, mut stride) = video_format(&reader)?;
        let duration = reader
            .GetPresentationAttribute(SOURCE, &MF_PD_DURATION)
            .ok()
            .map(|value| hns(value.Anonymous.Anonymous.Anonymous.uhVal as i64))
            .filter(|d| !d.is_zero());
        if events.send(MediaEvent::Opened { width, height, audio: audio_format, duration }).is_err() {
            return Ok(());
        }
        let mut ended = (false, !has_audio);
        let mut resizer = Resizer::new();
        loop {
            if control.stopped() {
                return Ok(());
            }
            let seek = control.seek.swap(-1, Ordering::Relaxed);
            if seek >= 0 {
                let mut position = PROPVARIANT::default();
                (*position.Anonymous.Anonymous).vt = VT_I8;
                (*position.Anonymous.Anonymous).Anonymous.hVal = seek * 10_000;
                reader.SetCurrentPosition(&GUID::zeroed(), &position)?;
                ended = (false, !has_audio);
                if events.send(MediaEvent::Seeked(Duration::from_millis(seek as u64))).is_err() {
                    return Ok(());
                }
            }
            if ended.0 && ended.1 {
                if events.send(MediaEvent::Ended).is_err() {
                    return Ok(());
                }
                // Stays open for a seek back (replaying), until stopped.
                control.wait();
                continue;
            }
            let (mut stream, mut flags, mut time) = (0u32, 0u32, 0i64);
            let mut sample: Option<IMFSample> = None;
            reader.ReadSample(ANY, 0, Some(&mut stream), Some(&mut flags), Some(&mut time), Some(&mut sample))?;
            let is_video = reader
                .GetCurrentMediaType(stream)
                .and_then(|format| format.GetGUID(&MF_MT_MAJOR_TYPE))
                .is_ok_and(|major| major == MFMediaType_Video);
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 && is_video {
                (width, height, stride) = video_format(&reader)?;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                if is_video {
                    ended.0 = true;
                } else {
                    ended.1 = true;
                }
            }
            let Some(sample) = sample else { continue };
            let event = if is_video {
                let picture =
                    with_bytes(&sample, |bytes| to_bgra(bytes, width, height, stride, max_size, &mut resizer))?;
                match picture {
                    Some((bgra, width, height)) => MediaEvent::Frame { bgra, width, height, at: hns(time) },
                    None => continue,
                }
            } else {
                let samples = with_bytes(&sample, |bytes| {
                    bytes
                        .chunks_exact(4)
                        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                        .collect()
                })?;
                MediaEvent::Audio { samples, at: hns(time) }
            };
            if events.send(event).is_err() {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANY_SIZE: (u32, u32) = (u32::MAX, u32::MAX);

    #[test]
    fn rows_come_out_top_down_and_opaque() {
        // Two rows of one pixel, bottom-up, with padding.
        let bytes = [1, 2, 3, 0, 9, 9, 9, 9, 4, 5, 6, 0, 9, 9, 9, 9];
        let mut resizer = Resizer::new();
        let mut convert = |bytes: &[u8], stride| to_bgra(bytes, 1, 2, stride, ANY_SIZE, &mut resizer);
        assert_eq!(convert(&bytes, 8), Some((vec![1, 2, 3, 255, 4, 5, 6, 255], 1, 2)));
        assert_eq!(convert(&bytes, -8), Some((vec![4, 5, 6, 255, 1, 2, 3, 255], 1, 2)));
        assert_eq!(convert(&bytes[..4], 8), None);
    }

    #[test]
    fn pictures_shrink_to_fit_but_never_grow() {
        assert_eq!(fit_within(1920, 1080, (800, 600)), (800, 450));
        assert_eq!(fit_within(1080, 1920, (800, 600)), (338, 600));
        assert_eq!(fit_within(640, 360, (800, 600)), (640, 360));
        assert_eq!(fit_within(800, 600, (800, 600)), (800, 600));
        assert_eq!(fit_within(4000, 10, (100, 100)), (100, 1));
    }

    /// A picture of `width`×`height` where every pixel is `color` (B, G, R), rows `stride` apart.
    fn solid(width: usize, height: usize, stride: usize, color: [u8; 3]) -> Vec<u8> {
        let mut bytes = vec![0; stride * height];
        for row in bytes.chunks_exact_mut(stride) {
            for pixel in row[..width * 4].chunks_exact_mut(4) {
                pixel[..3].copy_from_slice(&color);
            }
        }
        bytes
    }

    fn close(a: u8, b: u8) -> bool {
        a.abs_diff(b) <= 2
    }

    #[test]
    fn shrinking_keeps_colors_and_leaves_padding_out() {
        let mut resizer = Resizer::new();
        // 6x4, with nothing between the rows or two black padding pixels after each (the
        // last row of the padded ones cut short, as a buffer may end).
        let tight = solid(6, 4, 24, [100, 150, 200]);
        let padded = solid(6, 4, 32, [100, 150, 200]);
        for (bytes, stride) in [(&tight[..], 24), (&padded[..], 32), (&padded[..32 * 3 + 24], 32)] {
            let (out, width, height) = to_bgra(bytes, 6, 4, stride, (3, 2), &mut resizer).unwrap();
            assert_eq!((width, height, out.len()), (3, 2, 24));
            for pixel in out.chunks_exact(4) {
                assert!(close(pixel[0], 100) && close(pixel[1], 150) && close(pixel[2], 200));
                assert_eq!(pixel[3], 255);
            }
        }
    }

    #[test]
    fn shrinking_keeps_the_vertical_order() {
        // 8x4: the first two rows in memory blue, the last two red.
        let mut bytes = solid(8, 2, 32, [255, 0, 0]);
        bytes.extend(solid(8, 2, 32, [0, 0, 255]));
        let mut resizer = Resizer::new();
        let (top_down, ..) = to_bgra(&bytes, 8, 4, 32, (4, 2), &mut resizer).unwrap();
        let (bottom_up, ..) = to_bgra(&bytes, 8, 4, -32, (4, 2), &mut resizer).unwrap();
        // Top-down, the blue is on top; bottom-up, the first row in memory is the bottom.
        assert!(top_down[0] > top_down[2] && top_down[16] < top_down[18]);
        assert!(bottom_up[0] < bottom_up[2] && bottom_up[16] > bottom_up[18]);
    }

    #[test]
    fn a_decoder_waiting_for_the_end_wakes_for_a_seek_or_a_stop() {
        let asks: [fn(&MediaControl); 2] = [|c| c.seek(Duration::from_secs(1)), |c| c.stop()];
        for ask in asks {
            let control = MediaControl::new();
            let waiter = {
                let control = control.clone();
                std::thread::spawn(move || control.wait())
            };
            std::thread::sleep(Duration::from_millis(20));
            ask(&control);
            waiter.join().unwrap();
            // Asked before waiting: it does not wait at all.
            control.wait();
        }
    }
}
