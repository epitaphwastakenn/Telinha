use super::overlay::{Command, CommandSender};
use super::raster::{BadgeSprite, Rect, blend_premul, blend_span};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::thread;

const AVATAR_DIAM: u32 = 22;
const DEFAULT_AVATAR_PNG: &[u8] = include_bytes!("../../../../web/public/avatar.png");

/// Decodes raw image bytes into a center-cropped circular `diam x diam` premultiplied BGRA sprite.
fn decode_avatar_circle(bytes: &[u8], diam: u32) -> Option<Vec<u32>> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let side = w.min(h);
    let ox = (w - side) / 2;
    let oy = (h - side) / 2;
    let cropped = image::imageops::crop_imm(&img, ox, oy, side, side).to_image();
    let resized =
        image::imageops::resize(&cropped, diam, diam, image::imageops::FilterType::Triangle);

    let center = diam as f32 * 0.5;
    let radius = center - 0.5;
    let mut out = vec![0u32; (diam * diam) as usize];
    for py in 0..diam {
        let dy = py as f32 + 0.5 - center;
        for px in 0..diam {
            let dx = px as f32 + 0.5 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = (radius + 0.6 - dist).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let p = resized.get_pixel(px, py).0;
            let a = (p[3] as f32 / 255.0) * cov;
            let pr = (p[0] as f32 * a).round().clamp(0.0, 255.0) as u32;
            let pg = (p[1] as f32 * a).round().clamp(0.0, 255.0) as u32;
            let pb = (p[2] as f32 * a).round().clamp(0.0, 255.0) as u32;
            let pa = (a * 255.0).round().clamp(0.0, 255.0) as u32;
            out[(py * diam + px) as usize] = (pa << 24) | (pr << 16) | (pg << 8) | pb;
        }
    }
    Some(out)
}

fn default_avatar_circle() -> &'static Vec<u32> {
    static DEFAULT: OnceLock<Vec<u32>> = OnceLock::new();
    DEFAULT.get_or_init(|| {
        decode_avatar_circle(DEFAULT_AVATAR_PNG, AVATAR_DIAM)
            .unwrap_or_else(|| vec![0u32; (AVATAR_DIAM * AVATAR_DIAM) as usize])
    })
}

fn xml_escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            '\'' => "&apos;".into(),
            c if c.is_control() => " ".into(),
            c => c.to_string(),
        })
        .collect()
}

