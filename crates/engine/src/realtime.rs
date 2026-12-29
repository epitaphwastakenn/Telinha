use crate::sender::{Uplink, VideoSender, h264_track};
use anyhow::{Context, Result};
use sealscreen_cloud::{Api, LowLayer, SessionDescription};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::runtime::{Builder, Runtime};
use webrtc::{
    api::{
        API, APIBuilder, interceptor_registry::register_default_interceptors,
        media_engine::MediaEngine, setting_engine::SettingEngine,
    },
    ice::mdns::MulticastDnsMode,
    ice_transport::ice_server::RTCIceServer,
    interceptor::{nack::responder::Responder, registry::Registry, report::sender::SenderReport},
    media::{Sample, io::sample_builder::SampleBuilder},
    peer_connection::{
        RTCPeerConnection, configuration::RTCConfiguration,
        peer_connection_state::RTCPeerConnectionState,
        sdp::session_description::RTCSessionDescription,
    },
    rtcp::payload_feedbacks::{
        full_intra_request::FullIntraRequest, picture_loss_indication::PictureLossIndication,
    },
    rtp::codecs::h264::H264Packet,
    rtp_transceiver::{
        RTCRtpTransceiverInit,
        rtp_codec::{RTCRtpCodecCapability, RTPCodecType},
        rtp_transceiver_direction::RTCRtpTransceiverDirection,
    },
    track::track_local::{TrackLocal, track_local_static_sample::TrackLocalStaticSample},
};

fn rtc_runtime() -> Result<Runtime> {
    Ok(Builder::new_multi_thread()
        .worker_threads(1)
        .thread_name("sealscreen-rtc")
        .enable_all()
        .build()?)
}

pub fn build_api(sending: bool) -> Result<API> {
    let mut media = MediaEngine::default();
    media.register_default_codecs()?;
    let mut registry = register_default_interceptors(Registry::new(), &mut media)?;
    if sending {
        registry = Registry::new();
        registry.add(Box::new(Responder::builder().with_log2_size(11)));
        registry.add(Box::new(SenderReport::builder()));
    }
    // Link-local and loopback addresses can never reach the SFU; every extra host
    // candidate is another pair ICE has to try before connecting.
    let mut settings = SettingEngine::default();
    settings.set_ice_multicast_dns_mode(MulticastDnsMode::Disabled);
    settings.set_ice_timeouts(Some(Duration::from_secs(4)), Some(Duration::from_secs(25)), Some(Duration::from_secs(1)));
    settings.set_ip_filter(Box::new(|ip: std::net::IpAddr| match ip {
        std::net::IpAddr::V4(v4) => !v4.is_loopback() && !v4.is_link_local(),
        std::net::IpAddr::V6(v6) => {
            !v6.is_loopback() && (v6.segments()[0] & 0xffc0) != 0xfe80
        }
    }));
    Ok(APIBuilder::new()
        .with_media_engine(media)
        .with_interceptor_registry(registry)
        .with_setting_engine(settings)
        .build())
}

/// Waits for ICE gathering, but never longer than `GATHER_LIMIT`: Cloudflare's SFU is
/// ICE-lite and publicly reachable, so host candidates alone are enough to connect.
async fn wait_gathering(mut done: tokio::sync::mpsc::Receiver<()>) {
    let _ = tokio::time::timeout(GATHER_LIMIT, done.recv()).await;
}

const GATHER_LIMIT: Duration = Duration::from_millis(1_200);
#[allow(non_upper_case_globals)]
const lostAfter: Duration = Duration::from_secs(3);

