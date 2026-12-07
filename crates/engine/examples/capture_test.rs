use anyhow::Result;
use sealscreen_engine::config::{self, StreamConfig};
use sealscreen_engine::{capture, resize::Scaler};
use std::io::Write;
use std::time::{Duration, Instant};

fn save_bmp(path: &str, bgra: &[u8], w: u32, h: u32) -> std::io::Result<()> {
    let row = ((w * 3 + 3) / 4) * 4;
    let mut f = std::fs::File::create(path)?;
    f.write_all(b"BM")?;
    f.write_all(&(54 + row * h).to_le_bytes())?;
    f.write_all(&[0u8; 4])?;
    f.write_all(&54u32.to_le_bytes())?;
    f.write_all(&40u32.to_le_bytes())?;
    f.write_all(&(w as i32).to_le_bytes())?;
    f.write_all(&(h as i32).to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&24u16.to_le_bytes())?;
    f.write_all(&[0u8; 24])?;
    let mut rowbuf = vec![0u8; row as usize];
    for y in (0..h).rev() {
        for x in 0..w as usize {
            let p = (y as usize * w as usize + x) * 4;
            rowbuf[x * 3] = bgra[p + 2];
            rowbuf[x * 3 + 1] = bgra[p + 1];
            rowbuf[x * 3 + 2] = bgra[p];
        }
        f.write_all(&rowbuf)?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let monitors = capture::list_monitors()?;
    for m in &monitors {
        println!(
            "{}{}: {} ({}x{}) @ {},{}",
            m.name,
            if m.primary { " [principal]" } else { "" },
            m.handle,
            m.width,
            m.height,
            m.x,
            m.y
        );
    }
    let handle = monitors
        .iter()
        .find(|m| m.primary)
        .or(monitors.first())
        .map(|m| m.handle)
        .ok_or_else(|| anyhow::anyhow!("nenhum monitor"))?;

    let cfg = StreamConfig {
        monitor_index: 1,
        resolution: config::Resolution::P1080,
        fps: 60,
    };

    let dst = cfg.resolution.size();
    println!(
        "Capturando {} a {}fps → {}x{} por 5s...",
        handle, cfg.fps, dst.0, dst.1
    );

    let (tx_raw, rx_raw) = crossbeam_channel::bounded(2);
    let session = capture::start(handle, cfg.fps, tx_raw, None)?;
    let handle = std::thread::spawn(move || -> Result<(usize, Duration, Option<(u32, u32)>)> {
        let mut scaler = Scaler::new(dst);
        let mut first: Option<Vec<u8>> = None;
        let mut raw_dims = None;
        let mut count = 0usize;
        let mut total_scale = Duration::ZERO;
        while let Ok(frame) = rx_raw.recv_timeout(Duration::from_secs(2)) {
            if raw_dims.is_none() {
                raw_dims = Some((frame.width, frame.height));
            }
            let t = Instant::now();
            let scaled = scaler.scale(frame)?;
            total_scale += t.elapsed();
            if first.is_none() {
                first = Some(scaled.data.clone());
                save_bmp(
                    "capture_test.bmp",
                    &scaled.data,
                    scaled.width,
                    scaled.height,
                )?;
                println!("Frame salvo em capture_test.bmp");
            }
            count += 1;
        }
        Ok((count, total_scale, raw_dims))
    });

    std::thread::sleep(Duration::from_secs(5));
    session.stop()?;
    let (count, scale_time, raw_dims) = handle.join().unwrap()?;
    println!("Resolução nativa capturada: {:?}", raw_dims);
    println!("Frames recebidos: {count} ({:.1} fps)", count as f64 / 5.0);
    if count > 0 {
        println!(
            "Resize médio: {:.2} ms/frame",
            scale_time.as_secs_f64() * 1000.0 / count as f64
        );
    }
    Ok(())
}