/// Renders the user's circular avatar + bold display name inside a dark glass pill with a
/// colored glowing border into a cached `BadgeSprite`.
fn build_badge_sprite(display_name: &str, color: u32, avatar_circle: &[u32]) -> Option<BadgeSprite> {
    use resvg::{tiny_skia, usvg};
    let clean_name = display_name.trim();
    if clean_name.is_empty() {
        return None;
    }
    let short_name: String = if clean_name.chars().count() > 22 {
        let mut s: String = clean_name.chars().take(21).collect();
        s.push('…');
        s
    } else {
        clean_name.to_string()
    };

    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        let windows = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let fonts_dir = PathBuf::from(windows).join("Fonts");
        let _ = db.load_font_file(fonts_dir.join("segoeuib.ttf"));
        let _ = db.load_font_file(fonts_dir.join("segoeui.ttf"));
        if db.is_empty() {
            db.load_system_fonts();
        }
        Arc::new(db)
    });

    // Brighten the text color slightly toward white so it is always crisp on dark glass
    let r_col = ((color >> 16) & 0xFF) as f32;
    let g_col = ((color >> 8) & 0xFF) as f32;
    let b_col = (color & 0xFF) as f32;
    let tr = (r_col + (255.0 - r_col) * 0.22).round().clamp(0.0, 255.0) as u8;
    let tg = (g_col + (255.0 - g_col) * 0.22).round().clamp(0.0, 255.0) as u8;
    let tb = (b_col + (255.0 - b_col) * 0.22).round().clamp(0.0, 255.0) as u8;

    let max_text_w = 200u32;
    let pill_h = 28usize;
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{max_text_w}" height="{pill_h}" viewBox="0 0 {max_text_w} {pill_h}"><text x="1" y="18.5" font-family="Segoe UI" font-weight="700" font-size="12.5" fill="#{tr:02X}{tg:02X}{tb:02X}">{}</text></svg>"##,
        xml_escape(&short_name)
    );
    let options = usvg::Options {
        fontdb: fonts.clone(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(&svg, &options).ok()?;
    let mut text_pixmap = tiny_skia::Pixmap::new(max_text_w, pill_h as u32)?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut text_pixmap.as_mut());

    // Measure actual rightmost painted pixel of text
    let mut text_w = 0usize;
    let tp = text_pixmap.pixels();
    for py in 0..pill_h {
        for px in 0..(max_text_w as usize) {
            if tp[py * (max_text_w as usize) + px].alpha() > 8 && px + 1 > text_w {
                text_w = px + 1;
            }
        }
    }
    if text_w == 0 {
        text_w = (short_name.chars().count() * 7).clamp(24, 160);
    }

    let avatar_d = AVATAR_DIAM as usize;
    let pad_left = 4usize;
    let gap = 6usize;
    let pad_right = 10usize;
    let text_x = pad_left + avatar_d + gap;
    let width = (text_x + text_w + pad_right).clamp(48, 250);
    let height = pill_h;
    let mut pixels = vec![0u32; width * height];

    let r_rad = height as f32 * 0.5;
    for py in 0..height {
        let fy = py as f32 + 0.5;
        let cy = r_rad;
        for px in 0..width {
            let fx = px as f32 + 0.5;
            let cx = fx.clamp(r_rad, width as f32 - r_rad);
            let dist = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();

            let cov = (r_rad + 0.5 - dist).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }

            // Border around the pill (1.3px thick)
            let border_d = (dist - (r_rad - 1.2)).abs();
            let border_cov = (1.15 - border_d).clamp(0.0, 1.0) * cov;

            let bg_a = 0.88 * cov;
            let brd_a = 0.82 * border_cov;

            let out_a = (brd_a + bg_a * (1.0 - brd_a)).clamp(0.0, 1.0);
            let out_r = r_col * brd_a + 12.0 * bg_a * (1.0 - brd_a);
            let out_g = g_col * brd_a + 14.0 * bg_a * (1.0 - brd_a);
            let out_b = b_col * brd_a + 20.0 * bg_a * (1.0 - brd_a);

            let pr = out_r.round().clamp(0.0, 255.0) as u32;
            let pg = out_g.round().clamp(0.0, 255.0) as u32;
            let pb = out_b.round().clamp(0.0, 255.0) as u32;
            let pa = (out_a * 255.0).round().clamp(0.0, 255.0) as u32;
            pixels[py * width + px] = (pa << 24) | (pr << 16) | (pg << 8) | pb;
        }
    }

    // Blit circular avatar at (pad_left, (height - avatar_d) / 2)
    let av_y0 = (height - avatar_d) / 2;
    if avatar_circle.len() == avatar_d * avatar_d {
        for ay in 0..avatar_d {
            for ax in 0..avatar_d {
                let src = avatar_circle[ay * avatar_d + ax];
                let sa = (src >> 24) & 0xFF;
                if sa == 0 {
                    continue;
                }
                let dst_idx = (av_y0 + ay) * width + (pad_left + ax);
                pixels[dst_idx] = blend_premul(pixels[dst_idx], src, 1.0);
            }
        }
    }

    // Blit rendered text at (text_x, 0)
    for ty in 0..height {
        for tx in 0..text_w {
            if text_x + tx >= width {
                break;
            }
            let p = tp[ty * (max_text_w as usize) + tx];
            if p.alpha() == 0 {
                continue;
            }
            let src = ((p.alpha() as u32) << 24)
                | ((p.red() as u32) << 16)
                | ((p.green() as u32) << 8)
                | (p.blue() as u32);
            let dst_idx = ty * width + (text_x + tx);
            pixels[dst_idx] = blend_premul(pixels[dst_idx], src, 1.0);
        }
    }

    Some(BadgeSprite {
        width,
        height,
        pixels,
    })
}

pub(super) fn blit_badge(
    canvas: &mut [u32],
    side: usize,
    badge: &BadgeSprite,
    dst_x: isize,
    dst_y: isize,
    opacity: f32,
) -> Option<Rect> {
    let left = dst_x.clamp(0, side as isize) as usize;
    let right = (dst_x + badge.width as isize).clamp(0, side as isize) as usize;
    let top = dst_y.clamp(0, side as isize) as usize;
    let bottom = (dst_y + badge.height as isize).clamp(0, side as isize) as usize;
    if opacity <= 0.01 || left >= right || top >= bottom {
        return None;
    }
    let skipped = (left as isize - dst_x) as usize;
    for (by, line) in badge.pixels.chunks_exact(badge.width).enumerate() {
        let py = dst_y + by as isize;
        if py < 0 || py >= side as isize {
            continue;
        }
        let row = (py as usize) * side;
        blend_span(&mut canvas[row + left..row + right], &line[skipped..], opacity);
    }
    Some((left as i32, top as i32, right as i32 - 1, bottom as i32 - 1))
}

struct HeldBadge {
    user_id: String,
    avatar_version: i64,
    display_name: String,
    color: u32,
    sprite: Arc<BadgeSprite>,
}

pub(super) struct BadgeCache {
    avatars: HashMap<String, Vec<(i64, Arc<Vec<u32>>)>>,
    fetching: HashSet<(String, i64)>,
    badges: Vec<HeldBadge>,
    tx: CommandSender,
}

