//! Pictures sent in chat: compressed here before they leave (a picture of at most
//! 1920 pixels, and a small preview for the chat), kept in a cache on disk once
//! downloaded, and fetched only when someone looks at them.
//!
//! A chat picture is named by a key, `telinha:<chat>|<id>|<p or f>` (preview or full),
//! wherever the app names pictures by address (the image cache, the viewer).

use anyhow::{Context as _, Result, bail, ensure};
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage, codecs::jpeg::JpegEncoder};
use sealscreen_cloud::{Api, ImageUpload};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
};

/// Longest side of a picture as sent, and of its preview in the chat.
const FULL_SIDE: u32 = 1920;
const PREVIEW_SIDE: u32 = 640;
/// What a compressed picture should stay under; quality and size step down until it does.
const FULL_TARGET: usize = 900_000;
/// Animated GIFs are sent as they are, up to this.
const MAX_GIF: usize = 4_000_000;
/// Files larger than this are not even opened.
pub const MAX_SOURCE: u64 = 40_000_000;
/// Pictures attached to one message at most.
pub const MAX_ATTACHMENTS: usize = 4;
/// The cache of downloaded chat pictures is trimmed back to this.
const CACHE_LIMIT: u64 = 400_000_000;

const KEY: &str = "telinha:";

/// A picture compressed and ready to go, with what the composer shows of it.
pub struct Prepared {
    pub upload: Arc<ImageUpload>,
    /// The preview, for the composer and the message while it is sent.
    pub thumb: Arc<gpui::RenderImage>,
}

/// A picture attached in the composer: still being compressed, ready, or refused.
pub struct Attachment {
    pub id: u64,
    pub name: String,
    pub ready: Option<Result<Prepared, String>>,
}

/// A new id for an attachment in the composer.
pub fn next_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The key of a chat picture (`preview` or the full one).
pub fn key(room: &str, id: &str, preview: bool) -> String {
    format!("{KEY}{room}|{id}|{}", if preview { "p" } else { "f" })
}

/// Whether `url` names a chat picture rather than an address.
pub fn is_key(url: &str) -> bool {
    url.starts_with(KEY)
}

/// The preview's key for a full picture's key.
pub fn preview_key(full: &str) -> String {
    full.strip_suffix("|f").map_or_else(|| full.to_string(), |base| format!("{base}|p"))
}

fn parse_key(key: &str) -> Option<(&str, &str, bool)> {
    let mut parts = key.strip_prefix(KEY)?.split('|');
    let (room, id, size) = (parts.next()?, parts.next()?, parts.next()?);
    Some((room, id, size == "p"))
}

fn cache_dir() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("SealScreen\\cache\\imagens")
}

/// Downloads what `url` names: a chat picture or any https address (a GIF, a link
/// preview's picture), from the cache on disk when it was seen before. The chat frees
/// the decoded images it no longer shows and decodes them again from there. At most
/// `max_bytes`.
pub fn fetch(api: &Api, url: &str, max_bytes: u64) -> Result<Vec<u8>> {
    let Some((room, id, preview)) = parse_key(url) else {
        // Named by a hash of the address (ids are hexadecimal: no `u` to clash with).
        let file = cache_dir().join(format!("u{:016x}", fnv1a(url)));
        if let Some(bytes) = cached(&file) {
            ensure!(bytes.len() as u64 <= max_bytes, "GIF grande demais");
            return Ok(bytes);
        }
        let bytes = sealscreen_cloud::media::fetch_media(url, max_bytes)?;
        keep(&file, &bytes);
        return Ok(bytes);
    };
    ensure!(id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'), "imagem inválida");
    let file = cache_dir().join(format!("{id}{}", if preview { ".p" } else { "" }));
    if let Some(bytes) = cached(&file) {
        return Ok(bytes);
    }
    let bytes = api.chat_image(room, id, preview, max_bytes)?;
    keep(&file, &bytes);
    Ok(bytes)
}

/// A file of the cache, if there.
fn cached(file: &Path) -> Option<Vec<u8>> {
    let bytes = std::fs::read(file).ok()?;
    // Seen again: it stays in the cache longer than the ones nobody opens.
    let _ = std::fs::File::options().append(true).open(file).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    Some(bytes)
}

/// Writes a file of the cache whole (written aside, then renamed), so another download
/// never reads it half done.
fn keep(file: &Path, bytes: &[u8]) {
    if std::fs::create_dir_all(cache_dir()).is_ok() {
        let part = file.with_extension(format!("{}.part", next_id()));
        if std::fs::write(&part, bytes).is_err() || std::fs::rename(&part, file).is_err() {
            let _ = std::fs::remove_file(&part);
        }
    }
}

/// A steady 64-bit hash (FNV-1a), to name files after addresses.
fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// Deletes the least recently seen pictures of the cache past `CACHE_LIMIT`.
pub fn trim_cache() {
    let Ok(entries) = std::fs::read_dir(cache_dir()) else { return };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), entry.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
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

/// `image` no larger than `side` on its longest side.
fn fit(image: &DynamicImage, side: u32) -> DynamicImage {
    if image.width().max(image.height()) <= side {
        image.clone()
    } else {
        image.resize(side, side, image::imageops::FilterType::Lanczos3)
    }
}

fn opaque(image: &DynamicImage) -> bool {
    !image.color().has_alpha() || image.to_rgba8().pixels().all(|p| p.0[3] == 255)
}

fn jpeg(image: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality).encode_image(&DynamicImage::ImageRgb8(image.to_rgb8()))?;
    Ok(bytes)
}

