use gpui::{Pixels, Rgba, px, rgba};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

pub use sealscreen_cloud::{ThemeColors, ThemeDesign, ThemeGradient, ThemeMode as Theme};

pub const PRESET_NAMES: [&str; 8] = [
    "Grafite", "Meia-noite", "Ametista", "Oceano", "Aurora", "Musgo", "Brasa", "Crepúsculo",
];

/// Built-in themes as (dark, light), each in the order base, panel, controls, accent,
/// text, secondary text, borders. Surfaces stay close to neutral, with only a hint of
/// the theme's hue, so the accent is what gives each one its color.
pub fn preset(index: usize) -> ThemeDesign {
    let (dark, light) = [
        // Grafite: neutral grays on near-black with a white accent (light variant uses black).
        (
            [
                0x0C0C0E, 0x151517, 0x222226, 0xF4F4F5, 0xF4F4F5, 0x9C9CA4, 0x2E2E34,
            ],
            [
                0xF4F4F5, 0xFFFFFF, 0xE7E7EA, 0x18181B, 0x18181B, 0x6B6B73, 0xD4D4D8,
            ],
        ),
        // Meia-noite: blue-gray with an indigo accent.
        (
            [
                0x0B0D14, 0x12151F, 0x1C2030, 0x7C8CFF, 0xEEF0FA, 0x9298B0, 0x2A2F45,
            ],
            [
                0xF1F3FA, 0xFFFFFF, 0xE3E7F4, 0x4654D8, 0x151A2E, 0x646B85, 0xCDD3E6,
            ],
        ),
        // Ametista: violet.
        (
            [
                0x0F0C18, 0x171324, 0x221C36, 0xA78BFA, 0xF3EFFF, 0x9F95BC, 0x332A50,
            ],
            [
                0xF5F2FC, 0xFFFFFF, 0xE8E1F7, 0x6D45D1, 0x1F1738, 0x6B6188, 0xD4CAEC,
            ],
        ),
        // Oceano: deep blue with a sky accent.
        (
            [
                0x08111C, 0x0E1A29, 0x16273B, 0x4DB5FF, 0xEAF4FF, 0x8CA3BC, 0x243A54,
            ],
            [
                0xEEF5FC, 0xFFFFFF, 0xDCE9F6, 0x0B6FC2, 0x0F2438, 0x58708A, 0xC0D5EA,
            ],
        ),
        // Aurora: teal.
        (
            [
                0x0A1214, 0x101B1E, 0x19292D, 0x34D8B4, 0xEAF7F5, 0x8FA9A7, 0x27403F,
            ],
            [
                0xEEF6F5, 0xFFFFFF, 0xDDECEA, 0x0E8C75, 0x10282A, 0x587573, 0xC2DAD7,
            ],
        ),
        // Musgo: green.
        (
            [
                0x0C110D, 0x131A14, 0x1D281F, 0x7DDB6A, 0xEFF8EC, 0x97AB95, 0x2C3D2E,
            ],
            [
                0xF1F7EE, 0xFFFFFF, 0xE0EDDC, 0x2E8A2A, 0x16280F, 0x5E755A, 0xC6DBC1,
            ],
        ),
        // Brasa: warm grays with an orange accent.
        (
            [
                0x110E0C, 0x1A1613, 0x27211C, 0xFF9147, 0xFAF3EC, 0xAA9C8F, 0x3B322A,
            ],
            [
                0xFAF5EF, 0xFFFFFF, 0xF0E6DA, 0xC25A12, 0x2B1E14, 0x7C6A5B, 0xE0D1C0,
            ],
        ),
        // Crepúsculo: plum with a pink accent.
        (
            [
                0x120E17, 0x1A1522, 0x261E32, 0xF279A8, 0xF7EFF6, 0xA897B0, 0x3A2E4A,
            ],
            [
                0xFAF2F6, 0xFFFFFF, 0xF1E0EA, 0xC23A74, 0x2D1828, 0x7D6377, 0xE3CBD9,
            ],
        ),
    ][index];
    // Some come with a gradient behind the glass, as (angle, dark colors, light colors).
    let gradient = match index {
        2 => Some((135., [0x6D45D1, 0x1A1030], [0xC9B8F5, 0xF5F2FC])),
        3 => Some((160., [0x0B6FC2, 0x062033], [0xB9DBF7, 0xEEF5FC])),
        4 => Some((120., [0x0E8C75, 0x3A1F6B], [0xA8E6D9, 0xD9CCF5])),
        7 => Some((200., [0xC23A74, 0x2A1450], [0xF5C2D8, 0xD7CCF2])),
        _ => None,
    };
    ThemeDesign {
        name: PRESET_NAMES[index].into(),
        dark: ThemeColors::from_values(dark),
        light: ThemeColors::from_values(light),
        gradient: gradient.map(|(angle, dark, light)| ThemeGradient {
            angle,
            start: 0.,
            end: 1.,
            strength: 0.85,
            dark,
            light,
        }),
    }
}

