use super::event_loop::run_overlay_loop;
use super::gif::GifFrames;
use super::laser::LASER_TRAIL_DURATION;
use super::requests::{DrawClearRequest, DrawRequest, GifRequest, LaserRequest, PingRequest, ReactionRequest};
use super::wake::Wake;
use crossbeam_channel::{Receiver, SendError, Sender, unbounded};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub(super) enum Command {
    Ping(PingRequest),
    Laser(LaserRequest),
    Draw(DrawRequest),
    DrawClear(DrawClearRequest),
    Reaction(ReactionRequest),
    Gif(GifRequest),
    GifLoaded { key: String, frames: Option<Arc<GifFrames>> },
    AvatarLoaded {
        user_id: String,
        avatar_version: i64,
        bytes: Vec<u8>,
    },
    Clear,
}

#[derive(Clone)]
pub(super) struct CommandSender {
    tx: Sender<Command>,
    wake: Arc<Wake>,
}

impl CommandSender {
    pub(super) fn new() -> (Self, Receiver<Command>) {
        let (tx, rx) = unbounded();
        (Self { tx, wake: Arc::new(Wake::new()) }, rx)
    }

    pub(super) fn send(&self, cmd: Command) -> Result<(), SendError<Command>> {
        self.tx.send(cmd)?;
        self.wake.signal();
        Ok(())
    }

    pub(super) fn wait(&self, pause: Option<Duration>) {
        self.wake.wait(pause);
    }
}

pub struct ScreenPingOverlay {
    tx: CommandSender,
}

impl ScreenPingOverlay {
    pub fn new() -> Self {
        let (tx, rx) = CommandSender::new();
        let tx_bg = tx.clone();
        thread::Builder::new()
            .name("screen-ping-overlay".into())
            .spawn(move || run_overlay_loop(rx, tx_bg))
            .ok();
        Self { tx }
    }

    /// Shows a ping with customizable style, scale, duration, and user badge on `monitor`.
    pub fn trigger_full(&self, mut req: PingRequest) {
        req.x = req.x.clamp(0.0, 1.0);
        req.y = req.y.clamp(0.0, 1.0);
        req.scale = req.scale.clamp(0.6, 1.6);
        req.duration = req.duration.clamp(0.8, 6.0);
        let _ = self.tx.send(Command::Ping(req));
    }

    /// Backwards-compatible simple trigger.
    #[allow(dead_code)]
    pub fn trigger(&self, monitor: isize, x: f32, y: f32, color: u32) {
        self.trigger_full(PingRequest {
            monitor,
            user_id: String::new(),
            display_name: String::new(),
            avatar_version: 0,
            avatar_bytes: None,
            x,
            y,
            color,
            style: 0,
            scale: 1.0,
            duration: 2.6,
            show_label: false,
        });
    }

    /// Updates or clears a viewer's live laser pointer with full metadata.
    pub fn update_laser_full(&self, mut req: LaserRequest) {
        req.pos = req.pos.map(|(x, y)| (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)));
        for (px, py) in &mut req.pts {
            *px = px.clamp(0.0, 1.0);
            *py = py.clamp(0.0, 1.0);
        }
        req.scale = req.scale.clamp(0.6, 1.6);
        req.max_trail_px = if req.max_trail_px > 10.0 { req.max_trail_px.clamp(80.0, 560.0) } else { 380.0 };
        req.trail_duration = if req.trail_duration > 0.05 { req.trail_duration.clamp(0.12, 1.2) } else { LASER_TRAIL_DURATION };
        let _ = self.tx.send(Command::Laser(req));
    }

    /// Backwards-compatible simple laser update.
    #[allow(dead_code)]
    pub fn update_laser(
        &self,
        monitor: isize,
        user_id: impl Into<String>,
        pos: Option<(f32, f32)>,
        color: u32,
    ) {
        self.update_laser_full(LaserRequest {
            monitor,
            user_id: user_id.into(),
            display_name: String::new(),
            avatar_version: 0,
            avatar_bytes: None,
            pos,
            pts: Vec::new(),
            color,
            style: 0,
            scale: 1.0,
            max_trail_px: 380.0,
            trail_duration: LASER_TRAIL_DURATION,
            show_label: false,
        });
    }

    /// Appends points to a persistent freehand stroke drawn on `monitor`.
    pub fn update_draw(&self, mut req: DrawRequest) {
        if req.stroke_id.is_empty() {
            return;
        }
        for (px, py) in &mut req.pts {
            *px = px.clamp(0.0, 1.0);
            *py = py.clamp(0.0, 1.0);
        }
        req.width = req.width.min(2);
        req.scale = req.scale.clamp(0.6, 1.6);
        let _ = self.tx.send(Command::Draw(req));
    }

    /// Clears persistent strokes (all strokes, all strokes of one user, or one `stroke_id`).
    pub fn clear_drawings(&self, req: DrawClearRequest) {
        let _ = self.tx.send(Command::DrawClear(req));
    }

    /// Spawns a floating emoji reaction in the bottom-right margin of `monitor`.
    pub fn trigger_reaction(&self, mut req: ReactionRequest) {
        if req.emoji.is_empty() {
            return;
        }
        req.scale = req.scale.clamp(0.7, 1.5);
        let _ = self.tx.send(Command::Reaction(req));
    }

    pub fn show_gif(&self, mut req: GifRequest) {
        if !req.url.starts_with("https://") {
            return;
        }
        req.cover = req.cover.clamp(0.1, 1.0);
        req.x = req.x.clamp(0.0, 1.0);
        req.y = req.y.clamp(0.0, 1.0);
        req.seconds = if req.seconds.is_finite() { req.seconds.clamp(0.5, 5.0) } else { 5.0 };
        req.speed = if req.speed.is_finite() { req.speed.clamp(0.25, 3.0) } else { 1.0 };
        let _ = self.tx.send(Command::Gif(req));
    }

    /// Hides any active pings, lasers, and drawings immediately (e.g. when screen sharing stops).
    pub fn clear(&self) {
        let _ = self.tx.send(Command::Clear);
    }
}