fn png(image: &DynamicImage) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    DynamicImage::ImageRgba8(image.to_rgba8()).write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)?;
    Ok(bytes)
}

/// The picture compressed: JPEG when it has no transparency (quality, then size,
/// stepping down until it fits `FULL_TARGET`), PNG otherwise (size stepping down).
fn compress(image: &DynamicImage) -> Result<(Vec<u8>, u32, u32)> {
    let keep_alpha = !opaque(image);
    let mut side = FULL_SIDE;
    loop {
        let sized = fit(image, side);
        let mut best = None;
        for quality in [84, 74, 64] {
            let bytes = if keep_alpha { png(&sized)? } else { jpeg(&sized, quality)? };
            let fits = bytes.len() <= FULL_TARGET;
            best = Some(bytes);
            if fits || keep_alpha {
                break;
            }
        }
        let bytes = best.context("imagem vazia")?;
        if bytes.len() <= FULL_TARGET || side <= 960 {
            return Ok((bytes, sized.width(), sized.height()));
        }
        side = side * 3 / 4;
    }
}

/// The small version shown in the chat.
fn preview(image: &DynamicImage) -> Result<(Vec<u8>, RgbaImage)> {
    let small = fit(image, PREVIEW_SIDE);
    let bytes = if opaque(&small) { jpeg(&small, 72)? } else { png(&small)? };
    Ok((bytes, small.to_rgba8()))
}

/// Whether `bytes` is a GIF with more than one frame.
fn animated_gif(bytes: &[u8]) -> bool {
    use image::AnimationDecoder;
    bytes.starts_with(b"GIF8")
        && image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
            .is_ok_and(|decoder| decoder.into_frames().take(2).count() > 1)
}

/// Compresses the picture in `bytes` for sending. Slow: run it off the UI thread.
pub fn prepare(bytes: &[u8]) -> Result<Prepared> {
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
    let (preview, thumb) = preview(&image)?;
    Ok(Prepared {
        upload: Arc::new(ImageUpload { image: full, preview, width, height }),
        thumb: crate::assets::render_image(thumb),
    })
}

/// Reads and compresses the picture at `path`.
pub fn prepare_file(path: &Path) -> Result<Prepared> {
    let size = std::fs::metadata(path).context("não foi possível abrir o arquivo")?.len();
    ensure!(size <= MAX_SOURCE, "arquivo grande demais (máximo 40 MB)");
    prepare(&std::fs::read(path).context("não foi possível abrir o arquivo")?)
}

/// Whether a dropped or chosen file looks like a picture, by its name.
pub fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "jfif" | "webp" | "gif" | "bmp" | "tif" | "tiff" | "ico"))
}

/// A file name for a downloaded chat picture, by what its bytes are.
pub fn file_name(id: &str, bytes: &[u8]) -> String {
    let extension = match image::guess_format(bytes) {
        Ok(image::ImageFormat::Png) => "png",
        Ok(image::ImageFormat::Gif) => "gif",
        Ok(image::ImageFormat::WebP) => "webp",
        _ => "jpg",
    };
    format!("telinha-{}.{extension}", id.chars().take(8).collect::<String>())
}

/// The id inside a chat picture's key.
pub fn key_id(key: &str) -> Option<&str> {
    parse_key(key).map(|(_, id, _)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(image: DynamicImage, format: image::ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        image.write_to(&mut Cursor::new(&mut bytes), format).unwrap();
        bytes
    }

    /// A noisy picture, which compresses about as badly as a photo.
    fn noisy(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| {
            let n = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)).wrapping_mul(2_246_822_519);
            image::Rgb([(n >> 8) as u8, (n >> 16) as u8, (x + y) as u8])
        }))
    }

    #[test]
    fn big_photos_shrink_and_compress() {
        let prepared = prepare(&encoded(noisy(4000, 3000), image::ImageFormat::Png)).unwrap();
        let upload = &prepared.upload;
        assert!(upload.width <= FULL_SIDE && upload.height <= FULL_SIDE);
        assert_eq!(upload.width * 3, upload.height * 4);
        assert!(upload.image.len() <= FULL_TARGET, "{} bytes", upload.image.len());
        assert!(upload.image.starts_with(&[0xFF, 0xD8, 0xFF]));
        assert!(upload.preview.len() < upload.image.len());
        let thumb = prepared.thumb.size(0);
        assert_eq!(thumb.width.0.max(thumb.height.0) as u32, PREVIEW_SIDE);
    }

    #[test]
    fn transparency_stays() {
        let clear = DynamicImage::ImageRgba8(RgbaImage::from_pixel(300, 200, image::Rgba([10, 20, 30, 100])));
        let prepared = prepare(&encoded(clear, image::ImageFormat::Png)).unwrap();
        assert!(prepared.upload.image.starts_with(&[137, 80, 78, 71]));
        assert_eq!((prepared.upload.width, prepared.upload.height), (300, 200));
        assert!(prepare(b"isto nao e imagem").is_err());
    }

    #[test]
    fn keys_name_chat_pictures() {
        let preview = key("g/c", "1234-ab", true);
        assert!(is_key(&preview));
        assert_eq!(parse_key(&preview), Some(("g/c", "1234-ab", true)));
        assert_eq!(preview_key(&key("g/c", "1234-ab", false)), preview);
        assert_eq!(key_id(&preview), Some("1234-ab"));
        assert!(!is_key("https://example.com/a.png"));
    }
}
