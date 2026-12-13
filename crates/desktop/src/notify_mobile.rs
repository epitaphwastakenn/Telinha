//! Message alerts on the phone: Android notifications through `tauri-plugin-notification`
//! (the plugin asks for the POST_NOTIFICATIONS permission the first time one is shown).
//! The taskbar badge and the flashing button do not exist here. A tap on a notification
//! only opens the app for now: it does not open the chat.

use std::hash::{DefaultHasher, Hash, Hasher};
use tauri::AppHandle;
use tauri_plugin_notification::{NotificationExt, PermissionState};

/// What the alert commands need: nothing is kept, the plugin owns the notifications.
pub struct Alerts;

impl Alerts {
    pub fn start(_app: AppHandle) -> Self {
        Self
    }
}

/// Notifications of one chat share an id, so a new message replaces the last one and
/// reading the chat can take it away.
fn id_of(room: &str) -> i32 {
    let mut hasher = DefaultHasher::new();
    room.hash(&mut hasher);
    hasher.finish() as i32
}

#[tauri::command]
pub fn notify_show(app: AppHandle, room: String, title: String, body: String, avatar: Option<(String, i64)>) {
    let _ = avatar;
    if crate::background::listening() {
        return;
    }
    // Asking for the permission waits for the user: not on the caller's thread.
    std::thread::spawn(move || {
        let notification = app.notification();
        let granted = match notification.permission_state() {
            Ok(PermissionState::Granted) => true,
            Ok(PermissionState::Denied) => false,
            _ => matches!(notification.request_permission(), Ok(PermissionState::Granted)),
        };
        if granted {
            let _ = notification.builder().id(id_of(&room)).group(&room).title(title).body(body).show();
        }
    });
}

#[tauri::command]
pub fn notify_clear(app: AppHandle, room: String) {
    let _ = app.notification().remove_active(vec![id_of(&room)]);
}

#[tauri::command]
pub fn notify_flash() {}

#[tauri::command]
pub fn taskbar_badge(count: u32, dot: bool) {
    let _ = (count, dot);
}