/// A gradient for `colors` when a theme gets one: from a deep shade of the accent at
/// the top left to the background.
pub fn default_gradient(dark: ThemeColors, light: ThemeColors) -> ThemeGradient {
    ThemeGradient {
        angle: 135.,
        start: 0.,
        end: 1.,
        strength: 0.85,
        dark: [mix(dark.accent, dark.base, 0.55), dark.base],
        light: [mix(light.accent, 0xFFFFFF, 0.65), light.base],
    }
}

/// A photo behind the app's glass. The file is a copy kept beside the settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhotoBackdrop {
    /// Name of the copy in `backdrop_dir`.
    pub file: String,
    /// Where it is anchored when it overflows the window, 0 to 100 from the left and
    /// from the top (50 is the middle).
    pub x: u8,
    pub y: u8,
    /// Zoom in percent, 100 (just covering the window) to 250.
    pub zoom: u8,
    /// Blur, in points.
    pub blur: u8,
    /// How much of it shows, 0 to 100.
    pub strength: u8,
    /// Size of its pixels, 1 (as it is) to 12, in points of a window 1600 wide.
    #[serde(default = "default_one")]
    pub pixel: u8,
    /// Ordered dithering, 0 (off) to 100 (two shades per color): the dotted look of
    /// pixel art and old screens.
    #[serde(default)]
    pub dither: u8,
    /// Film grain, 0 to 100.
    #[serde(default)]
    pub grain: u8,
    /// Saturation, 0 (gray) to 200, and brightness, 50 to 150, in percent.
    #[serde(default = "default_hundred")]
    pub saturation: u8,
    #[serde(default = "default_hundred")]
    pub brightness: u8,
    /// The edge it melts into a color from: `Fade`.
    #[serde(default)]
    pub fade: Fade,
    /// How far the fade reaches into the window, 10 to 100 percent.
    #[serde(default = "default_fade_size")]
    pub fade_size: u8,
    /// The color it fades into; None picks the image's own, from that edge.
    #[serde(default)]
    pub fade_color: Option<u32>,
    /// Darkened corners, 0 to 100.
    #[serde(default)]
    pub vignette: u8,
    /// It drifts a little against the mouse, as if far behind the glass.
    #[serde(default)]
    pub parallax: bool,
    /// The ready-made style picked last (see `backdrop::STYLES`), kept marked while
    /// its settings are tweaked.
    #[serde(default)]
    pub style: Option<u8>,
    /// Which way the fade melts, in degrees like a CSS gradient: 0 toward the top edge,
    /// 90 the right, 180 the bottom, 270 the left. None takes it from `fade` (settings
    /// from before any angle could be picked).
    #[serde(default)]
    pub fade_angle: Option<u16>,
    /// How far it drifts with the mouse, 0 to 100 (of the most it can).
    #[serde(default = "default_parallax_amount")]
    pub parallax_amount: u8,
    /// Duotone, 0 to 100: its darks and lights recolored with the theme's colors.
    #[serde(default)]
    pub duotone: u8,
    /// Comic-book dots, CRT lines, fewer shades, colors split apart, glitched bands,
    /// ink outlines and glowing highlights, 0 to 100; the hue turned (100 is a full
    /// turn) and the colors inverted, 0 to 100.
    #[serde(default)]
    pub halftone: u8,
    #[serde(default)]
    pub scanlines: u8,
    #[serde(default)]
    pub posterize: u8,
    #[serde(default)]
    pub chroma: u8,
    #[serde(default)]
    pub glitch: u8,
    #[serde(default)]
    pub edges: u8,
    #[serde(default)]
    pub bloom: u8,
    #[serde(default)]
    pub hue: u8,
    #[serde(default)]
    pub invert: u8,
    /// The style saved by the user (`Settings::photo_styles`) applied last, by name.
    #[serde(default)]
    pub saved_style: Option<String>,
}

