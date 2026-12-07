use crate::SealScreenApp;
use crate::sfx;
use crate::ui::anim::{
    animating, ease_out_back, ease_out_cubic, ease_out_overshoot, lerp, progress, pulse,
};
use crate::ui::icons::{self, icon, line, line_icon};
use crate::ui::theme::{FONT, FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::widgets::{
    Tone, avatar, btn, elevation, glow, kbd, loading_dots, switch, tip, tip_keys,
};
use gpui::{
    AnyView, App, Bounds, BoxShadow, Context, Corners, FontWeight, PathBuilder, PathStyle, Pixels,
    Point, SharedString, StrokeOptions, Window, anchored, canvas, div, point, prelude::*, px,
    relative, rgb, size,
};
use sealscreen_cloud::StreamInfo;
use std::time::{Duration, Instant};

/// How long a pinned stream takes to fill the stage, at normal motion, in seconds.
const FOCUS_SECONDS: f32 = 0.42;

/// How long a viewer ping stays visible on the stage (and on the sharer's screen).
pub const PING_SECONDS: f32 = 2.4;

/// How long a laser pointer's comet trail takes to fade out.
pub const LASER_FADE_SECONDS: f32 = 0.24;

/// How long before an idle laser pointer without updates is pruned.
pub const LASER_STALE_SECONDS: f32 = 0.65;

/// Single active ping on a stream (replacing any previous ping on that stream).
#[derive(Clone)]
pub struct StagePing {
    pub user_id: String,
    pub x: f32,
    pub y: f32,
    pub start: Instant,
}

/// Live laser pointer shone by a viewer onto a stream.
#[derive(Clone)]
pub struct StageLaser {
    pub user_id: String,
    pub x: f32,
    pub y: f32,
    pub trail: Vec<(f32, f32, Instant)>,
    pub updated: Instant,
    pub active: bool,
}

/// Mouse press state on a watched video tile, distinguishing a quick click (ping),
/// a hold/drag (laser pointer), and a double-click (fullscreen).
#[derive(Clone)]
pub struct StagePress {
    pub target: String,
    pub down_at: Instant,
    pub start_x: f32,
    pub start_y: f32,
    pub norm_x: f32,
    pub norm_y: f32,
    pub dragging_laser: bool,
}

/// A stream growing out of the stage's grid as it is pinned, or shrinking back into it
/// as it is unpinned.
pub struct FocusMotion {
    pub id: String,
    pub pin: bool,
    pub start: Instant,
}

impl FocusMotion {
    pub fn done(&self, motion: Option<f32>) -> bool {
        motion.is_none_or(|speed| self.start.elapsed().as_secs_f32() * speed >= FOCUS_SECONDS)
    }
}

/// Computes the letterboxed/pillarboxed (`ObjectFit::Contain`) video rectangle `(x, y, w, h)`
/// in window pixels inside `bounds`.
pub(crate) fn video_content_rect(bounds: Bounds<Pixels>, aspect: f32) -> (f32, f32, f32, f32) {
    let bx = f32::from(bounds.origin.x);
    let by = f32::from(bounds.origin.y);
    let bw = f32::from(bounds.size.width).max(1.0);
    let bh = f32::from(bounds.size.height).max(1.0);
    let aspect = if aspect.is_finite() && aspect > 0.05 {
        aspect
    } else {
        16.0 / 9.0
    };
    let tile_aspect = bw / bh;
    if tile_aspect > aspect {
        let vw = bh * aspect;
        let vx = bx + (bw - vw) * 0.5;
        (vx, by, vw.max(1.0), bh)
    } else {
        let vh = bw / aspect;
        let vy = by + (bh - vh) * 0.5;
        (bx, vy, bw, vh.max(1.0))
    }
}

/// Converts a window point into normalized `(0.0..=1.0, 0.0..=1.0)` video coordinates.
pub(crate) fn norm_in_video(
    bounds: Bounds<Pixels>,
    aspect: f32,
    pos: Point<Pixels>,
) -> (f32, f32) {
    let (vx, vy, vw, vh) = video_content_rect(bounds, aspect);
    let nx = ((f32::from(pos.x) - vx) / vw).clamp(0.0, 1.0);
    let ny = ((f32::from(pos.y) - vy) / vh).clamp(0.0, 1.0);
    (nx, ny)
}

/// Paints the active ping and any active laser pointers for a stream inside `bounds`.
pub(crate) fn paint_stream_annotations(
    bounds: Bounds<Pixels>,
    aspect: f32,
    pings: &[(StagePing, u32)],
    lasers: &[(StageLaser, u32)],
    window: &mut Window,
) {
    let (vx, vy, vw, vh) = video_content_rect(bounds, aspect);

    // 1. Active Pings (multiple concurrent pings supported)
    for (ping, color) in pings {
        let elapsed = ping.start.elapsed().as_secs_f32();
        if elapsed < PING_SECONDS {
            animating();
            let t = (elapsed / PING_SECONDS).clamp(0.0, 1.0);
            let cx = vx + ping.x.clamp(0.0, 1.0) * vw;
            let cy = vy + ping.y.clamp(0.0, 1.0) * vh;
            let max_r = (vw.min(vh) * 0.11).clamp(36.0, 76.0);
            let master_fade = (1.0 - ((t - 0.72) / 0.28).clamp(0.0, 1.0)).powi(2);

            let pop = if t < 0.12 {
                1.0 + 0.35 * ((t / 0.12) * std::f32::consts::PI).sin()
            } else {
                1.0 + 0.08 * (t * 14.0).sin()
            };
            let core_r = 6.0 * pop;

            // Soft ambient glow behind the beacon
            let glow_r = core_r + 16.0;
            let glow_bounds = Bounds {
                origin: point(px(cx - glow_r), px(cy - glow_r)),
                size: size(px(glow_r * 2.0), px(glow_r * 2.0)),
            };
            let shadow = [BoxShadow {
                color: with_alpha(*color, 0.55 * master_fade).into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(18.),
                spread_radius: px(0.),
            }];
            window.paint_shadows(glow_bounds, Corners::all(px(glow_r)), &shadow);

            // 3 staggered concentric expanding sonar rings
            for idx in 0..3 {
                let delay = idx as f32 * 0.16;
                let rt = ((t - delay) / (1.0 - delay)).clamp(0.0, 1.0);
                if t > delay && rt < 1.0 {
                    let ease = 1.0 - (1.0 - rt).powi(3);
                    let r = 8.0 + ease * (max_r - 8.0);
                    let alpha = (1.0 - rt).powi(2) * master_fade * 0.92;
                    let width = (3.0 * (1.0 - 0.45 * rt)).max(1.2);
                    // Subtle dark contrast backing ring
                    let back_r = r + 1.0;
                    window.paint_quad(gpui::quad(
                        Bounds {
                            origin: point(px(cx - back_r), px(cy - back_r)),
                            size: size(px(back_r * 2.0), px(back_r * 2.0)),
                        },
                        px(back_r),
                        gpui::transparent_black(),
                        px(width + 2.0),
                        with_alpha(0x000000, alpha * 0.38),
                        gpui::BorderStyle::Solid,
                    ));
                    // Colored sonar ring
                    window.paint_quad(gpui::quad(
                        Bounds {
                            origin: point(px(cx - r), px(cy - r)),
                            size: size(px(r * 2.0), px(r * 2.0)),
                        },
                        px(r),
                        gpui::transparent_black(),
                        px(width),
                        with_alpha(*color, alpha),
                        gpui::BorderStyle::Solid,
                    ));
                }
            }

            // Dark contrast halo around center dot
            let halo_r = core_r + 2.0;
            window.paint_quad(
                gpui::fill(
                    Bounds {
                        origin: point(px(cx - halo_r), px(cy - halo_r)),
                        size: size(px(halo_r * 2.0), px(halo_r * 2.0)),
                    },
                    with_alpha(0x000000, 0.5 * master_fade),
                )
                .corner_radii(px(halo_r)),
            );

            // Colored center dot
            window.paint_quad(
                gpui::fill(
                    Bounds {
                        origin: point(px(cx - core_r), px(cy - core_r)),
                        size: size(px(core_r * 2.0), px(core_r * 2.0)),
                    },
                    with_alpha(*color, master_fade),
                )
                .corner_radii(px(core_r)),
            );

            // Bright white inner core
            let inner_r = core_r * 0.48;
            window.paint_quad(
                gpui::fill(
                    Bounds {
                        origin: point(px(cx - inner_r), px(cy - inner_r)),
                        size: size(px(inner_r * 2.0), px(inner_r * 2.0)),
                    },
                    with_alpha(0xFFFFFF, 0.92 * master_fade),
                )
                .corner_radii(px(inner_r)),
            );
        }
    }

    // 2. Active / fading Laser Pointers
    for (laser, color) in lasers {
        let since = laser.updated.elapsed().as_secs_f32();
        let head_alpha = if laser.active {
            ((LASER_STALE_SECONDS - since) / 0.22).clamp(0.0, 1.0)
        } else {
            (1.0 - since / LASER_FADE_SECONDS).clamp(0.0, 1.0)
        };
        let has_trail = laser
            .trail
            .iter()
            .any(|(_, _, at)| at.elapsed().as_secs_f32() < LASER_FADE_SECONDS);
        if head_alpha <= 0.005 && !has_trail {
            continue;
        }
        animating();

        // Draw comet trail segments
        if laser.trail.len() >= 2 {
            for pair in laser.trail.windows(2) {
                let (x0, y0, _) = pair[0];
                let (x1, y1, at1) = pair[1];
                let age = at1.elapsed().as_secs_f32();
                if age >= LASER_FADE_SECONDS {
                    continue;
                }
                let freshness = (1.0 - age / LASER_FADE_SECONDS).clamp(0.0, 1.0).powi(2);
                let p0 = point(px(vx + x0 * vw), px(vy + y0 * vh));
                let p1 = point(px(vx + x1 * vw), px(vy + y1 * vh));
                let width = lerp(1.5, 6.0, freshness);
                let mut builder = PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(
                    StrokeOptions::default()
                        .with_line_width(width)
                        .with_line_cap(lyon::path::LineCap::Round)
                        .with_line_join(lyon::path::LineJoin::Round),
                ));
                builder.move_to(p0);
                builder.line_to(p1);
                if let Ok(path) = builder.build() {
                    window.paint_path(path, with_alpha(*color, 0.72 * freshness));
                }
            }
        }

        if head_alpha > 0.01 {
            let lx = vx + laser.x.clamp(0.0, 1.0) * vw;
            let ly = vy + laser.y.clamp(0.0, 1.0) * vh;

            let glow_r = 14.0;
            let shadow = [BoxShadow {
                color: with_alpha(*color, 0.75 * head_alpha).into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(14.),
                spread_radius: px(0.),
            }];
            window.paint_shadows(
                Bounds {
                    origin: point(px(lx - glow_r), px(ly - glow_r)),
                    size: size(px(glow_r * 2.0), px(glow_r * 2.0)),
                },
                Corners::all(px(glow_r)),
                &shadow,
            );

            // Dark contrast halo
            let back_r = 8.0;
            window.paint_quad(
                gpui::fill(
                    Bounds {
                        origin: point(px(lx - back_r), px(ly - back_r)),
                        size: size(px(back_r * 2.0), px(back_r * 2.0)),
                    },
                    with_alpha(0x000000, 0.45 * head_alpha),
                )
                .corner_radii(px(back_r)),
            );

            // Colored laser ring
            let tip_r = 6.5;
            window.paint_quad(
                gpui::fill(
                    Bounds {
                        origin: point(px(lx - tip_r), px(ly - tip_r)),
                        size: size(px(tip_r * 2.0), px(tip_r * 2.0)),
                    },
                    with_alpha(*color, head_alpha),
                )
                .corner_radii(px(tip_r)),
            );

            // White-hot laser center
            let hot_r = 3.2;
            window.paint_quad(
                gpui::fill(
                    Bounds {
                        origin: point(px(lx - hot_r), px(ly - hot_r)),
                        size: size(px(hot_r * 2.0), px(hot_r * 2.0)),
                    },
                    with_alpha(0xFFFFFF, 0.96 * head_alpha),
                )
                .corner_radii(px(hot_r)),
            );
        }
    }
}

