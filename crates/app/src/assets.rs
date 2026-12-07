use anyhow::{Context as _, Result, ensure};
use gpui::{AssetSource, RenderImage, SharedString, Styled as _};
use image::RgbaImage;
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Condvar, Mutex, OnceLock, PoisonError},
    time::{Duration, Instant},
};

pub struct Assets;

macro_rules! assets {
    ($($name:literal),+) => {
        const LIST: &[(&str, &[u8])] = &[$(($name, include_bytes!(concat!("../assets/", $name)))),+];
    };
}

assets!(
    "brand.png",
    "avatar.png",
    "ScreenShareStarted.mp3",
    "SomeoneStartedWatchingYourStream.mp3",
    "SomeoneStoppedWatchingYourStream.mp3",
    "FixedAStream.mp3",
    "RecebeuMensagem.mp3",
    "icons/arrow-down.svg",
    "icons/at-sign.svg",
    "icons/check.svg",
    "icons/chevron-down.svg",
    "icons/clock.svg",
    "icons/copy.svg",
    "icons/crown.svg",
    "icons/download.svg",
    "icons/ellipsis-vertical.svg",
    "icons/external-link.svg",
    "icons/eye.svg",
    "icons/flag.svg",
    "icons/gamepad-2.svg",
    "icons/hash.svg",
    "icons/heart.svg",
    "icons/inbox.svg",
    "icons/leaf.svg",
    "icons/lightbulb.svg",
    "icons/link.svg",
    "icons/lock.svg",
    "icons/message-circle-off.svg",
    "icons/message-circle.svg",
    "icons/monitor-up.svg",
    "icons/pause.svg",
    "icons/pencil.svg",
    "icons/picture-in-picture-2.svg",
    "icons/pizza.svg",
    "icons/plane.svg",
    "icons/play.svg",
    "icons/plus.svg",
    "icons/radio.svg",
    "icons/reply.svg",
    "icons/search.svg",
    "icons/settings.svg",
    "icons/shield.svg",
    "icons/smile-plus.svg",
    "icons/smile.svg",
    "icons/trash-2.svg",
    "icons/tv-minimal.svg",
    "icons/user-check.svg",
    "icons/user-minus.svg",
    "icons/user-plus.svg",
    "icons/users.svg",
    "icons/volume-2.svg",
    "icons/volume-x.svg",
    "icons/x.svg"
);

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(LIST
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, data)| Cow::Borrowed(*data)))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(LIST
            .iter()
            .map(|(name, _)| SharedString::from(*name))
            .collect())
    }
}

pub fn asset(name: &'static str) -> &'static [u8] {
    LIST.iter().find(|(n, _)| *n == name).unwrap().1
}

pub fn render_image(mut buf: image::RgbaImage) -> Arc<RenderImage> {
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![image::Frame::new(buf)]))
}

/// Converts RGBA frames (with their delays) into a GPUI image; GPUI animates any
/// image with more than one frame when the element has an id.
pub fn render_frames(frames: Vec<image::Frame>) -> Arc<RenderImage> {
    let frames: Vec<image::Frame> = frames
        .into_iter()
        .map(|frame| {
            let (left, top, delay) = (frame.left(), frame.top(), frame.delay());
            let mut buffer = frame.into_buffer();
            for px in buffer.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            image::Frame::from_parts(buffer, left, top, delay)
        })
        .collect();
    Arc::new(RenderImage::new(frames))
}

/// RGBA frames, each with how long it shows (ms), as one GPUI image.
pub fn render_timed(frames: Vec<(RgbaImage, u32)>) -> Arc<RenderImage> {
    render_frames(
        frames
            .into_iter()
            .map(|(image, ms)| image::Frame::from_parts(image, 0, 0, image::Delay::from_numer_denom_ms(ms, 1)))
            .collect(),
    )
}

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

    /// The first frame alone.
    pub fn first(mut self) -> Result<RgbaImage> {
        Ok(self.frames.next().context("o GIF não tem quadros")??.into_buffer())
    }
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

