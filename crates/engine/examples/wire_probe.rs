#![allow(non_upper_case_globals)]
#[path = "support/scene.rs"]
mod scene;
use anyhow::{Context as _, Result};
use scene::Scene;
use sealscreen_engine::{capture::VideoFrame, codec::{EncoderSpec, H264Encoder, Tier}, gpu::GpuScaler, realtime::build_api, sender::{Uplink, VideoSender, h264_track}};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering}};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use webrtc::media::Sample;
use webrtc::peer_connection::{configuration::RTCConfiguration, sdp::session_description::RTCSessionDescription};
use webrtc::rtcp::payload_feedbacks::{full_intra_request::FullIntraRequest, picture_loss_indication::PictureLossIndication};
use webrtc::rtp_transceiver::rtp_codec::RTCRtpCodecCapability;
use webrtc::track::track_local::{TrackLocal, track_local_static_sample::TrackLocalStaticSample};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

const page: &str = include_str!("wire_probe.html");

fn option(name: &str) -> Option<String> {
    std::env::args().find_map(|arg| arg.strip_prefix(&format!("{name}=")).map(str::to_string))
}

fn number(name: &str, fallback: f64) -> f64 {
    option(name).and_then(|value| value.parse().ok()).unwrap_or(fallback)
}

struct Link {
    kbps: f64,
    queue_ms: f64,
    delay_ms: f64,
    jitter_ms: f64,
    loss: f64,
}

fn relay(publisher: SocketAddr, link: Link) -> Result<(u16, Arc<AtomicU64>)> {
    let (outer, inner) = (Arc::new(UdpSocket::bind("0.0.0.0:0")?), Arc::new(UdpSocket::bind("0.0.0.0:0")?));
    let port = outer.local_addr()?.port();
    let viewer: Arc<Mutex<Option<SocketAddr>>> = Arc::default();
    let dropped = Arc::new(AtomicU64::new(0));
    let back = Duration::from_secs_f64(link.delay_ms / 1000.);
    let (up_tx, up_rx) = crossbeam_channel::unbounded::<(Instant, Vec<u8>)>();
    let (outer_in, viewer_in, inner_out) = (outer.clone(), viewer.clone(), inner.clone());
    std::thread::spawn(move || {
        let mut buffer = [0u8; 2048];
        loop {
            let Ok((len, from)) = outer_in.recv_from(&mut buffer) else { continue };
            *viewer_in.lock().unwrap() = Some(from);
            let _ = up_tx.send((Instant::now() + back, buffer[..len].to_vec()));
        }
    });
    std::thread::spawn(move || {
        while let Ok((at, data)) = up_rx.recv() {
            std::thread::sleep(at.saturating_duration_since(Instant::now()));
            let _ = inner_out.send_to(&data, publisher);
        }
    });
    let line: Arc<Mutex<VecDeque<(Instant, Vec<u8>)>>> = Arc::default();
    let (line_in, lost) = (line.clone(), dropped.clone());
    std::thread::spawn(move || {
        let (mut buffer, mut free, mut seed, mut last) = ([0u8; 2048], Instant::now(), 12345u32, Instant::now());
        loop {
            let Ok((len, _)) = inner.recv_from(&mut buffer) else { continue };
            let now = Instant::now();
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let chance = (seed >> 8) as f64 / (1u32 << 24) as f64;
            let waiting = free.saturating_duration_since(now).as_secs_f64() * 1000.;
            if chance * 100. < link.loss || link.kbps > 0. && waiting > link.queue_ms {
                lost.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            if link.kbps > 0. {
                free = free.max(now) + Duration::from_secs_f64((len + 28) as f64 * 8. / 1000. / link.kbps);
            } else {
                free = now;
            }
            last = last.max(free + Duration::from_secs_f64((link.delay_ms + link.jitter_ms * ((seed >> 4) & 255) as f64 / 255.) / 1000.));
            line_in.lock().unwrap().push_back((last, buffer[..len].to_vec()));
        }
    });
    std::thread::spawn(move || {
        loop {
            let next = line.lock().unwrap().pop_front();
            let Some((at, data)) = next else {
                std::thread::sleep(Duration::from_micros(500));
                continue;
            };
            let wait = at.saturating_duration_since(Instant::now());
            if wait > Duration::from_micros(300) {
                std::thread::sleep(wait);
            }
            if let Some(viewer) = *viewer.lock().unwrap() {
                let _ = outer.send_to(&data, viewer);
            }
        }
    });
    Ok((port, dropped))
}

fn through(sdp: &str, host: &str, port: u16) -> String {
    let mut out: Vec<String> = sdp.lines().filter(|line| !line.starts_with("a=candidate") && !line.starts_with("a=end-of-candidates")).map(str::to_string).collect();
    out.push(format!("a=candidate:1 1 udp 2130706431 {host} {port} typ host"));
    out.push("a=end-of-candidates".into());
    out.join("\r\n") + "\r\n"
}

fn serve(offer: String, answers: crossbeam_channel::Sender<String>, reports: crossbeam_channel::Sender<String>) -> Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    std::thread::spawn(move || {
        for socket in listener.incoming() {
            let Ok(mut socket) = socket else { continue };
            let (offer, answers, reports) = (offer.clone(), answers.clone(), reports.clone());
            std::thread::spawn(move || {
                let (mut data, mut chunk) = (Vec::new(), [0u8; 8192]);
                let (head, length) = loop {
                    let Ok(read) = socket.read(&mut chunk) else { return };
                    if read == 0 {
                        return;
                    }
                    data.extend_from_slice(&chunk[..read]);
                    if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let text = String::from_utf8_lossy(&data[..at]).to_lowercase();
                        break (at + 4, text.lines().find_map(|line| line.strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0));
                    }
                };
                while data.len() < head + length {
                    let Ok(read) = socket.read(&mut chunk) else { return };
                    data.extend_from_slice(&chunk[..read]);
                }
                let line = String::from_utf8_lossy(&data[..head]).lines().next().unwrap_or_default().to_string();
                let body = String::from_utf8_lossy(&data[head..]).to_string();
                let reply = if line.contains("/offer") {
                    offer
                } else if line.contains("/answer") {
                    let _ = answers.send(body);
                    String::new()
                } else if line.contains("/report") {
                    let _ = reports.send(body);
                    String::new()
                } else {
                    page.to_string()
                };
                let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}", reply.len()).as_bytes());
            });
        }
    });
    Ok(port)
}

