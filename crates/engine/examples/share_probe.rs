use sealscreen_engine::{capture, codec::H264Encoder};
use std::time::{Duration, Instant};

fn has_idr(data: &[u8]) -> bool {
    data.windows(4).any(|w| w[0] == 0 && w[1] == 0 && w[2] == 1 && w[3] & 0x1f == 5)
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let height: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1080);
    let fps: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seconds: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(15);
    let width = height * 16 / 9;
    let kbps = match height {
        h if h <= 720 => if fps >= 60 { 3_500 } else { 2_500 },
        h if h <= 1080 => if fps >= 60 { 6_000 } else { 4_500 },
        _ => if fps >= 60 { 9_000 } else { 7_000 },
    };
    let monitor = capture::list_monitors()?.into_iter().find(|m| m.primary).expect("monitor");
    println!("monitor {}x{}, stream {width}x{height}@{fps}, {kbps} kbps", monitor.width, monitor.height);
    let (session, frames) = capture::start_pipeline(monitor.handle, fps, (width, height))?;
    let first = frames.recv_timeout(Duration::from_secs(3))?;
    println!("quadro: textura {} nv12 {} gpu {}", first.texture.is_some(), first.nv12, first.gpu);
    let mut encoder = H264Encoder::new_with_device(width, height, fps, kbps, first.d3d_device().as_ref())?;
    println!("encoder: {}", encoder.describe());
    encoder.force_keyframe();
    let guard_kbps = std::env::var("PROBE_GUARD_KBPS").ok().and_then(|v| v.parse().ok()).unwrap_or(kbps);
    let mut guard = sealscreen_engine::codec::RateGuard::new(guard_kbps);
    let start = Instant::now();
    let mut tick = Instant::now();
    let (mut bytes, mut count, mut keys, mut biggest) = (0usize, 0usize, 0usize, 0usize);
    let (mut total, mut total_frames) = (0usize, 0usize);
    let mut next = Some(first);
    while start.elapsed() < Duration::from_secs(seconds) {
        let frame = match next.take() {
            Some(frame) => frame,
            None => match frames.recv_timeout(Duration::from_millis(200)) {
                Ok(frame) => frame,
                Err(_) => {
                    if tick.elapsed() >= Duration::from_secs(1) {
                        println!("{:>5.1} Mbps  {count:>3} quadros  {keys} keyframes  maior {:.0} KB", bytes as f64 * 8. / 1e6, biggest as f64 / 1024.);
                        (bytes, count, keys, biggest) = (0, 0, 0, 0);
                        tick = Instant::now();
                    }
                    continue;
                }
            },
        };
        if std::env::var_os("PROBE_PLI").is_some() && total_frames % (fps as usize * 3) == (fps as usize * 3) - 1 {
            encoder.force_keyframe();
        }
        if std::env::var_os("PROBE_ALLKEY").is_some() {
            encoder.force_keyframe();
        }
        let out = encoder.encode_frame(&frame)?.concat();
        if let Some(bps) = guard.observe(out.len()) {
            if guard.tripped() {
                println!("protecao disparou em {:.1} Mbps: trocando para OpenH264", bps / 1e6);
                encoder = H264Encoder::software(fps, kbps)?;
                encoder.force_keyframe();
                guard = sealscreen_engine::codec::RateGuard::new(kbps);
                unsafe { std::env::remove_var("PROBE_ALLKEY") };
            }
        }
        bytes += out.len();
        total += out.len();
        total_frames += 1;
        count += 1;
        biggest = biggest.max(out.len());
        if has_idr(&out) {
            keys += 1;
        }
        if tick.elapsed() >= Duration::from_secs(1) {
            println!("{:>5.1} Mbps  {count:>3} quadros  {keys} keyframes  maior {:.0} KB", bytes as f64 * 8. / 1e6, biggest as f64 / 1024.);
            (bytes, count, keys, biggest) = (0, 0, 0, 0);
            tick = Instant::now();
        }
    }
    println!("media {:.2} Mbps, {:.1} quadros/s", total as f64 * 8. / 1e6 / seconds as f64, total_frames as f64 / seconds as f64);
    session.stop()?;
    Ok(())
}