/// Decodes a chat GIF for display: at most `max_frames` (dropped frames' time folds
/// into the kept ones) and at most `max_side` pixels, so many GIFs fit in memory.
pub fn decode_animation(bytes: &[u8], max_frames: usize, max_side: u32) -> Result<Arc<RenderImage>> {
    if bytes.starts_with(b"GIF8") {
        let animation = Animation::gif(bytes)?;
        let step = animation.count.div_ceil(max_frames.max(1));
        return Ok(render_timed(animation.read(step, at_least_20ms, |frame| shrink(frame, max_side))?));
    }
    Ok(render_image(shrink(image::load_from_memory(bytes)?.into_rgba8(), max_side)))
}

/// Decodes a picture or GIF as `decode_animation` does, but a large animation is packed
/// to play frame by frame (see `Reel`): what the image viewer shows.
pub fn decode_picture(bytes: &[u8], max_frames: usize, max_side: u32) -> Result<Picture> {
    if bytes.starts_with(b"GIF8") {
        let animation = Animation::gif(bytes)?;
        let step = animation.count.div_ceil(max_frames.max(1)).max(1);
        let (w, h) = shrunk(animation.size.0, animation.size.1, max_side);
        if Reel::worth_it(animation.count.div_ceil(step), w, h) {
            let frames = animation.read(step, at_least_20ms, |frame| Reel::pack(shrink(frame, max_side)))?;
            return Ok(Picture::Reel(Reel::new(frames)?));
        }
    }
    decode_animation(bytes, max_frames, max_side).map(Picture::Whole)
}

/// A decoded picture or animation as it is shown: in one piece, or a large animation
/// packed (see `Reel`).
#[derive(Clone)]
pub enum Picture {
    Whole(Arc<RenderImage>),
    Reel(Reel),
}

impl Picture {
    /// Its size in pixels.
    pub fn size(&self) -> (u32, u32) {
        match self {
            Self::Whole(image) => {
                let size = image.size(0);
                (size.width.0 as u32, size.height.0 as u32)
            }
            Self::Reel(reel) => reel.0.size,
        }
    }

    pub fn animated(&self) -> bool {
        match self {
            Self::Whole(image) => image.frame_count() > 1,
            Self::Reel(_) => true,
        }
    }

    /// Draws it over its whole box, as `widgets::picture` does.
    pub fn view(&self, fit: gpui::ObjectFit, corners: gpui::Corners<gpui::Pixels>) -> gpui::Canvas<()> {
        match self {
            Self::Whole(image) => crate::ui::widgets::picture(image.clone(), fit, corners),
            Self::Reel(reel) => reel.view(fit, corners),
        }
    }

    /// The images it put in the window, to free once it is dropped.
    pub fn images(&self) -> Vec<Arc<RenderImage>> {
        match self {
            Self::Whole(image) => vec![image.clone()],
            Self::Reel(reel) => {
                let play = reel.0.play.lock().unwrap_or_else(PoisonError::into_inner);
                play.ready.iter().map(|(_, image)| image.clone()).chain([play.shown.1.clone()]).collect()
            }
        }
    }

    /// Memory it takes, decoded and packed.
    pub fn bytes(&self) -> usize {
        let packed = match self {
            Self::Whole(_) => 0,
            Self::Reel(reel) => reel.0.frames.iter().map(Vec::len).sum(),
        };
        packed + self.images().iter().map(|image| image_bytes(image)).sum::<usize>()
    }
}

/// A large animation kept packed (QOI, in GPUI's BGRA order): each frame is unpacked on
/// a worker thread just before it shows, so only the frame on screen and the next one
/// are held decoded. Decoded whole, a long GIF in the viewer or behind the app took
/// hundreds of MB. Frames follow the wall clock from when it is first drawn, as with
/// `widgets::picture`.
#[derive(Clone)]
pub struct Reel(Arc<ReelFrames>);

struct ReelFrames {
    size: (u32, u32),
    frames: Arc<Vec<Vec<u8>>>,
    delays: Vec<Duration>,
    play: Mutex<Play>,
}

struct Play {
    /// When it started, on `anim::play_time`.
    start: Option<Duration>,
    /// The frame on screen, the one unpacked ahead, and the one asked of the worker.
    shown: (usize, Arc<RenderImage>),
    ready: Option<(usize, Arc<RenderImage>)>,
    asked: Option<usize>,
    worker: Option<(crossbeam_channel::Sender<usize>, crossbeam_channel::Receiver<(usize, Arc<RenderImage>)>)>,
}

