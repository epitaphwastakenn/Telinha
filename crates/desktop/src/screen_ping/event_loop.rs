use super::badge::BadgeCache;
use super::canvas::{MonitorCanvas, wnd_proc};
use super::commands::apply_command;
use super::draw::{DrawStroke, draw_area, paint_draw_rect, union_rect};
use super::gif::{GifScale, GifState, gif_placement};
use super::laser::{ActiveLaser, StillLaser, LASER_SIDE, LASER_TTL, clamp_screen_trail, paint_laser_frame};
use super::overlay::{Command, CommandSender};
use super::ping::{ActivePing, PING_SIDE, paint_ping_frame};
use super::raster::{BadgeSprite, Rect, blit_sprite, overlaps};
use super::reaction::{
    ActiveReaction, REACTION_BOX_H, REACTION_BOX_W, REACTION_DURATION, paint_reactions_frame,
};
use crossbeam_channel::Receiver;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, TranslateMessage, WNDCLASSW,
};
use windows::core::w;

pub(super) fn run_overlay_loop(rx: Receiver<Command>, tx_bg: CommandSender) {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("TelinhaScreenPingOverlay");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let mut ping_canvases: Vec<MonitorCanvas> = Vec::new();
        let mut laser_canvases: Vec<(MonitorCanvas, Option<StillLaser>)> = Vec::new();
        let mut draw_canvas: Option<MonitorCanvas> = None;
        let mut reaction_canvas: Option<MonitorCanvas> = None;

        let mut active_pings: Vec<ActivePing> = Vec::new();
        let mut active_lasers: HashMap<String, ActiveLaser> = HashMap::new();
        let mut active_strokes: Vec<DrawStroke> = Vec::new();
        let mut active_reactions: Vec<ActiveReaction> = Vec::new();
        let mut emoji_sprites: HashMap<String, Arc<BadgeSprite>> = HashMap::new();
        let mut reaction_seq: u32 = 0;
        let mut draw_dirty: Vec<Rect> = Vec::new();
        let mut drawn: Option<(Rect, Rect)> = None;
        let mut draw_cleared_all = false;
        let mut gifs = GifState { active: Vec::new(), cache: Vec::new(), loading: HashSet::new(), tx: tx_bg.clone() };
        let mut cache = BadgeCache::new(tx_bg.clone());

        loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).into() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            for cmd in rx.try_iter() {
                apply_command(
                    cmd,
                    &mut active_pings,
                    &mut active_lasers,
                    &mut active_strokes,
                    &mut active_reactions,
                    &mut emoji_sprites,
                    &mut reaction_seq,
                    &mut draw_dirty,
                    &mut draw_cleared_all,
                    &mut cache,
                    &mut gifs,
                );
            }

            // 0. Update persistent full-monitor drawing surface (only when strokes changed)
            let cleared = std::mem::take(&mut draw_cleared_all);
            if cleared {
                if let Some(dc) = &mut draw_canvas {
                    dc.pixels_mut().fill(0);
                    if active_strokes.is_empty() {
                        dc.hide();
                    }
                }
            }
            let mut dirty = std::mem::take(&mut draw_dirty);
            if active_strokes.is_empty() {
                if let Some(dc) = &mut draw_canvas {
                    dc.hide();
                }
            } else if !dirty.is_empty()
                && let Ok((mx, my, mw_u, mh_u)) =
                    sealscreen_engine::capture::monitor_bounds(active_strokes[0].monitor)
            {
                let (mw, mh) = (mw_u as i32, mh_u as i32);
                let held = drawn.filter(|(monitor, _)| *monitor == (mx, my, mw, mh) && draw_canvas.is_some()).map(|(_, area)| area);
                let growing = draw_canvas.as_ref().is_some_and(|dc| dc.shown());
                let area = draw_area(held.filter(|_| growing), &active_strokes, mw, mh);
                if held != Some(area) {
                    let (x, y, w, h) = (mx + area.0, my + area.1, area.2 - area.0 + 1, area.3 - area.1 + 1);
                    if held.is_none() || !draw_canvas.as_mut().is_some_and(|dc| dc.reshape(x, y, w, h)) {
                        draw_canvas = MonitorCanvas::create(class_name, x, y, w, h);
                        dirty = vec![area];
                    }
                    drawn = Some(((mx, my, mw, mh), area));
                }
                if let Some(dc) = &mut draw_canvas {
                    let painted: Vec<Rect> = dirty.iter().filter_map(|&rect| paint_draw_rect(dc.pixels_mut(), mw as usize, mh as usize, area, rect, &active_strokes)).collect();
                    if cleared || held != Some(area) {
                        dc.present_part(255, None);
                    } else {
                        painted.iter().for_each(|&rect| dc.present_part(255, Some(rect)));
                    }
                }
            }

            let now = Instant::now();

            // 1. Update Ping windows
            active_pings.retain(|p| now.duration_since(p.started).as_secs_f32() < p.duration);
            while ping_canvases.len() < active_pings.len() {
                let Some(c) = MonitorCanvas::create(class_name, 0, 0, PING_SIDE, PING_SIDE) else {
                    break;
                };
                ping_canvases.push(c);
            }
            for (idx, ping) in active_pings.iter().enumerate() {
                if let Some(canvas) = ping_canvases.get_mut(idx) {
                    let elapsed = now.duration_since(ping.started).as_secs_f32();
                    let t = (elapsed / ping.duration).clamp(0.0, 1.0);
                    let badge = if ping.show_label {
                        cache.get_badge(
                            &ping.user_id,
                            ping.avatar_version,
                            &ping.display_name,
                            ping.color,
                        )
                    } else {
                        None
                    };
                    canvas.repaint(|pixels| paint_ping_frame(pixels, PING_SIDE as usize, t, ping, badge.as_deref()));
                    canvas.center_at(ping.screen_x, ping.screen_y);
                    canvas.present();
                }
            }
            for canvas in ping_canvases.iter_mut().skip(active_pings.len()) {
                canvas.hide();
            }

            // 2. Update Laser windows
            active_lasers.retain(|_, l| now.duration_since(l.updated).as_secs_f32() < LASER_TTL);
            while laser_canvases.len() < active_lasers.len() {
                let Some(c) = MonitorCanvas::create(class_name, 0, 0, LASER_SIDE, LASER_SIDE) else {
                    break;
                };
                laser_canvases.push((c, None));
            }
            for (idx, laser) in active_lasers.values_mut().enumerate() {
                if let Some((canvas, shown)) = laser_canvases.get_mut(idx) {
                    let age = now.duration_since(laser.updated).as_secs_f32();
                    let trail_dur = laser.trail_duration;
                    laser.trail.retain(|&(_, _, t)| {
                        now.duration_since(t).as_secs_f32() < trail_dur
                    });
                    clamp_screen_trail(&mut laser.trail, laser.max_trail_px);
                    let badge = if laser.show_label {
                        cache.get_badge(
                            &laser.user_id,
                            laser.avatar_version,
                            &laser.display_name,
                            laser.color,
                        )
                    } else {
                        None
                    };
                    let still = laser.still(age, &badge);
                    if still.is_none() || *shown != still {
                        canvas.repaint(|pixels| paint_laser_frame(pixels, LASER_SIDE as usize, laser, now, age, badge.as_deref()));
                    }
                    *shown = still;
                    canvas.center_at(laser.screen_x, laser.screen_y);
                    canvas.present();
                }
            }
            for (canvas, _) in laser_canvases.iter_mut().skip(active_lasers.len()) {
                canvas.hide();
            }

            // 3. Update compact floating reactions window in bottom-right margin of monitor
            active_reactions.retain(|r| now.duration_since(r.started).as_secs_f32() < REACTION_DURATION);
            if let Some(first) = active_reactions.first()
                && let Ok((mx, my, mw_u, mh_u)) =
                    sealscreen_engine::capture::monitor_bounds(first.monitor)
            {
                let (mw, mh) = (mw_u as i32, mh_u as i32);
                let rx_win = mx + (mw - REACTION_BOX_W - 24).max(0);
                let ry_win = my + (mh - REACTION_BOX_H - 68).max(0);
                if reaction_canvas
                    .as_ref()
                    .is_none_or(|rc| !rc.matches(rx_win, ry_win, REACTION_BOX_W, REACTION_BOX_H))
                {
                    reaction_canvas =
                        MonitorCanvas::create(class_name, rx_win, ry_win, REACTION_BOX_W, REACTION_BOX_H);
                }
                if let Some(rc) = &mut reaction_canvas {
                    rc.repaint(|pixels| paint_reactions_frame(pixels, REACTION_BOX_W as usize, REACTION_BOX_H as usize, now, &active_reactions, &emoji_sprites));
                    rc.present();
                }
            } else if let Some(rc) = &mut reaction_canvas {
                rc.hide();
            }

            gifs.active.retain(|gif| match gif.started {
                Some(started) => now.duration_since(started).as_secs_f32() < gif.duration,
                None => now.duration_since(gif.requested).as_secs_f32() < 40.0,
            });
            for gif in &mut gifs.active {
                let (Some(frames), Some(started)) = (gif.frames.clone(), gif.started) else {
                    continue;
                };
                let Ok((mx, my, mw, mh)) = sealscreen_engine::capture::monitor_bounds(gif.monitor) else {
                    continue;
                };
                let (x, y, w, h, crop) = gif_placement(mw as i32, mh as i32, frames.width, frames.height, gif.cover, (gif.x, gif.y));
                if gif.canvas.as_ref().is_none_or(|(canvas, _)| !canvas.matches(mx + x, my + y, w, h)) {
                    gif.canvas = MonitorCanvas::create(class_name, mx + x, my + y, w, h).map(|canvas| (canvas, GifScale::new(w as usize, h as usize, frames.width, frames.height, crop)));
                    gif.painted = None;
                }
                let Some((canvas, scale)) = &mut gif.canvas else {
                    continue;
                };
                let elapsed = now.duration_since(started).as_secs_f32();
                let index = frames.index_at(elapsed * gif.speed);
                let fade = (elapsed / 0.12).min((gif.duration - elapsed) / 0.2).clamp(0.0, 1.0);
                let alpha = (fade * 255.0).round() as u8;
                let badge = if gif.show_label {
                    cache.get_badge(&gif.user_id, gif.avatar_version, &gif.display_name, gif.color)
                } else {
                    None
                };
                let mut part = match &gif.painted {
                    Some((painted, shown)) if *shown == badge => frames.changed(*painted, index).and_then(|changed| scale.part(changed)),
                    _ => Some(scale.whole()),
                };
                let label = badge.as_ref().map(|badge| (12, 12, 11 + badge.width as i32, 11 + badge.height as i32));
                let label = label.filter(|label| label.2 < w && label.3 < h && part.is_some_and(|part| overlaps(part, *label)));
                if let Some(label) = label {
                    union_rect(&mut part, label);
                }
                if let Some(part) = part {
                    scale.paint(canvas.pixels_mut(), &frames.frames[index], part);
                    if let Some(badge) = badge.as_ref().filter(|_| label.is_some()) {
                        blit_sprite(canvas.pixels_mut(), w as usize, h as usize, badge, 12, 12);
                    }
                    canvas.present_part(alpha, Some(part));
                } else {
                    canvas.present_unchanged(alpha);
                }
                gif.painted = Some((index, badge));
            }

            ping_canvases.retain(|canvas| canvas.wanted());
            laser_canvases.retain(|(canvas, _)| canvas.wanted());
            draw_canvas.take_if(|canvas| !canvas.wanted());
            reaction_canvas.take_if(|canvas| !canvas.wanted());
            let forget = gifs.forget_unused();

            if !active_pings.is_empty() || !active_lasers.is_empty() || !active_reactions.is_empty() {
                thread::sleep(Duration::from_millis(14));
            } else {
                let idle = laser_canvases.iter().map(|(canvas, _)| canvas).chain(&ping_canvases).chain(&draw_canvas).chain(&reaction_canvas);
                tx_bg.wait(idle.filter_map(|canvas| canvas.expires_in()).chain(forget).chain(gifs.rest(now)).min());
            }
        }
    }
}
