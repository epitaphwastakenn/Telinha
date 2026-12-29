#![allow(non_upper_case_globals)]
#[path = "support/scene.rs"]
mod scene;
use anyhow::Result;
use openh264::{OpenH264API, decoder::{Decoder, DecoderConfig, Flush}, formats::YUVSource};
use scene::Scene;
use sealscreen_engine::{capture::VideoFrame, codec::{EncoderSpec, H264Encoder, Tier}, gpu::{GpuScaler, copy_nv12}};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

fn mse(source: &[u8], decoded: &[u8], stride: usize, width: usize, height: usize) -> f64 {
    let mut total = 0u64;
    for y in (0..height).step_by(2) {
        let (a, b) = (&source[y * width..(y + 1) * width], &decoded[y * stride..y * stride + width]);
        total += a.iter().zip(b).map(|(a, b)| { let d = *a as i32 - *b as i32; (d * d) as u64 }).sum::<u64>();
    }
    total as f64 / (width * height.div_ceil(2)) as f64
}

fn ssim(source: &[u8], decoded: &[u8], stride: usize, width: usize, height: usize) -> f64 {
    let (mut total, mut blocks) = (0., 0u32);
    for by in (0..height - 8).step_by(24) {
        for bx in (0..width - 8).step_by(24) {
            let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0f64, 0f64, 0f64, 0f64, 0f64);
            for y in by..by + 8 {
                for x in bx..bx + 8 {
                    let (a, b) = (source[y * width + x] as f64, decoded[y * stride + x] as f64);
                    (sa, sb, saa, sbb, sab) = (sa + a, sb + b, saa + a * a, sbb + b * b, sab + a * b);
                }
            }
            let (ma, mb) = (sa / 64., sb / 64.);
            let (va, vb, cov) = (saa / 64. - ma * ma, sbb / 64. - mb * mb, sab / 64. - ma * mb);
            total += ((2. * ma * mb + 6.5025) * (2. * cov + 58.5225)) / ((ma * ma + mb * mb + 6.5025) * (va + vb + 58.5225));
            blocks += 1;
        }
    }
    total / blocks as f64
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let number = |at: usize, fallback: u32| args.get(at).and_then(|v| v.parse().ok()).unwrap_or(fallback);
    let (height, fps, kbps, seconds) = (number(1, 1080), number(2, 60), number(3, 6_000), number(4, 6));
    let width = height * 16 / 9;
    let render = Scene::new(width, height)?;
    let rate: f64 = args.get(5).and_then(|v| v.parse().ok()).unwrap_or(fps as f64);
    let later: u32 = args.get(6).and_then(|v| v.parse().ok()).unwrap_or(kbps);
    let mut encoder = H264Encoder::open(EncoderSpec { width, height, fps, kbps }, Some(&render.device), Tier::Gpu)?;
    if !encoder.skipped.is_empty() {
        println!("  pulados: {:?}", encoder.skipped);
    }
    let start = Instant::now();
    encoder.force_keyframe();
    let mut decoder = Decoder::with_api_config(OpenH264API::from_source(), DecoderConfig::new().flush_after_decode(Flush::NoFlush))?;
    let mut convert = GpuScaler::new(&render.device, &render.context, width, height, DXGI_FORMAT_B8G8R8A8_UNORM, width, height)?;
    let mut sources = VecDeque::new();
    let (mut staging, mut errors, mut likeness, mut sizes) = (None, Vec::new(), Vec::new(), Vec::new());
    let (w, h) = (width as usize, height as usize);
    let mut took = 0f64;
    let count = (rate * seconds as f64) as u32;
    let mut keys = 0;
    for n in 0..count {
        if n == count / 2 {
            encoder.set_bitrate(later);
        }
        if std::env::var_os("PROBE_KEY").is_some() && n == count / 2 {
            encoder.force_keyframe();
        }
        let at = start + Duration::from_secs_f64(n as f64 / rate);
        if std::env::var_os("PROBE_REAL").is_some() {
            std::thread::sleep(at.saturating_duration_since(Instant::now()));
        }
        render.draw(n as f32 / rate as f32, std::env::var_os("PROBE_STILL").is_some(), 0);
        let texture = convert.blit(&render.target)?;
        let mut nv12 = Vec::new();
        copy_nv12(&render.device, &render.context, &texture, width, height, &mut staging, &mut nv12)?;
        nv12.truncate(w * h);
        sources.push_back(nv12);
        let frame = VideoFrame { data: Vec::new(), texture: Some(texture), width, height, native_width: width, native_height: height, nv12: true, gpu: true, captured_at: at };
        let begin = Instant::now();
        let units = encoder.encode_frame(&frame, at)?;
        took += begin.elapsed().as_secs_f64();
        for unit in units {
            sizes.push(unit.data.len());
            keys += unit.key as u32;
            let Some(picture) = decoder.decode(&unit.data)? else { continue };
            let Some(source) = sources.pop_front() else { break };
            if n % 2 == 0 {
                errors.push(mse(&source, picture.y(), picture.strides().0, w, h));
                likeness.push(ssim(&source, picture.y(), picture.strides().0, w, h));
            }
        }
    }
    let psnr = |mse: f64| 10. * (255. * 255. / mse.max(0.01)).log10();
    let average = errors.iter().map(|e| psnr(*e)).sum::<f64>() / errors.len() as f64;
    if std::env::var_os("PROBE_KEY").is_some() {
        let middle = errors.len() / 2;
        println!("  em volta do quadro-chave: PSNR {:?} | KB {:?}", errors[middle - 3..(middle + 14).min(errors.len())].iter().map(|e| (psnr(*e) * 10.).round() / 10.).collect::<Vec<_>>(), sizes[sizes.len() / 2 - 2..sizes.len() / 2 + 8].iter().map(|s| s / 1024).collect::<Vec<_>>());
    }
    let mut worst: Vec<f64> = errors.iter().map(|e| psnr(*e)).collect();
    worst.sort_by(f64::total_cmp);
    let likeness = likeness.iter().sum::<f64>() / likeness.len() as f64;
    let mbps = sizes.iter().sum::<usize>() as f64 * 8. / seconds as f64 / 1e6;
    let second: Vec<String> = sizes.chunks(rate as usize).map(|s| format!("{:.1}", s.iter().sum::<usize>() as f64 * 8. / 1e6)).collect();
    println!("{:<44} {kbps:>6} kbps -> {mbps:>5.2} Mbps | PSNR {average:.2} dB (p5 {:.2}) | SSIM {likeness:.4} | encode {:.1} ms | quadros {}/{} maior {:.0} KB | {keys} keyframes | por segundo {}", encoder.describe(), worst[worst.len() / 20], took * 1000. / count as f64, sizes.len(), count, sizes.iter().max().copied().unwrap_or(0) as f64 / 1024., second.join(" "));
    Ok(())
}