/// A look for the photo saved by the user under a name, kept in the settings on this
/// computer: every setting of the photo but the file and its framing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedPhotoStyle {
    pub name: String,
    pub look: PhotoBackdrop,
}

fn default_parallax_amount() -> u8 {
    40
}

/// The edge a photo backdrop fades into a color from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fade {
    #[default]
    None,
    Bottom,
    Top,
    Left,
    Right,
}

fn default_fade_size() -> u8 {
    45
}

impl PhotoBackdrop {
    pub fn new(file: String) -> Self {
        Self {
            file,
            x: 50,
            y: 50,
            zoom: 100,
            blur: 0,
            strength: 100,
            pixel: 1,
            dither: 0,
            grain: 0,
            saturation: 100,
            brightness: 100,
            fade: Fade::None,
            fade_size: default_fade_size(),
            fade_color: None,
            vignette: 0,
            parallax: false,
            style: None,
            fade_angle: None,
            parallax_amount: default_parallax_amount(),
            duotone: 0,
            halftone: 0,
            scanlines: 0,
            posterize: 0,
            chroma: 0,
            glitch: 0,
            edges: 0,
            bloom: 0,
            hue: 0,
            invert: 0,
            saved_style: None,
        }
    }

    /// The photo as it is: every effect off, its framing, blur, strength and drift kept.
    pub fn clear_effects(&mut self) {
        let plain = Self::new(String::new());
        *self = Self {
            file: std::mem::take(&mut self.file),
            x: self.x,
            y: self.y,
            zoom: self.zoom,
            blur: self.blur,
            strength: self.strength,
            parallax: self.parallax,
            parallax_amount: self.parallax_amount,
            ..plain
        };
    }

    /// Whether every effect is off (the photo as it is).
    pub fn plain(&self) -> bool {
        let mut plain = self.clone();
        plain.clear_effects();
        plain.style = self.style;
        plain.saved_style = self.saved_style.clone();
        plain == *self
    }

    /// `look`'s settings on this photo, keeping its file and framing.
    pub fn with_look(&self, look: &PhotoBackdrop) -> Self {
        Self { file: self.file.clone(), x: self.x, y: self.y, zoom: self.zoom, style: None, saved_style: None, ..look.clone() }
    }

    /// Whether it looks as `look` does (framing and names aside).
    pub fn same_look(&self, look: &PhotoBackdrop) -> bool {
        let mut mine = self.with_look(self);
        mine.saved_style = None;
        mine == self.with_look(look)
    }

    /// The angle the fade melts toward, if it fades at all.
    pub fn fade_degrees(&self) -> Option<u16> {
        let side = match self.fade {
            Fade::None => return None,
            Fade::Top => 0,
            Fade::Right => 90,
            Fade::Bottom => 180,
            Fade::Left => 270,
        };
        Some(self.fade_angle.unwrap_or(side) % 360)
    }
}

/// Where photo backdrops are kept.
pub fn backdrop_dir() -> PathBuf {
    Settings::path().with_file_name("backdrops")
}

pub const ACCENTS: [u32; 5] = [0x2F8CFF, 0xB388FF, 0x3DDC84, 0xFF8A3D, 0x5C6370];

pub const FONT_XS: f32 = 11.0;
pub const FONT_SM: f32 = 12.0;
pub const FONT: f32 = 13.0;
pub const FONT_MD: f32 = 14.0;
pub const INPUT_H: f32 = 38.0;
pub const BTN_H: f32 = 36.0;