impl Reel {
    /// Animations larger than this decoded are packed.
    const OVER: usize = 24 << 20;

    /// Whether `count` frames of `w`×`h` are better packed.
    pub fn worth_it(count: usize, w: u32, h: u32) -> bool {
        count > 1 && count * w as usize * h as usize * 4 > Self::OVER
    }

    /// Packs a frame as it is read.
    pub fn pack(mut frame: RgbaImage) -> Result<Vec<u8>> {
        for px in frame.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        let mut packed = qoi::encode_to_vec(frame.as_raw(), frame.width(), frame.height())?;
        // Packing writes into room for the frame unpacked.
        packed.shrink_to_fit();
        Ok(packed)
    }

    /// The reel of frames packed by `pack`, each with how long it shows (ms). The first
    /// frame shows from the start.
    pub fn new(frames: Vec<(Result<Vec<u8>>, u32)>) -> Result<Self> {
        let (mut packed, mut delays) = (Vec::with_capacity(frames.len()), Vec::with_capacity(frames.len()));
        for (frame, ms) in frames {
            packed.push(frame?);
            delays.push(Duration::from_millis(u64::from(ms)));
        }
        let first = packed.first().context("o GIF não tem quadros")?;
        let header = qoi::decode_header(first)?;
        let size = (header.width, header.height);
        let shown = (0, unpack(first, size));
        let play = Mutex::new(Play { start: None, shown, ready: None, asked: None, worker: None });
        Ok(Self(Arc::new(ReelFrames { size, frames: Arc::new(packed), delays, play })))
    }

    fn view(&self, fit: gpui::ObjectFit, corners: gpui::Corners<gpui::Pixels>) -> gpui::Canvas<()> {
        let reel = self.clone();
        gpui::canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                if !crate::ui::anim::visible(window, bounds) {
                    return;
                }
                let (image, next) = reel.frame(window);
                let fitted = fit.get_bounds(bounds, image.size(0));
                let corners = corners.clamp_radii_for_quad_size(fitted.size);
                let _ = window.paint_image(fitted, corners, image, 0, false);
                if let Some(next) = next {
                    crate::ui::anim::schedule(window, cx, next);
                }
            },
        )
        .size_full()
    }

    /// The frame to draw now, and when to draw again. (none while the window is in the back:
    /// it holds still then). The frame it replaces is freed from `window`; a frame not
    /// unpacked in time leaves the one before up a moment.
    fn frame(&self, window: &mut gpui::Window) -> (Arc<RenderImage>, Option<Instant>) {
        let reel = &*self.0;
        let mut play = reel.play.lock().unwrap_or_else(PoisonError::into_inner);
        let Play { start, shown, ready, asked, worker } = &mut *play;
        let (asks, unpacked) = worker.get_or_insert_with(|| unpacker(reel.frames.clone(), reel.size));
        for arrived in unpacked.try_iter() {
            if let Some((_, old)) = ready.replace(arrived) {
                let _ = window.drop_image(old);
            }
        }
        let now = Instant::now();
        let (active, played) = crate::ui::anim::play_time(window);
        let (due, left) = crate::ui::anim::frame_at(&reel.delays, played.saturating_sub(*start.get_or_insert(played)));
        if shown.0 != due && ready.as_ref().is_some_and(|(index, _)| *index == due) {
            let old = std::mem::replace(shown, ready.take().unwrap());
            let _ = window.drop_image(old.1);
        }
        // On time, the next frame is unpacked ahead; late, the one due.
        let on_time = shown.0 == due;
        let wanted = if on_time { (due + 1) % reel.frames.len() } else { due };
        if *asked != Some(wanted) && ready.as_ref().is_none_or(|(index, _)| *index != wanted) {
            let _ = asks.send(wanted);
            *asked = Some(wanted);
        }
        let next = if on_time { now.checked_add(left).unwrap_or(now) } else { now };
        (shown.1.clone(), Some(next).filter(|_| active))
    }
}

/// A frame packed by `Reel::pack`, as a GPUI image of `w`×`h`.
fn unpack(packed: &[u8], (w, h): (u32, u32)) -> Arc<RenderImage> {
    let pixels = qoi::decode_to_vec(packed).map(|(_, pixels)| pixels).unwrap_or_default();
    let buffer = RgbaImage::from_raw(w, h, pixels).unwrap_or_else(|| RgbaImage::new(w, h));
    Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]))
}