impl BadgeCache {
    pub(super) fn new(tx: CommandSender) -> Self {
        Self {
            avatars: HashMap::new(),
            fetching: HashSet::new(),
            badges: Vec::new(),
            tx,
        }
    }

    fn avatar(&self, user_id: &str, avatar_version: i64) -> Option<&Arc<Vec<u32>>> {
        self.avatars.get(user_id)?.iter().find(|(version, _)| *version == avatar_version).map(|(_, circle)| circle)
    }

    fn keep_avatar(&mut self, user_id: &str, avatar_version: i64, circle: Vec<u32>) {
        let held = self.avatars.entry(user_id.to_string()).or_default();
        held.retain(|(version, _)| *version != avatar_version);
        held.push((avatar_version, Arc::new(circle)));
        self.badges.retain(|badge| !(badge.user_id == user_id && badge.avatar_version == avatar_version));
    }

    pub(super) fn ingest_avatar(
        &mut self,
        user_id: &str,
        avatar_version: i64,
        avatar_bytes: Option<&Arc<Vec<u8>>>,
    ) {
        if user_id.is_empty() || avatar_version <= 0 {
            return;
        }
        if self.avatar(user_id, avatar_version).is_some() {
            return;
        }
        if let Some(bytes) = avatar_bytes {
            if let Some(circle) = decode_avatar_circle(bytes, AVATAR_DIAM) {
                self.keep_avatar(user_id, avatar_version, circle);
                return;
            }
        }
        if self.fetching.insert((user_id.to_string(), avatar_version)) {
            let tx = self.tx.clone();
            let uid = user_id.to_string();
            thread::spawn(move || {
                if let Ok(bytes) = sealscreen_cloud::Api::load().avatar(&uid, avatar_version) {
                    let _ = tx.send(Command::AvatarLoaded {
                        user_id: uid,
                        avatar_version,
                        bytes,
                    });
                }
            });
        }
    }

    pub(super) fn on_avatar_loaded(&mut self, user_id: String, avatar_version: i64, bytes: &[u8]) {
        self.fetching.remove(&(user_id.clone(), avatar_version));
        if let Some(circle) = decode_avatar_circle(bytes, AVATAR_DIAM) {
            self.keep_avatar(&user_id, avatar_version, circle);
        }
    }

    pub(super) fn get_badge(
        &mut self,
        user_id: &str,
        avatar_version: i64,
        display_name: &str,
        color: u32,
    ) -> Option<Arc<BadgeSprite>> {
        if display_name.trim().is_empty() {
            return None;
        }
        let custom = self.avatar(user_id, avatar_version).filter(|_| avatar_version > 0);
        let eff_version = if custom.is_some() { avatar_version } else { 0 };
        let held = |badge: &&HeldBadge| badge.color == color && badge.avatar_version == eff_version && badge.user_id == user_id && badge.display_name == display_name;
        if let Some(badge) = self.badges.iter().find(held) {
            return Some(badge.sprite.clone());
        }
        let avatar_pixels = custom.map_or_else(|| default_avatar_circle().as_slice(), |circle| circle.as_slice());
        let sprite = Arc::new(build_badge_sprite(display_name, color, avatar_pixels)?);
        if self.badges.len() > 64 {
            self.badges.clear();
        }
        self.badges.push(HeldBadge { user_id: user_id.into(), avatar_version: eff_version, display_name: display_name.into(), color, sprite: sprite.clone() });
        Some(sprite)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_are_held_until_the_avatar_or_the_name_changes() {
        let mut cache = BadgeCache::new(CommandSender::new().0);
        let plain = cache.get_badge("u1", 3, "Ana", 0x38bdf8).unwrap();
        assert!(Arc::ptr_eq(&plain, &cache.get_badge("u1", 3, "Ana", 0x38bdf8).unwrap()));
        assert!(!Arc::ptr_eq(&plain, &cache.get_badge("u1", 3, "Bia", 0x38bdf8).unwrap()));
        assert!(!Arc::ptr_eq(&plain, &cache.get_badge("u2", 3, "Ana", 0x38bdf8).unwrap()));
        assert!(cache.get_badge("u1", 3, "  ", 0x38bdf8).is_none());

        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        cache.ingest_avatar("u1", 3, Some(&Arc::new(png.into_inner())));
        let custom = cache.get_badge("u1", 3, "Ana", 0x38bdf8).unwrap();
        assert!(custom.pixels != plain.pixels);
        assert!(Arc::ptr_eq(&custom, &cache.get_badge("u1", 3, "Ana", 0x38bdf8).unwrap()));
        assert!(Arc::ptr_eq(&plain, &cache.get_badge("u1", 4, "Ana", 0x38bdf8).unwrap()));
    }
}
