//! The profile editor's pictures (ported from `crates/app/src/ui/profile.rs`): the avatar
//! and the banner being framed stay here, decoded; the web view asks for previews of
//! them and for the save.

use crate::{commands::State, images};
use anyhow::Context;
use image::{DynamicImage, ImageFormat, RgbaImage, imageops};
use sealscreen_cloud::{ProfileUpdate, User};
use serde::{Deserialize, Serialize};
use std::{
    io::Cursor,
    sync::{Arc, Mutex},
};
use tauri::AppHandle;

type Out<T> = Result<T, String>;

/// Frames kept from a GIF, and the largest side kept while editing.
const MAX_FRAMES: usize = 90;
const MAX_EDIT_SIDE: u32 = 320;
/// Animated avatars are stored at this size to stay under the 4 MB upload limit.
const GIF_SIDE: u32 = 128;
const GIF_LIMIT: usize = 3_900_000;

/// The picture being framed in the profile editor.
#[derive(Clone)]
pub struct AvatarSource {
    frames: Vec<(RgbaImage, image::Delay)>,
}

impl AvatarSource {
    fn animated(&self) -> bool {
        self.frames.len() > 1
    }

    fn still(image: RgbaImage) -> Self {
        Self { frames: vec![(image, image::Delay::from_numer_denom_ms(0, 1))] }
    }

    /// Decodes a PNG/JPG/WebP or GIF (or animated WebP, as Klipy serves), shrinking big
    /// animations so editing stays responsive.
    pub fn decode(bytes: &[u8]) -> anyhow::Result<Self> {
        // Keep every n-th frame, folding the dropped frames' time into the kept one.
        let read = |animation: images::Animation| {
            let step = animation.count.div_ceil(MAX_FRAMES);
            animation.read(step, images::at_least_20ms, |frame| images::shrink(frame, MAX_EDIT_SIDE))
        };
        let frames = if bytes.starts_with(b"GIF8") {
            Some(read(images::Animation::gif(bytes)?)?)
        } else {
            // A WebP that fails to play still shows as a picture.
            images::Animation::webp(bytes).and_then(|animation| read(animation).ok())
        };
        if let Some(frames) = frames {
            let frames = frames.into_iter().map(|(image, ms)| (image, image::Delay::from_numer_denom_ms(ms, 1)));
            return Ok(Self { frames: frames.collect() });
        }
        Ok(Self::still(images::load_upright(bytes)?.into_rgba8()))
    }
}

fn crop(source: &RgbaImage, zoom: f32, cx: f32, cy: f32, side_out: u32, filter: imageops::FilterType) -> RgbaImage {
    let side = ((source.width().min(source.height()) as f32 / zoom).round() as u32).max(1);
    let x = ((source.width() - side) as f32 * (cx + 1.) * 0.5).round() as u32;
    let y = ((source.height() - side) as f32 * (cy + 1.) * 0.5).round() as u32;
    imageops::resize(&imageops::crop_imm(source, x, y, side, side).to_image(), side_out, side_out, filter)
}

fn color_gap(a: &[u8], b: &[u8]) -> i32 {
    a.iter().zip(b).map(|(a, b)| (i32::from(*a) - i32::from(*b)).pow(2)).sum()
}

fn free_color(frame: &mut gif::Frame) -> u8 {
    let palette = frame.palette.get_or_insert_default();
    let colors = palette.len() / 3;
    if colors < 256 {
        palette.extend([0, 0, 0]);
        return colors as u8;
    }
    let mut uses = [0usize; 256];
    frame.buffer.iter().for_each(|&index| uses[usize::from(index)] += 1);
    let spare = (0..256).min_by_key(|&index| uses[index]).unwrap_or(0);
    if uses[spare] > 0 {
        let color = |index: usize| &palette[index * 3..index * 3 + 3];
        let twin = (0..256).filter(|&index| index != spare).min_by_key(|&index| color_gap(color(index), color(spare)));
        let twin = twin.unwrap_or(0) as u8;
        frame.buffer.to_mut().iter_mut().filter(|index| usize::from(**index) == spare).for_each(|index| *index = twin);
    }
    spare as u8
}

