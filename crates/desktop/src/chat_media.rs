//! Pictures in the chat (ported from `crates/app/src/ui/attach.rs` and `image_viewer.rs`):
//! link previews, pictures compressed before they are sent, and saving a picture to disk.
//!
//! A chat picture is named by a key, `telinha:<chat>|<id>|<p or f>` (preview or full),
//! wherever the web view names pictures by address.

use crate::{commands::State, images, media};
use anyhow::{Context as _, Result, bail, ensure};
use image::{DynamicImage, ImageDecoder, ImageReader, RgbImage, codecs::jpeg::JpegEncoder};
use sealscreen_cloud::{ChatMessage, ImageUpload, embed::Embed};
use serde::Serialize;
use std::{
    borrow::Cow,
    collections::HashMap,
    io::Cursor,
    path::Path,
    sync::{Arc, Mutex},
};
use tauri::AppHandle;

type Out<T> = Result<T, String>;

/// Longest side of a picture as sent, and of its preview in the chat.
const FULL_SIDE: u32 = 1920;
const PREVIEW_SIDE: u32 = 640;
/// What a compressed picture should stay under; quality and size step down until it does.
const FULL_TARGET: usize = 900_000;
/// Animated GIFs are sent as they are, up to this.
const MAX_GIF: usize = 4_000_000;
/// Files larger than this are not even opened.
const MAX_SOURCE: u64 = 40_000_000;

#[cfg(windows)]
const KEY: &str = "telinha:";

/// The pictures compressed and waiting in the composer, by the id the web view gave them.
#[derive(Default)]
pub struct Uploads(Mutex<HashMap<u64, Arc<ImageUpload>>>);

#[cfg(windows)]
fn parse_key(key: &str) -> Option<(&str, &str, bool)> {
    let mut parts = key.strip_prefix(KEY)?.split('|');
    let (room, id, size) = (parts.next()?, parts.next()?, parts.next()?);
    Some((room, id, size == "p"))
}

/// A file name for a downloaded chat picture, by what its bytes are.
#[cfg(windows)]
fn file_name(id: &str, bytes: &[u8]) -> String {
    let extension = match image::guess_format(bytes) {
        Ok(image::ImageFormat::Png) => "png",
        Ok(image::ImageFormat::Gif) => "gif",
        Ok(image::ImageFormat::WebP) => "webp",
        _ => "jpg",
    };
    format!("telinha-{}.{extension}", id.chars().take(8).collect::<String>())
}

/// A file name for the picture at `url`: the last part of its path.
#[cfg(windows)]
fn url_file_name(url: &str) -> String {
    let name = url
        .split(['?', '#'])
        .next()
        .and_then(|path| path.rsplit('/').next())
        .filter(|name| !name.is_empty())
        .unwrap_or("imagem");
    let name: String = name.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
    if name.contains('.') { name } else { format!("{name}.png") }
}

/// Downloads what `url` names: a chat picture or any https address, at most `max_bytes`.
#[cfg(windows)]
fn fetch(api: &sealscreen_cloud::Api, url: &str, max_bytes: u64) -> Result<Vec<u8>> {
    let Some((room, id, preview)) = parse_key(url) else {
        return sealscreen_cloud::media::fetch_media(url, max_bytes);
    };
    ensure!(id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'), "imagem inválida");
    api.chat_image(room, id, preview, max_bytes)
}

// ------------------------------------------------------------------ compressing

/// `image` no larger than `side` on its longest side.
fn fit(image: &DynamicImage, side: u32) -> Cow<'_, DynamicImage> {
    if image.width().max(image.height()) <= side {
        Cow::Borrowed(image)
    } else {
        Cow::Owned(image.resize(side, side, image::imageops::FilterType::Lanczos3))
    }
}

fn opaque(image: &DynamicImage) -> bool {
    match image {
        DynamicImage::ImageRgba8(pixels) => pixels.pixels().all(|p| p.0[3] == 255),
        _ => !image.color().has_alpha() || image.to_rgba8().pixels().all(|p| p.0[3] == 255),
    }
}

fn rgb(image: &DynamicImage) -> Cow<'_, RgbImage> {
    image.as_rgb8().map_or_else(|| Cow::Owned(image.to_rgb8()), Cow::Borrowed)
}

fn jpeg(image: &RgbImage, quality: u8) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality).encode_image(image)?;
    Ok(bytes)
}

fn png(image: &DynamicImage) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let pixels = image.as_rgba8().map_or_else(|| Cow::Owned(image.to_rgba8()), Cow::Borrowed);
    pixels.write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)?;
    Ok(bytes)
}