/// A thread unpacking the frames asked of it (the latest ask first), while the reel lives.
fn unpacker(
    frames: Arc<Vec<Vec<u8>>>,
    size: (u32, u32),
) -> (crossbeam_channel::Sender<usize>, crossbeam_channel::Receiver<(usize, Arc<RenderImage>)>) {
    let (asks, asked) = crossbeam_channel::unbounded::<usize>();
    let (unpacked, arrived) = crossbeam_channel::unbounded();
    std::thread::spawn(move || {
        while let Ok(index) = asked.recv() {
            let index = asked.try_iter().last().unwrap_or(index);
            if unpacked.send((index, unpack(&frames[index], size))).is_err() {
                break;
            }
        }
    });
    (asks, arrived)
}

/// Longest side kept of avatars, banners and group icons: what the app uploads (stills
/// at 256 and 640 pixels, icons at 128, GIFs smaller), so only odd uploads shrink.
pub const AVATAR_SIDE: u32 = 256;
pub const BANNER_SIDE: u32 = 640;
pub const ICON_SIDE: u32 = 128;
/// Frames kept of an animated avatar or banner, as many as the profile editor uploads.
const PROFILE_FRAMES: usize = 90;

/// A picture, or an animated GIF's first frame, at most `max_side`.
pub fn decode_still(bytes: &[u8], max_side: u32) -> Result<RgbaImage> {
    if bytes.starts_with(b"GIF8") {
        let animation = Animation::gif(bytes)?;
        if animation.count > 1 {
            return Ok(shrink(animation.first()?, max_side));
        }
    }
    Ok(shrink(image::load_from_memory(bytes)?.into_rgba8(), max_side))
}

/// Decodes an avatar or banner (still or GIF), at most `max_side` and `PROFILE_FRAMES`
/// (the time of the frames skipped folding into the ones kept).
pub fn decode_profile_image(bytes: &[u8], max_side: u32) -> Result<Arc<RenderImage>> {
    if bytes.starts_with(b"GIF8") {
        let animation = Animation::gif(bytes)?;
        if animation.count > 1 {
            let step = animation.count.div_ceil(PROFILE_FRAMES);
            return Ok(render_timed(animation.read(step, browser_ms, |frame| shrink(frame, max_side))?));
        }
    }
    Ok(render_image(decode_still(bytes, max_side)?))
}

/// A banner as fetched: what shows of it, and an animated one's file.
pub struct Banner {
    pub image: Arc<RenderImage>,
    pub animation: Option<Arc<[u8]>>,
}

/// Decodes a fetched banner. An animated one stops at its first frame: it is decoded in
/// full only while it shows (see `SealScreenApp::banner_for`).
pub fn decode_banner(bytes: Vec<u8>) -> Result<Banner> {
    let animated = bytes.starts_with(b"GIF8") && gif_frame_count(&bytes)? > 1;
    let image = render_image(decode_still(&bytes, BANNER_SIDE)?);
    Ok(Banner { image, animation: animated.then(|| bytes.into()) })
}

/// The first frame of `image` alone: what an animation shows while it is decoded again.
pub fn first_frame(image: &RenderImage) -> Arc<RenderImage> {
    let size = image.size(0);
    // Already in GPUI's order (BGRA): copied as is.
    let pixels = image.as_bytes(0).unwrap_or_default().to_vec();
    let buffer = RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, pixels).unwrap_or_default();
    Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]))
}

/// Memory the frames of `image` take.
pub fn image_bytes(image: &RenderImage) -> usize {
    (0..image.frame_count()).filter_map(|frame| image.as_bytes(frame)).map(<[u8]>::len).sum()
}

thread_local! {
    /// When each image was last painted, by id (see `widgets::picture`), so caches keep
    /// what is on screen.
    static PAINTED: RefCell<HashMap<usize, Instant>> = RefCell::default();
}

/// Notes that `image` is being painted.
pub fn painted(image: &RenderImage) {
    PAINTED.with_borrow_mut(|painted| {
        let now = Instant::now();
        if painted.len() > 1024 {
            painted.retain(|_, at| now.duration_since(*at) < Duration::from_secs(30));
        }
        painted.insert(image.id.0, now);
    });
}