fn rtc_config() -> RTCConfiguration {
    RTCConfiguration {
        ice_servers: vec![RTCIceServer {
            // One server only: gathering waits for every STUN server, and a single slow or
            // dead one (stun.services.mozilla.com) used to add ~5 s to each connection.
            urls: vec!["stun:stun.cloudflare.com:3478".into()],
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn parse_video_ssrc(sdp: &str) -> Option<u32> {
    let mut video = false;
    for line in sdp.lines() {
        if line.starts_with("m=") {
            video = line.starts_with("m=video ");
        } else if video
            && let Some(value) = line.strip_prefix("a=ssrc:")
            && let Ok(ssrc) = value.split_whitespace().next()?.parse()
        {
            return Some(ssrc);
        }
    }
    None
}

fn debug_sdp(label: &str, sdp: &str) {
    if std::env::var("SEALSCREEN_DEBUG_SDP").is_ok() {
        eprintln!("===== {label} =====\n{sdp}\n===== /{label} =====");
    }
}

type WriteError = Arc<Mutex<Option<String>>>;

fn spawn_writer(runtime: &Runtime, track: Arc<TrackLocalStaticSample>, capacity: usize, error: WriteError, started: Arc<AtomicBool>) -> tokio::sync::mpsc::Sender<(Vec<u8>, Duration)> {
    let (tx, mut rx) = tokio::sync::mpsc::channel::<(Vec<u8>, Duration)>(capacity);
    runtime.spawn(async move {
        while let Some((data, duration)) = rx.recv().await {
            match track.write_sample(&Sample { data: data.into(), duration, ..Default::default() }).await {
                Ok(()) => {
                    *error.lock().unwrap() = None;
                    started.store(true, Ordering::Relaxed);
                }
                Err(e) => *error.lock().unwrap() = Some(e.to_string()),
            }
        }
    });
    tx
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LowSpec {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
}

impl LowSpec {
    pub fn of(width: u32, height: u32, fps: u32) -> Self {
        let (low_height, bitrate_kbps) = if height > 720 { (480, 800) } else if height > 480 { (360, 500) } else { (height.min(360), 350) };
        let low_width = ((width as u64 * low_height as u64 / height.max(1) as u64) as u32 + 1) & !1;
        Self { width: low_width.max(16), height: low_height.max(16) & !1, fps: if fps >= 30 { 30 } else { 15 }, bitrate_kbps }
    }
}

fn has_idr(data: &[u8]) -> bool {
    data.windows(4).filter(|window| window[..3] == [0, 0, 1]).map(|window| window[3] & 0x1f).find(|kind| (1..=5).contains(kind)) == Some(5)
}

fn keyframe_due(wanted: &AtomicBool, last: &Mutex<Option<Instant>>) -> bool {
    let mut last = last.lock().unwrap();
    if last.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) || !wanted.swap(false, Ordering::Relaxed) {
        return false;
    }
    *last = Some(Instant::now());
    true
}

async fn watch_feedback(sender: Arc<webrtc::rtp_transceiver::rtp_sender::RTCRtpSender>, wanted: Arc<AtomicBool>, uplink: Option<Arc<Uplink>>) {
    while let Ok((packets, _)) = sender.read_rtcp().await {
        for packet in packets {
            if let Some(uplink) = &uplink {
                uplink.hear(&*packet);
            }
            let any = packet.as_any();
            if any.downcast_ref::<PictureLossIndication>().is_some() || any.downcast_ref::<FullIntraRequest>().is_some() {
                wanted.store(true, Ordering::Relaxed);
            }
        }
    }
}

pub struct Publisher {
    video: VideoSender,
    low_video: Option<VideoSender>,
    uplink: Arc<Uplink>,
    runtime: Runtime,
    peer: Arc<RTCPeerConnection>,
    audio_tx: Option<tokio::sync::mpsc::Sender<(Vec<u8>, Duration)>>,
    audio_error: WriteError,
    audio_started: Arc<AtomicBool>,
    keyframe_wanted: Arc<AtomicBool>,
    last_keyframe: Mutex<Option<Instant>>,
    low_keyframe_wanted: Arc<AtomicBool>,
    last_low_keyframe: Mutex<Option<Instant>>,
    api: Api,
    group_id: String,
    pub session_id: String,
    pub video_track: String,
    pub audio_track: Option<String>,
    pub low: Option<LowLayer>,
    mids: Vec<String>,
    away_since: Mutex<Option<Instant>>,
}

impl Publisher {
    pub fn connect(
        api: Api,
        group_id: &str,
        width: u32,
        height: u32,
        fps: u32,
        bitrate_kbps: u32,
        with_audio: bool,
        low: Option<LowSpec>,
    ) -> Result<Self> {
        let runtime = rtc_runtime()?;
        let group_id = group_id.to_owned();
        let connect_api = api.clone();
        let connect_group = group_id.clone();
        let keyframe_wanted = Arc::new(AtomicBool::new(false));
        let keyframe_flag = keyframe_wanted.clone();
        let low_keyframe_wanted = Arc::new(AtomicBool::new(false));
        let low_keyframe_flag = low_keyframe_wanted.clone();
        let (peer, video_track_local, audio_sender, session_id, video_track, audio_name, mids, low_track_local, low_layer, feedback) = runtime
            .block_on(async move {
                let peer = Arc::new(build_api(true)?.new_peer_connection(rtc_config()).await?);
                let track = h264_track("screen");
                let transceiver = peer
                    .add_transceiver_from_track(
                        track.clone() as Arc<dyn TrackLocal + Send + Sync>,
                        Some(RTCRtpTransceiverInit {
                            direction: RTCRtpTransceiverDirection::Sendonly,
                            send_encodings: vec![],
                        }),
                    )
                    .await?;
                let audio_track = with_audio.then(|| {
                    Arc::new(TrackLocalStaticSample::new(
                        RTCRtpCodecCapability {
                            mime_type: "audio/opus".into(),
                            clock_rate: 48_000,
                            channels: 2,
                            sdp_fmtp_line: "minptime=10;useinbandfec=1".into(),
                            ..Default::default()
                        },
                        "audio".into(),
                        "sealscreen".into(),
                    ))
                });
                let audio_transceiver = if let Some(audio_track) = &audio_track {
                    Some(
                        peer.add_transceiver_from_track(
                            audio_track.clone() as Arc<dyn TrackLocal + Send + Sync>,
                            Some(RTCRtpTransceiverInit {
                                direction: RTCRtpTransceiverDirection::Sendonly,
                                send_encodings: vec![],
                            }),
                        )
                        .await?,
                    )
                } else {
                    None
                };
                let low_track = low.map(|_| h264_track("screen-low"));
                let low_transceiver = match &low_track {
                    Some(track) => Some(peer.add_transceiver_from_track(track.clone() as Arc<dyn TrackLocal + Send + Sync>, Some(RTCRtpTransceiverInit { direction: RTCRtpTransceiverDirection::Sendonly, send_encodings: vec![] })).await?),
                    None => None,
                };
                let gathered = peer.gathering_complete_promise().await;
                peer.set_local_description(peer.create_offer(None).await?)
                    .await?;
                wait_gathering(gathered).await;
                let local = peer
                    .local_description()
                    .await
                    .context("oferta WebRTC ausente")?;
                debug_sdp("PUBLISHER OFFER", &local.sdp);
                let mid = transceiver.mid().context("MID H.264 ausente")?.to_string();
                let session = connect_api.realtime_session(&connect_group)?;
                let video_track = format!("screen-{}", session.session_id);
                let audio_mid = audio_transceiver
                    .as_ref()
                    .map(|t| t.mid().context("MID Opus ausente"))
                    .transpose()?
                    .map(|mid| mid.to_string());
                let audio_name = audio_mid
                    .as_ref()
                    .map(|_| format!("audio-{}", session.session_id));
                let mut tracks = vec![
                    serde_json::json!({ "mid": mid, "kind": "video", "track_name": video_track }),
                ];
                if let (Some(audio_mid), Some(audio_name)) = (&audio_mid, &audio_name) {
                    tracks.push(
                        serde_json::json!({"mid":audio_mid,"kind":"audio","track_name":audio_name}),
                    );
                }
                let low_mid = low_transceiver.as_ref().map(|t| t.mid().context("MID da camada leve ausente")).transpose()?.map(|mid| mid.to_string());
                let low_layer = low.map(|spec| LowLayer { track: format!("screen-low-{}", session.session_id), width: spec.width, height: spec.height, fps: spec.fps, bitrate_kbps: spec.bitrate_kbps });
                if let (Some(low_mid), Some(layer)) = (&low_mid, &low_layer) {
                    tracks.push(serde_json::json!({ "mid": low_mid, "kind": "video", "track_name": layer.track }));
                }
                let answer = connect_api.publish(
                    &connect_group,
                    &session.session_id,
                    SessionDescription {
                        sdp: local.sdp,
                        kind: "offer".into(),
                    },
                    &tracks,
                    width,
                    height,
                    fps,
                    bitrate_kbps,
                    low_layer.as_ref(),
                )?;
                let sdp = answer
                    .session_description
                    .map(|s| s.sdp)
                    .context("resposta do Cloudflare Realtime sem descrição de sessão (SDP)")?;
                debug_sdp("PUBLISHER ANSWER", &sdp);
                peer.set_remote_description(RTCSessionDescription::answer(sdp)?)
                    .await?;
                let feedback = transceiver.sender().await;
                if let Some(low_transceiver) = &low_transceiver {
                    tokio::spawn(watch_feedback(low_transceiver.sender().await, low_keyframe_flag, None));
                }
                let audio_sender = if let (Some(audio_track), Some(audio_transceiver)) =
                    (audio_track, audio_transceiver)
                {
                    let sender = audio_transceiver.sender().await;
                    tokio::spawn(async move { while sender.read_rtcp().await.is_ok() {} });
                    Some(audio_track)
                } else {
                    None
                };
                let mids: Vec<String> = std::iter::once(mid).chain(audio_mid).chain(low_mid).collect();
                Ok::<_, anyhow::Error>((
                    peer,
                    track,
                    audio_sender,
                    session.session_id,
                    video_track,
                    audio_name,
                    mids,
                    low_track,
                    low_layer,
                    feedback,
                ))
            })?;
        let video = VideoSender::start(runtime.handle().clone(), video_track_local, 4, bitrate_kbps);
        let low_video = low_track_local.map(|track| VideoSender::start(runtime.handle().clone(), track, 2, low.map_or(800, |spec| spec.bitrate_kbps)));
        let uplink = Uplink::new(bitrate_kbps, video.traffic());
        runtime.spawn(watch_feedback(feedback, keyframe_flag, Some(uplink.clone())));
        let deadline = Instant::now() + Duration::from_secs(12);
        let failed = loop {
            match peer.connection_state() {
                RTCPeerConnectionState::Connected => break None,
                RTCPeerConnectionState::Failed | RTCPeerConnectionState::Closed => break Some("conexão WebRTC do publicador falhou"),
                _ if Instant::now() >= deadline => break Some("tempo esgotado ao conectar o publicador ao Cloudflare Realtime"),
                _ => std::thread::sleep(Duration::from_millis(25)),
            }
        };
        if let Some(reason) = failed {
            let _ = runtime.block_on(peer.close());
            let _ = api.release_publisher(&group_id, &session_id, &mids);
            anyhow::bail!(reason);
        }
        let audio_error = WriteError::default();
        let audio_started = Arc::new(AtomicBool::new(false));
        let audio_tx = audio_sender.map(|track| spawn_writer(&runtime, track, 16, audio_error.clone(), audio_started.clone()));
        Ok(Self {
            video,
            low_video,
            uplink,
            runtime,
            peer,
            audio_tx,
            audio_error,
            audio_started,
            keyframe_wanted,
            last_keyframe: Mutex::new(None),
            low_keyframe_wanted,
            last_low_keyframe: Mutex::new(None),
            api,
            group_id,
            session_id,
            video_track,
            audio_track: audio_name,
            low: low_layer,
            mids,
            away_since: Mutex::new(None),
        })
    }

    /// True when a viewer asked for a fresh keyframe (PLI/FIR). Clears the flag.
    pub fn wants_keyframe(&self) -> bool {
        keyframe_due(&self.keyframe_wanted, &self.last_keyframe)
    }

    pub fn wants_low_keyframe(&self) -> bool {
        keyframe_due(&self.low_keyframe_wanted, &self.last_low_keyframe)
    }

    pub fn send_low_h264(&self, access_unit: Vec<u8>, at: Instant) -> bool {
        self.low_video.as_ref().is_none_or(|low| low.try_send(access_unit, at))
    }

    pub fn set_bitrate(&self, kbps: u32) {
        self.uplink.set_ceiling(kbps);
    }

    pub fn allowed_kbps(&self) -> u32 {
        let kbps = self.uplink.allowed();
        self.video.set_kbps(kbps);
        kbps
    }

    pub fn state(&self) -> String {
        self.peer.connection_state().to_string()
    }

    pub fn connected(&self) -> bool {
        self.peer.connection_state() == RTCPeerConnectionState::Connected
    }

    pub fn lost(&self) -> bool {
        let mut away = self.away_since.lock().unwrap();
        match self.peer.connection_state() {
            RTCPeerConnectionState::Failed | RTCPeerConnectionState::Closed => true,
            RTCPeerConnectionState::Disconnected => away.get_or_insert_with(Instant::now).elapsed() >= lostAfter,
            _ => {
                *away = None;
                false
            }
        }
    }

    pub fn retire(&self) -> Result<()> {
        let released = self.api.release_publisher(&self.group_id, &self.session_id, &self.mids);
        let _ = self.runtime.block_on(self.peer.close());
        released.map(|_| ())
    }

    pub fn send_opus(&self, packet: Vec<u8>) -> Result<()> {
        let Some(audio) = &self.audio_tx else { return Ok(()) };
        if let Some(error) = self.audio_error.lock().unwrap().clone() {
            return Err(anyhow::anyhow!(error));
        }
        match audio.try_send((packet, Duration::from_millis(20))) {
            Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => anyhow::bail!("trilha de áudio encerrada"),
            _ => Ok(()),
        }
    }

    pub fn ready_to_activate(&self) -> bool {
        self.audio_tx.is_none() || self.audio_started.load(Ordering::Relaxed)
    }

    pub fn send_h264(&self, access_unit: Vec<u8>, at: Instant) -> Result<()> {
        self.video.send(access_unit, at)
    }

    pub fn stop(&self) -> Result<()> {
        let api_result = self
            .api
            .close_publisher(&self.group_id, &self.session_id, &self.mids);
        let peer_result = self
            .runtime
            .block_on(self.peer.close())
            .map_err(anyhow::Error::from);
        api_result.and(peer_result)
    }
}

pub struct AudioPacket {
    pub sequence_number: u16,
    pub payload: Vec<u8>,
}

/// Where received video goes, shared by every video connection of one subscriber so a
/// paused and resumed stream keeps feeding the same decoder.
#[derive(Clone)]
struct VideoFeed {
    tx: crossbeam_channel::Sender<Vec<u8>>,
    packets: Arc<AtomicU64>,
    lost: Arc<AtomicU64>,
    frames: Arc<AtomicU64>,
    active: Arc<AtomicU64>,
    links: Arc<AtomicU64>,
    cancelled: Arc<Mutex<u64>>,
}

impl VideoFeed {
    fn take(&self, id: u64) -> bool {
        let cancelled = self.cancelled.lock().unwrap();
        if *cancelled == id {
            return false;
        }
        self.active.store(id, Ordering::Relaxed);
        true
    }

    fn cancel(&self, id: u64) -> bool {
        let mut cancelled = self.cancelled.lock().unwrap();
        if self.active.load(Ordering::Relaxed) >= id {
            return false;
        }
        *cancelled = id;
        true
    }
}

/// One pull of the publisher's video track on its own Realtime session.
struct VideoLink {
    peer: Arc<RTCPeerConnection>,
    session_id: String,
    subscription_id: String,
    mids: Vec<String>,
    ssrc: Arc<AtomicU32>,
    id: u64,
    low: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VideoStats {
    pub packets: u64,
    pub lost: u64,
    pub frames: u64,
}

async fn connect_video(
    api: Api,
    group_id: String,
    publisher_id: String,
    feed: VideoFeed,
    low: bool,
) -> Result<VideoLink> {
    let peer = Arc::new(build_api(false)?.new_peer_connection(rtc_config()).await?);
    let peer_weak = Arc::downgrade(&peer);
    let track_feed = feed.clone();
    let id = feed.links.fetch_add(1, Ordering::Relaxed) + 1;
    let link_ssrc = Arc::new(AtomicU32::new(0));
    let track_ssrc = link_ssrc.clone();
    peer.on_track(Box::new(move |track, _, _| {
        let feed = track_feed.clone();
        let peer_weak = peer_weak.clone();
        let link_ssrc = track_ssrc.clone();
        Box::pin(async move {
            if track.kind() == RTPCodecType::Audio {
                return;
            }
            link_ssrc.store(track.ssrc(), Ordering::Relaxed);
            if let Some(peer) = peer_weak.upgrade() {
                let _ = peer
                    .write_rtcp(&[Box::new(PictureLossIndication {
                        sender_ssrc: 0,
                        media_ssrc: track.ssrc(),
                    })])
                    .await;
            }
            // Keep large 1080p/1440p keyframes intact while bounding packet-loss recovery.
            let mut builder = SampleBuilder::new(2048, H264Packet::default(), 90_000)
                .with_max_time_delay(Duration::from_millis(500));
            let mut last_pli = Instant::now();
            while let Ok((packet, _)) = track.read_rtp().await {
                let active = feed.active.load(Ordering::Relaxed);
                if active > id {
                    return;
                }
                if active == id {
                    feed.packets.fetch_add(1, Ordering::Relaxed);
                }
                builder.push(packet);
                while let Some(sample) = builder.pop() {
                    let lost = sample.prev_dropped_packets > sample.prev_padding_packets;
                    match feed.active.load(Ordering::Relaxed) {
                        active if active > id => return,
                        active if active == id => {
                            if lost {
                                feed.lost.fetch_add(u64::from(sample.prev_dropped_packets - sample.prev_padding_packets), Ordering::Relaxed);
                            }
                        }
                        waiting if waiting == 0 || has_idr(&sample.data) => {
                            if !feed.take(id) {
                                return;
                            }
                        }
                        _ => {
                            if last_pli.elapsed() >= Duration::from_millis(1500) {
                                last_pli = Instant::now();
                                if let Some(peer) = peer_weak.upgrade() {
                                    let _ = peer.write_rtcp(&[Box::new(PictureLossIndication { sender_ssrc: 0, media_ssrc: track.ssrc() })]).await;
                                }
                            }
                            continue;
                        }
                    }
                    feed.frames.fetch_add(1, Ordering::Relaxed);
                    if lost && last_pli.elapsed() >= Duration::from_secs(1) {
                        last_pli = Instant::now();
                        if let Some(peer) = peer_weak.upgrade() {
                            let _ = peer.write_rtcp(&[Box::new(PictureLossIndication { sender_ssrc: 0, media_ssrc: track.ssrc() })]).await;
                        }
                    }
                    if matches!(
                        feed.tx.try_send(sample.data.to_vec()),
                        Err(crossbeam_channel::TrySendError::Disconnected(_))
                    ) {
                        return;
                    }
                }
            }
        })
    }));
    let session = api.realtime_session(&group_id)?;
    let offer = api.subscribe(&group_id, &session.session_id, &publisher_id, low)?;
    // O worker só devolve 200 quando a track de vídeo puxou com sucesso;
    // áudio indisponível segue sem som. SDP ausente = transmissão encerrada.
    let sdp = offer
        .session_description
        .as_ref()
        .map(|s| s.sdp.clone())
        .context("a transmissão foi encerrada pelo transmissor ou a resposta não contém SDP")?;
    if let Some(ssrc) = parse_video_ssrc(&sdp) {
        link_ssrc.store(ssrc, Ordering::Relaxed);
    }
    let subscription_id = offer
        .subscription_id
        .clone()
        .context("assinatura Realtime ausente")?;
    let mids: Vec<String> = offer
        .tracks
        .iter()
        .filter_map(|track| track.mid.clone())
        .collect();
    peer.set_remote_description(RTCSessionDescription::offer(sdp)?)
        .await?;
    let gathered = peer.gathering_complete_promise().await;
    peer.set_local_description(peer.create_answer(None).await?)
        .await?;
    wait_gathering(gathered).await;
    let answer = peer
        .local_description()
        .await
        .context("resposta WebRTC ausente")?;
    api.renegotiate(
        &group_id,
        &session.session_id,
        SessionDescription {
            sdp: answer.sdp,
            kind: "answer".into(),
        },
    )?;
    Ok(VideoLink {
        peer,
        session_id: session.session_id,
        subscription_id,
        mids,
        ssrc: link_ssrc,
        id,
        low: low && offer.quality.as_deref() == Some("low"),
    })
}

/// Connects a video link and waits for the transport, then asks for a keyframe.
fn open_video(
    runtime: &Runtime,
    api: &Api,
    group_id: &str,
    publisher_id: &str,
    feed: &VideoFeed,
    low: bool,
) -> Result<VideoLink> {
    let link = runtime.block_on(connect_video(
        api.clone(),
        group_id.to_owned(),
        publisher_id.to_owned(),
        feed.clone(),
        low,
    ))?;
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match link.peer.connection_state() {
            RTCPeerConnectionState::Connected => break,
            RTCPeerConnectionState::Failed | RTCPeerConnectionState::Closed => anyhow::bail!(
                "conexão WebRTC do espectador falhou; desative VPN/filtro de rede e permita o SealScreen no firewall"
            ),
            _ if Instant::now() >= deadline => anyhow::bail!(
                "tempo esgotado na conexão WebRTC; desative VPN/filtro de rede e permita tráfego UDP do SealScreen"
            ),
            _ => std::thread::sleep(Duration::from_millis(25)),
        }
    }
    let ssrc = link.ssrc.load(Ordering::Relaxed);
    if ssrc != 0 {
        runtime.block_on(link.peer.write_rtcp(&[Box::new(PictureLossIndication {
            sender_ssrc: 0,
            media_ssrc: ssrc,
        })]))?;
    }
    Ok(link)
}

pub struct Subscriber {
    runtime: Arc<Runtime>,
    /// `None` while the video is paused (nobody is looking at it); audio keeps playing.
    video_link: Mutex<Option<VideoLink>>,
    feed: VideoFeed,
    low: AtomicBool,
    switching: Mutex<()>,
    stopped: AtomicBool,
    audio_link: Arc<Mutex<AudioState>>,
    api: Api,
    group_id: String,
    publisher_id: String,
    pub video: crossbeam_channel::Receiver<Vec<u8>>,
    pub audio: crossbeam_channel::Receiver<AudioPacket>,
}

impl Subscriber {
    pub fn connect(api: Api, group_id: &str, publisher_id: &str, low: bool) -> Result<Self> {
        let runtime = Arc::new(rtc_runtime()?);
        let (video_tx, video) = crossbeam_channel::bounded(30);
        let (audio_tx, audio) = crossbeam_channel::bounded(24);
        let feed = VideoFeed {
            tx: video_tx,
            packets: Arc::default(),
            lost: Arc::default(),
            frames: Arc::default(),
            active: Arc::default(),
            links: Arc::default(),
            cancelled: Arc::default(),
        };
        let group_id = group_id.to_owned();
        let publisher_id = publisher_id.to_owned();
        let link = open_video(&runtime, &api, &group_id, &publisher_id, &feed, low)?;
        let low = link.low;

        // Audio rides a second session. It connects in the background so video starts
        // decoding right away instead of overflowing its queue (and losing the first
        // keyframe) while the audio handshake runs.
        let audio_link = Arc::new(Mutex::new(AudioState::Pending));
        {
            let (runtime, state) = (runtime.clone(), audio_link.clone());
            let (api, group_id, publisher_id) = (api.clone(), group_id.clone(), publisher_id.clone());
            std::thread::spawn(move || {
                let result = runtime.block_on(connect_audio(
                    api.clone(),
                    group_id.clone(),
                    publisher_id.clone(),
                    audio_tx,
                ));
                match result {
                    Ok(Some(link)) => {
                        let mut state = state.lock().unwrap();
                        if matches!(*state, AudioState::Closed) {
                            drop(state);
                            close_audio(&runtime, &api, &group_id, &publisher_id, link);
                        } else {
                            *state = AudioState::Ready(link);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => eprintln!("[Realtime] áudio indisponível: {error:#}"),
                }
            });
        }

        Ok(Self {
            runtime,
            video_link: Mutex::new(Some(link)),
            feed,
            low: AtomicBool::new(low),
            switching: Mutex::new(()),
            stopped: AtomicBool::new(false),
            audio_link,
            api,
            group_id,
            publisher_id,
            video,
            audio,
        })
    }

    /// Sends a PLI so the publisher regenerates a keyframe (used when decoding stalls).
    pub fn request_keyframe(&self) {
        let Some((peer, ssrc)) = self.video_link.lock().unwrap().as_ref().map(|l| (l.peer.clone(), l.ssrc.load(Ordering::Relaxed))) else {
            return;
        };
        if ssrc == 0 {
            return;
        }
        self.runtime.spawn(async move {
            let _ = peer
                .write_rtcp(&[Box::new(PictureLossIndication {
                    sender_ssrc: 0,
                    media_ssrc: ssrc,
                })])
                .await;
        });
    }

    pub fn video_packets_received(&self) -> u64 {
        self.feed.packets.load(Ordering::Relaxed)
    }

    pub fn video_stats(&self) -> VideoStats {
        VideoStats { packets: self.feed.packets.load(Ordering::Relaxed), lost: self.feed.lost.load(Ordering::Relaxed), frames: self.feed.frames.load(Ordering::Relaxed) }
    }

    pub fn low(&self) -> bool {
        self.low.load(Ordering::Relaxed)
    }

    pub fn set_low(&self, low: bool) -> Result<bool> {
        let _switching = self.switching.lock().unwrap();
        if self.low() == low || self.stopped.load(Ordering::Relaxed) {
            return Ok(self.low());
        }
        if self.video_paused() {
            self.low.store(low, Ordering::Relaxed);
            return Ok(low);
        }
        let link = open_video(&self.runtime, &self.api, &self.group_id, &self.publisher_id, &self.feed, low)?;
        let deadline = Instant::now() + Duration::from_secs(6);
        while self.feed.active.load(Ordering::Relaxed) < link.id && Instant::now() < deadline && !self.stopped.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let taken = !self.feed.cancel(link.id) && !self.stopped.load(Ordering::Relaxed);
        if taken {
            self.low.store(link.low, Ordering::Relaxed);
        }
        let unused = if taken { self.video_link.lock().unwrap().replace(link) } else { Some(link) };
        if let Some(link) = unused {
            let _ = self.api.pause_subscriber(&self.group_id, &link.session_id, &link.mids, &link.subscription_id, &self.publisher_id);
            let _ = self.runtime.block_on(link.peer.close());
        }
        Ok(self.low())
    }

    pub fn video_paused(&self) -> bool {
        self.video_link.lock().unwrap().is_none()
    }

    /// Stops pulling video (the costly part) while nobody can see it; audio goes on
    /// and the room still counts you as watching.
    pub fn pause_video(&self) -> Result<()> {
        let Some(link) = self.video_link.lock().unwrap().take() else {
            return Ok(());
        };
        let api_result = self.api.pause_subscriber(
            &self.group_id,
            &link.session_id,
            &link.mids,
            &link.subscription_id,
            &self.publisher_id,
        );
        let _ = self.runtime.block_on(link.peer.close());
        api_result.map(|_| ())
    }

    /// Pulls the video again after `pause_video`; the next frame is a keyframe.
    pub fn resume_video(&self) -> Result<()> {
        if !self.video_paused() {
            return Ok(());
        }
        let link = open_video(&self.runtime, &self.api, &self.group_id, &self.publisher_id, &self.feed, self.low())?;
        self.low.store(link.low, Ordering::Relaxed);
        *self.video_link.lock().unwrap() = Some(link);
        Ok(())
    }

    pub fn stop(&self) -> Result<()> {
        self.stopped.store(true, Ordering::Relaxed);
        let _switching = self.switching.lock().unwrap();
        let video = self.video_link.lock().unwrap().take();
        let api_result = match &video {
            Some(link) => self
                .api
                .close_subscriber(
                    &self.group_id,
                    &link.session_id,
                    &link.mids,
                    &link.subscription_id,
                    &self.publisher_id,
                )
                .map(|_| ()),
            None => Ok(()),
        };
        // A pending audio handshake sees `Closed` and tears itself down when it finishes.
        let audio = match std::mem::replace(&mut *self.audio_link.lock().unwrap(), AudioState::Closed) {
            AudioState::Ready(link) => Some(link),
            _ => None,
        };
        if let Some(link) = audio {
            close_audio(&self.runtime, &self.api, &self.group_id, &self.publisher_id, link);
        }
        let peer_result = match video {
            Some(link) => self
                .runtime
                .block_on(link.peer.close())
                .map_err(anyhow::Error::from),
            None => Ok(()),
        };
        api_result.and(peer_result)
    }
}

struct AudioLink {
    peer: Arc<RTCPeerConnection>,
    session_id: String,
    subscription_id: String,
    mids: Vec<String>,
}

enum AudioState {
    Pending,
    Ready(AudioLink),
    Closed,
}

fn close_audio(runtime: &Runtime, api: &Api, group_id: &str, publisher_id: &str, link: AudioLink) {
    let _ = api.close_subscriber(
        group_id,
        &link.session_id,
        &link.mids,
        &link.subscription_id,
        publisher_id,
    );
    let _ = runtime.block_on(link.peer.close());
}

async fn connect_audio(
    api: Api,
    group_id: String,
    publisher_id: String,
    audio_tx: crossbeam_channel::Sender<AudioPacket>,
) -> Result<Option<AudioLink>> {
    let audio_peer = Arc::new(build_api(false)?.new_peer_connection(rtc_config()).await?);
    audio_peer.on_track(Box::new(move |track, _, _| {
        let audio_tx = audio_tx.clone();
        Box::pin(async move {
            while let Ok((packet, _)) = track.read_rtp().await {
                let _ = audio_tx.try_send(AudioPacket {
                    sequence_number: packet.header.sequence_number,
                    payload: packet.payload.to_vec(),
                });
            }
        })
    }));
    let audio_session = api.realtime_session(&group_id)?;
    let offer = api.subscribe_audio(&group_id, &audio_session.session_id, &publisher_id)?;
    let Some(description) = offer.session_description else {
        audio_peer.close().await?;
        return Ok(None);
    };
    let subscription_id = offer
        .subscription_id
        .context("assinatura de áudio ausente")?;
    let mids = offer
        .tracks
        .iter()
        .filter_map(|track| track.mid.clone())
        .collect();
    audio_peer
        .set_remote_description(RTCSessionDescription::offer(description.sdp)?)
        .await?;
    let gathered = audio_peer.gathering_complete_promise().await;
    audio_peer
        .set_local_description(audio_peer.create_answer(None).await?)
        .await?;
    wait_gathering(gathered).await;
    let answer = audio_peer
        .local_description()
        .await
        .context("resposta WebRTC de áudio ausente")?;
    api.renegotiate(
        &group_id,
        &audio_session.session_id,
        SessionDescription {
            sdp: answer.sdp,
            kind: "answer".into(),
        },
    )?;
    Ok(Some(AudioLink {
        peer: audio_peer,
        session_id: audio_session.session_id,
        subscription_id,
        mids,
    }))
}
