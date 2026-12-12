use std::sync::Arc;

pub struct PingRequest {
    pub monitor: isize,
    pub user_id: String,
    pub display_name: String,
    pub avatar_version: i64,
    pub avatar_bytes: Option<Arc<Vec<u8>>>,
    pub x: f32,
    pub y: f32,
    pub color: u32,
    pub style: u8,
    pub scale: f32,
    pub duration: f32,
    pub show_label: bool,
}

pub struct LaserRequest {
    pub monitor: isize,
    pub user_id: String,
    pub display_name: String,
    pub avatar_version: i64,
    pub avatar_bytes: Option<Arc<Vec<u8>>>,
    pub pos: Option<(f32, f32)>,
    pub pts: Vec<(f32, f32)>,
    pub color: u32,
    pub style: u8,
    pub scale: f32,
    pub max_trail_px: f32,
    pub trail_duration: f32,
    pub show_label: bool,
}

pub struct DrawRequest {
    pub monitor: isize,
    pub user_id: String,
    pub stroke_id: String,
    pub pts: Vec<(f32, f32)>,
    pub color: u32,
    pub width: u8,
    pub scale: f32,
}

pub struct DrawClearRequest {
    pub user_id: Option<String>,
    pub stroke_id: Option<String>,
    pub clear_all: bool,
}

pub struct ReactionRequest {
    pub monitor: isize,
    pub emoji: String,
    pub sprite_png: Option<Vec<u8>>,
    pub scale: f32,
}

pub struct GifRequest {
    pub monitor: isize,
    pub user_id: String,
    pub display_name: String,
    pub avatar_version: i64,
    pub avatar_bytes: Option<Arc<Vec<u8>>>,
    pub url: String,
    pub cover: f32,
    pub x: f32,
    pub y: f32,
    pub color: u32,
    pub show_label: bool,
    pub cutout: bool,
    pub seconds: f32,
    pub speed: f32,
}