/// Quick accent swatches offered on top of any theme.
pub const ACCENT_SWATCHES: [u32; 11] = [
    0xF4F4F5, 0xA78BFA, 0x818CF8, 0x60A5FA, 0x38BDF8, 0x2DD4BF, 0x4ADE80, 0xFACC15, 0xFB923C, 0xF87171,
    0xF472B6,
];

pub const SIDEBAR_MIN: f32 = 210.0;
pub const SIDEBAR_MAX: f32 = 420.0;
pub const MEMBERS_MIN: f32 = 240.0;
pub const MEMBERS_MAX: f32 = 500.0;
pub const RAIL_W: f32 = 64.0;
/// Width of the Discord-style column of groups on the far left.
pub const SERVER_RAIL_W: f32 = 72.0;

#[derive(Serialize, Deserialize)]
pub struct Settings {
    pub theme: Theme,
    pub accent: usize,
    #[serde(default = "default_members_width")]
    pub members_width: f32,
    #[serde(default)]
    pub design: Option<ThemeDesign>,
    #[serde(default)]
    pub custom_themes: Vec<ThemeDesign>,
    #[serde(default = "default_glass_opacity")]
    pub glass_opacity: u8,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: f32,
    /// Text size in percent (85–130).
    #[serde(default = "default_hundred")]
    pub text_scale: u8,
    /// 0 = square, 1 = soft, 2 = round.
    #[serde(default = "default_one")]
    pub corners: u8,
    /// 0 = compact, 1 = comfortable, 2 = spacious.
    #[serde(default = "default_one")]
    pub density: u8,
    /// 0 = off, 1 = fast, 2 = normal, 3 = gentle.
    #[serde(default = "default_two")]
    pub motion: u8,
    #[serde(default)]
    pub accent_override: Option<u32>,
    #[serde(default = "default_true")]
    pub ambient: bool,
    #[serde(default = "default_true")]
    pub status_bar: bool,
    /// Avatar borders and nameplates in lists, chat and panels hold still until
    /// hovered (profile cards and the editor always animate).
    #[serde(default)]
    pub still_art: bool,
    #[serde(default = "default_true")]
    pub sounds: bool,
    #[serde(default = "default_sound_volume")]
    pub sound_volume: u8,
    /// Volume of the message sound; None follows `sound_volume` (as before it existed).
    #[serde(default)]
    pub message_volume: Option<u8>,
    /// Bit mask of enabled sound events, see `sfx::EVENTS`.
    #[serde(default = "default_sound_mask")]
    pub sound_events: u8,
    #[serde(default = "default_two_usize")]
    pub share_resolution: usize,
    #[serde(default = "default_one_usize")]
    pub share_fps: usize,
    /// 0 = none, 1 = desktop, 2 = selected apps, 3 = playing now.
    #[serde(default = "default_one")]
    pub share_audio: u8,
    /// Accent colors picked with the color wheel, newest first.
    #[serde(default)]
    pub saved_accents: Vec<u32>,
    /// Last version whose release notes were shown (or skipped on first install).
    #[serde(default)]
    pub last_seen_version: Option<String>,
    /// Group or private conversation open when the app last closed.
    #[serde(default)]
    pub last_room: Option<String>,
    /// Emojis picked lately, newest first (picker "Usados recentemente").
    #[serde(default)]
    pub recent_emojis: Vec<String>,
    /// GIFs starred in the picker or in the chat, newest first (picker "Favoritos").
    #[serde(default)]
    pub favorite_gifs: Vec<sealscreen_cloud::GifResult>,
    /// A photo behind the glass, in place of the theme's gradient.
    #[serde(default)]
    pub backdrop: Option<PhotoBackdrop>,
    /// Windows notifications for messages that arrive while the app is in the background.
    #[serde(default = "default_true")]
    pub desktop_alerts: bool,
    /// The taskbar button flashes orange when a message arrives in the background.
    #[serde(default = "default_true")]
    pub taskbar_flash: bool,
    /// The red badge with the unread count over the taskbar icon.
    #[serde(default = "default_true")]
    pub taskbar_badge: bool,
    /// Group messages that alert: 0 = all of them, 1 = only mentions and replies to you.
    #[serde(default)]
    pub group_alerts: u8,
    /// Looks for the photo backdrop saved by the user, in the order they were saved.
    #[serde(default)]
    pub photo_styles: Vec<SavedPhotoStyle>,
    /// Animations without overshoot, flashes or big moves (see `anim::set_calm`).
    #[serde(default)]
    pub calm_motion: bool,
    /// Typeface of the interface, an index into `fonts::APP_FONTS` (0: Windows' own).
    #[serde(default)]
    pub app_font: u8,
    /// How chat messages are laid out: 0 = grouped under names, 1 = compact lines,
    /// 2 = bubbles.
    #[serde(default)]
    pub chat_style: u8,
    /// Light or dark follows Windows.
    #[serde(default)]
    pub auto_theme: bool,
    /// How strong the app's ambient light is when `ambient` is on: 1 soft, 2 medium,
    /// 3 strong.
    #[serde(default = "default_two")]
    pub ambient_level: u8,
    /// Keyboard shortcuts changed by the user: action id → keys ("ctrl-shift-m").
    #[serde(default)]
    pub shortcuts: std::collections::BTreeMap<String, String>,
    #[serde(default = "default_true")]
    pub show_stage_annotations: bool,
    #[serde(default = "default_true")]
    pub show_screen_annotations: bool,
    #[serde(default = "default_true")]
    pub show_annotation_labels: bool,
    #[serde(default = "default_true")]
    pub ping_sound: bool,
    #[serde(default)]
    pub annotation_color: Option<u32>,
    #[serde(default)]
    pub ping_style: u8,
    #[serde(default)]
    pub laser_style: u8,
    #[serde(default = "default_one")]
    pub annotation_size: u8,
    #[serde(default = "default_one")]
    pub ping_duration: u8,
    #[serde(default = "default_one")]
    pub laser_trail_length: u8,
}
fn default_glass_opacity() -> u8 {
    75
}
fn default_members_width() -> f32 {
    280.0
}
fn default_sidebar_width() -> f32 {
    260.0
}
fn default_hundred() -> u8 {
    100
}
fn default_one() -> u8 {
    1
}
fn default_two() -> u8 {
    2
}
fn default_one_usize() -> usize {
    1
}
fn default_two_usize() -> usize {
    2
}
fn default_true() -> bool {
    true
}
fn default_sound_volume() -> u8 {
    35
}
fn default_sound_mask() -> u8 {
    0xFF
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            accent: 0,
            members_width: default_members_width(),
            design: Some(preset(0)),
            custom_themes: vec![],
            glass_opacity: default_glass_opacity(),
            sidebar_width: default_sidebar_width(),
            text_scale: 100,
            corners: 1,
            density: 1,
            motion: 2,
            accent_override: None,
            ambient: true,
            status_bar: true,
            still_art: false,
            sounds: true,
            sound_volume: default_sound_volume(),
            message_volume: None,
            sound_events: default_sound_mask(),
            share_resolution: 2,
            share_fps: 1,
            share_audio: 1,
            saved_accents: vec![],
            last_seen_version: None,
            last_room: None,
            recent_emojis: Vec::new(),
            favorite_gifs: Vec::new(),
            backdrop: None,
            desktop_alerts: true,
            taskbar_flash: true,
            taskbar_badge: true,
            group_alerts: 0,
            photo_styles: Vec::new(),
            calm_motion: false,
            app_font: 0,
            chat_style: 0,
            auto_theme: false,
            ambient_level: 2,
            shortcuts: Default::default(),
            show_stage_annotations: true,
            show_screen_annotations: true,
            show_annotation_labels: true,
            ping_sound: true,
            annotation_color: None,
            ping_style: 0,
            laser_style: 0,
            annotation_size: 1,
            ping_duration: 1,
            laser_trail_length: 1,
        }
    }
}