/// Round translucent control shown over a video.
fn overlay_btn(
    id: SharedString,
    glyph: &'static str,
    on: bool,
    p: Palette,
    tooltip: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
) -> gpui::Stateful<gpui::Div> {
    overlay_base(id, on, p, tooltip).child(icon(glyph, 13.))
}

/// `overlay_btn` with a line icon (`line::*`).
fn overlay_line_btn(
    id: SharedString,
    path: &'static str,
    on: bool,
    p: Palette,
    tooltip: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
) -> gpui::Stateful<gpui::Div> {
    overlay_base(id, on, p, tooltip).child(line_icon(path, 15., 0xFFFFFF))
}

fn overlay_base(
    id: SharedString,
    on: bool,
    p: Palette,
    tooltip: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(32.))
        .rounded(rad(9.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(if on {
            with_alpha(p.accent, 0.85)
        } else {
            with_alpha(0x000000, 0.45)
        })
        .border_1()
        .border_color(with_alpha(0xFFFFFF, 0.14))
        .text_color(rgb(0xFFFFFF))
        .hover(move |s| s.bg(with_alpha(if on { p.accent } else { 0x000000 }, 0.75)))
        .active(|s| s.opacity(0.7))
        .tooltip(tooltip)
}

impl SealScreenApp {
    pub(crate) fn stream_aspect(&self, user_id: &str) -> f32 {
        if let Some(frame) = self.frames.get(user_id) {
            let sz = frame.size(0);
            let (w, h) = (sz.width.0 as f32, sz.height.0 as f32);
            if w > 1.0 && h > 1.0 {
                return w / h;
            }
        }
        self.room_streams
            .values()
            .flatten()
            .find(|s| s.user_id == user_id)
            .filter(|s| s.width > 0 && s.height > 0)
            .map(|s| s.width as f32 / s.height as f32)
            .unwrap_or(16.0 / 9.0)
    }

    pub(crate) fn user_display_name(&self, user_id: &str) -> String {
        if let Some(me) = &self.user
            && me.id == user_id
        {
            return me.display_name.clone();
        }
        if let Some(g) = &self.selected
            && let Some(m) = g.members.iter().find(|m| m.id == user_id)
        {
            return m.display_name.clone();
        }
        for g in self.group_cache.values() {
            if let Some(m) = g.members.iter().find(|m| m.id == user_id) {
                return m.display_name.clone();
            }
        }
        if let Some(f) = self.friend(user_id) {
            return f.user.display_name.clone();
        }
        if let Some(s) = self
            .room_streams
            .values()
            .flatten()
            .find(|s| s.user_id == user_id)
        {
            return s.display_name.clone();
        }
        "Espectador".into()
    }

    pub(crate) fn stage_color_for(&self, user_id: &str, p: Palette) -> u32 {
        const VIVID: [u32; 8] = [
            0xFF5D73, 0x38BDF8, 0x34D399, 0xFBBF24, 0xA78BFA, 0xFB7185, 0x22D3EE, 0xF97316,
        ];
        let hash = user_id
            .bytes()
            .fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(u32::from(b)));
        let fallback = VIVID[(hash as usize) % VIVID.len()].max(p.accent & 0);
        self.name_color_for(user_id, 0x101218, fallback)
    }

    pub(crate) fn stage_annotations_for(
        &self,
        stream_id: &str,
        p: Palette,
    ) -> (Vec<(StagePing, u32)>, Vec<(StageLaser, u32)>) {
        let pings = self
            .stage_pings
            .get(stream_id)
            .map(|list| {
                list.iter()
                    .filter(|ping| ping.start.elapsed().as_secs_f32() < PING_SECONDS)
                    .map(|ping| (ping.clone(), self.stage_color_for(&ping.user_id, p)))
                    .collect()
            })
            .unwrap_or_default();
        let lasers = self
            .stage_lasers
            .iter()
            .filter(|((target, _), laser)| {
                target == stream_id && laser.updated.elapsed().as_secs_f32() < LASER_STALE_SECONDS
            })
            .map(|(_, laser)| (laser.clone(), self.stage_color_for(&laser.user_id, p)))
            .collect();
        (pings, lasers)
    }

    fn stream_tile(
        &self,
        stream: &StreamInfo,
        p: Palette,
        fullscreen: bool,
        t: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let id = stream.user_id.clone();
        let is_me = self.me() == Some(id.as_str());
        let pinned = self.focused.as_ref() == Some(&id);
        let hovered = self.stream_hover_visual.as_ref() == Some(&id)
            || self.stream_menu.as_ref() == Some(&id);
        let hover_anim = if self.stream_hover_visual.as_ref() == Some(&id) {
            ease_out_cubic(self.stream_hover_anim)
        } else if hovered {
            1.0
        } else {
            0.0
        };
        let frame = self.frames.get(&id);
        let viewers = self
            .selected
            .as_ref()
            .and_then(|g| self.room_viewers.get(&g.id))
            .map(|v| v.values().filter(|target| **target == id).count())
            .unwrap_or(0);
        let name_color = self.name_color_for(&id, 0, 0xFFFFFF);
        let decoration = self
            .selected
            .as_ref()
            .and_then(|g| g.members.iter().find(|m| m.id == id))
            .and_then(|m| m.decoration.clone());
        let mut tile = div()
            .id(SharedString::from(format!("tile-{id}")))
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .relative()
            .overflow_hidden()
            .bg(if frame.is_some() {
                gpui::rgba(0x000000FF)
            } else {
                gpui::rgba(p.glass_elevated)
            })
            .when(!fullscreen, |d| {
                d.rounded(rad(16.))
                    .border_1()
                    .border_color(if pinned {
                        with_alpha(p.accent, 0.7)
                    } else if hovered {
                        with_alpha(p.accent, 0.2 + 0.35 * hover_anim)
                    } else {
                        gpui::rgba(p.glass_border)
                    })
                    .when(hovered, |d| d.shadow(glow(p.accent, 0.18 * hover_anim, 24.)))
            })
            .on_hover(cx.listener({
                let hid = id.clone();
                move |this, hovered: &bool, _, cx| {
                    cx.notify();
                    if *hovered {
                        if this.stream_hover_visual.as_ref() != Some(&hid) {
                            this.stream_hover_anim = 0.;
                        }
                        this.hovered_stream = Some(hid.clone());
                        this.stream_hover_visual = Some(hid.clone());
                    } else {
                        if this.hovered_stream.as_ref() == Some(&hid) {
                            this.hovered_stream = None;
                        }
                        if this.laser_mode.as_ref() == Some(&hid) {
                            this.update_own_laser(&hid, None);
                        }
                    }
                }
            }));
        tile = if let Some(frame) = frame {
            let aspect = self.stream_aspect(&id);
            let (ping_annot, laser_annots) = self.stage_annotations_for(&id, p);
            let tile_bounds_cell = self.tile_bounds.clone();
            let canvas_id = id.clone();
            let ping_for_paint = ping_annot.clone();
            let lasers_for_paint = laser_annots.clone();
            let laser_on = self.laser_mode.as_ref() == Some(&id)
                || self
                    .stage_press
                    .as_ref()
                    .is_some_and(|pr| pr.target == id && pr.dragging_laser);

            let mut tile = tile
                .child(
                    gpui::img(frame.clone())
                        .absolute()
                        .size_full()
                        .object_fit(gpui::ObjectFit::Contain),
                )
                .child(
                    canvas(
                        move |bounds, window, _| {
                            let changed =
                                tile_bounds_cell.borrow().get(&canvas_id).copied() != Some(bounds);
                            if changed {
                                tile_bounds_cell.borrow_mut().insert(canvas_id.clone(), bounds);
                                window.request_animation_frame();
                            }
                        },
                        move |bounds, _, window, _| {
                            paint_stream_annotations(
                                bounds,
                                aspect,
                                &ping_for_paint,
                                &lasers_for_paint,
                                window,
                            );
                        },
                    )
                    .absolute()
                    .size_full(),
                );

            // Floating name tags for active Ping and active Lasers
            if let Some(bounds) = self.tile_bounds.borrow().get(&id).copied() {
                let (vx, vy, vw, vh) = video_content_rect(bounds, aspect);
                let ox = vx - f32::from(bounds.origin.x);
                let oy = vy - f32::from(bounds.origin.y);
                let tw = f32::from(bounds.size.width);
                let th = f32::from(bounds.size.height);

                for (ping, color) in &ping_annot {
                    let elapsed = ping.start.elapsed().as_secs_f32();
                    let fade = (1.0 - ((elapsed / PING_SECONDS - 0.72) / 0.28).clamp(0.0, 1.0)).powi(2);
                    let px_x = (ox + ping.x * vw + 14.0).clamp(8.0, (tw - 130.0).max(8.0));
                    let px_y = (oy + ping.y * vh + 12.0).clamp(8.0, (th - 32.0).max(8.0));
                    let who = self.user_display_name(&ping.user_id);
                    tile = tile.child(
                        div()
                            .absolute()
                            .left(px(px_x))
                            .top(px(px_y))
                            .opacity(fade)
                            .px(px(7.))
                            .py(px(3.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .bg(with_alpha(0x080A0F, 0.82))
                            .border_1()
                            .border_color(with_alpha(*color, 0.75))
                            .shadow(glow(*color, 0.28 * fade, 12.))
                            .child(avatar(self.avatar_for(&ping.user_id), 15.))
                            .child(
                                div()
                                    .text_size(ts(10.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(*color))
                                    .child(who),
                            ),
                    );
                }

                for (laser, color) in &laser_annots {
                    let since = laser.updated.elapsed().as_secs_f32();
                    let alpha = if laser.active {
                        ((LASER_STALE_SECONDS - since) / 0.22).clamp(0.0, 1.0)
                    } else {
                        (1.0 - since / LASER_FADE_SECONDS).clamp(0.0, 1.0)
                    };
                    if alpha <= 0.05 {
                        continue;
                    }
                    let lx = (ox + laser.x * vw + 12.0).clamp(8.0, (tw - 120.0).max(8.0));
                    let ly = (oy + laser.y * vh - 26.0).clamp(8.0, (th - 28.0).max(8.0));
                    let who = self.user_display_name(&laser.user_id);
                    tile = tile.child(
                        div()
                            .absolute()
                            .left(px(lx))
                            .top(px(ly))
                            .opacity(alpha)
                            .px(px(6.))
                            .py(px(2.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .bg(with_alpha(0x080A0F, 0.78))
                            .border_1()
                            .border_color(with_alpha(*color, 0.65))
                            .child(avatar(self.avatar_for(&laser.user_id), 13.))
                            .child(
                                div()
                                    .text_size(ts(10.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(*color))
                                    .child(who),
                            ),
                    );
                }
            }

            // Interactive layer for Ping (single click), Laser (hold & drag or laser mode),
            // and Fullscreen (double click).
            tile.child(
                div()
                    .id(SharedString::from(format!("video-hit-{id}")))
                    .absolute()
                    .inset_0()
                    .when(laser_on, |d| d.cursor(gpui::CursorStyle::Crosshair))
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener({
                            let id = id.clone();
                            move |this, event: &gpui::MouseDownEvent, window, cx| {
                                if event.click_count >= 2 {
                                    this.stage_press = None;
                                    this.update_own_laser(&id, None);
                                    if !window.is_fullscreen() {
                                        this.focused = Some(id.clone());
                                    }
                                    window.toggle_fullscreen();
                                    cx.notify();
                                    return;
                                }
                                let Some(bounds) = this.tile_bounds.borrow().get(&id).copied()
                                else {
                                    return;
                                };
                                let aspect = this.stream_aspect(&id);
                                let (nx, ny) = norm_in_video(bounds, aspect, event.position);
                                this.stage_press = Some(StagePress {
                                    target: id.clone(),
                                    down_at: Instant::now(),
                                    start_x: f32::from(event.position.x),
                                    start_y: f32::from(event.position.y),
                                    norm_x: nx,
                                    norm_y: ny,
                                    dragging_laser: false,
                                });
                                cx.notify();
                            }
                        }),
                    )
                    .on_mouse_move(cx.listener({
                        let id = id.clone();
                        move |this, event: &gpui::MouseMoveEvent, _, cx| {
                            let Some(bounds) = this.tile_bounds.borrow().get(&id).copied() else {
                                return;
                            };
                            let aspect = this.stream_aspect(&id);
                            let (nx, ny) = norm_in_video(bounds, aspect, event.position);
                            let held = event.pressed_button == Some(gpui::MouseButton::Left);

                            if held
                                && let Some(press) = this.stage_press.as_mut()
                                && press.target == id
                            {
                                let dx = f32::from(event.position.x) - press.start_x;
                                let dy = f32::from(event.position.y) - press.start_y;
                                press.norm_x = nx;
                                press.norm_y = ny;
                                if dx.hypot(dy) >= 5.0
                                    || press.down_at.elapsed() >= Duration::from_millis(170)
                                {
                                    press.dragging_laser = true;
                                }
                                if press.dragging_laser {
                                    this.update_own_laser(&id, Some((nx, ny)));
                                    cx.notify();
                                    return;
                                }
                            } else if !held
                                && this
                                    .stage_press
                                    .as_ref()
                                    .is_some_and(|p| p.target == id && p.dragging_laser)
                            {
                                this.stage_press = None;
                                this.update_own_laser(&id, None);
                                cx.notify();
                            }

                            if this.laser_mode.as_ref() == Some(&id) {
                                this.update_own_laser(&id, Some((nx, ny)));
                                cx.notify();
                            }
                        }
                    }))
                    .on_mouse_up(
                        gpui::MouseButton::Left,
                        cx.listener({
                            let id = id.clone();
                            move |this, event: &gpui::MouseUpEvent, _, cx| {
                                if let Some(press) = this.stage_press.take()
                                    && press.target == id
                                {
                                    if press.dragging_laser {
                                        if this.laser_mode.as_ref() != Some(&id) {
                                            this.update_own_laser(&id, None);
                                        }
                                    } else if press.down_at.elapsed() < Duration::from_millis(320) {
                                        let (nx, ny) = if let Some(bounds) =
                                            this.tile_bounds.borrow().get(&id).copied()
                                        {
                                            norm_in_video(
                                                bounds,
                                                this.stream_aspect(&id),
                                                event.position,
                                            )
                                        } else {
                                            (press.norm_x, press.norm_y)
                                        };
                                        this.trigger_stage_ping(&id, nx, ny);
                                    }
                                    cx.notify();
                                }
                            }
                        }),
                    )
                    .on_mouse_up_out(
                        gpui::MouseButton::Left,
                        cx.listener({
                            let id = id.clone();
                            move |this, _, _, cx| {
                                if let Some(press) = this.stage_press.take()
                                    && press.target == id
                                    && press.dragging_laser
                                    && this.laser_mode.as_ref() != Some(&id)
                                {
                                    this.update_own_laser(&id, None);
                                    cx.notify();
                                }
                            }
                        }),
                    ),
            )
        } else {
            let connecting = self.watching.contains(&id);
            let action = if connecting {
                let cancel_id = id.clone();
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.text))
                            .child(loading_dots(t, p.accent))
                            .child("Conectando ao vídeo"),
                    )
                    .child(
                        btn(
                            SharedString::from(format!("watch-cancel-{id}")),
                            None,
                            "Cancelar",
                            p,
                            Tone::Ghost,
                        )
                        .h(px(28.))
                        .on_click(cx.listener(move |this, _, window, _| {
                            this.stop_watching(&cancel_id, window)
                        })),
                    )
            } else {
                let watch_id = id.clone();
                div().child(
                    btn(
                        SharedString::from(format!("watch-{id}")),
                        Some(icons::EYE),
                        if is_me { "Ver prévia" } else { "Assistir" },
                        p,
                        Tone::Primary,
                    )
                    .h(px(38.))
                    .px_5()
                    .on_click(cx.listener(move |this, _, _, _| this.watch_stream(watch_id.clone()))),
                )
            };
            let beat = pulse(t, 0.6);
            tile.child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .p_4()
                    .child(
                        div()
                            .id(SharedString::from(format!("tile-avatar-{id}")))
                            .cursor_pointer()
                            .on_click(cx.listener({
                                let id = id.clone();
                                move |this, event: &gpui::ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    let at = event.position();
                                    this.open_profile_card(id.clone(), f32::from(at.x), f32::from(at.y));
                                }
                            }))
                            .child(crate::ui::decorations::decorated_avatar(
                                self.avatar_for(&id),
                                72.,
                                decoration.as_deref(),
                                self.art_t(self.hovered_stream.as_ref() == Some(&id)),
                            ))
                            .shadow(glow(p.danger, 0.1 + beat * 0.25, 36.))
                            .rounded_full(),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(ts(16.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(self.name_color_for(&id, p.elevated, p.text)))
                                    .child(if is_me {
                                        "Sua transmissão".to_string()
                                    } else {
                                        stream.display_name.clone()
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(ts(FONT_SM))
                                    .text_color(rgb(p.muted))
                                    .child(format!(
                                        "{}p · {} FPS{}",
                                        stream.height,
                                        stream.fps,
                                        if stream.audio_track.is_some() {
                                            " · com áudio"
                                        } else {
                                            ""
                                        }
                                    )),
                            ),
                    )
                    .child(action),
            )
        };
        // Audience count (and a marker on your own local preview).
        tile = tile.child(
            div()
                .absolute()
                .top(px(10.))
                .left(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .when(self.pip_user() == Some(id.as_str()), |d| {
                    d.child(
                        div()
                            .h(px(18.))
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .rounded(rad(5.))
                            .bg(with_alpha(p.accent, 0.85))
                            .text_size(ts(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xFFFFFF))
                            .child("EM JANELA DESTACADA"),
                    )
                })
                .when(is_me && frame.is_some(), |d| {
                    d.child(
                        div()
                            .h(px(18.))
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .rounded(rad(5.))
                            .bg(with_alpha(0x000000, 0.5))
                            .text_size(ts(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xFFFFFF))
                            .child("PRÉVIA LOCAL"),
                    )
                })
                .when(viewers > 0, |d| {
                    d.child(
                        div()
                            .h(px(18.))
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .rounded(rad(5.))
                            .bg(with_alpha(0x000000, 0.5))
                            .text_size(ts(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xFFFFFF))
                            .child(icon(icons::EYE, 10.))
                            .child(format!("{viewers}")),
                    )
                }),
        );
        if hovered {
            let is_watching = frame.is_some();
            let in_pip = self.pip_user() == Some(id.as_str());
            let pip_id = id.clone();
            let laser_mode_on = self.laser_mode.as_ref() == Some(&id);
            let laser_id = id.clone();
            let controls = div()
                .flex()
                .gap(px(6.))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // Laser pointer hands-free mode toggle (can also hold & drag on video, or click to ping)
                .when(is_watching, |d| {
                    d.child(
                        overlay_line_btn(
                            SharedString::from(format!("laser-{id}")),
                            line::LIVE,
                            laser_mode_on,
                            p,
                            tip(
                                if laser_mode_on {
                                    "Desativar apontador laser · clique no vídeo para dar ping"
                                } else {
                                    "Apontador laser · ou clique para ping e segure para apontar"
                                },
                                p,
                            ),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if this.laser_mode.as_ref() == Some(&laser_id) {
                                this.laser_mode = None;
                                this.update_own_laser(&laser_id, None);
                            } else {
                                if let Some(prev) = this.laser_mode.take() {
                                    this.update_own_laser(&prev, None);
                                }
                                this.laser_mode = Some(laser_id.clone());
                            }
                            cx.notify();
                        })),
                    )
                })
                // Picture-in-picture: the same button brings the stream back.
                .when(self.watching.contains(&id), |d| {
                    d.child(
                        overlay_line_btn(
                            SharedString::from(format!("pip-{id}")),
                            line::PIP,
                            in_pip,
                            p,
                            tip(if in_pip { "Voltar para o app" } else { "Destacar tela" }, p),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_pip(pip_id.clone(), cx);
                        })),
                    )
                })
                // Private conversations: the stage can grow over the chat, for whoever
                // clicks (the other side keeps their own layout).
                .when(!fullscreen && self.selected.as_ref().is_some_and(|g| g.is_dm()), |d| {
                    let hidden = self.chat.dm_hidden;
                    let unread = self
                        .selected
                        .as_ref()
                        .filter(|_| hidden)
                        .map_or(0, |g| self.dm_unread(&g.id));
                    d.child(
                        overlay_line_btn(
                            SharedString::from(format!("dm-chat-{id}")),
                            if hidden { line::MESSAGE } else { line::MESSAGE_OFF },
                            hidden,
                            p,
                            tip(if hidden { "Mostrar o chat" } else { "Esconder o chat" }, p),
                        )
                        .relative()
                        .when(unread > 0, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .top(px(-6.))
                                    .right(px(-6.))
                                    .child(crate::ui::friends::badge(unread as usize, p)),
                            )
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_dm_chat();
                            cx.notify();
                        })),
                    )
                })
                .child(
                    overlay_btn(
                        SharedString::from(format!("volume-{id}")),
                        if *self.stream_muted.get(&id).unwrap_or(&false) {
                            icons::MUTE
                        } else {
                            icons::VOLUME
                        },
                        self.stream_menu.as_ref() == Some(&id),
                        p,
                        tip("Volume · clique direito", p),
                    )
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener({
                            let id = id.clone();
                            move |this, event: &gpui::MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_stream_menu(&id, event.position, window);
                                cx.notify();
                            }
                        }),
                    ),
                )
                .child(
                    overlay_btn(
                        SharedString::from(format!("focus-{id}")),
                        if pinned { icons::UNPIN } else { icons::PIN },
                        pinned,
                        p,
                        tip(if pinned { "Desafixar" } else { "Fixar no palco" }, p),
                    )
                    .on_click(cx.listener({
                        let id = id.clone();
                        move |this, _, window, _| {
                            let pin = this.focused.as_ref() != Some(&id);
                            this.focused = if pin { Some(id.clone()) } else { None };
                            if !window.is_fullscreen() && this.streams.len() > 1 {
                                this.focus_motion = Some(FocusMotion {
                                    id: id.clone(),
                                    pin,
                                    start: Instant::now(),
                                });
                            }
                            if pin {
                                sfx::play("FixedAStream.mp3");
                            }
                        }
                    })),
                )
                .child(
                    overlay_btn(
                        SharedString::from(format!("full-{id}")),
                        if fullscreen {
                            icons::EXIT_FULLSCREEN
                        } else {
                            icons::FULLSCREEN
                        },
                        false,
                        p,
                        tip_keys(if fullscreen { "Sair da tela cheia" } else { "Tela cheia" }, crate::ui::shortcuts::shown("tela-cheia"), p),
                    )
                    .on_click(cx.listener({
                        let id = id.clone();
                        move |this, _, window, _| {
                            this.focused = Some(id.clone());
                            window.toggle_fullscreen();
                        }
                    })),
                )
                .when(is_watching, |d| {
                    let stop_id = id.clone();
                    d.child(
                        overlay_btn(
                            SharedString::from(format!("stop-watch-{id}")),
                            icons::CLOSE,
                            false,
                            p,
                            tip("Parar de assistir", p),
                        )
                        .on_click(cx.listener(move |this, _, window, _| {
                            this.stop_watching(&stop_id, window)
                        })),
                    )
                });
            tile = tile
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(90.))
                        .opacity(hover_anim)
                        .bg(gpui::linear_gradient(
                            180.,
                            gpui::linear_color_stop(with_alpha(0x000000, 0.55), 0.),
                            gpui::linear_color_stop(with_alpha(0x000000, 0.), 1.),
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(10. - (1. - hover_anim) * 8.))
                        .right(px(10.))
                        .opacity(hover_anim)
                        .child(controls),
                );
            if is_watching {
                tile = tile.child(
                    div()
                        .absolute()
                        .bottom(px(10. - (1. - hover_anim) * 8.))
                        .left(px(10.))
                        .opacity(hover_anim)
                        .px_2()
                        .py_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(rad(8.))
                        .bg(with_alpha(0x000000, 0.55))
                        .child(avatar(self.avatar_for(&id), 18.))
                        .child(
                            div()
                                .text_size(ts(FONT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(name_color))
                                .child(stream.display_name.clone()),
                        )
                        .child(
                            div()
                                .text_size(ts(10.5))
                                .text_color(rgb(0xC8CCD4))
                                .child(format!("{}p{}", stream.height, stream.fps)),
                        ),
                );
            }
        }
        let right_id = id.clone();
        tile.on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                if this.stream_menu.as_ref() == Some(&right_id) {
                    this.stream_menu = None;
                } else {
                    this.open_stream_menu(&right_id, event.position, window);
                }
                this.volume_dragging = None;
                cx.notify();
            }),
        )
    }

    fn open_stream_menu(&mut self, id: &str, position: gpui::Point<gpui::Pixels>, window: &Window) {
        let viewport = window.viewport_size();
        let (x, y) = (f32::from(position.x), f32::from(position.y));
        let (width, height, gap, edge) = (296.0, 250.0, 8.0, 8.0);
        self.stream_menu_x = if x + gap + width <= f32::from(viewport.width) - edge {
            x + gap
        } else {
            x - gap - width
        }
        .clamp(edge, (f32::from(viewport.width) - width - edge).max(edge));
        self.stream_menu_y = if y + gap + height <= f32::from(viewport.height) - edge {
            y + gap
        } else {
            y - gap - height
        }
        .clamp(edge, (f32::from(viewport.height) - height - edge).max(edge));
        if self.stream_menu.as_deref() != Some(id) {
            self.stream_menu_anim = 0.;
        }
        self.stream_menu = Some(id.to_string());
    }

    pub(crate) fn stage(&self, p: Palette, fullscreen: bool, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.start_time.elapsed().as_secs_f32();
        let stage = div()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .when(!fullscreen, |d| {
                d.rounded(rad(18.))
                    .bg(with_alpha(p.base, 0.35))
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .p_2()
                    .gap_2()
            });
        if self.streams.is_empty() {
            let partner = self.dm_partner().map(|f| f.user.display_name.clone());
            // Your stream is starting on this very stage (not in another room or channel).
            let preparing = self.sharing
                && self.sharing_group.as_deref() == self.selected.as_ref().map(|g| g.id.as_str())
                && (self.sharing_channel.is_none() || self.sharing_channel == self.stage_channel_id());
            let locked = self
                .current_stream_channel()
                .filter(|c| !self.can_talk(c))
                .map(|c| c.name.clone());
            let float = (t * 1.2).sin() * 6.;
            let beat = pulse(t, 0.35);
            return stage.items_center().justify_center().child(
                div()
                    .text_center()
                    .flex()
                    .flex_col()
                    .items_center()
                    .p_4()
                    .max_w(px(440.))
                    .child(
                        div()
                            .relative()
                            .mt(px(float))
                            .mb(px(-float))
                            .size(px(104.))
                            .rounded(rad(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(gpui::linear_gradient(
                                145.,
                                gpui::linear_color_stop(with_alpha(p.accent, 0.28), 0.),
                                gpui::linear_color_stop(with_alpha(p.accent, 0.06), 1.),
                            ))
                            .border_1()
                            .border_color(with_alpha(p.accent, 0.35))
                            .shadow(glow(p.accent, 0.2 + beat * 0.2, 44.))
                            .text_color(rgb(p.accent))
                            .child(if preparing {
                                loading_dots(t, p.accent)
                            } else {
                                icon(icons::SCREEN, 42.)
                            }),
                    )
                    .child(
                        div()
                            .mt_5()
                            .font_weight(FontWeight::BOLD)
                            .text_size(ts(22.))
                            .text_color(rgb(p.text))
                            .child(match (preparing, &partner, &locked) {
                                (true, _, _) => "Preparando sua transmissão".to_string(),
                                (false, Some(name), _) => format!("Transmita só para {name}"),
                                (false, None, Some(_)) => "Só alguns cargos transmitem aqui".to_string(),
                                (false, None, None) => "A próxima tela pode ser a sua".to_string(),
                            }),
                    )
                    .child(
                        div()
                            .mt_2()
                            .text_size(ts(FONT))
                            .text_color(rgb(p.muted))
                            .child(match (preparing, &partner, &locked) {
                                (true, _, _) => "Seu vídeo aparecerá aqui em instantes.".to_string(),
                                (false, Some(name), _) => format!("Esta conversa é privada: só {name} pode assistir ao que você compartilhar aqui. Se {name} transmitir para você, a tela aparece neste lugar."),
                                (false, None, Some(channel)) => format!("Em {channel}, só alguns cargos compartilham a tela. Quando alguém deles entrar ao vivo, você ouvirá um aviso e poderá assistir."),
                                (false, None, None) => "Compartilhe uma tela com o grupo ou espere alguém começar. Quando alguém entrar ao vivo, você ouvirá um aviso.".to_string(),
                            }),
                    )
                    .when(!self.sharing && locked.is_none(), |d| {
                        d.child(
                            btn(
                                "empty-share",
                                Some(icons::SCREEN),
                                "Compartilhar minha tela",
                                p,
                                Tone::Primary,
                            )
                            .mt_5()
                            .h(px(40.))
                            .px_5()
                            .on_click(cx.listener(|this, _, _, _| this.toggle_share())),
                        )
                        .child(
                            div()
                                .mt_3()
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_size(ts(FONT_SM - 1.))
                                .text_color(rgb(p.muted))
                                .child("ou pressione")
                                .child(kbd("Ctrl", p))
                                .child(kbd("Shift", p))
                                .child(kbd("S", p)),
                        )
                    }),
            );
        }
        let pinned = self
            .focused
            .as_ref()
            .filter(|id| self.streams.iter().any(|s| s.user_id == **id));
        let mut stage = stage.relative().child(self.stage_area.cover());
        if let Some((moving, grow, along)) = self.focus_growth(fullscreen) {
            return self.stage_growing(stage, moving, grow, along, p, t, cx);
        }
        let visible: Vec<&StreamInfo> = self
            .streams
            .iter()
            .filter(|s| pinned.is_none_or(|id| *id == s.user_id))
            .collect();
        let cols = (visible.len() as f32).sqrt().ceil().max(1.) as usize;
        for chunk in visible.chunks(cols) {
            let mut row = div().flex_1().min_h(px(0.)).flex().gap_2();
            for stream in chunk {
                row = row.child(self.stream_tile(stream, p, fullscreen, t, cx));
            }
            // Keep tiles in a partial last row the same width as the rows above.
            for _ in chunk.len()..cols {
                row = row.child(div().flex_1().min_w(px(0.)));
            }
            stage = stage.child(row);
        }
        stage
    }

    /// The stream being pinned or unpinned, how far it has grown out of its place in the
    /// grid (0) towards the whole stage (1), overshooting a little, and how far along
    /// (0 to 1) the move is.
    fn focus_growth(&self, fullscreen: bool) -> Option<(usize, f32, f32)> {
        let motion = self.focus_motion.as_ref().filter(|_| !fullscreen)?;
        // Still the state it set out for.
        if (self.focused.as_ref() == Some(&motion.id)) != motion.pin {
            return None;
        }
        let index = self.streams.iter().position(|s| s.user_id == motion.id)?;
        let t = progress(motion.start, FOCUS_SECONDS, self.settings.motion_speed());
        if t >= 1. {
            return None;
        }
        let e = ease_out_overshoot(t, 0.07);
        Some((index, if motion.pin { e } else { 1. - e }, t))
    }

    /// The whole grid, with the moving stream's place left empty and the others flung
    /// outwards and fading as it grows, and the moving stream laid over it, glowing,
    /// between its place and the whole stage.
    #[allow(clippy::too_many_arguments)]
    fn stage_growing(
        &self,
        mut stage: gpui::Div,
        moving: usize,
        grow: f32,
        along: f32,
        p: Palette,
        t: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        // The grid as the stage lays it out (outside full screen): 8 of padding around
        // it and between rows and tiles, all rows and tiles the same size.
        const GAP: f32 = 8.;
        /// How far the other streams are flung, in points.
        const FLING: f32 = 110.;
        let count = self.streams.len();
        let cols = (count as f32).sqrt().ceil().max(1.) as usize;
        let rows = count.div_ceil(cols);
        let area = self.stage_area.get();
        let (width, height) = area.map_or((0., 0.), |area| {
            (f32::from(area.size.width) - 2. * GAP, f32::from(area.size.height) - 2. * GAP)
        });
        let tile_w = (width - GAP * (cols - 1) as f32) / cols as f32;
        let tile_h = (height - GAP * (rows - 1) as f32) / rows as f32;
        let place = |index: usize| {
            let (col, row) = ((index % cols) as f32, (index / cols) as f32);
            (GAP + col * (tile_w + GAP), GAP + row * (tile_h + GAP))
        };
        let (x, y) = place(moving);
        let away = grow.clamp(0., 1.);
        for (row_index, chunk) in self.streams.chunks(cols).enumerate() {
            let mut row = div().flex_1().min_h(px(0.)).flex().gap_2();
            for (col, stream) in chunk.iter().enumerate() {
                let index = row_index * cols + col;
                row = if index == moving {
                    row.child(div().flex_1().min_w(px(0.)))
                } else {
                    // Straight away from the moving stream.
                    let (other_x, other_y) = place(index);
                    let (dx, dy) = (other_x - x, other_y - y);
                    let fling = FLING * away / dx.hypot(dy).max(1.);
                    row.child(
                        self.stream_tile(stream, p, false, t, cx)
                            .opacity(1. - away)
                            .left(px(dx * fling))
                            .top(px(dy * fling)),
                    )
                };
            }
            for _ in chunk.len()..cols {
                row = row.child(div().flex_1().min_w(px(0.)));
            }
            stage = stage.child(row);
        }
        if area.is_none() {
            return stage;
        }
        let light = (std::f32::consts::PI * along).sin();
        stage.child(
            self.stream_tile(&self.streams[moving], p, false, t, cx)
                .absolute()
                .left(px(lerp(x, GAP, grow)))
                .top(px(lerp(y, GAP, grow)))
                .w(px(lerp(tile_w, width, grow)))
                .h(px(lerp(tile_h, height, grow)))
                .shadow(glow(p.accent, 0.6 * light, 56.)),
        )
    }

    pub(crate) fn volume_menu(
        &self,
        user_id: &str,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let menu_anim = self.stream_menu_anim;
        let shown = if self.stream_menu.is_some() {
            ease_out_back(menu_anim)
        } else {
            menu_anim
        };
        let menu_uid = user_id.to_string();
        let vol = *self.stream_volume_levels.get(user_id).unwrap_or(&100);
        let muted = *self.stream_muted.get(user_id).unwrap_or(&false);
        let fill = if muted { p.muted } else { p.accent };
        let name = self
            .streams
            .iter()
            .find(|s| s.user_id == user_id)
            .map(|s| s.display_name.clone())
            .unwrap_or_default();
        let mut menu = div()
            .w(px(296.))
            .p_4()
            .rounded(rad(16.))
            .bg(with_alpha(p.panel, 0.985))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(1.))
            .occlude()
            .opacity(menu_anim)
            .mt(px((1.0 - shown) * 10.0))
            .flex()
            .flex_col()
            .gap_3()
            .text_color(rgb(p.text));
        menu = menu.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(avatar(self.avatar_for(user_id), 30.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .text_size(ts(FONT))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(name),
                        )
                        .child(
                            div()
                                .text_size(ts(10.5))
                                .text_color(rgb(p.muted))
                                .child("Volume só para você"),
                        ),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("volclose-{menu_uid}")))
                        .cursor_pointer()
                        .size(px(26.))
                        .rounded(rad(7.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(p.muted))
                        .hover(move |s| s.text_color(rgb(p.text)).bg(p.hover()))
                        .child(icon(icons::CLOSE, 10.))
                        .on_click(cx.listener(|this, _, _, _| {
                            this.stream_menu = None;
                            this.volume_dragging = None;
                        })),
                ),
        );
        let mute_id = menu_uid.clone();
        menu = menu.child(
            div()
                .id(SharedString::from(format!("volmute-{menu_uid}")))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_2()
                .rounded(rad(10.))
                .bg(gpui::rgba(p.glass_elevated))
                .hover(move |s| s.bg(p.hover()))
                .on_click(cx.listener(move |this, _, _, _| this.toggle_stream_mute(&mute_id)))
                .child(
                    div()
                        .text_color(rgb(if muted { p.danger } else { p.muted }))
                        .child(icon(if muted { icons::MUTE } else { icons::VOLUME }, 14.)),
                )
                .child(div().flex_1().text_size(ts(FONT_SM)).child("Silenciar"))
                .child(switch(muted, p)),
        );
        menu = menu.child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .child(
                    div()
                        .text_size(ts(10.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.muted))
                        .child("VOLUME"),
                )
                .child(
                    div()
                        .text_size(ts(20.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(fill))
                        .child(format!("{vol}%")),
                ),
        );
        let slider_uid = menu_uid.clone();
        let position = vol as f32 / 200.0;
        menu = menu.child(
            div()
                .id(SharedString::from(format!("volslider-{menu_uid}")))
                .cursor_pointer()
                .h(px(28.))
                .relative()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                        if *this.stream_muted.get(&slider_uid).unwrap_or(&false) {
                            this.toggle_stream_mute(&slider_uid);
                        }
                        this.volume_dragging = Some(slider_uid.clone());
                        this.set_volume_from_cursor(&slider_uid, f32::from(event.position.x));
                        cx.notify();
                    }),
                )
                .on_mouse_up(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.volume_dragging = None;
                        cx.notify();
                    }),
                )
                .on_mouse_up_out(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.volume_dragging = None;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(11.))
                        .left_0()
                        .right_0()
                        .h(px(6.))
                        .rounded_full()
                        .bg(gpui::rgba(p.glass_border)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(4.))
                        .left(relative(0.5))
                        .w(px(2.))
                        .h(px(20.))
                        .rounded_full()
                        .bg(with_alpha(p.muted, 0.4)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(11.))
                        .left_0()
                        .h(px(6.))
                        .w(relative(position))
                        .rounded_full()
                        .bg(if vol > 100 && !muted {
                            gpui::linear_gradient(
                                90.,
                                gpui::linear_color_stop(rgb(p.accent), 0.5),
                                gpui::linear_color_stop(rgb(0xF5B942), 1.),
                            )
                        } else {
                            rgb(fill).into()
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(5.))
                        .left(relative(position))
                        .ml(px(-9.))
                        .size(px(18.))
                        .rounded_full()
                        .bg(rgb(0xFFFFFF))
                        .border_2()
                        .border_color(rgb(fill))
                        .shadow(if self.volume_dragging.is_some() {
                            glow(fill, 0.7, 12.)
                        } else {
                            elevation(0.5)
                        }),
                ),
        );
        let mut presets = div().flex().gap_1();
        for level in [0u32, 50, 100, 150, 200] {
            let preset_uid = menu_uid.clone();
            let on = vol == level && !muted;
            presets = presets.child(
                div()
                    .id(SharedString::from(format!("volpreset-{level}-{menu_uid}")))
                    .flex_1()
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(rad(6.))
                    .cursor_pointer()
                    .text_size(ts(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(if on { p.accent } else { p.muted }))
                    .when(on, |d| d.bg(p.active()))
                    .hover(move |s| s.bg(p.hover()).text_color(rgb(p.text)))
                    .child(format!("{level}%"))
                    .on_click(cx.listener(move |this, _, _, _| {
                        if *this.stream_muted.get(&preset_uid).unwrap_or(&false) {
                            this.toggle_stream_mute(&preset_uid);
                        }
                        this.set_stream_volume(&preset_uid, level);
                    })),
            );
        }
        menu = menu.child(presets);
        anchored()
            .position(point(px(self.stream_menu_x), px(self.stream_menu_y)))
            .snap_to_window_with_margin(px(8.))
            .child(menu)
    }
}
