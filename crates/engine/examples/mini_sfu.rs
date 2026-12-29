use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use webrtc::{
    api::{API, APIBuilder, interceptor_registry::register_default_interceptors, media_engine::MediaEngine},
    interceptor::registry::Registry,
    peer_connection::{RTCPeerConnection, configuration::RTCConfiguration, sdp::session_description::RTCSessionDescription},
    rtcp::{payload_feedbacks::{full_intra_request::FullIntraRequest, picture_loss_indication::PictureLossIndication}, transport_feedbacks::transport_layer_nack::TransportLayerNack},
    rtp::packet::Packet,
    rtp_transceiver::rtp_sender::RTCRtpSender,
    track::track_local::{TrackLocal, TrackLocalWriter, track_local_static_rtp::TrackLocalStaticRTP},
};

#[derive(Default)]
struct Loss {
    percent: AtomicU64,
    sent: AtomicU64,
}

impl Loss {
    fn dropped(&self) -> bool {
        let percent = self.percent.load(Ordering::Relaxed);
        let count = self.sent.fetch_add(1, Ordering::Relaxed);
        percent > 0 && count.wrapping_mul(2654435761) % 100 < percent
    }
}

struct Published {
    peer: Arc<RTCPeerConnection>,
    ssrc: u32,
    capability: webrtc::rtp_transceiver::rtp_codec::RTCRtpCodecCapability,
    pulls: Mutex<Vec<(u64, Arc<TrackLocalStaticRTP>)>>,
    missed: Mutex<HashMap<(u64, u16), Packet>>,
}

struct Pull {
    id: u64,
    source: (String, String),
    sender: Arc<RTCRtpSender>,
}

struct Session {
    peer: Arc<RTCPeerConnection>,
    names: Arc<Mutex<HashMap<String, String>>>,
    pulls: Mutex<HashMap<String, Pull>>,
}

#[derive(Default)]
struct Sfu {
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    published: Arc<Mutex<HashMap<(String, String), Arc<Published>>>>,
    next: AtomicU64,
    loss: Arc<Loss>,
}

fn api() -> Result<API> {
    let mut media = MediaEngine::default();
    media.register_default_codecs()?;
    let registry = register_default_interceptors(Registry::new(), &mut media)?;
    Ok(APIBuilder::new().with_media_engine(media).with_interceptor_registry(registry).build())
}

async fn described(peer: &RTCPeerConnection, offer: bool) -> Result<Value> {
    let mut gathered = peer.gathering_complete_promise().await;
    let local = if offer { peer.create_offer(None).await? } else { peer.create_answer(None).await? };
    peer.set_local_description(local).await?;
    let _ = tokio::time::timeout(Duration::from_secs(2), gathered.recv()).await;
    let sdp = peer.local_description().await.context("sem descrição local")?.sdp;
    Ok(json!({ "type": if offer { "offer" } else { "answer" }, "sdp": sdp }))
}

impl Sfu {
    fn id(&self) -> String {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        format!("{:016x}{:016x}", at as u64, self.next.fetch_add(1, Ordering::Relaxed))
    }

    async fn session(&self, id: &str) -> Result<Arc<Session>> {
        if let Some(session) = self.sessions.lock().unwrap().get(id) {
            return Ok(session.clone());
        }
        let peer = Arc::new(api()?.new_peer_connection(RTCConfiguration::default()).await?);
        let names: Arc<Mutex<HashMap<String, String>>> = Arc::default();
        let (published, track_names, track_peer, session_id, loss) = (self.published.clone(), names.clone(), Arc::downgrade(&peer), id.to_string(), self.loss.clone());
        peer.on_track(Box::new(move |track, _, transceiver| {
            let (published, names, peer, session_id, loss) = (published.clone(), track_names.clone(), track_peer.clone(), session_id.clone(), loss.clone());
            Box::pin(async move {
                let Some(peer) = peer.upgrade() else { return };
                let Some(mid) = transceiver.mid().map(|mid| mid.to_string()) else { return };
                let Some(name) = names.lock().unwrap().get(&mid).cloned() else { return };
                let entry = Arc::new(Published { peer, ssrc: track.ssrc(), capability: track.codec().capability, pulls: Mutex::default(), missed: Mutex::default() });
                println!("[sfu] {name} chegou ({})", entry.capability.mime_type);
                let key = (session_id, name);
                published.lock().unwrap().insert(key.clone(), entry.clone());
                tokio::spawn(async move {
                    while let Ok((packet, _)) = track.read_rtp().await {
                        let pulls = entry.pulls.lock().unwrap().clone();
                        for (id, pull) in pulls {
                            if loss.dropped() {
                                let mut missed = entry.missed.lock().unwrap();
                                if missed.len() > 4096 {
                                    missed.clear();
                                }
                                missed.insert((id, packet.header.sequence_number), packet.clone());
                                continue;
                            }
                            let _ = pull.write_rtp(&packet).await;
                        }
                    }
                    let mut published = published.lock().unwrap();
                    if published.get(&key).is_some_and(|current| Arc::ptr_eq(current, &entry)) {
                        published.remove(&key);
                    }
                });
            })
        }));
        let session = Arc::new(Session { peer, names, pulls: Mutex::default() });
        self.sessions.lock().unwrap().insert(id.to_string(), session.clone());
        Ok(session)
    }