struct Drawn {
    frame: gif::Frame<'static>,
    pixels: RgbaImage,
}

impl Drawn {
    fn new(mut frame: gif::Frame<'static>, x: u32, y: u32, width: u32, height: u32) -> Self {
        (frame.left, frame.top, frame.width, frame.height) = (x as u16, y as u16, width as u16, height as u16);
        let palette = frame.palette.as_deref().unwrap_or_default();
        let color = |index: &u8| match palette.get(usize::from(*index) * 3..usize::from(*index) * 3 + 3) {
            Some(color) if frame.transparent != Some(*index) => [color[0], color[1], color[2], 255],
            _ => [0; 4],
        };
        let pixels = RgbaImage::from_vec(width, height, frame.buffer.iter().flat_map(color).collect()).unwrap_or_default();
        frame.make_lzw_pre_encoded();
        Self { frame, pixels }
    }

    fn over(&self, canvas: &RgbaImage) -> impl Iterator<Item = (u32, u32, image::Rgba<u8>)> {
        let (left, top) = (u32::from(self.frame.left), u32::from(self.frame.top));
        let at = move |(x, y, pixel): (u32, u32, &image::Rgba<u8>)| (x + left, y + top, *pixel);
        self.pixels.enumerate_pixels().map(at).map(|(x, y, pixel)| (x, y, if pixel.0[3] == 0 { *canvas.get_pixel(x, y) } else { pixel }))
    }

    fn error(&self, canvas: &RgbaImage, source: &RgbaImage) -> i64 {
        self.over(canvas).map(|(x, y, pixel)| i64::from(color_gap(&pixel.0[..3], &source.get_pixel(x, y).0[..3]))).sum()
    }
}

fn whole_frame(image: &RgbaImage, x: u32, y: u32, width: u32, height: u32) -> Drawn {
    let mut part = imageops::crop_imm(image, x, y, width, height).to_image();
    Drawn::new(gif::Frame::from_rgba_speed(width as u16, height as u16, &mut part, 10), x, y, width, height)
}

fn moved_frame(before: &RgbaImage, after: &RgbaImage) -> (Drawn, Option<Drawn>) {
    let (x, y, width, height) = images::changed(before, after);
    let part = |image: &RgbaImage| imageops::crop_imm(image, x, y, width, height).to_image();
    let (old, new) = (part(before), part(after));
    let same: Vec<bool> = old.pixels().zip(new.pixels()).map(|(old, new)| old == new).collect();
    let mut moved: Vec<u8> = new.pixels().zip(&same).filter(|(_, same)| !**same).flat_map(|(pixel, _)| pixel.0).collect();
    let whole = whole_frame(after, x, y, width, height);
    let count = moved.len() / 4;
    if count == same.len() || count > usize::from(u16::MAX) {
        return (whole, None);
    }
    let mut frame = gif::Frame::from_rgba_speed(count as u16, 1, &mut moved, 10);
    let clear = free_color(&mut frame);
    let mut indexes = frame.buffer.to_vec().into_iter();
    frame.buffer = same.iter().map(|same| if *same { clear } else { indexes.next().unwrap_or(clear) }).collect::<Vec<_>>().into();
    frame.transparent = Some(clear);
    (whole, Some(Drawn::new(frame, x, y, width, height)))
}

