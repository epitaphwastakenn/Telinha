use anyhow::{Context, Result};
use sealscreen_cloud::{Api, StreamInfo, server};
use sealscreen_engine::{capture, codec::{H264Encoder, SoftwareH264Decoder}, layers::LowEncoder, realtime::{LowSpec, Publisher, Subscriber}};
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};

fn login(name: &str, password: &str) -> Result<(Api, String)> {
    let mut api = Api::load();
    let session = api.login(name, password)?;
    Ok((api, session.user.id))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 6, "uso: stream_probe <servidor> <grupo> <transmissor> <espectador> <senha> [segundos] [altura] [fps]");
    anyhow::ensure!(std::env::var_os("TELINHA_TEST_SESSION").is_some(), "defina TELINHA_TEST_SESSION para não tocar na sessão real");
    let seconds: u64 = args.get(6).and_then(|s| s.parse().ok()).unwrap_or(12);
    let height: u32 = args.get(7).and_then(|s| s.parse().ok()).unwrap_or(720);
    let fps: u32 = args.get(8).and_then(|s| s.parse().ok()).unwrap_or(30);
    let width = height * 16 / 9;
    let kbps = if height <= 720 { 2_500 } else { 4_500 };
    sealscreen_cloud::set_data_dir(std::env::temp_dir().join(format!("telinha-stream-probe-{}", std::process::id())));
    std::fs::create_dir_all(sealscreen_cloud::data_dir())?;
    server::select(&args[1])?;
    let group = args[2].clone();
    let (sharer, sharer_id) = login(&args[3], &args[5])?;
    let (viewer, _) = login(&args[4], &args[5])?;

    let monitor = capture::list_monitors()?.into_iter().find(|m| m.primary).context("sem monitor")?;
    let (session, frames) = capture::start_pipeline(monitor.handle, fps, (width, height))?;
    let first = frames.recv_timeout(Duration::from_secs(3))?;
    let mut encoder = H264Encoder::new_with_device(width, height, fps, kbps, first.d3d_device().as_ref())?;
    encoder.force_keyframe();
    let spec = LowSpec::of(width, height, fps);
    let mut low = Some(LowEncoder::new(spec, fps, &first, false)?);
    let publisher = Publisher::connect(sharer.clone(), &group, width, height, fps, kbps, false, Some(spec))?;
    println!("publicador conectado: {} ({}), camada leve: {:?}", publisher.video_track, encoder.describe(), publisher.low);
    let stream = StreamInfo {
        user_id: sharer_id.clone(),
        display_name: args[3].clone(),
        session_id: publisher.session_id.clone(),
        video_track: publisher.video_track.clone(),
        audio_track: None,
        width,
        height,
        fps,
        bitrate_kbps: kbps,
        channel_id: None,
        camera_only: false,
        camera_session_id: None,
        camera_track: None,
        camera_width: None,
        camera_height: None,
        low: publisher.low.clone(),
    };
    let done = Arc::new(AtomicBool::new(false));
    let watching = {
        let (done, group, sharer_id) = (done.clone(), group.clone(), sharer_id.clone());
        std::thread::spawn(move || -> Result<()> {
            std::thread::sleep(Duration::from_secs(2));
            let subscriber = Arc::new(Subscriber::connect(viewer, &group, &sharer_id, false)?);
            println!("espectador conectado");
            let switcher = {
                let (subscriber, done) = (subscriber.clone(), done.clone());
                std::thread::spawn(move || {
                    let mut low = false;
                    while !done.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_secs(4));
                        low = !low;
                        let started = Instant::now();
                        println!("troca para {}: {:?} em {:?}", if low { "leve" } else { "original" }, subscriber.set_low(low), started.elapsed());
                    }
                })
            };
            let mut decoder = SoftwareH264Decoder::new()?;
            let (mut shown, mut size, mut tick) = (0u32, (0, 0), Instant::now());
            while !done.load(Ordering::Relaxed) {
                if let Ok(unit) = subscriber.video.recv_timeout(Duration::from_millis(200))
                    && let Ok(Some(frame)) = decoder.decode(&unit)
                {
                    shown += 1;
                    size = (frame.width, frame.height);
                }
                if tick.elapsed() >= Duration::from_secs(1) {
                    println!("espectador: {shown} quadros/s em {}x{} {:?}", size.0, size.1, subscriber.video_stats());
                    (shown, tick) = (0, Instant::now());
                }
            }
            let _ = switcher.join();
            subscriber.stop()
        })
    };
    let start = Instant::now();
    let frame_time = Duration::from_secs_f64(1.0 / fps as f64);
    let mut activated = false;
    let (mut low_bytes, mut low_dropped, mut low_tick) = (0usize, 0u32, Instant::now());
    let mut next = Some(first);
    while start.elapsed() < Duration::from_secs(seconds) {
        let Some(frame) = next.take().or_else(|| frames.recv_timeout(Duration::from_millis(200)).ok()) else { continue };
        if publisher.wants_keyframe() {
            encoder.force_keyframe();
        }
        let encoded = encoder.encode_frame(&frame)?;
        if encoded.is_empty() {
            continue;
        }
        if let Some(low) = low.as_mut() {
            if publisher.wants_low_keyframe() {
                low.force_keyframe();
            }
            for small in low.encode(&frame)? {
                low_bytes += small.len();
                if !publisher.send_low_h264(small, Duration::from_secs_f64(1.0 / low.size().fps as f64)) {
                    low_dropped += 1;
                    low.force_keyframe();
                }
            }
        }
        if low_tick.elapsed() >= Duration::from_secs(2) {
            println!("camada leve: {:.0} kbps, {low_dropped} descartes", low_bytes as f64 * 8. / 1000. / low_tick.elapsed().as_secs_f64());
            (low_bytes, low_dropped, low_tick) = (0, 0, Instant::now());
        }
        for unit in encoded {
            publisher.send_h264(unit, frame_time)?;
        }
        if !activated {
            sharer.activate_publisher(&group, &stream)?;
            activated = true;
        }
    }
    done.store(true, Ordering::Relaxed);
    let watched = watching.join().unwrap_or_else(|_| Err(anyhow::anyhow!("o espectador caiu")));
    session.stop()?;
    publisher.stop()?;
    watched
}