/// The picture compressed: JPEG when it has no transparency (quality, then size,
/// stepping down until it fits `FULL_TARGET`), PNG otherwise (size stepping down).
fn compress(image: &DynamicImage) -> Result<(Vec<u8>, u32, u32)> {
    let keep_alpha = !opaque(image);
    let mut side = FULL_SIDE;
    loop {
        let sized = fit(image, side);
        let bytes = if keep_alpha {
            png(&sized)?
        } else {
            let pixels = rgb(&sized);
            let mut best = jpeg(&pixels, 84)?;
            for quality in [74, 64] {
                if best.len() > FULL_TARGET {
                    best = jpeg(&pixels, quality)?;
                }
            }
            best
        };
        if bytes.len() <= FULL_TARGET || side <= 960 {
            return Ok((bytes, sized.width(), sized.height()));
        }
        side = side * 3 / 4;
    }
}

/// The small version shown in the chat, with its size.
fn preview(image: &DynamicImage) -> Result<(Vec<u8>, u32, u32)> {
    let small = fit(image, PREVIEW_SIDE);
    let bytes = if opaque(&small) { jpeg(&rgb(&small), 72)? } else { png(&small)? };
    Ok((bytes, small.width(), small.height()))
}

/// Whether `bytes` is a GIF with more than one frame.
fn animated_gif(bytes: &[u8]) -> bool {
    use image::AnimationDecoder;
    bytes.starts_with(b"GIF8")
        && image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
            .is_ok_and(|decoder| decoder.into_frames().take(2).count() > 1)
}

/// Compresses the picture in `bytes` for sending, with the size of its preview. Slow.
fn prepare(bytes: &[u8]) -> Result<(ImageUpload, u32, u32)> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    ensure!(reader.format().is_some(), "isso não é uma imagem");
    let mut decoder = reader.into_decoder().context("não foi possível ler a imagem")?;
    // Phone photos are stored sideways and say which way is up.
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).context("não foi possível ler a imagem")?;
    image.apply_orientation(orientation);
    ensure!(image.width() > 0 && image.height() > 0, "imagem vazia");
    let (full, width, height) = if animated_gif(bytes) {
        if bytes.len() > MAX_GIF {
            bail!("GIF grande demais: o máximo é 4 MB");
        }
        (bytes.to_vec(), image.width(), image.height())
    } else {
        compress(&image)?
    };
    let (preview, thumb_width, thumb_height) = preview(&image)?;
    Ok((ImageUpload { image: full, preview, width, height }, thumb_width, thumb_height))
}

/// Reads and compresses the picture at `path`.
fn prepare_file(path: &Path) -> Result<(ImageUpload, u32, u32)> {
    let size = std::fs::metadata(path).context("não foi possível abrir o arquivo")?.len();
    ensure!(size <= MAX_SOURCE, "arquivo grande demais (máximo 40 MB)");
    prepare(&std::fs::read(path).context("não foi possível abrir o arquivo")?)
}

// ------------------------------------------------------------------ commands