static TEXT_SCALE: AtomicU32 = AtomicU32::new(0x3F80_0000);
static RADIUS_SCALE: AtomicU32 = AtomicU32::new(0x3F80_0000);
static DENSITY_SCALE: AtomicU32 = AtomicU32::new(0x3F80_0000);

fn load(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

/// Scaled text size.
pub fn ts(v: f32) -> Pixels {
    px(v * load(&TEXT_SCALE))
}
/// Scaled corner radius.
pub fn rad(v: f32) -> Pixels {
    px(v * load(&RADIUS_SCALE))
}
/// Density-scaled length (row heights, paddings).
pub fn dn(v: f32) -> Pixels {
    px((v * load(&DENSITY_SCALE)).round())
}

impl Settings {
    /// Publishes the interface metrics used by `ts`, `rad` and `dn`.
    pub fn apply_metrics(&self) {
        let text = f32::from(self.text_scale.clamp(85, 130)) / 100.;
        let radius = [0.35, 1.0, 1.6][usize::from(self.corners.min(2))];
        let density = [0.82, 1.0, 1.18][usize::from(self.density.min(2))];
        TEXT_SCALE.store(text.to_bits(), Ordering::Relaxed);
        RADIUS_SCALE.store(f32::to_bits(radius), Ordering::Relaxed);
        DENSITY_SCALE.store(f32::to_bits(density), Ordering::Relaxed);
    }
    /// Multiplier for animation speeds; `None` disables motion.
    pub fn motion_speed(&self) -> Option<f32> {
        match self.motion {
            0 => None,
            1 => Some(1.7),
            3 => Some(0.6),
            _ => Some(1.0),
        }
    }
    pub fn palette(&self) -> Palette {
        let mut palette = self
            .design
            .as_ref()
            .map(|d| Palette::custom(d.colors(self.theme)))
            .unwrap_or_else(|| Palette::from(self.theme, self.accent))
            .with_glass_opacity(self.glass_opacity);
        if let Some(accent) = self.accent_override {
            palette.accent = accent & 0xFFFFFF;
        }
        palette
    }
    pub fn current_design(&self) -> ThemeDesign {
        self.design.clone().unwrap_or_else(|| ThemeDesign {
            name: "Meu tema".into(),
            dark: Palette::from(Theme::Dark, self.accent).colors(),
            light: Palette::from(Theme::Light, self.accent).colors(),
            gradient: None,
        })
    }
    pub fn path() -> PathBuf {
        PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("SealScreen/settings.json")
    }
    pub fn load() -> Self {
        fs::read(Self::path())
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) {
        let path = Self::path();
        let _ = fs::create_dir_all(path.parent().unwrap());
        let _ = fs::write(path, serde_json::to_vec(self).unwrap());
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub base: u32,
    pub panel: u32,
    pub elevated: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub border: u32,
    pub selected: u32,
    pub green: u32,
    pub purple: u32,
    pub blue: u32,
    pub glass_base: u32,
    pub glass_panel: u32,
    pub glass_topbar: u32,
    pub glass_elevated: u32,
    pub glass_border: u32,
    pub danger: u32,
}

impl Palette {
    pub fn with_glass_opacity(mut self, percent: u8) -> Self {
        let alpha = (u32::from(percent.clamp(30, 100)) * 255 + 50) / 100;
        self.glass_base = (self.base << 8) | alpha;
        self.glass_panel = (self.panel << 8) | alpha;
        self.glass_topbar = self.glass_panel;
        self.glass_elevated = (self.elevated << 8) | alpha;
        self
    }
    pub fn colors(self) -> ThemeColors {
        ThemeColors {
            base: self.base,
            panel: self.panel,
            elevated: self.elevated,
            accent: self.accent,
            text: self.text,
            muted: self.muted,
            border: self.border,
        }
    }
    pub fn custom(c: ThemeColors) -> Self {
        Self {
            base: c.base,
            panel: c.panel,
            elevated: c.elevated,
            accent: c.accent,
            text: c.text,
            muted: c.muted,
            border: c.border,
            selected: c.elevated,
            glass_base: (c.base << 8) | if c.base == 0 { 0xFF } else { 0xC4 },
            glass_panel: (c.panel << 8) | 0xB8,
            glass_topbar: (c.panel << 8) | 0xC4,
            glass_elevated: (c.elevated << 8) | 0xA8,
            glass_border: (c.border << 8) | 0x70,
            ..Self::from(if luminance(c.base) > 0.4 { Theme::Light } else { Theme::Dark }, 0)
        }
    }
    pub fn from(theme: Theme, accent: usize) -> Self {
        let accent = ACCENTS[accent % ACCENTS.len()];
        match theme {
            Theme::Dark => Self {
                base: 0x080C14,
                panel: 0x0E1522,
                elevated: 0x141C2C,
                text: 0xF5F7FB,
                muted: 0x8A97AD,
                accent,
                border: 0x2A3A50,
                selected: 0x12263C,
                green: 0x3DDC84,
                purple: 0xB388FF,
                blue: 0x60A5FA,
                glass_base: 0x080C14F2,
                glass_panel: 0x0E1522F5,
                glass_topbar: 0x0E1522F5,
                glass_elevated: 0x1B2638E6,
                glass_border: 0x486B9259,
                danger: 0xF2555A,
            },
            Theme::Light => Self {
                base: 0xF3F5F9,
                panel: 0xFFFFFF,
                elevated: 0xE8EDF5,
                text: 0x121826,
                muted: 0x5B6780,
                accent,
                border: 0xC9D3E2,
                selected: 0xE4EEFA,
                green: 0x1FA85A,
                purple: 0x7C4DFF,
                blue: 0x2563EB,
                glass_base: 0xF3F5F9F2,
                glass_panel: 0xFFFFFFF0,
                glass_topbar: 0xFFFFFFF0,
                glass_elevated: 0xE8EDF5CC,
                glass_border: 0xA8B8CC66,
                danger: 0xD92D3F,
            },
            Theme::Oled => Self {
                base: 0x000000,
                panel: 0x0A0A0A,
                elevated: 0x161616,
                text: 0xF5F7FB,
                muted: 0x8A97AD,
                accent,
                border: 0x222222,
                selected: 0x121212,
                green: 0x3DDC84,
                purple: 0xB388FF,
                blue: 0x60A5FA,
                glass_base: 0x000000FA,
                glass_panel: 0x0A0A0AF5,
                glass_topbar: 0x000000F5,
                glass_elevated: 0x1A1A1AE6,
                glass_border: 0x3A3A3A66,
                danger: 0xF2555A,
            },
        }
    }

    /// Layout surfaces from deepest to nearest, like Discord: the group rail, the
    /// channel column (and side panels), and the main content. Dark themes get
    /// lighter towards the content; light themes end on the brightest color.
    pub fn rail_bg(self) -> Rgba {
        self.glass(if self.is_light() { mix(self.base, self.elevated, 0.85) } else { self.base })
    }
    pub fn channel_bg(self) -> Rgba {
        self.glass(if self.is_light() { self.base } else { self.panel })
    }
    pub fn content_bg(self) -> Rgba {
        self.glass(if self.is_light() { self.panel } else { mix(self.panel, self.elevated, 0.35) })
    }
    /// Solid colors matching the surfaces, for cutouts such as status dots.
    pub fn rail_solid(self) -> u32 {
        if self.is_light() { mix(self.base, self.elevated, 0.85) } else { self.base }
    }
    pub fn channel_solid(self) -> u32 {
        if self.is_light() { self.base } else { self.panel }
    }
    pub fn content_solid(self) -> u32 {
        if self.is_light() { self.panel } else { mix(self.panel, self.elevated, 0.35) }
    }
    fn is_light(self) -> bool {
        luminance(self.base) > 0.4
    }
    fn glass(self, color: u32) -> Rgba {
        rgba((color << 8) | (self.glass_base & 0xFF))
    }

    pub fn hover(self) -> Rgba {
        with_alpha(self.accent, 0.12)
    }
    pub fn active(self) -> Rgba {
        with_alpha(self.accent, 0.22)
    }
    pub fn hover_border(self) -> Rgba {
        with_alpha(self.accent, 0.35)
    }
}

pub fn with_alpha(rgb_hex: u32, alpha: f32) -> Rgba {
    let a = ((alpha.clamp(0.0, 1.0) * 255.0) as u32) & 0xFF;
    rgba((rgb_hex << 8) | a)
}

/// Linear blend between two RGB colors.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let (x, y) = (((a >> shift) & 255) as f32, ((b >> shift) & 255) as f32);
        out | (((x + (y - x) * t).round() as u32) << shift)
    })
}