fn encode_gif(frames: &[(RgbaImage, image::Delay)]) -> anyhow::Result<Vec<u8>> {
    let first = &frames.first().context("o GIF não tem quadros")?.0;
    let (width, height) = first.dimensions();
    let screen = (u16::try_from(width)?, u16::try_from(height)?);
    let solid = frames.iter().all(|(frame, _)| frame.pixels().all(|pixel| pixel.0[3] != 0));
    let drawn = |index: usize| {
        let image = &frames[index].0;
        if index > 0 && solid { moved_frame(&frames[index - 1].0, image) } else { (whole_frame(image, 0, 0, width, height), None) }
    };
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(frames.len());
    let per_worker = frames.len().div_ceil(workers);
    let parts: Vec<Vec<(Drawn, Option<Drawn>)>> = std::thread::scope(|scope| {
        let starts = (0..frames.len()).step_by(per_worker);
        let drawn = &drawn;
        let jobs: Vec<_> = starts.map(|start| scope.spawn(move || (start..frames.len().min(start + per_worker)).map(drawn).collect())).collect();
        jobs.into_iter().map(|job| job.join().unwrap_or_default()).collect()
    });
    let mut encoder = gif::Encoder::new(Vec::new(), screen.0, screen.1, &[])?;
    encoder.set_repeat(gif::Repeat::Infinite)?;
    let mut canvas = RgbaImage::new(width, height);
    for ((image, delay), (whole, sparse)) in frames.iter().zip(parts.into_iter().flatten()) {
        let smaller = sparse.filter(|sparse| sparse.frame.buffer.len() < whole.frame.buffer.len());
        let faithful = smaller.filter(|sparse| sparse.error(&canvas, image) <= whole.error(&canvas, image));
        let mut chosen = faithful.unwrap_or(whole);
        if solid {
            let shown: Vec<_> = chosen.over(&canvas).collect();
            shown.into_iter().for_each(|(x, y, pixel)| canvas.put_pixel(x, y, pixel));
        } else {
            chosen.frame.dispose = gif::DisposalMethod::Background;
        }
        let (numerator, denominator) = delay.numer_denom_ms();
        chosen.frame.delay = u16::try_from(numerator / denominator.max(1) / 10).unwrap_or(u16::MAX);
        encoder.write_lzw_pre_encoded_frame(&chosen.frame)?;
    }
    Ok(encoder.into_inner()?)
}

/// Banner size on the card is 320×96; stills are stored at 2×.
const BANNER_W: u32 = 640;
const BANNER_H: u32 = 192;

/// Center-crops to the banner's 10:3 shape and scales to `width`.
fn banner_crop(source: &RgbaImage, width: u32, filter: imageops::FilterType) -> RgbaImage {
    let (w, h) = source.dimensions();
    let ratio = BANNER_W as f32 / BANNER_H as f32;
    let (cw, ch) = if w as f32 / h as f32 > ratio {
        (((h as f32 * ratio) as u32).clamp(1, w), h)
    } else {
        (w, ((w as f32 / ratio) as u32).clamp(1, h))
    };
    let cropped = imageops::crop_imm(source, (w - cw) / 2, (h - ch) / 2, cw, ch).to_image();
    let height = ((width as f32 / ratio) as u32).max(1);
    imageops::resize(&cropped, width, height, filter)
}

/// Banner file to upload: PNG for stills, GIF (at card size) when animated.
fn encode_banner(source: &AvatarSource) -> anyhow::Result<Vec<u8>> {
    if !source.animated() {
        let mut bytes = Vec::new();
        DynamicImage::ImageRgba8(banner_crop(&source.frames[0].0, BANNER_W, imageops::FilterType::Lanczos3))
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
        return Ok(bytes);
    }
    let mut step = 1;
    loop {
        let frames: Vec<_> = source
            .frames
            .chunks(step)
            .map(|chunk| {
                let delay: u32 = chunk.iter().map(|(_, d)| d.numer_denom_ms().0).sum();
                (
                    banner_crop(&chunk[0].0, BANNER_W / 2, imageops::FilterType::Triangle),
                    image::Delay::from_numer_denom_ms(delay, 1),
                )
            })
            .collect();
        let bytes = encode_gif(&frames)?;
        if bytes.len() <= GIF_LIMIT {
            return Ok(bytes);
        }
        anyhow::ensure!(frames.len() > 8, "o GIF do banner continua grande demais");
        step += 1;
    }
}

/// What the editor holds: the avatar and the banner picked, until saved or discarded.
#[derive(Default)]
pub struct ProfileDrafts {
    avatar: Mutex<Option<Arc<AvatarSource>>>,
    banner: Mutex<Option<Arc<AvatarSource>>>,
}

impl ProfileDrafts {
    fn slot(&self, kind: &str) -> &Mutex<Option<Arc<AvatarSource>>> {
        if kind == "banner" { &self.banner } else { &self.avatar }
    }
}

