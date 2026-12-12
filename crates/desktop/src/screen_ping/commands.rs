use super::badge::BadgeCache;
use super::draw::{DrawStroke, MAX_ACTIVE_STROKES, MAX_STROKE_POINTS, stroke_radii, union_rect};
use super::gif::{ActiveGif, GifState, load_gif_frames};
use super::laser::{ActiveLaser, MAX_ACTIVE_LASERS, clamp_screen_trail};
use super::overlay::Command;
use super::ping::{ActivePing, MAX_ACTIVE_PINGS};
use super::raster::{BadgeSprite, decode_rgba_sprite};
use super::reaction::{ActiveReaction, MAX_ACTIVE_REACTIONS, REACTION_BOX_W};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

fn resolve_screen_point(monitor: isize, x: f32, y: f32) -> Option<(i32, i32)> {
    let (mx, my, mw, mh) = sealscreen_engine::capture::monitor_bounds(monitor).ok()?;
    let sx = mx + (x * mw as f32).round() as i32;
    let sy = my + (y * mh as f32).round() as i32;
    Some((sx, sy))
}

pub(super) fn apply_command(
    cmd: Command,
    active_pings: &mut Vec<ActivePing>,
    active_lasers: &mut HashMap<String, ActiveLaser>,
    active_strokes: &mut Vec<DrawStroke>,
    active_reactions: &mut Vec<ActiveReaction>,
    emoji_sprites: &mut HashMap<String, Arc<BadgeSprite>>,
    reaction_seq: &mut u32,
    draw_dirty_rect: &mut Option<(i32, i32, i32, i32)>,
    draw_cleared_all: &mut bool,
    cache: &mut BadgeCache,
    gifs: &mut GifState,
) {
    match cmd {
        Command::Ping(req) => {
            cache.ingest_avatar(&req.user_id, req.avatar_version, req.avatar_bytes.as_ref());
            if let Some((screen_x, screen_y)) = resolve_screen_point(req.monitor, req.x, req.y) {
                if active_pings.len() >= MAX_ACTIVE_PINGS {
                    active_pings.remove(0);
                }
                active_pings.push(ActivePing {
                    user_id: req.user_id,
                    display_name: req.display_name,
                    avatar_version: req.avatar_version,
                    screen_x,
                    screen_y,
                    color: req.color,
                    style: req.style,
                    scale: req.scale,
                    duration: req.duration,
                    show_label: req.show_label,
                    started: Instant::now(),
                });
            }
        }
        Command::Laser(req) => {
            cache.ingest_avatar(&req.user_id, req.avatar_version, req.avatar_bytes.as_ref());
            if let Some((x, y)) = req.pos {
                if let Some((screen_x, screen_y)) = resolve_screen_point(req.monitor, x, y) {
                    let now = Instant::now();
                    let key = if req.user_id.is_empty() {
                        format!("color:{:06x}", req.color)
                    } else {
                        req.user_id.clone()
                    };
                    let mut screen_pts: Vec<(i32, i32)> = req
                        .pts
                        .iter()
                        .filter_map(|&(px, py)| resolve_screen_point(req.monitor, px, py))
                        .collect();
                    if screen_pts.is_empty() {
                        screen_pts.push((screen_x, screen_y));
                    }
                    if let Some(laser) = active_lasers.get_mut(&key) {
                        laser.screen_x = screen_x;
                        laser.screen_y = screen_y;
                        laser.color = req.color;
                        laser.style = req.style;
                        laser.scale = req.scale;
                        laser.max_trail_px = req.max_trail_px;
                        laser.trail_duration = req.trail_duration;
                        laser.show_label = req.show_label;
                        if !req.display_name.is_empty() {
                            laser.display_name = req.display_name;
                            laser.avatar_version = req.avatar_version;
                        }
                        laser.updated = now;
                        for (sx, sy) in screen_pts {
                            let should_push = laser.trail.back().is_none_or(|&(lx, ly, _)| {
                                (sx - lx).pow(2) + (sy - ly).pow(2) >= 4
                            });
                            if should_push {
                                laser.trail.push_back((sx, sy, now));
                            }
                        }
                        clamp_screen_trail(&mut laser.trail, laser.max_trail_px);
                    } else {
                        if active_lasers.len() >= MAX_ACTIVE_LASERS
                            && let Some(oldest_key) = active_lasers
                                .iter()
                                .min_by_key(|(_, l)| l.updated)
                                .map(|(k, _)| k.clone())
                        {
                            active_lasers.remove(&oldest_key);
                        }
                        let mut trail: VecDeque<(i32, i32, Instant)> = VecDeque::with_capacity(64);
                        for (sx, sy) in screen_pts {
                            let should_push = trail.back().is_none_or(|&(lx, ly, _)| {
                                (sx - lx).pow(2) + (sy - ly).pow(2) >= 4
                            });
                            if should_push {
                                trail.push_back((sx, sy, now));
                            }
                        }
                        clamp_screen_trail(&mut trail, req.max_trail_px);
                        active_lasers.insert(
                            key,
                            ActiveLaser {
                                user_id: req.user_id,
                                display_name: req.display_name,
                                avatar_version: req.avatar_version,
                                screen_x,
                                screen_y,
                                color: req.color,
                                style: req.style,
                                scale: req.scale,
                                max_trail_px: req.max_trail_px,
                                trail_duration: req.trail_duration,
                                show_label: req.show_label,
                                updated: now,
                                trail,
                            },
                        );
                    }
                }
            } else if req.user_id.is_empty() {
                active_lasers.clear();
            } else {
                active_lasers.remove(&req.user_id);
            }
        }
        Command::Draw(req) => {
            let Ok((_mx, _my, mw_u, mh_u)) = sealscreen_engine::capture::monitor_bounds(req.monitor)
            else {
                return;
            };
            let (mw, mh) = (mw_u as i32, mh_u as i32);
            if mw <= 0 || mh <= 0 {
                return;
            }
            if active_strokes.first().is_some_and(|s| s.monitor != req.monitor) {
                active_strokes.clear();
                *draw_cleared_all = true;
                *draw_dirty_rect = None;
            }
            let res_scale = (mh.min(mw) as f32 / 1080.0).clamp(0.75, 2.5);
            let (_, outline_r) = stroke_radii(req.width, req.scale, res_scale);
            let pad = (outline_r + 2.5).ceil() as i32;

            let idx = if let Some(pos) = active_strokes
                .iter()
                .position(|s| s.stroke_id == req.stroke_id && s.user_id == req.user_id)
            {
                pos
            } else {
                if req.pts.is_empty() {
                    return;
                }
                if active_strokes.len() >= MAX_ACTIVE_STROKES {
                    let evicted = active_strokes.remove(0);
                    union_rect(draw_dirty_rect, evicted.bbox);
                }
                active_strokes.push(DrawStroke {
                    user_id: req.user_id,
                    stroke_id: req.stroke_id,
                    monitor: req.monitor,
                    color: req.color,
                    width: req.width,
                    scale: req.scale,
                    points_px: Vec::with_capacity(req.pts.len().max(16)),
                    bbox: (mw, mh, -1, -1),
                });
                active_strokes.len() - 1
            };

            let stroke = &mut active_strokes[idx];
            stroke.color = req.color;
            stroke.width = req.width;
            stroke.scale = req.scale;

            let anchor = stroke.points_px.last().copied();
            let mut added: Vec<(f32, f32)> = Vec::with_capacity(req.pts.len());
            for &(nx, ny) in &req.pts {
                if stroke.points_px.len() >= MAX_STROKE_POINTS {
                    break;
                }
                let px = nx.clamp(0.0, 1.0) * mw as f32;
                let py = ny.clamp(0.0, 1.0) * mh as f32;
                let keep = stroke
                    .points_px
                    .last()
                    .is_none_or(|&(lx, ly)| (px - lx).powi(2) + (py - ly).powi(2) >= 0.45);
                if keep {
                    stroke.points_px.push((px, py));
                    added.push((px, py));
                }
            }

            if !added.is_empty() {
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for (px, py) in anchor.into_iter().chain(added.into_iter()) {
                    min_x = min_x.min(px);
                    min_y = min_y.min(py);
                    max_x = max_x.max(px);
                    max_y = max_y.max(py);
                }
                let chunk_rect = (
                    (min_x.floor() as i32 - pad).clamp(0, mw - 1),
                    (min_y.floor() as i32 - pad).clamp(0, mh - 1),
                    (max_x.ceil() as i32 + pad).clamp(0, mw - 1),
                    (max_y.ceil() as i32 + pad).clamp(0, mh - 1),
                );
                if stroke.bbox.0 > stroke.bbox.2 {
                    stroke.bbox = chunk_rect;
                } else {
                    stroke.bbox = (
                        stroke.bbox.0.min(chunk_rect.0),
                        stroke.bbox.1.min(chunk_rect.1),
                        stroke.bbox.2.max(chunk_rect.2),
                        stroke.bbox.3.max(chunk_rect.3),
                    );
                }
                union_rect(draw_dirty_rect, chunk_rect);
            }
        }
        Command::DrawClear(req) => {
            if req.clear_all {
                if !active_strokes.is_empty() {
                    active_strokes.clear();
                    *draw_cleared_all = true;
                    *draw_dirty_rect = None;
                }
            } else {
                let mut removed_any = false;
                active_strokes.retain(|s| {
                    let remove = match (&req.user_id, &req.stroke_id) {
                        (Some(uid), Some(sid)) => &s.user_id == uid && &s.stroke_id == sid,
                        (Some(uid), None) => &s.user_id == uid,
                        (None, Some(sid)) => &s.stroke_id == sid,
                        (None, None) => false,
                    };
                    if remove {
                        removed_any = true;
                        union_rect(draw_dirty_rect, s.bbox);
                    }
                    !remove
                });
                if removed_any && active_strokes.is_empty() {
                    *draw_cleared_all = true;
                    *draw_dirty_rect = None;
                }
            }
        }
        Command::AvatarLoaded {
            user_id,
            avatar_version,
            bytes,
        } => {
            cache.on_avatar_loaded(user_id, avatar_version, &bytes);
        }
        Command::Reaction(req) => {
            if let Some(bytes) = req.sprite_png.as_deref()
                && !emoji_sprites.contains_key(&req.emoji)
                && let Some(sprite) = decode_rgba_sprite(bytes, 56)
            {
                if emoji_sprites.len() >= 64 {
                    emoji_sprites.clear();
                }
                emoji_sprites.insert(req.emoji.clone(), Arc::new(sprite));
            }
            if !emoji_sprites.contains_key(&req.emoji) {
                return;
            }
            if active_reactions.first().is_some_and(|r| r.monitor != req.monitor) {
                active_reactions.clear();
            }
            if active_reactions.len() >= MAX_ACTIVE_REACTIONS {
                active_reactions.remove(0);
            }
            *reaction_seq = reaction_seq.wrapping_add(1);
            let s = *reaction_seq;
            // Golden-ratio quasi-random spread so rapid clicks fan out gracefully without clumping.
            let u1 = ((s as f32 * 0.618_034) % 1.0).abs();
            let u2 = ((s as f32 * 0.381_966) % 1.0).abs();
            active_reactions.push(ActiveReaction {
                monitor: req.monitor,
                emoji: req.emoji,
                scale: req.scale * (0.9 + 0.24 * u2),
                lane_x: 38.0 + u1 * (REACTION_BOX_W as f32 - 76.0),
                sway_amp: 8.0 + u2 * 14.0,
                sway_freq: 3.4 + u1 * 2.2,
                phase: u2 * std::f32::consts::TAU,
                started: Instant::now(),
            });
        }
        Command::Gif(req) => {
            cache.ingest_avatar(&req.user_id, req.avatar_version, req.avatar_bytes.as_ref());
            gifs.active.retain(|gif| gif.user_id != req.user_id);
            if gifs.active.len() >= 4 {
                gifs.active.remove(0);
            }
            let limit = ((req.seconds * req.speed).ceil() as u32).clamp(1, 15) * 1000;
            let key = format!("{}|{limit}|{}", req.cutout, req.url);
            let frames = gifs.cache.iter().find(|(held, _)| *held == key).map(|(_, frames)| frames.clone());
            if frames.is_none() && gifs.loading.insert(key.clone()) {
                let (tx, key, url, cutout) = (gifs.tx.clone(), key.clone(), req.url.clone(), req.cutout);
                thread::spawn(move || {
                    let frames = load_gif_frames(&url, cutout, limit).map(Arc::new);
                    let _ = tx.send(Command::GifLoaded { key, frames });
                });
            }
            let now = Instant::now();
            gifs.active.push(ActiveGif {
                monitor: req.monitor,
                user_id: req.user_id,
                display_name: req.display_name,
                avatar_version: req.avatar_version,
                color: req.color,
                show_label: req.show_label,
                key,
                cover: req.cover,
                x: req.x,
                y: req.y,
                seconds: req.seconds,
                speed: req.speed,
                duration: frames.as_ref().map_or(0.0, |frames| frames.span(req.speed, req.seconds)),
                requested: now,
                started: frames.is_some().then_some(now),
                frames,
                canvas: None,
                painted: None,
                presented: None,
            });
        }
        Command::GifLoaded { key, frames } => {
            gifs.loading.remove(&key);
            let Some(frames) = frames else {
                gifs.active.retain(|gif| gif.key != key || gif.frames.is_some());
                return;
            };
            if gifs.cache.len() >= 2 {
                gifs.cache.remove(0);
            }
            gifs.cache.push((key.clone(), frames.clone()));
            let now = Instant::now();
            for gif in gifs.active.iter_mut().filter(|gif| gif.key == key && gif.frames.is_none()) {
                gif.duration = frames.span(gif.speed, gif.seconds);
                gif.frames = Some(frames.clone());
                gif.started = Some(now);
            }
        }
        Command::Clear => {
            gifs.active.clear();
            gifs.cache.clear();
            active_pings.clear();
            active_lasers.clear();
            active_strokes.clear();
            active_reactions.clear();
            *draw_cleared_all = true;
            *draw_dirty_rect = None;
        }
    }
}