pub fn luminance(c: u32) -> f32 {
        [16, 8, 0]
            .into_iter()
            .zip([0.2126, 0.7152, 0.0722])
            .map(|(shift, weight)| {
                let v = ((c >> shift) & 255) as f32 / 255.;
                weight
                    * if v <= 0.04045 {
                        v / 12.92
                    } else {
                        ((v + 0.055) / 1.055).powf(2.4)
                    }
            })
            .sum()
}

pub fn readable_name(color: u32, background: u32) -> u32 {
    let bg = luminance(background);
    let target = if bg < 0.179 { 255 } else { 0 };
    for step in 0..=20 {
        let adjusted = [16, 8, 0].into_iter().fold(0, |result, shift| {
            result | (((((color >> shift) & 255) * (20 - step) + target * step) / 20) << shift)
        });
        let fg = luminance(adjusted);
        if (fg.max(bg) + 0.05) / (fg.min(bg) + 0.05) >= 4.5 {
            return adjusted;
        }
    }
    target * 0x010101
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_settings_keep_their_palette() {
        let settings: Settings =
            serde_json::from_str(r#"{"theme":"Light","sidebar_open":false,"accent":2}"#).unwrap();
        assert_eq!(
            settings.palette().colors(),
            Palette::from(Theme::Light, 2).colors()
        );
        assert!(settings.custom_themes.is_empty());
        assert_eq!(settings.glass_opacity, 75);
    }

    #[test]
    fn presets_round_trip_and_reject_invalid_imports() {
        for i in 0..PRESET_NAMES.len() {
            let design = preset(i);
            design.validate().unwrap();
            assert_ne!(design.dark, design.light);
            let encoded = serde_json::to_string(&design).unwrap();
            assert_eq!(
                serde_json::from_str::<ThemeDesign>(&encoded).unwrap(),
                design
            );
        }
        let mut design = preset(0);
        design.dark.accent = 0x1000000;
        assert!(design.validate().is_err());
        design = preset(0);
        design.name = " ".into();
        assert!(design.validate().is_err());
        let appearance = sealscreen_cloud::Appearance {
            mode: Theme::Dark,
            design: preset(0),
            custom_themes: vec![preset(0); 25],
        };
        assert!(appearance.validate().is_err());
    }

    #[test]
    fn name_colors_stay_visible_on_opposite_themes() {
        assert_eq!(readable_name(0xFFFFFF, 0), 0xFFFFFF);
        assert_eq!(readable_name(0, 0xFFFFFF), 0);
        assert!(readable_name(0, 0) >= 0x757575);
        assert!(readable_name(0xFFFFFF, 0xFFFFFF) <= 0x767676);
    }

    #[test]
    fn new_interface_settings_default_and_override_accent() {
        let mut settings: Settings =
            serde_json::from_str(r#"{"theme":"Dark","sidebar_open":true,"accent":0}"#).unwrap();
        assert_eq!(settings.text_scale, 100);
        assert_eq!((settings.corners, settings.density, settings.motion), (1, 1, 2));
        assert!(settings.ambient && settings.status_bar && settings.sounds);
        assert_eq!(settings.sidebar_width, 260.);
        settings.accent_override = Some(0x123456);
        assert_eq!(settings.palette().accent, 0x123456);
        settings.motion = 0;
        assert!(settings.motion_speed().is_none());
    }

    #[test]
    fn mix_blends_channels() {
        assert_eq!(mix(0x000000, 0xFFFFFF, 0.5), 0x808080);
        assert_eq!(mix(0x102030, 0x102030, 0.7), 0x102030);
    }

    #[test]
    fn glass_endpoints_preserve_theme_colors_and_persist() {
        let mut settings = Settings::default();
        for (percent, alpha) in [(30, 77), (50, 128), (75, 191), (100, 255)] {
            settings.glass_opacity = percent;
            let restored: Settings =
                serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
            let palette = restored.palette();
            assert_eq!(palette.glass_panel, (palette.panel << 8) | alpha);
            assert_eq!(palette.glass_base, (palette.base << 8) | alpha);
            assert_eq!(restored.glass_opacity, percent);
        }
    }
}
