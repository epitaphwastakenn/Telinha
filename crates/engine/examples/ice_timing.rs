//! Measures how long ICE gathering takes with different STUN server lists.
use std::time::Instant;
use webrtc::{
    api::{APIBuilder, media_engine::MediaEngine},
    ice_transport::ice_server::RTCIceServer,
    peer_connection::configuration::RTCConfiguration,
    rtp_transceiver::rtp_codec::RTPCodecType,
};

async fn gather(label: &str, urls: Vec<&str>) {
    let mut media = MediaEngine::default();
    media.register_default_codecs().unwrap();
    let api = APIBuilder::new().with_media_engine(media).build();
    let config = RTCConfiguration {
        ice_servers: vec![RTCIceServer { urls: urls.into_iter().map(String::from).collect(), ..Default::default() }],
        ..Default::default()
    };
    let peer = api.new_peer_connection(config).await.unwrap();
    peer.add_transceiver_from_kind(RTPCodecType::Video, None).await.unwrap();
    let start = Instant::now();
    let mut done = peer.gathering_complete_promise().await;
    peer.set_local_description(peer.create_offer(None).await.unwrap()).await.unwrap();
    let _ = done.recv().await;
    let sdp = peer.local_description().await.unwrap().sdp;
    let candidates = sdp.lines().filter(|l| l.starts_with("a=candidate")).count();
    println!("{label}: {:?} ({candidates} candidatos)", start.elapsed());
    peer.close().await.unwrap();
}

fn main() {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    rt.block_on(async {
    gather("atual (5 STUN)", vec![
        "stun:stun.cloudflare.com:3478", "stun:stun.l.google.com:19302", "stun:stun1.l.google.com:19302",
        "stun:stun2.l.google.com:19302", "stun:stun.services.mozilla.com",
    ]).await;
    gather("só Cloudflare", vec!["stun:stun.cloudflare.com:3478"]).await;
    });
}