#[derive(Serialize)]
pub struct ImageSource {
    animated: bool,
    frames: usize,
}

fn keep(drafts: &ProfileDrafts, kind: &str, source: AvatarSource) -> ImageSource {
    let info = ImageSource { animated: source.animated(), frames: source.frames.len() };
    *drafts.slot(kind).lock().unwrap() = Some(Arc::new(source));
    info
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Out<T> + Send + 'static) -> Out<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

/// Asks for a picture or GIF in the file dialog (`choose_profile_avatar`, `choose_banner`);
/// none when it is dismissed. The phone has no file dialog: it uses
/// `profile_pick_image_bytes`.
#[tauri::command]
pub async fn profile_pick_image(
    app: AppHandle,
    drafts: tauri::State<'_, ProfileDrafts>,
    kind: String,
) -> Out<Option<ImageSource>> {
    #[cfg(windows)]
    {
        use crate::dialog;
        let parent = dialog::parent(&app);
        let title = if kind == "banner" { "Escolher banner" } else { "Escolher foto ou GIF" };
        let source = blocking(move || {
            let Some(path) = dialog::open(parent, title, &[dialog::PICTURES], false)?.into_iter().next() else {
                return Ok(None);
            };
            // Decoding a large GIF takes a moment: this is off the UI thread.
            std::fs::read(&path)
                .map_err(anyhow::Error::from)
                .and_then(|bytes| AvatarSource::decode(&bytes))
                .map(Some)
                .map_err(|error| format!("Não foi possível abrir a imagem: {error}"))
        })
        .await?;
        Ok(source.map(|source| keep(&drafts, &kind, source)))
    }
    #[cfg(not(windows))]
    {
        let _ = (app, drafts, kind);
        Err(crate::commands::NOT_ON_PHONE.into())
    }
}

/// The same as `profile_pick_image` for a picture the web view already has the bytes of
/// (an `<input type=file>`): the raw bytes are the body, `kind` ("avatar" or "banner")
/// the `x-kind` header.
#[tauri::command]
pub async fn profile_pick_image_bytes(
    drafts: tauri::State<'_, ProfileDrafts>,
    request: tauri::ipc::Request<'_>,
) -> Out<ImageSource> {
    let kind = request.headers().get("x-kind").and_then(|value| value.to_str().ok()).unwrap_or("avatar").to_string();
    let Some(bytes) = crate::commands::body_bytes(&request) else {
        return Err("imagem inválida".into());
    };
    let source = blocking(move || {
        AvatarSource::decode(&bytes).map_err(|error| format!("Não foi possível abrir a imagem: {error}"))
    })
    .await?;
    Ok(keep(&drafts, &kind, source))
}

/// Resolves a Tenor/Klipy/GIF link (`fetch_profile_gif`, `fetch_banner_gif`).
#[tauri::command]
pub async fn profile_fetch_gif(
    drafts: tauri::State<'_, ProfileDrafts>,
    kind: String,
    link: String,
) -> Out<ImageSource> {
    let source = blocking(move || {
        sealscreen_cloud::media::fetch_gif(&link)
            .and_then(|bytes| AvatarSource::decode(&bytes))
            .map_err(|error| format!("{error:#}"))
    })
    .await?;
    Ok(keep(&drafts, &kind, source))
}

fn gif_bytes(frames: &[(RgbaImage, image::Delay)]) -> Out<(Vec<u8>, &'static str)> {
    Ok((encode_gif(frames).map_err(|e| e.to_string())?, "gif"))
}

fn png_bytes(image: &RgbaImage) -> (Vec<u8>, &'static str) {
    (crate::backdrop::png(image), "png")
}

/// The framed picture, served under `telinha://` (`refresh_profile_preview`,
/// `set_banner_source`). An animated avatar is cropped whole only when `full`; dragging
/// shows its first frame.
#[tauri::command]
pub async fn profile_preview(
    store: tauri::State<'_, std::sync::Arc<crate::media::Store>>,
    drafts: tauri::State<'_, ProfileDrafts>,
    kind: String,
    zoom: f32,
    x: f32,
    y: f32,
    full: bool,
) -> Out<String> {
    let source = drafts.slot(&kind).lock().unwrap().clone().ok_or("nenhuma imagem escolhida")?;
    let store = store.inner().clone();
    blocking(move || {
        let triangle = imageops::FilterType::Triangle;
        let tag = if kind == "banner" { "banner" } else { "avatar" };
        let (bytes, extension) = if kind == "banner" {
            if source.animated() {
                let frames: Vec<_> = source
                    .frames
                    .iter()
                    .map(|(frame, delay)| (banner_crop(frame, BANNER_W / 2, triangle), *delay))
                    .collect();
                gif_bytes(&frames)?
            } else {
                png_bytes(&banner_crop(&source.frames[0].0, BANNER_W, triangle))
            }
        } else if source.animated() && full {
            let frames: Vec<_> =
                source.frames.iter().map(|(frame, delay)| (crop(frame, zoom, x, y, GIF_SIDE, triangle), *delay)).collect();
            gif_bytes(&frames)?
        } else {
            png_bytes(&crop(&source.frames[0].0, zoom, x, y, 256, triangle))
        };
        let prefix = format!("profile/preview-{tag}-");
        let path = format!("{prefix}{}.{extension}", crate::commands::next_id());
        let mime = if extension == "gif" { "image/gif" } else { "image/png" };
        store.remove_prefix(&prefix);
        store.put(path.clone(), mime, bytes);
        Ok(format!("http://telinha.localhost/{path}"))
    })
    .await
}

/// Frees both drafts and their previews (`drop_profile_drafts`).
#[tauri::command]
pub fn profile_discard(store: tauri::State<'_, std::sync::Arc<crate::media::Store>>, drafts: tauri::State<'_, ProfileDrafts>) {
    *drafts.avatar.lock().unwrap() = None;
    *drafts.banner.lock().unwrap() = None;
    store.remove_prefix("profile/preview-");
}

#[derive(Deserialize)]
pub struct AvatarCrop {
    zoom: f32,
    x: f32,
    y: f32,
}

/// `save_profile`: the avatar (a GIF shrunk until it fits, or a 256 px PNG), the banner
/// (`banner`: "keep", "remove" or "upload"), then the profile fields.
#[tauri::command]
pub async fn profile_save(
    state: tauri::State<'_, State>,
    drafts: tauri::State<'_, ProfileDrafts>,
    update: ProfileUpdate,
    avatar: Option<AvatarCrop>,
    banner: String,
) -> Out<User> {
    let api = state.api();
    let avatar =
        avatar.and_then(|crop| drafts.avatar.lock().unwrap().clone().map(|source| (source, crop.zoom, crop.x, crop.y)));
    let banner = match banner.as_str() {
        "keep" => None,
        "remove" => Some(None),
        "upload" => Some(Some(drafts.banner.lock().unwrap().clone().ok_or("nenhum banner escolhido")?)),
        other => return Err(format!("banner inválido: {other}")),
    };
    blocking(move || {
        (|| {
            if let Some((source, zoom, x, y)) = avatar {
                let bytes = if source.animated() {
                    let mut side = GIF_SIDE;
                    loop {
                        let frames: Vec<_> = source
                            .frames
                            .iter()
                            .map(|(frame, delay)| (crop(frame, zoom, x, y, side, imageops::FilterType::Triangle), *delay))
                            .collect();
                        let bytes = encode_gif(&frames)?;
                        if bytes.len() <= GIF_LIMIT {
                            break bytes;
                        }
                        anyhow::ensure!(side > 64, "o GIF continua grande demais mesmo reduzido");
                        side -= 32;
                    }
                } else {
                    let mut bytes = Vec::new();
                    DynamicImage::ImageRgba8(crop(&source.frames[0].0, zoom, x, y, 256, imageops::FilterType::Lanczos3))
                        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
                    bytes
                };
                api.update_avatar(&bytes)?;
            }
            match banner {
                Some(Some(source)) => {
                    api.update_banner(&encode_banner(&source)?)?;
                }
                Some(None) => api.remove_banner()?,
                None => {}
            }
            api.update_profile(&update)
        })()
        .map_err(|error| error.to_string())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn full_frames(frames: &[(RgbaImage, image::Delay)]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(&mut bytes, 10);
        encoder.set_repeat(image::codecs::gif::Repeat::Infinite).unwrap();
        encoder.encode_frames(frames.iter().map(|(image, delay)| image::Frame::from_parts(image.clone(), 0, 0, *delay))).unwrap();
        drop(encoder);
        bytes
    }

    fn played(bytes: &[u8]) -> Vec<(RgbaImage, u32)> {
        images::Animation::gif(bytes).unwrap().read(1, images::browser_ms, |frame| frame).unwrap()
    }

    fn timed(frames: impl Iterator<Item = RgbaImage>) -> Vec<(RgbaImage, image::Delay)> {
        frames.enumerate().map(|(index, frame)| (frame, image::Delay::from_numer_denom_ms(30 + index as u32 * 10, 1))).collect()
    }

    fn error(frames: &[(RgbaImage, image::Delay)], bytes: &[u8]) -> f64 {
        let pairs = frames.iter().zip(played(bytes));
        let sums = pairs.map(|((source, _), (shown, _))| source.as_raw().iter().zip(shown.as_raw()).map(|(a, b)| (f64::from(*a) - f64::from(*b)).powi(2)).sum::<f64>());
        sums.sum::<f64>() / (frames.len() * frames[0].0.as_raw().len()) as f64
    }

    fn ball(x: u32, y: u32, step: u32) -> bool {
        (x as i32 - 20 - step as i32 * 9).pow(2) + (y as i32 - 40).pow(2) < 200
    }

    #[test]
    fn a_gif_of_what_moves_shows_the_same_pixels() {
        let still = |x: u32, y: u32| Rgba([(x / 16 * 16) as u8, (y / 16 * 16) as u8, 60, 255]);
        let mut frames = timed((0..8).map(|step| RgbaImage::from_fn(128, 128, |x, y| if ball(x, y, step) { Rgba([250, 220, 40, 255]) } else { still(x, y) })));
        frames.push(frames[7].clone());
        let (bytes, full) = (encode_gif(&frames).unwrap(), full_frames(&frames));
        assert!(played(&bytes) == played(&full));
        assert!(played(&bytes).iter().zip(&frames).all(|((shown, _), (source, _))| shown == source));
        assert!(bytes.len() * 3 < full.len(), "{} of {}", bytes.len(), full.len());
        assert_eq!(gif::DecodeOptions::new().read_info(Cursor::new(&bytes)).unwrap().repeat(), gif::Repeat::Infinite);
    }

    #[test]
    fn a_gif_of_many_colors_is_smaller_and_as_faithful() {
        let photo = |x: u32, y: u32, shift: u32| Rgba([((x + shift) * 2) as u8, (y * 2) as u8, ((x * y / 40 + shift) % 256) as u8, 255]);
        let calm = timed((0..10).map(|step| RgbaImage::from_fn(128, 128, |x, y| if ball(x, y, step) { photo(y, x, step * 5) } else { photo(x, y, 0) })));
        let busy = timed((0..6).map(|step| RgbaImage::from_fn(128, 96, |x, y| photo(x, y, step * 3))));
        for frames in [&calm, &busy] {
            let (bytes, full) = (encode_gif(frames).unwrap(), full_frames(frames));
            let (now, before) = (error(frames, &bytes), error(frames, &full));
            assert!(bytes.len() <= full.len(), "{} of {}", bytes.len(), full.len());
            assert!(now <= before, "{now} against {before}");
        }
        assert!(encode_gif(&calm).unwrap().len() * 2 < full_frames(&calm).len());
    }

    #[test]
    fn a_see_through_gif_leaves_no_trail() {
        let frames = timed((0..5).map(|step| RgbaImage::from_fn(96, 80, |x, y| if ball(x, y, step) { Rgba([250, 220, 40, 255]) } else { Rgba([0, 0, 0, 0]) })));
        let shown = played(&encode_gif(&frames).unwrap());
        assert!(shown.iter().zip(&frames).all(|((shown, _), (source, _))| shown.pixels().zip(source.pixels()).all(|(a, b)| a.0[3] == b.0[3])));
    }
}