    async fn tracks_new(&self, id: &str, input: &Value) -> Result<Value> {
        let session = self.session(id).await?;
        let tracks = input["tracks"].as_array().cloned().unwrap_or_default();
        let mut out = Vec::new();
        if let Some(sdp) = input["sessionDescription"]["sdp"].as_str() {
            for track in &tracks {
                let (mid, name) = (track["mid"].as_str().unwrap_or_default(), track["trackName"].as_str().unwrap_or_default());
                session.names.lock().unwrap().insert(mid.to_string(), name.to_string());
                out.push(json!({ "mid": mid, "trackName": name }));
            }
            session.peer.set_remote_description(RTCSessionDescription::offer(sdp.to_string())?).await?;
            let answer = described(&session.peer, false).await?;
            return Ok(json!({ "sessionDescription": answer, "tracks": out }));
        }
        let mut added = Vec::new();
        for track in &tracks {
            let key = (track["sessionId"].as_str().unwrap_or_default().to_string(), track["trackName"].as_str().unwrap_or_default().to_string());
            let Some(source) = self.published.lock().unwrap().get(&key).cloned() else {
                out.push(json!({ "trackName": key.1, "sessionId": key.0, "errorCode": "not_found", "errorDescription": "track not found" }));
                continue;
            };
            let pull_id = self.next.fetch_add(1, Ordering::Relaxed);
            let local = Arc::new(TrackLocalStaticRTP::new(source.capability.clone(), key.1.clone(), format!("sfu-{pull_id}")));
            let sender = session.peer.add_track(local.clone() as Arc<dyn TrackLocal + Send + Sync>).await?;
            let (feedback, publisher, line, loss) = (sender.clone(), source.clone(), local.clone(), self.loss.clone());
            tokio::spawn(async move {
                while let Ok((packets, _)) = feedback.read_rtcp().await {
                    let asked: Vec<u16> = packets.iter().filter_map(|packet| packet.as_any().downcast_ref::<TransportLayerNack>()).flat_map(|nack| nack.nacks.iter().flat_map(|pair| pair.into_iter())).collect();
                    for number in asked {
                        if !loss.dropped() {
                            let packet = publisher.missed.lock().unwrap().remove(&(pull_id, number));
                            if let Some(packet) = packet {
                                let _ = line.write_rtp(&packet).await;
                            }
                        }
                    }
                    let wanted = packets.iter().any(|packet| {
                        let any = packet.as_any();
                        any.downcast_ref::<PictureLossIndication>().is_some() || any.downcast_ref::<FullIntraRequest>().is_some()
                    });
                    if wanted {
                        let _ = publisher.peer.write_rtcp(&[Box::new(PictureLossIndication { sender_ssrc: 0, media_ssrc: publisher.ssrc })]).await;
                    }
                }
            });
            source.pulls.lock().unwrap().push((pull_id, local));
            added.push((key, pull_id, sender));
        }
        let offer = described(&session.peer, true).await?;
        for (key, pull_id, sender) in added {
            let mut mid = None;
            for transceiver in session.peer.get_transceivers().await {
                if Arc::ptr_eq(&transceiver.sender().await, &sender) {
                    mid = transceiver.mid().map(|mid| mid.to_string());
                }
            }
            let mid = mid.context("trilha sem mid")?;
            out.push(json!({ "mid": mid, "trackName": key.1, "sessionId": key.0 }));
            session.pulls.lock().unwrap().insert(mid, Pull { id: pull_id, source: key, sender });
        }
        Ok(json!({ "sessionDescription": offer, "requiresImmediateRenegotiation": true, "tracks": out }))
    }

