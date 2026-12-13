use super::*;

/// The share dialog's list: just the error, as a failed screen listing reports it.
#[tauri::command]
pub fn share_sources(on_event: Channel<serde_json::Value>) {
    let _ = on_event.send(serde_json::json!({ "kind": "monitors_error", "error": crate::commands::NOT_ON_PHONE }));
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn share_start(
    group: String,
    channel_id: Option<String>,
    monitor: isize,
    width: u32,
    height: u32,
    fps: u32,
    audio_processes: Option<Vec<u32>>,
    user_id: String,
    display_name: String,
    layers: Option<bool>,
) -> Result<(), String> {
    let _ = (group, channel_id, monitor, width, height, fps, audio_processes, user_id, display_name, layers);
    Err(crate::commands::NOT_ON_PHONE.into())
}

#[tauri::command]
pub fn watch_self(
    user: String,
    monitor: isize,
    fps: u32,
    on_frame: Channel<tauri::ipc::InvokeResponseBody>,
) -> Result<(), String> {
    let _ = (user, monitor, fps, on_frame);
    Err(crate::commands::NOT_ON_PHONE.into())
}

#[tauri::command]
pub fn share_reconfigure_video(monitor: isize, width: u32, height: u32, fps: u32) {
    let _ = (monitor, width, height, fps);
}

#[tauri::command]
pub fn share_reconfigure_audio(mode: String, pids: Vec<u32>) {
    let _ = (mode, pids);
}

#[tauri::command]
pub fn share_set_muted(muted: bool) {
    let _ = muted;
}
