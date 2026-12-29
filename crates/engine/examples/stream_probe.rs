use anyhow::{Context, Result};
use sealscreen_cloud::{Api, StreamInfo, server};
use sealscreen_engine::{capture, codec::{EncoderSpec, H264Encoder, SoftwareH264Decoder, Tier}, layers::LowEncoder, realtime::{LowSpec, Publisher, Subscriber}};
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};

fn login(name: &str, password: &str) -> Result<(Api, String)> {
    let mut api = Api::load();
    let session = api.login(name, password)?;
    Ok((api, session.user.id))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 6, "uso: stream_probe <servidor> <grupo> <transmissor> <espectador> <senha> [segundos] [altura] [fps] [parada]");
    anyhow::ensure!(std::env::var_os("TELINHA_TEST_SESSION").is_some(), "defina TELINHA_TEST_SESSION para não tocar na sessão real");
    let seconds: u64 = args.get(6).and_then(|s| s.parse().ok()).unwrap_or(12);
    let height: u32 = args.get(7).and_then(|s| s.parse().ok()).unwrap_or(720);
    let fps: u32 = args.get(8).and_then(|s| s.parse().ok()).unwrap_or(30);
    let still = args.get(9).is_some_and(|s| s == "parada");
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
    let mut encoder = H264Encoder::open(EncoderSpec { width, height, fps, kbps }, first.d3d_device().as_ref(), Tier::Gpu)?;
    encoder.force_keyframe();
    let spec = LowSpec::of(width, height, fps);
    let mut low = Some(LowEncoder::new(spec, fps, &first, Tier::Gpu)?);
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
            std::thread::sleep(Duration::from_secs(3));
            let joined = Instant::now();
            let subscriber = Arc::new(Subscriber::connect(viewer, &group, &sharer_id, false)?);
            println!("espectador conectado em {:?}, pacotes {}", joined.elapsed(), subscriber.video_packets_received());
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
            let mut waiting = true;
            let (mut shown, mut size, mut tick) = (0u32, (0, 0), Instant::now());
            while !done.load(Ordering::Relaxed) {
                let Ok(unit) = subscriber.video.recv_timeout(Duration::from_millis(200)) else { continue };
                if std::mem::take(&mut waiting) {
                    println!("primeiro quadro recebido {:?} depois de entrar: {:02x?}", joined.elapsed(), &unit[..unit.len().min(48)]);
                }
                if let Ok(Some(frame)) = decoder.decode(&unit) {
                    if size == (0, 0) {
                        println!("primeira imagem {:?} depois de entrar", joined.elapsed());
                    }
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
    let (mut activated, mut sent) = (false, 0u32);
    let (mut low_bytes, mut low_dropped, mut low_tick) = (0usize, 0u32, Instant::now());
    let (mut last, mut calm) = (first, 0u32);
    while start.elapsed() < Duration::from_secs(seconds) {
        let fresh = if still && start.elapsed() > Duration::from_millis(1500) {
            std::thread::sleep(Duration::from_millis(100));
            None
        } else {
            frames.recv_timeout(Duration::from_millis(100)).ok()
        };
        let quiet = fresh.is_none();
        if let Some(frame) = fresh {
            last = frame;
        }
        let (wanted, low_wanted) = (publisher.wants_keyframe(), publisher.wants_low_keyframe());
        calm = if quiet && !wanted && !low_wanted { calm + 1 } else { 0 };
        if wanted || low_wanted {
            println!("pedido de keyframe aos {:?}: original {wanted}, leve {low_wanted}, tela parada {quiet}", start.elapsed());
        }
        if wanted {
            encoder.force_keyframe();
        }
        let mut encoded = Vec::new();
        let at = if quiet { Instant::now() } else { last.captured_at };
        if !quiet || !activated || calm <= 5 && !encoder.settled() {
            encoded = encoder.encode_frame(&last, at)?;
        }
        if let Some(low) = low.as_mut().filter(|low| !quiet || low_wanted || calm <= 5 && !low.settled()) {
            if low_wanted {
                low.force_keyframe();
            }
            for small in if quiet { low.refresh(&last, at)? } else { low.encode(&last, at)? } {
                low_bytes += small.data.len();
                if !publisher.send_low_h264(small.data, small.at) {
                    low_dropped += 1;
                    low.force_keyframe();
                }
            }
        }
        if low_tick.elapsed() >= Duration::from_secs(2) {
            println!("camada leve: {:.0} kbps, {low_dropped} descartes, {sent} quadros enviados na original", low_bytes as f64 * 8. / 1000. / low_tick.elapsed().as_secs_f64());
            (low_bytes, low_dropped, low_tick) = (0, 0, Instant::now());
        }
        for unit in encoded {
            publisher.send_h264(unit.data, unit.at)?;
            sent += 1;
        }
        if !activated && sent > 0 {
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