    async fn renegotiate(&self, id: &str, input: &Value) -> Result<Value> {
        let session = self.session(id).await?;
        let sdp = input["sessionDescription"]["sdp"].as_str().context("sem sdp")?;
        session.peer.set_remote_description(RTCSessionDescription::answer(sdp.to_string())?).await?;
        Ok(json!({}))
    }

    async fn tracks_close(&self, id: &str, input: &Value) -> Result<Value> {
        let Some(session) = self.sessions.lock().unwrap().get(id).cloned() else { return Ok(json!({})) };
        for track in input["tracks"].as_array().cloned().unwrap_or_default() {
            let mid = track["mid"].as_str().unwrap_or_default().to_string();
            let pull = session.pulls.lock().unwrap().remove(&mid);
            if let Some(pull) = pull {
                if let Some(source) = self.published.lock().unwrap().get(&pull.source).cloned() {
                    source.pulls.lock().unwrap().retain(|(id, _)| *id != pull.id);
                }
                let _ = session.peer.remove_track(&pull.sender).await;
            }
            let name = session.names.lock().unwrap().remove(&mid);
            if let Some(name) = name {
                self.published.lock().unwrap().remove(&(id.to_string(), name));
            }
        }
        if session.pulls.lock().unwrap().is_empty() && session.names.lock().unwrap().is_empty() {
            self.sessions.lock().unwrap().remove(id);
            let _ = session.peer.close().await;
        }
        Ok(json!({}))
    }

    async fn handle(&self, method: &str, path: &str, body: &[u8]) -> Result<Value> {
        let input: Value = if body.is_empty() { Value::Null } else { serde_json::from_slice(body)? };
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let rest = parts.iter().position(|part| *part == "sessions").map(|at| &parts[at + 1..]).context("rota desconhecida")?;
        match (method, rest) {
            ("POST", ["new"]) => Ok(json!({ "sessionId": self.id() })),
            ("PUT", ["loss", percent]) => {
                self.loss.percent.store(percent.parse::<u64>()?.min(90), Ordering::Relaxed);
                Ok(json!({ "loss": self.loss.percent.load(Ordering::Relaxed) }))
            }
            ("POST", [id, "tracks", "new"]) => self.tracks_new(id, &input).await,
            ("PUT", [id, "renegotiate"]) => self.renegotiate(id, &input).await,
            ("PUT", [id, "tracks", "close"]) => self.tracks_close(id, &input).await,
            _ => anyhow::bail!("rota desconhecida: {method} {path}"),
        }
    }
}

async fn serve(sfu: Arc<Sfu>, mut socket: TcpStream) -> Result<()> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 8192];
    let head = loop {
        let read = socket.read(&mut chunk).await?;
        anyhow::ensure!(read > 0, "conexão fechada");
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(at) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            break at + 4;
        }
    };
    let text = String::from_utf8_lossy(&buffer[..head]).to_string();
    let mut lines = text.lines();
    let mut first = lines.next().unwrap_or_default().split_whitespace();
    let (method, path) = (first.next().unwrap_or_default().to_string(), first.next().unwrap_or_default().to_string());
    let length = lines.filter_map(|line| line.split_once(':')).find(|(name, _)| name.eq_ignore_ascii_case("content-length")).and_then(|(_, value)| value.trim().parse::<usize>().ok()).unwrap_or(0);
    while buffer.len() < head + length {
        let read = socket.read(&mut chunk).await?;
        anyhow::ensure!(read > 0, "corpo incompleto");
        buffer.extend_from_slice(&chunk[..read]);
    }
    let (status, value) = match sfu.handle(&method, &path, &buffer[head..head + length]).await {
        Ok(value) => ("200 OK", value),
        Err(error) => {
            println!("[sfu] {method} {path}: {error:#}");
            ("500 Internal Server Error", json!({ "errorCode": "internal_error", "errorDescription": format!("{error:#}") }))
        }
    };
    let body = value.to_string();
    socket.write_all(format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes()).await?;
    Ok(())
}

fn main() -> Result<()> {
    let port: u16 = std::env::args().nth(1).and_then(|port| port.parse().ok()).unwrap_or(8899);
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    runtime.block_on(async move {
        let sfu = Arc::new(Sfu::default());
        let listener = TcpListener::bind(("127.0.0.1", port)).await?;
        println!("[sfu] ouvindo em http://127.0.0.1:{port}/v1");
        loop {
            let (socket, _) = listener.accept().await?;
            let sfu = sfu.clone();
            tokio::spawn(async move {
                let _ = serve(sfu, socket).await;
            });
        }
    })
}
