use super::badge::BadgeCache;
use super::canvas::{LayeredCanvas, MonitorCanvas, wnd_proc};
use super::commands::apply_command;
use super::draw::{DrawStroke, paint_draw_rect};
use super::gif::{GifState, gif_placement, paint_gif_frame};
use super::laser::{ActiveLaser, LASER_SIDE, LASER_TTL, clamp_screen_trail, paint_laser_frame};
use super::overlay::Command;
use super::ping::{ActivePing, PING_SIDE, paint_ping_frame};
use super::raster::{BadgeSprite, blit_sprite};
use super::reaction::{
    ActiveReaction, REACTION_BOX_H, REACTION_BOX_W, REACTION_DURATION, paint_reactions_frame,
};
use crossbeam_channel::{Receiver, Sender};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, TranslateMessage, WNDCLASSW,
};
use windows::core::w;

pub(super) fn run_overlay_loop(rx: Receiver<Command>, tx_bg: Sender<Command>) {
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

        let mut ping_canvases: Vec<LayeredCanvas> = Vec::new();
        let mut laser_canvases: Vec<LayeredCanvas> = Vec::new();
        let mut draw_canvas: Option<MonitorCanvas> = None;
        let mut reaction_canvas: Option<MonitorCanvas> = None;

        let mut active_pings: Vec<ActivePing> = Vec::new();
        let mut active_lasers: HashMap<String, ActiveLaser> = HashMap::new();
        let mut active_strokes: Vec<DrawStroke> = Vec::new();
        let mut active_reactions: Vec<ActiveReaction> = Vec::new();
        let mut emoji_sprites: HashMap<String, Arc<BadgeSprite>> = HashMap::new();
        let mut reaction_seq: u32 = 0;
        let mut draw_dirty_rect: Option<(i32, i32, i32, i32)> = None;
        let mut draw_cleared_all = false;
        let mut gifs = GifState { active: Vec::new(), cache: Vec::new(), loading: HashSet::new(), tx: tx_bg.clone() };
        let mut cache = BadgeCache::new(tx_bg);

        loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).into() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if active_pings.is_empty()
                && active_lasers.is_empty()
                && active_reactions.is_empty()
                && !gifs.playing()
                && draw_dirty_rect.is_none()
                && !draw_cleared_all
            {
                for c in &mut ping_canvases {
                    c.hide();
                }
                for c in &mut laser_canvases {
                    c.hide();
                }
                if let Some(rc) = &mut reaction_canvas {
                    rc.hide();
                }
                if active_strokes.is_empty() {
                    if let Some(dc) = &mut draw_canvas {
                        dc.hide();
                    }
                    match rx.recv() {
                        Ok(cmd) => apply_command(
                            cmd,
                            &mut active_pings,
                            &mut active_lasers,
                            &mut active_strokes,
                            &mut active_reactions,
                            &mut emoji_sprites,
                            &mut reaction_seq,
                            &mut draw_dirty_rect,
                            &mut draw_cleared_all,
                            &mut cache,
                            &mut gifs,
                        ),
                        Err(_) => break,
                    }
                } else {
                    match rx.recv_timeout(Duration::from_millis(200)) {
                        Ok(cmd) => apply_command(
                            cmd,
                            &mut active_pings,
                            &mut active_lasers,
                            &mut active_strokes,
                            &mut active_reactions,
                            &mut emoji_sprites,
                            &mut reaction_seq,
                            &mut draw_dirty_rect,
                            &mut draw_cleared_all,
                            &mut cache,
                            &mut gifs,
                        ),
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }
                }
            }

            while let Ok(cmd) = rx.try_recv() {
                apply_command(
                    cmd,
                    &mut active_pings,
                    &mut active_lasers,
                    &mut active_strokes,
                    &mut active_reactions,
                    &mut emoji_sprites,
                    &mut reaction_seq,
                    &mut draw_dirty_rect,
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
            if !active_strokes.is_empty()
                && let Some(dirty) = draw_dirty_rect.take()
                && let Ok((mx, my, mw_u, mh_u)) =
                    sealscreen_engine::capture::monitor_bounds(active_strokes[0].monitor)
            {
                let (mw, mh) = (mw_u as i32, mh_u as i32);
                let mut full_repaint = false;
                if draw_canvas.as_ref().is_none_or(|dc| !dc.matches(mx, my, mw, mh)) {
                    draw_canvas = MonitorCanvas::create(class_name, mx, my, mw, mh);
                    full_repaint = true;
                }
                if let Some(dc) = &mut draw_canvas {
                    let rect = if full_repaint {
                        (0, 0, mw - 1, mh - 1)
                    } else {
                        dirty
                    };
                    paint_draw_rect(
                        dc.pixels_mut(),
                        mw as usize,
                        mh as usize,
                        rect,
                        &active_strokes,
                    );
                    dc.present_part(255, (!cleared).then_some(rect));
                }
            } else if active_strokes.is_empty() {
                draw_dirty_rect = None;
                if let Some(dc) = &mut draw_canvas {
                    dc.hide();
                }
            }

            let now = Instant::now();

            // 1. Update Ping windows
            active_pings.retain(|p| now.duration_since(p.started).as_secs_f32() < p.duration);
            while ping_canvases.len() < active_pings.len() {
                let Some(c) = LayeredCanvas::create(class_name, PING_SIDE) else {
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
                    paint_ping_frame(
                        canvas.pixels_mut(),
                        PING_SIDE as usize,
                        t,
                        ping,
                        badge.as_deref(),
                    );
                    canvas.present(ping.screen_x, ping.screen_y);
                }
            }
            for canvas in ping_canvases.iter_mut().skip(active_pings.len()) {
                canvas.hide();
            }

            // 2. Update Laser windows
            active_lasers.retain(|_, l| now.duration_since(l.updated).as_secs_f32() < LASER_TTL);
            while laser_canvases.len() < active_lasers.len() {
                let Some(c) = LayeredCanvas::create(class_name, LASER_SIDE) else {
                    break;
                };
                laser_canvases.push(c);
            }
            for (idx, laser) in active_lasers.values_mut().enumerate() {
                if let Some(canvas) = laser_canvases.get_mut(idx) {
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
                    paint_laser_frame(
                        canvas.pixels_mut(),
                        LASER_SIDE as usize,
                        laser,
                        now,
                        age,
                        badge.as_deref(),
                    );
                    canvas.present(laser.screen_x, laser.screen_y);
                }
            }
            for canvas in laser_canvases.iter_mut().skip(active_lasers.len()) {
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
                    paint_reactions_frame(
                        rc.pixels_mut(),
                        REACTION_BOX_W as usize,
                        REACTION_BOX_H as usize,
                        now,
                        &active_reactions,
                        &emoji_sprites,
                    );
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
                if gif.canvas.as_ref().is_none_or(|canvas| !canvas.matches(mx + x, my + y, w, h)) {
                    gif.canvas = MonitorCanvas::create(class_name, mx + x, my + y, w, h);
                    gif.painted = None;
                    gif.presented = None;
                }
                let Some(canvas) = &mut gif.canvas else {
                    continue;
                };
                let elapsed = now.duration_since(started).as_secs_f32();
                let index = frames.index_at(elapsed * gif.speed);
                let fade = (elapsed / 0.12).min((gif.duration - elapsed) / 0.2).clamp(0.0, 1.0);
                let alpha = (fade * 255.0).round() as u8;
                if gif.painted != Some(index) {
                    paint_gif_frame(canvas.pixels_mut(), w as usize, h as usize, &frames.frames[index], frames.width, frames.height, crop);
                    let badge = if gif.show_label {
                        cache.get_badge(&gif.user_id, gif.avatar_version, &gif.display_name, gif.color)
                    } else {
                        None
                    };
                    if let Some(badge) = badge {
                        blit_sprite(canvas.pixels_mut(), w as usize, h as usize, &badge, 12, 12);
                    }
                    gif.painted = Some(index);
                }
                if gif.presented != Some((index, alpha)) {
                    canvas.present_alpha(alpha);
                    gif.presented = Some((index, alpha));
                }
            }

            if !active_pings.is_empty()
                || !active_lasers.is_empty()
                || !active_reactions.is_empty()
                || gifs.playing()
            {
                thread::sleep(Duration::from_millis(14));
            }
        }
    }
}
