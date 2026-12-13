use super::*;

#[derive(Serialize, Clone)]
pub struct RtcSubscribeResult {
    pub sdp: String,
    pub subscription_id: String,
    pub mids: Vec<String>,
    pub low: bool,
}

async fn blocking<T: Send + 'static>(call: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || call().map_err(|e| format!("{e:#}"))).await.map_err(|e| e.to_string())?
}

fn subscribe_result(offer: sealscreen_cloud::RealtimeAnswer) -> Result<Option<RtcSubscribeResult>, String> {
    let Some(description) = offer.session_description else { return Ok(None) };
    let subscription_id = offer.subscription_id.ok_or("assinatura Realtime ausente")?;
    let mids = offer.tracks.iter().filter_map(|t| t.mid.clone()).collect();
    let low = offer.quality.as_deref() == Some("low");
    Ok(Some(RtcSubscribeResult { sdp: description.sdp, subscription_id, mids, low }))
}

fn remember(streams: &Streams, session_id: String, room: String, publisher_id: String, owner: String, result: &RtcSubscribeResult) {
    let session = WebSession { room, publisher_id, subscription_id: result.subscription_id.clone(), mids: result.mids.clone(), owner };
    streams.web_sessions.lock().unwrap().insert(session_id, session);
}

#[tauri::command]
pub async fn rtc_session(state: tauri::State<'_, State>, room: String) -> Result<String, String> {
    let api = state.api();
    blocking(move || api.realtime_session(&room)).await.map(|session| session.session_id)
}

#[tauri::command]
pub async fn rtc_subscribe(
    state: tauri::State<'_, State>,
    streams: tauri::State<'_, Arc<Streams>>,
    room: String,
    session_id: String,
    publisher_id: String,
    owner: String,
    low: Option<bool>,
) -> Result<RtcSubscribeResult, String> {
    let api = state.api();
    let (r, s, p) = (room.clone(), session_id.clone(), publisher_id.clone());
    let offer = blocking(move || api.subscribe(&r, &s, &p, low.unwrap_or(false))).await?;
    let result = subscribe_result(offer)?.ok_or("a transmissão foi encerrada pelo transmissor ou a resposta não contém SDP")?;
    remember(&streams, session_id, room, publisher_id, owner, &result);
    Ok(result)
}

#[tauri::command]
pub async fn rtc_subscribe_audio(
    state: tauri::State<'_, State>,
    streams: tauri::State<'_, Arc<Streams>>,
    room: String,
    session_id: String,
    publisher_id: String,
) -> Result<Option<RtcSubscribeResult>, String> {
    let api = state.api();
    let (r, s, p) = (room.clone(), session_id.clone(), publisher_id.clone());
    let offer = blocking(move || api.subscribe_audio(&r, &s, &p)).await?;
    let result = subscribe_result(offer)?;
    if let Some(result) = &result {
        remember(&streams, session_id, room, publisher_id, "main-audio".into(), result);
    }
    Ok(result)
}

#[tauri::command]
pub async fn rtc_subscribe_camera(
    state: tauri::State<'_, State>,
    streams: tauri::State<'_, Arc<Streams>>,
    room: String,
    session_id: String,
    publisher_id: String,
) -> Result<Option<RtcSubscribeResult>, String> {
    let api = state.api();
    let (r, s, p) = (room.clone(), session_id.clone(), publisher_id.clone());
    let offer = blocking(move || api.subscribe_camera(&r, &s, &p)).await?;
    let result = subscribe_result(offer)?;
    if let Some(result) = &result {
        remember(&streams, session_id, room, publisher_id, "camera".into(), result);
    }
    Ok(result)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn rtc_camera_start(
    state: tauri::State<'_, State>,
    streams: tauri::State<'_, Arc<Streams>>,
    room: String,
    session_id: String,
    sdp: String,
    mid: String,
    track_name: String,
    width: u32,
    height: u32,
    channel_id: Option<String>,
) -> Result<String, String> {
    let api = state.api();
    let description = sealscreen_cloud::SessionDescription { sdp, kind: "offer".into() };
    let (r, s, m) = (room.clone(), session_id.clone(), mid.clone());
    let answer = blocking(move || api.publish_camera(&r, &s, description, &m, &track_name, width, height, channel_id.as_deref())).await?;
    let description = answer.session_description.ok_or("o servidor não respondeu à câmera")?;
    *streams.camera.lock().unwrap() = Some(CameraSession { room, session_id, mid });
    Ok(description.sdp)
}

#[tauri::command]
pub async fn rtc_camera_stop(
    state: tauri::State<'_, State>,
    streams: tauri::State<'_, Arc<Streams>>,
    room: String,
    session_id: String,
    mid: String,
) -> Result<(), String> {
    {
        let mut camera = streams.camera.lock().unwrap();
        if camera.as_ref().is_some_and(|c| c.session_id == session_id) {
            *camera = None;
        }
    }
    let api = state.api();
    blocking(move || api.close_camera(&room, &session_id, &mid)).await.map(|_| ())
}

#[tauri::command]
pub async fn rtc_renegotiate(state: tauri::State<'_, State>, room: String, session_id: String, sdp: String) -> Result<(), String> {
    let api = state.api();
    let description = sealscreen_cloud::SessionDescription { sdp, kind: "answer".into() };
    blocking(move || api.renegotiate(&room, &session_id, description)).await.map(|_| ())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn rtc_close_subscriber(
    state: tauri::State<'_, State>,
    streams: tauri::State<'_, Arc<Streams>>,
    room: String,
    session_id: String,
    mids: Vec<String>,
    subscription_id: String,
    publisher_id: String,
    paused: bool,
) -> Result<(), String> {
    streams.web_sessions.lock().unwrap().remove(&session_id);
    if !paused {
        streams.web_announced.lock().unwrap().remove(&(room.clone(), publisher_id.clone()));
    }
    let api = state.api();
    blocking(move || {
        if paused {
            api.pause_subscriber(&room, &session_id, &mids, &subscription_id, &publisher_id)
        } else {
            api.close_subscriber(&room, &session_id, &mids, &subscription_id, &publisher_id)
        }
    })
    .await
    .map(|_| ())
}