enum Way {
    Old(Arc<TrackLocalStaticSample>),
    New(VideoSender, Arc<Uplink>),
}

fn main() -> Result<()> {
    let old = option("modo").is_some_and(|mode| mode == "antigo");
    let (height, fps, kbps, seconds) = (number("altura", 1080.) as u32, number("fps", 60.) as u32, number("kbps", 8_000.) as u32, number("s", 12.));
    let width = height * 16 / 9;
    let rhythm = option("jogo").unwrap_or("estavel".into());
    let link = Link { kbps: number("banda", 0.), queue_ms: number("fila", 200.), delay_ms: number("atraso", 15.), jitter_ms: number("tremor", 0.), loss: number("perda", 0.) };
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
    let peer = Arc::new(runtime.block_on(async { build_api(true)?.new_peer_connection(RTCConfiguration::default()).await.map_err(anyhow::Error::from) })?);
    let fresh = h264_track("screen");
    let stale = Arc::new(TrackLocalStaticSample::new(RTCRtpCodecCapability { mime_type: "video/H264".into(), clock_rate: 90_000, ..Default::default() }, "screen".into(), "sealscreen".into()));
    let track = if old { stale.clone() as Arc<dyn TrackLocal + Send + Sync> } else { fresh.clone() as Arc<dyn TrackLocal + Send + Sync> };
    let sender = runtime.block_on(peer.add_track(track))?;
    let offer = runtime.block_on(async {
        let mut gathered = peer.gathering_complete_promise().await;
        peer.set_local_description(peer.create_offer(None).await?).await?;
        let _ = tokio::time::timeout(Duration::from_secs(2), gathered.recv()).await;
        peer.local_description().await.context("sem oferta")
    })?;
    let candidate = offer.sdp.lines().filter(|line| line.starts_with("a=candidate")).map(|line| line.split_whitespace().collect::<Vec<_>>()).find(|parts| parts[1] == "1" && parts[4].contains('.')).context("sem candidato")?.iter().map(|part| part.to_string()).collect::<Vec<_>>();
    let (port, dropped) = relay(format!("{}:{}", candidate[4], candidate[5]).parse()?, link)?;
    let (answer_tx, answers) = crossbeam_channel::bounded(1);
    let (report_tx, reports) = crossbeam_channel::bounded(1);
    let http = serve(through(&offer.sdp, &candidate[4], port), answer_tx, report_tx)?;
    let began = Instant::now();
    let epoch = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let profile = std::env::temp_dir().join(format!("telinha-fio-{}", std::process::id()));
    let url = format!("http://127.0.0.1:{http}/?s={seconds}&epoch={epoch}&jb={}&cego={}", option("jb").unwrap_or_default(), option("cego").unwrap_or_default());
    let browser = option("navegador").unwrap_or(r"C:\Program Files\Google\Chrome\Application\chrome.exe".into());
    let mut viewer = std::process::Command::new(browser).args(["--headless=new", "--no-first-run", "--mute-audio", "--autoplay-policy=no-user-gesture-required", "--window-size=1300,760", "--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream"]).args(option("flags").unwrap_or_default().split_whitespace()).arg(format!("--user-data-dir={}", profile.display())).arg(&url).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn()?;
    let answer = answers.recv_timeout(Duration::from_secs(20)).context("o navegador não respondeu")?;
    let plain: String = answer.lines().filter(|line| !line.starts_with("a=candidate")).map(|line| format!("{line}\r\n")).collect();
    runtime.block_on(peer.set_remote_description(RTCSessionDescription::answer(plain)?))?;
    let way = if old {
        Way::Old(stale)
    } else {
        let video = VideoSender::start(runtime.handle().clone(), fresh, 4, kbps);
        let uplink = Uplink::new(kbps, video.traffic());
        Way::New(video, uplink)
    };
    let wanted = Arc::new(AtomicBool::new(true));
    let (flag, ear) = (wanted.clone(), if let Way::New(_, uplink) = &way { Some(uplink.clone()) } else { None });
    runtime.spawn(async move {
        while let Ok((packets, _)) = sender.read_rtcp().await {
            for packet in packets {
                let any = packet.as_any();
                if any.downcast_ref::<PictureLossIndication>().is_some() || any.downcast_ref::<FullIntraRequest>().is_some() {
                    flag.store(true, Ordering::Relaxed);
                }
                if let Some(ear) = &ear {
                    ear.hear(&*packet);
                }
            }
        }
    });
    let render = Scene::new(width, height)?;
    let mut convert = GpuScaler::new(&render.device, &render.context, width, height, DXGI_FORMAT_B8G8R8A8_UNORM, width, height)?;
    let mut encoder = H264Encoder::open(EncoderSpec { width, height, fps, kbps }, Some(&render.device), Tier::Gpu)?;
    let (mut next, mut seed, mut last_key, mut rate, mut track_rates, mut noted, mut captured) = (Instant::now(), 7u32, Instant::now() - Duration::from_secs(5), kbps, Vec::new(), Instant::now(), 0u32);
    let report = loop {
        if let Ok(report) = reports.try_recv() {
            break report;
        }
        anyhow::ensure!(began.elapsed().as_secs_f64() < seconds + 40., "o navegador não terminou");
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = (seed >> 8) as f64 / (1u32 << 24) as f64;
        let real = match rhythm.as_str() {
            "estavel" => fps as f64,
            "instavel" => if began.elapsed().as_secs() / 2 % 2 == 0 { fps as f64 } else { fps as f64 * 0.62 },
            fixed => fixed.parse().unwrap_or(fps as f64),
        };
        next += Duration::from_secs_f64(1. / real);
        if next < Instant::now() - Duration::from_millis(100) {
            next = Instant::now();
        }
        let due = next + Duration::from_secs_f64(if rhythm == "estavel" { 0. } else { noise * 0.004 });
        while due > Instant::now() {
            std::thread::sleep((due - Instant::now()).min(Duration::from_millis(2)));
            if encoder.pending() {
                for unit in encoder.poll()? {
                    deliver(&way, &runtime, unit.data, unit.at, fps);
                }
            }
        }
        let at = Instant::now();
        captured += 1;
        let stamp = (SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() - epoch) as u32;
        render.draw(at.duration_since(began).as_secs_f32(), option("cena").is_some_and(|kind| kind == "parada"), stamp.max(1));
        let texture = convert.blit(&render.target)?;
        if last_key.elapsed() > Duration::from_secs(1) && wanted.swap(false, Ordering::Relaxed) {
            last_key = Instant::now();
            encoder.force_keyframe();
        }
        if let Way::New(video, uplink) = &way {
            let allowed = uplink.allowed();
            if allowed != rate {
                rate = allowed;
                video.set_kbps(rate);
                encoder.set_bitrate(rate);
            }
        }
        if noted.elapsed() > Duration::from_secs(1) {
            noted = Instant::now();
            track_rates.push(rate);
        }
        let frame = VideoFrame { data: Vec::new(), texture: Some(texture), width, height, native_width: width, native_height: height, nv12: true, gpu: true, captured_at: at };
        for unit in encoder.encode_frame(&frame, at)? {
            deliver(&way, &runtime, unit.data, unit.at, fps);
        }
    };
    let _ = viewer.kill();
    let _ = std::process::Command::new("taskkill").args(["/F", "/T", "/PID", &viewer.id().to_string()]).output();
    println!("{} | capturados {:.1}/s | caiu no caminho {} | taxa pedida {:?}", std::env::args().skip(1).collect::<Vec<_>>().join(" "), captured as f64 / began.elapsed().as_secs_f64(), dropped.load(Ordering::Relaxed), track_rates);
    println!("  {report}");
    drop(way);
    runtime.block_on(peer.close())?;
    std::thread::sleep(Duration::from_millis(300));
    let _ = std::fs::remove_dir_all(profile);
    std::process::exit(0)
}

fn deliver(way: &Way, runtime: &tokio::runtime::Runtime, data: Vec<u8>, at: Instant, fps: u32) {
    match way {
        Way::Old(track) => {
            let _ = runtime.block_on(track.write_sample(&Sample { data: data.into(), duration: Duration::from_secs_f64(1. / fps as f64), ..Default::default() }));
        }
        Way::New(video, _) => {
            let _ = video.send(data, at);
        }
    }
}
