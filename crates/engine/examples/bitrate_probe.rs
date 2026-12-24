use sealscreen_engine::{capture, codec::H264Encoder};
use std::time::{Duration, Instant};

fn has_idr(data: &[u8]) -> bool {
    let mut i = 0;
    while i + 4 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            if data[i + 3] & 0x1f == 5 {
                return true;
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    false
}

fn page(width: usize, height: usize) -> Vec<u8> {
    let mut seed = 12345u32;
    let mut rnd = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed >> 8
    };
    let mut bgra = vec![255u8; width * height * 4];
    let mut y = 8;
    while y + 14 < height {
        let mut x = 12 + (rnd() % 40) as usize;
        while x + 60 < width {
            let word = 12 + (rnd() % 60) as usize;
            let dark = (rnd() % 80) as u8;
            for row in y..y + 11 {
                for col in x..x + word {
                    if (col * 7 + row * 3 + (rnd() as usize % 3)) % 4 != 0 {
                        let p = (row * width + col) * 4;
                        bgra[p..p + 3].copy_from_slice(&[dark, dark, dark]);
                    }
                }
            }
            x += word + 8;
        }
        y += 18;
    }
    bgra
}

fn screen(width: usize, height: usize) -> Option<Vec<u8>> {
    let monitor = capture::list_monitors().ok()?.into_iter().find(|m| m.primary)?;
    let (tx, rx) = crossbeam_channel::bounded(1);
    let session = capture::start(monitor.handle, 1, tx, None).ok()?;
    let shot = rx.recv_timeout(Duration::from_secs(3)).ok();
    let _ = session.stop();
    let shot = shot?;
    let (sw, sh) = (shot.width as usize, shot.height as usize);
    let mut out = vec![0u8; width * height * 4];
    for y in 0..height {
        for x in 0..width {
            let (fx, fy) = (x * sw / width, y * sh / height);
            let s = (fy * sw + fx) * 4;
            out[(y * width + x) * 4..][..4].copy_from_slice(&shot.data[s..s + 4]);
        }
    }
    Some(out)
}

fn frame(base: &[u8], scenario: usize, n: usize, width: usize, height: usize) -> Vec<u8> {
    match scenario {
        0 => {
            let mut out = base.to_vec();
            let (bx, by, size) = (width - 260, 60, 200);
            for row in by..by + size {
                for col in bx..bx + size {
                    let p = (row * width + col) * 4;
                    let v = ((col + row + n * 9) % 255) as u8;
                    out[p..p + 3].copy_from_slice(&[v, 255 - v, (n * 5 % 255) as u8]);
                }
            }
            out
        }
        1 => {
            let shift = (n * 3) % height;
            let row = width * 4;
            let mut out = vec![0u8; base.len()];
            out[..(height - shift) * row].copy_from_slice(&base[shift * row..]);
            out[(height - shift) * row..].copy_from_slice(&base[..shift * row]);
            out
        }
        _ => {
            let mut out = vec![0u8; base.len()];
            let mut seed = n as u32 * 2654435761;
            for (i, px) in out.chunks_exact_mut(4).enumerate() {
                let (x, y) = (i % width, i / width);
                seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
                let wave = ((x as f32 * 0.02 + n as f32 * 0.3).sin() * 60. + (y as f32 * 0.015 - n as f32 * 0.2).cos() * 60.) as i32;
                let v = (128 + wave + (seed >> 28) as i32).clamp(0, 255) as u8;
                px.copy_from_slice(&[v, v / 2, 255 - v, 255]);
            }
            out
        }
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let (width, height, fps, kbps) = match args.get(1).map(String::as_str) {
        Some("720") => (1280usize, 720usize, 30u32, 2_500u32),
        _ => (1920, 1080, 30, 4_500),
    };
    let seconds = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(15usize);
    let base = if args.get(3).is_some_and(|a| a == "tela") { screen(width, height).expect("captura") } else { page(width, height) };
    let names = ["pagina parada + animacao pequena", "rolagem de texto", "movimento total (video/jogo)"];
    for (scenario, name) in names.iter().enumerate() {
        let mut encoder = H264Encoder::new_with_device(width as u32, height as u32, fps, kbps, None)?;
        encoder.force_keyframe();
        let (mut bytes, mut keys, mut key_bytes, mut biggest) = (0usize, 0usize, 0usize, 0usize);
        let start = Instant::now();
        for n in 0..seconds * fps as usize {
            let bgra = frame(&base, scenario, n, width, height);
            let out = match &mut encoder {
                H264Encoder::Hardware(hw) => hw.encode_bgra(&bgra)?.concat(),
                H264Encoder::Software(sw) => sw.encode_bgra(&bgra, width as u32, height as u32)?.concat(),
            };
            bytes += out.len();
            biggest = biggest.max(out.len());
            if has_idr(&out) {
                keys += 1;
                key_bytes += out.len();
            }
            let due = start + Duration::from_secs_f64((n + 1) as f64 / fps as f64);
            if let Some(wait) = due.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            }
        }
        let mbps = bytes as f64 * 8. / seconds as f64 / 1e6;
        println!(
            "{name}: {mbps:.2} Mbps ({:.0} MB/h), sem keyframes {:.2} Mbps, {keys} keyframes, media {:.0} KB, maior quadro {:.0} KB, {:.0}% em keyframes ({})",
            mbps / 8. * 3600.,
            (bytes - key_bytes) as f64 * 8. / seconds as f64 / 1e6,
            key_bytes as f64 / keys.max(1) as f64 / 1024.,
            biggest as f64 / 1024.,
            key_bytes as f64 * 100. / bytes.max(1) as f64,
            encoder.describe()
        );
    }
    Ok(())
}