/// When `image` was last painted.
pub fn last_painted(image: &RenderImage) -> Option<Instant> {
    PAINTED.with_borrow(|painted| painted.get(&image.id.0).copied())
}

fn decode_png(name: &'static str) -> Arc<RenderImage> {
    render_image(image::load_from_memory(asset(name)).unwrap().into_rgba8())
}

static BRAND: OnceLock<Arc<RenderImage>> = OnceLock::new();
static AVATAR: OnceLock<Arc<RenderImage>> = OnceLock::new();

pub fn brand_img() -> Arc<RenderImage> {
    BRAND.get_or_init(|| decode_png("brand.png")).clone()
}

pub fn avatar_img() -> Arc<RenderImage> {
    AVATAR.get_or_init(|| decode_png("avatar.png")).clone()
}

impl crate::SealScreenApp {
    /// Image chores of each frame drawn: animated banners out of sight back to their
    /// first frame, the photo's decoded original kept only while it is edited, the
    /// profile editor's drafts freed once it has faded out; then frees what was
    /// replaced.
    pub(crate) fn tend_images(&mut self, window: &mut gpui::Window) {
        self.rest_banners();
        self.tend_photo_base();
        if !self.profile_open && self.profile_anim <= 0.01 {
            self.drop_profile_drafts();
        }
        self.free_images(window);
    }

    /// Frees from the window's atlas the images replaced or dropped since last time.
    pub(crate) fn free_images(&mut self, window: &mut gpui::Window) {
        for image in self.stale_images.drain(..) {
            let _ = window.drop_image(image);
        }
        self.log_memory();
    }

    /// With `TELINHA_STATS` set (only then), writes the image memory each cache holds to
    /// %TEMP%\telinha-mem.log, at most once a second, as the window draws or wakes.
    fn log_memory(&self) {
        static ON: OnceLock<bool> = OnceLock::new();
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        if !*ON.get_or_init(|| std::env::var_os("TELINHA_STATS").is_some()) {
            return;
        }
        {
            let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
            if last.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
                return;
            }
            *last = Some(Instant::now());
        }
        let sum = |images: &mut dyn Iterator<Item = &Arc<RenderImage>>| {
            images.fold((0, 0), |(bytes, count), image| (bytes + image_bytes(image), count + 1))
        };
        let mut caches: Vec<(&str, usize, usize)> = self.chat.image_memory().to_vec();
        let (bytes, count) = sum(&mut self.avatars.values().map(|(_, image)| image));
        caches.push(("avatars", bytes, count));
        let (bytes, count) = sum(&mut self.banners.values().map(|(_, image)| image));
        caches.push(("banners", bytes, count));
        let files = self.banner_files.values().map(|(_, file)| file.len());
        caches.push(("banner_files", files.clone().sum(), files.count()));
        let (bytes, count) = sum(&mut self.group_icons.values().map(|(_, image)| image));
        caches.push(("group_icons", bytes, count));
        let (bytes, count) = self.backdrop_bytes();
        caches.push(("backdrop", bytes, count));
        let viewed = self.image_viewer.iter().filter_map(|viewer| viewer.full.as_ref());
        let (bytes, count) = viewed.fold((0, 0), |(bytes, count), picture| (bytes + picture.bytes(), count + 1));
        caches.push(("viewer", bytes, count));
        let previews = [
            self.profile_preview.as_ref().filter(|_| self.profile_preview_owned),
            self.profile_banner_preview.as_ref().filter(|_| self.profile_banner_changed),
        ];
        let (bytes, count) = sum(&mut previews.into_iter().flatten());
        let sources = [&self.profile_source, &self.profile_banner_source].map(|source| source.as_ref().map_or(0, |s| s.bytes()));
        caches.push(("profile_drafts", bytes + sources.iter().sum::<usize>(), count + sources.iter().filter(|b| **b > 0).count()));
        let (bytes, count) = sum(&mut self.frames.values().chain(self.share_previews.values().filter_map(|p| p.as_ref().ok())));
        caches.push(("streams", bytes, count));
        let (bytes, count) = sum(&mut [&BRAND, &AVATAR].into_iter().filter_map(OnceLock::get));
        caches.push(("bundled", bytes, count));
        let total: usize = caches.iter().map(|(_, bytes, _)| bytes).sum();
        let (allocated, committed) = heap_usage();
        let mut line = format!(
            "{:.1}s total={:.1}MB heap={:.1}MB/{:.1}MB",
            self.start_time.elapsed().as_secs_f32(),
            total as f64 / 1e6,
            allocated as f64 / 1e6,
            committed as f64 / 1e6
        );
        for (name, bytes, count) in caches {
            line += &format!(" {name}={:.1}MB/{count}", bytes as f64 / 1e6);
        }
        let path = std::env::temp_dir().join("telinha-mem.log");
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            use std::io::Write as _;
            let _ = writeln!(file, "{line}");
        }
    }
}