/// A link's preview (`fetch_embed`), none when the page has nothing to show.
#[tauri::command]
pub async fn embed_fetch(url: String) -> Out<Option<Embed>> {
    tauri::async_runtime::spawn_blocking(move || {
        sealscreen_cloud::embed::fetch_embed(&url).map_err(|error| format!("{error:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Asks for pictures to send, in the file dialog: their paths, none when dismissed. The
/// phone has no file dialog: it sends the bytes of an `<input type=file>` to
/// `image_prepare_bytes`.
#[tauri::command]
pub async fn image_pick(app: AppHandle) -> Out<Vec<String>> {
    #[cfg(windows)]
    {
        use crate::dialog;
        let parent = dialog::parent(&app);
        tauri::async_runtime::spawn_blocking(move || {
            dialog::open(parent, "Escolher imagens", &[dialog::PICTURES], true)
                .map(|paths| paths.into_iter().map(|path| path.display().to_string()).collect())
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

#[derive(Serialize)]
pub struct PreparedInfo {
    id: u64,
    /// The preview, as a `data:` URL.
    thumb: String,
    thumb_width: u32,
    thumb_height: u32,
    /// Size of the compressed picture that will be uploaded.
    bytes: usize,
}

async fn prepared(
    uploads: &Uploads,
    id: u64,
    work: impl FnOnce() -> Result<(ImageUpload, u32, u32)> + Send + 'static,
) -> Out<PreparedInfo> {
    let (upload, thumb_width, thumb_height) = tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|error| format!("{error:#}"))?;
    let info = PreparedInfo {
        id,
        thumb: images::data_url(media::sniff(&upload.preview), &upload.preview),
        thumb_width,
        thumb_height,
        bytes: upload.image.len(),
    };
    uploads.0.lock().unwrap().insert(id, Arc::new(upload));
    Ok(info)
}

#[tauri::command]
pub async fn image_prepare_file(uploads: tauri::State<'_, Uploads>, id: u64, path: String) -> Out<PreparedInfo> {
    prepared(&uploads, id, move || prepare_file(Path::new(&path))).await
}

/// A pasted picture: the raw bytes are the body, its id the `x-id` header.
#[tauri::command]
pub async fn image_prepare_bytes(
    uploads: tauri::State<'_, Uploads>,
    request: tauri::ipc::Request<'_>,
) -> Out<PreparedInfo> {
    let id: u64 = request
        .headers()
        .get("x-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
        .ok_or("faltou o id da imagem")?;
    let Some(bytes) = crate::commands::body_bytes(&request) else {
        return Err("imagem inválida".into());
    };
    prepared(&uploads, id, move || {
        ensure!(bytes.len() as u64 <= MAX_SOURCE, "arquivo grande demais (máximo 40 MB)");
        prepare(&bytes)
    })
    .await
}

/// Lets go of a picture that was not sent.
#[tauri::command]
pub fn image_discard(uploads: tauri::State<'_, Uploads>, id: u64) {
    uploads.0.lock().unwrap().remove(&id);
}

/// Sends a message with the picture prepared as `prepared`.
#[tauri::command]
pub async fn api_send_image_message(
    state: tauri::State<'_, State>,
    uploads: tauri::State<'_, Uploads>,
    room: String,
    content: String,
    nonce: String,
    reply: Option<(String, bool)>,
    prepared: u64,
) -> Out<ChatMessage> {
    let api = state.api();
    let upload = uploads.0.lock().unwrap().remove(&prepared).ok_or("a imagem não está mais disponível")?;
    tauri::async_runtime::spawn_blocking(move || {
        api.send_image_message(&room, &content, &nonce, reply.as_ref().map(|(id, ping)| (id.as_str(), *ping)), &upload)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Asks where to save the picture (`image`: a chat key or an https address), then
/// downloads it there. The path, none when the dialog is dismissed.
#[tauri::command]
pub async fn save_image(
    app: AppHandle,
    state: tauri::State<'_, State>,
    image: String,
    name: String,
) -> Out<Option<String>> {
    #[cfg(windows)]
    {
        use crate::dialog;
        use std::path::PathBuf;
        let api = state.api();
        let parent = dialog::parent(&app);
        tauri::async_runtime::spawn_blocking(move || {
            let downloads = std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Downloads"));
            // A chat picture is named after its id; its kind is only known once downloaded.
            let name = if name.is_empty() { url_file_name(&image) } else { name };
            let filters = [dialog::PICTURES, ("Todos os arquivos", "*.*")];
            let Some(path) = dialog::save(parent, "Salvar imagem", downloads.as_deref(), &name, &filters)? else {
                return Ok(None);
            };
            let bytes = fetch(&api, &image, 100_000_000).map_err(|e| format!("{e:#}"))?;
            // A chat picture keeps the name picked, with the extension of what it really is.
            let path = match parse_key(&image) {
                Some((_, id, _)) => {
                    let real = file_name(id, &bytes);
                    path.with_extension(real.rsplit('.').next().unwrap_or("jpg"))
                }
                None => path,
            };
            std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
            Ok(Some(path.display().to_string()))
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        let _ = (app, state, image, name);
        Err(crate::commands::NOT_ON_PHONE.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn pictures_are_compressed_the_same_whatever_their_pixels_come_in() {
        let busy = |alpha: u8| RgbaImage::from_fn(1400, 1000, |x, y| Rgba([(x * y % 251) as u8, (x * 7 % 256) as u8, (y * 13 + x * x % 97) as u8, alpha]));
        let photo = DynamicImage::ImageRgba8(busy(255));
        let (bytes, width, height) = compress(&photo).unwrap();
        assert!(bytes.starts_with(&[0xFF, 0xD8]) && width <= 1400 && height <= 1000);
        assert!(compress(&DynamicImage::ImageRgb8(photo.to_rgb8())).unwrap().0 == bytes);
        assert_eq!(preview(&photo).unwrap().1, 640);
        let clear = DynamicImage::ImageRgba8(busy(120));
        let (kept, w, h) = compress(&clear).unwrap();
        assert!(kept.starts_with(&[0x89, b'P']) && (w, h) != (1400, 1000));
        let small = DynamicImage::ImageRgba8(RgbaImage::from_pixel(30, 20, Rgba([10, 200, 30, 90])));
        assert_eq!(image::load_from_memory(&compress(&small).unwrap().0).unwrap().into_rgba8(), small.into_rgba8());
    }
}