/// Bytes allocated and committed in all of the process's heaps (Rust's allocations,
/// and those of system libraries), for the stats: what is not in them is mapped
/// directly (driver, D3D, fonts, stacks).
fn heap_usage() -> (usize, usize) {
    #[repr(C)]
    #[derive(Default)]
    struct HeapSummary {
        size: u32,
        allocated: usize,
        committed: usize,
        reserved: usize,
        max_reserve: usize,
    }
    unsafe extern "system" {
        fn GetProcessHeaps(count: u32, heaps: *mut isize) -> u32;
        fn HeapSummary(heap: isize, flags: u32, summary: *mut HeapSummary) -> i32;
    }
    let mut heaps = [0isize; 64];
    let count = unsafe { GetProcessHeaps(heaps.len() as u32, heaps.as_mut_ptr()) } as usize;
    heaps[..count.min(heaps.len())].iter().fold((0, 0), |(allocated, committed), &heap| {
        let mut summary = HeapSummary { size: size_of::<HeapSummary>() as u32, ..Default::default() };
        if unsafe { HeapSummary(heap, 0, &mut summary) } != 0 {
            (allocated + summary.allocated, committed + summary.committed)
        } else {
            (allocated, committed)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A GIF on a 40×30 canvas whose frames cover parts of it (offset, see-through,
    /// disposed in each way), so they only look right composited.
    fn patchy_gif(delays_cs: &[u16]) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut bytes, 40, 30, &[]).unwrap();
            for (i, &delay) in delays_cs.iter().enumerate() {
                let i = i as u16;
                let (w, h) = if i == 0 { (40, 30) } else { (12 + i % 5 * 4, 8 + i % 3 * 5) };
                let mut rgba: Vec<u8> = (0..u32::from(w) * u32::from(h))
                    .flat_map(|p| {
                        let clear = i > 0 && p % 7 == 0;
                        [(p * 7 + u32::from(i) * 40) as u8, (p * 3) as u8, (u32::from(i) * 25) as u8, if clear { 0 } else { 255 }]
                    })
                    .collect();
                let mut frame = gif::Frame::from_rgba_speed(w, h, &mut rgba, 30);
                (frame.left, frame.top) = ((i * 3) % (40 - w + 1), (i * 2) % (30 - h + 1));
                frame.delay = delay;
                frame.dispose = [gif::DisposalMethod::Keep, gif::DisposalMethod::Background, gif::DisposalMethod::Previous][usize::from(i % 3)];
                encoder.write_frame(&frame).unwrap();
            }
        }
        bytes
    }

    /// How chat GIFs were decoded before frames were streamed: all composited, then
    /// every n-th kept and shrunk.
    fn decoded_whole(bytes: &[u8], max_frames: usize, max_side: u32) -> Arc<RenderImage> {
        use image::AnimationDecoder;
        let frames = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes))
            .unwrap()
            .into_frames()
            .collect_frames()
            .unwrap();
        let step = frames.len().div_ceil(max_frames.max(1)).max(1);
        let kept = frames
            .chunks(step)
            .map(|chunk| {
                let delay: u32 = chunk.iter().map(|f| at_least_20ms(f.delay())).sum();
                let image = shrink(chunk[0].buffer().clone(), max_side);
                image::Frame::from_parts(image, 0, 0, image::Delay::from_numer_denom_ms(delay, 1))
            })
            .collect();
        render_frames(kept)
    }

    fn same_frames(a: &RenderImage, b: &RenderImage) {
        assert_eq!(a.frame_count(), b.frame_count());
        for i in 0..a.frame_count() {
            assert_eq!(a.size(i), b.size(i), "frame {i}");
            assert_eq!(a.delay(i).numer_denom_ms(), b.delay(i).numer_denom_ms(), "frame {i}");
            assert!(a.as_bytes(i) == b.as_bytes(i), "frame {i}");
        }
    }

    #[test]
    fn streamed_gifs_match_gifs_decoded_whole() {
        let delays = [0, 1, 3, 5, 2, 0, 7, 4, 9, 1, 6, 2, 2];
        let bytes = patchy_gif(&delays);
        assert_eq!(gif_frame_count(&bytes).unwrap(), delays.len());
        for (frames, side) in [(60, 400), (5, 400), (4, 24), (3, 7), (1, 40), (13, 39)] {
            same_frames(&decode_animation(&bytes, frames, side).unwrap(), &decoded_whole(&bytes, frames, side));
        }
        assert!(decode_animation(b"GIF89a nope", 60, 400).is_err());
    }

    #[test]
    fn avatars_play_as_before() {
        // Before: every frame, with the GIF's own delays (shown as browsers do).
        let bytes = patchy_gif(&[0, 1, 4, 12]);
        let image = decode_profile_image(&bytes, AVATAR_SIDE).unwrap();
        let whole = decoded_whole(&bytes, 100, 400);
        assert_eq!(image.frame_count(), 4);
        for i in 0..4 {
            assert!(image.as_bytes(i) == whole.as_bytes(i));
        }
        let ms: Vec<u32> = (0..4).map(|i| image.delay(i).numer_denom_ms().0).collect();
        assert_eq!(ms, [100, 100, 40, 120]);
        // The banner keeps its first frame and its file until it shows.
        let banner = decode_banner(bytes.clone()).unwrap();
        assert!(banner.animation.is_some() && banner.image.frame_count() == 1);
        assert!(banner.image.as_bytes(0) == whole.as_bytes(0));
        assert!(first_frame(&image).as_bytes(0) == whole.as_bytes(0));
        assert_eq!(image_bytes(&image), 4 * 40 * 30 * 4);
        // Odd uploads shrink; stills too.
        let small = decode_profile_image(&bytes, 20).unwrap().size(0);
        assert_eq!((small.width.0, small.height.0), (20, 15));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(RgbaImage::new(1000, 500)).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        assert_eq!(decode_still(&png, ICON_SIDE).unwrap().dimensions(), (128, 64));
        assert!(decode_banner(png).unwrap().animation.is_none());
    }

    #[test]
    fn webp_frames_are_its_anmf_chunks() {
        let chunk = |name: &[u8; 4], size: u32| {
            let mut bytes = name.to_vec();
            bytes.extend(size.to_le_bytes());
            bytes.extend(std::iter::repeat_n(0, (size + size % 2) as usize));
            bytes
        };
        let body: Vec<u8> = [chunk(b"VP8X", 10), chunk(b"ANIM", 6), chunk(b"ANMF", 31), chunk(b"ANMF", 40), chunk(b"EXIF", 3)].concat();
        let mut webp = b"RIFF".to_vec();
        webp.extend((body.len() as u32 + 4).to_le_bytes());
        webp.extend(b"WEBP");
        webp.extend(&body);
        assert_eq!(webp_frame_count(&webp), 2);
        // Past the RIFF's own size is not part of it.
        webp.extend(chunk(b"ANMF", 30));
        assert_eq!(webp_frame_count(&webp), 2);
    }

    #[test]
    fn decodes_wait_their_turn() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static RUNNING: AtomicUsize = AtomicUsize::new(0);
        static MOST: AtomicUsize = AtomicUsize::new(0);
        let threads: Vec<_> = (0..6)
            .map(|_| {
                std::thread::spawn(|| {
                    limited(|| {
                        let now = RUNNING.fetch_add(1, Ordering::SeqCst) + 1;
                        MOST.fetch_max(now, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(20));
                        RUNNING.fetch_sub(1, Ordering::SeqCst);
                    })
                })
            })
            .collect();
        threads.into_iter().for_each(|t| t.join().unwrap());
        assert_eq!(MOST.load(Ordering::SeqCst), 2);
    }
}
