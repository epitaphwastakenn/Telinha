//! The Worker's API for the Svelte side: one command per `sealscreen_cloud::Api` call,
//! run off the UI thread, errors as their message (what the GPUI app shows).

use crate::commands::State;
use sealscreen_cloud::{
    Api, ChatMessage, FriendAdded, FriendList, GifPage, GifResult, Group, GroupList, GroupSummary, InviteAccepted,
    MessagePage, ProfileUpdate, Session, User,
};
use tauri::{AppHandle, Emitter};

type Out<T> = Result<T, String>;

async fn run<T: Send + 'static>(state: &State, call: impl FnOnce(Api) -> anyhow::Result<T> + Send + 'static) -> Out<T> {
    let api = state.api();
    tauri::async_runtime::spawn_blocking(move || call(api).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn api_login(state: tauri::State<'_, State>, username: String, password: String) -> Out<Session> {
    let mut api = state.api();
    let session = tauri::async_runtime::spawn_blocking(move || {
        let session = api.login(&username, &password)?;
        api.save_session(&session)?;
        anyhow::Ok(session)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    state.adopt(&session);
    Ok(session)
}

#[tauri::command]
pub async fn api_register(
    state: tauri::State<'_, State>,
    invite: String,
    username: String,
    display_name: String,
    password: String,
    bootstrap: bool,
) -> Out<Session> {
    let mut api = state.api();
    let session = tauri::async_runtime::spawn_blocking(move || {
        let session = if bootstrap {
            api.bootstrap(&invite, &username, &display_name, &password)?
        } else {
            api.register(&invite, &username, &display_name, &password)?
        };
        api.save_session(&session)?;
        anyhow::Ok(session)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    state.adopt(&session);
    Ok(session)
}

#[tauri::command]
pub async fn api_recover(state: tauri::State<'_, State>, username: String, code: String, password: String) -> Out<String> {
    run(&state, move |api| api.recover(&username, &code, &password)).await
}

#[tauri::command]
pub async fn api_renew_recovery_code(state: tauri::State<'_, State>, password: String) -> Out<String> {
    run(&state, move |api| api.renew_recovery_code(&password)).await
}

#[tauri::command]
pub async fn api_logout(state: tauri::State<'_, State>) -> Out<()> {
    let mut api = state.api();
    let result = tauri::async_runtime::spawn_blocking(move || api.logout().map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?;
    if result.is_ok() {
        state.forget();
    }
    result
}

#[tauri::command]
pub async fn api_me(state: tauri::State<'_, State>) -> Out<User> {
    run(&state, |api| api.me()).await
}

#[tauri::command]
pub async fn api_groups(state: tauri::State<'_, State>) -> Out<GroupList> {
    run(&state, |api| api.groups()).await
}

#[tauri::command]
pub async fn api_group(state: tauri::State<'_, State>, id: String) -> Out<Group> {
    run(&state, move |api| api.group(&id)).await
}

#[tauri::command]
pub async fn api_friends(state: tauri::State<'_, State>) -> Out<FriendList> {
    run(&state, |api| api.friends()).await
}

#[tauri::command]
pub async fn api_add_friend(state: tauri::State<'_, State>, username: String) -> Out<FriendAdded> {
    run(&state, move |api| api.add_friend(&username)).await
}

#[tauri::command]
pub async fn api_accept_friend(state: tauri::State<'_, State>, user: String) -> Out<()> {
    run(&state, move |api| api.accept_friend(&user)).await
}

#[tauri::command]
pub async fn api_remove_friend(state: tauri::State<'_, State>, user: String) -> Out<()> {
    run(&state, move |api| api.remove_friend(&user)).await
}

#[tauri::command]
pub async fn api_messages(
    state: tauri::State<'_, State>,
    room: String,
    before: Option<(i64, String)>,
) -> Out<MessagePage> {
    run(&state, move |api| api.messages(&room, before.as_ref().map(|(at, id)| (*at, id.as_str())))).await
}

#[tauri::command]
pub async fn api_send_message(
    state: tauri::State<'_, State>,
    room: String,
    content: String,
    gif: Option<GifResult>,
    nonce: String,
    reply: Option<(String, bool)>,
) -> Out<ChatMessage> {
    run(&state, move |api| {
        api.send_message(&room, &content, gif.as_ref(), &nonce, reply.as_ref().map(|(id, ping)| (id.as_str(), *ping)))
    })
    .await
}

#[tauri::command]
pub async fn api_edit_message(state: tauri::State<'_, State>, room: String, id: String, content: String) -> Out<()> {
    run(&state, move |api| api.edit_message(&room, &id, &content)).await
}

#[tauri::command]
pub async fn api_delete_message(state: tauri::State<'_, State>, room: String, id: String) -> Out<()> {
    run(&state, move |api| api.delete_message(&room, &id)).await
}

#[tauri::command]
pub async fn api_react(state: tauri::State<'_, State>, room: String, id: String, emoji: String, add: bool) -> Out<()> {
    run(&state, move |api| api.react(&room, &id, &emoji, add)).await
}

#[tauri::command]
pub async fn api_typing(state: tauri::State<'_, State>, room: String) -> Out<()> {
    run(&state, move |api| api.typing(&room)).await
}

#[tauri::command]
pub async fn api_create_channel(
    state: tauri::State<'_, State>,
    group: String,
    kind: String,
    name: String,
    restricted: bool,
    roles: Vec<String>,
) -> Out<sealscreen_cloud::Channel> {
    run(&state, move |api| api.create_channel(&group, &kind, &name, restricted, &roles)).await
}

#[tauri::command]
pub async fn api_update_channel(
    state: tauri::State<'_, State>,
    group: String,
    channel: String,
    name: String,
    restricted: bool,
    roles: Vec<String>,
) -> Out<()> {
    run(&state, move |api| api.update_channel(&group, &channel, &name, restricted, &roles)).await
}

#[tauri::command]
pub async fn api_delete_channel(state: tauri::State<'_, State>, group: String, channel: String) -> Out<()> {
    run(&state, move |api| api.delete_channel(&group, &channel)).await
}

#[tauri::command]
pub async fn api_create_role(state: tauri::State<'_, State>, group: String, name: String, color: Option<u32>) -> Out<()> {
    run(&state, move |api| api.create_role(&group, &name, color)).await
}

#[tauri::command]
pub async fn api_update_role(
    state: tauri::State<'_, State>,
    group: String,
    role: String,
    name: String,
    color: Option<u32>,
) -> Out<()> {
    run(&state, move |api| api.update_role(&group, &role, &name, color)).await
}

#[tauri::command]
pub async fn api_delete_role(state: tauri::State<'_, State>, group: String, role: String) -> Out<()> {
    run(&state, move |api| api.delete_role(&group, &role)).await
}

#[tauri::command]
pub async fn api_set_member_roles(
    state: tauri::State<'_, State>,
    group: String,
    user: String,
    roles: Vec<String>,
) -> Out<()> {
    run(&state, move |api| api.set_member_roles(&group, &user, &roles)).await
}

#[tauri::command]
pub async fn api_gifs(state: tauri::State<'_, State>, query: String, page: u32) -> Out<GifPage> {
    run(&state, move |api| api.gifs(&query, page)).await
}

#[tauri::command]
pub async fn api_create_group(state: tauri::State<'_, State>, name: String) -> Out<GroupSummary> {
    run(&state, move |api| api.create_group(&name)).await
}

#[tauri::command]
pub async fn api_invite_code(state: tauri::State<'_, State>, group: String, uses: u8) -> Out<String> {
    run(&state, move |api| api.invite_code(&group, uses)).await
}

#[tauri::command]
pub async fn api_update_member(state: tauri::State<'_, State>, group: String, user: String, role: String) -> Out<()> {
    run(&state, move |api| api.update_member(&group, &user, &role)).await
}

#[tauri::command]
pub async fn api_accept_invite(state: tauri::State<'_, State>, code: String) -> Out<InviteAccepted> {
    run(&state, move |api| api.accept_invite(&code)).await
}

#[tauri::command]
pub async fn api_appearance(state: tauri::State<'_, State>) -> Out<Option<sealscreen_cloud::Appearance>> {
    run(&state, |api| api.appearance()).await
}

#[tauri::command]
pub async fn api_save_appearance(state: tauri::State<'_, State>, appearance: sealscreen_cloud::Appearance) -> Out<()> {
    run(&state, move |api| api.save_appearance(&appearance)).await
}

#[tauri::command]
pub async fn api_update_profile(state: tauri::State<'_, State>, profile: ProfileUpdate) -> Out<User> {
    run(&state, move |api| api.update_profile(&profile)).await
}

#[tauri::command]
pub async fn api_remove_banner(state: tauri::State<'_, State>) -> Out<()> {
    run(&state, |api| api.remove_banner()).await
}

#[tauri::command]
pub async fn api_rename_group(state: tauri::State<'_, State>, group: String, name: String) -> Out<()> {
    run(&state, move |api| api.rename_group(&group, &name)).await
}

#[tauri::command]
pub async fn api_update_group_icon(state: tauri::State<'_, State>, group: String, png: Vec<u8>) -> Out<()> {
    run(&state, move |api| api.update_group_icon(&group, &png)).await
}

#[tauri::command]
pub async fn api_remove_member(state: tauri::State<'_, State>, group: String, user: String) -> Out<()> {
    run(&state, move |api| api.remove_member(&group, &user)).await
}

#[tauri::command]
pub async fn api_delete_group(state: tauri::State<'_, State>, group: String) -> Out<()> {
    run(&state, move |api| api.delete_group(&group)).await
}

/// Opens the live connection of `room`: its events arrive as `room` events
/// (`{ room, event }` or `{ room, error }`) until `room_unwatch`.
#[tauri::command]
pub fn room_watch(app: AppHandle, state: tauri::State<'_, State>, room: String) -> Out<()> {
    let (events, outbound, fast_poll) = state.api().live_room(&room).map_err(|e| e.to_string())?;
    let live = state.watch(&room, outbound, fast_poll);
    std::thread::spawn(move || {
        while let Ok(event) = events.recv() {
            // Leaving the loop drops the receiver, which ends the live connection.
            if !live.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            let payload = match event {
                Ok(event) => serde_json::json!({ "room": room, "event": event }),
                Err(error) => serde_json::json!({ "room": room, "error": error }),
            };
            let _ = app.emit("room", payload);
        }
    });
    Ok(())
}

#[tauri::command]
pub fn room_unwatch(state: tauri::State<'_, State>, room: String) {
    state.unwatch(&room);
}

#[tauri::command]
pub fn room_signal(state: tauri::State<'_, State>, room: String, payload: String) {
    state.signal(&room, payload);
}

#[tauri::command]
pub fn room_fast_poll(state: tauri::State<'_, State>, room: String, fast: bool) {
    state.set_fast_poll(&room, fast);
}

#[tauri::command]
pub fn screen_ping_trigger(
    store: tauri::State<'_, std::sync::Arc<crate::media::Store>>,
    state: tauri::State<'_, State>,
    monitor: isize,
    user: Option<String>,
    name: Option<String>,
    avatar_version: Option<i64>,
    x: f32,
    y: f32,
    color: u32,
    style: Option<u8>,
    scale: Option<f32>,
    duration: Option<f32>,
    show_label: Option<bool>,
) {
    let uid = user.unwrap_or_default();
    let av = avatar_version.unwrap_or(0);
    let avatar_bytes = if !uid.is_empty() && av > 0 {
        store.get(&format!("avatar/{uid}/{av}")).map(|(_, b)| b)
    } else {
        None
    };
    state.screen_ping.trigger_full(crate::screen_ping::PingRequest {
        monitor,
        user_id: uid,
        display_name: name.unwrap_or_default(),
        avatar_version: av,
        avatar_bytes,
        x,
        y,
        color,
        style: style.unwrap_or(0),
        scale: scale.unwrap_or(1.0),
        duration: duration.unwrap_or(2.6),
        show_label: show_label.unwrap_or(true),
    });
}

#[tauri::command]
pub fn screen_ping_clear(state: tauri::State<'_, State>) {
    state.screen_ping.clear();
}

#[tauri::command]
pub fn screen_laser_update(
    store: tauri::State<'_, std::sync::Arc<crate::media::Store>>,
    state: tauri::State<'_, State>,
    monitor: isize,
    user: Option<String>,
    name: Option<String>,
    avatar_version: Option<i64>,
    x: Option<f32>,
    y: Option<f32>,
    pts: Option<Vec<(f32, f32)>>,
    color: u32,
    style: Option<u8>,
    scale: Option<f32>,
    max_trail_px: Option<f32>,
    trail_duration: Option<f32>,
    show_label: Option<bool>,
) {
    let uid = user.unwrap_or_default();
    let av = avatar_version.unwrap_or(0);
    let avatar_bytes = if !uid.is_empty() && av > 0 {
        store.get(&format!("avatar/{uid}/{av}")).map(|(_, b)| b)
    } else {
        None
    };
    state.screen_ping.update_laser_full(crate::screen_ping::LaserRequest {
        monitor,
        user_id: uid,
        display_name: name.unwrap_or_default(),
        avatar_version: av,
        avatar_bytes,
        pos: x.zip(y),
        pts: pts.unwrap_or_default(),
        color,
        style: style.unwrap_or(0),
        scale: scale.unwrap_or(1.0),
        max_trail_px: max_trail_px.unwrap_or(380.0),
        trail_duration: trail_duration.unwrap_or(0.36),
        show_label: show_label.unwrap_or(true),
    });
}

#[tauri::command]
pub fn screen_draw_update(
    state: tauri::State<'_, State>,
    monitor: isize,
    user: Option<String>,
    stroke_id: String,
    pts: Vec<(f32, f32)>,
    color: u32,
    width: Option<u8>,
    scale: Option<f32>,
) {
    state.screen_ping.update_draw(crate::screen_ping::DrawRequest {
        monitor,
        user_id: user.unwrap_or_default(),
        stroke_id,
        pts,
        color,
        width: width.unwrap_or(1),
        scale: scale.unwrap_or(1.0),
    });
}

#[tauri::command]
pub fn screen_draw_clear(
    state: tauri::State<'_, State>,
    user: Option<String>,
    stroke_id: Option<String>,
    clear_all: Option<bool>,
) {
    state.screen_ping.clear_drawings(crate::screen_ping::DrawClearRequest {
        user_id: user.filter(|u| !u.is_empty()),
        stroke_id: stroke_id.filter(|s| !s.is_empty()),
        clear_all: clear_all.unwrap_or(false),
    });
}

#[tauri::command]
pub fn screen_reaction_trigger(
    state: tauri::State<'_, State>,
    monitor: isize,
    emoji: String,
    sprite_png: Option<Vec<u8>>,
    scale: Option<f32>,
) {
    state.screen_ping.trigger_reaction(crate::screen_ping::ReactionRequest {
        monitor,
        emoji,
        sprite_png,
        scale: scale.unwrap_or(1.0),
    });
}

#[tauri::command]
pub fn screen_gif_show(
    store: tauri::State<'_, std::sync::Arc<crate::media::Store>>,
    state: tauri::State<'_, State>,
    monitor: isize,
    user: Option<String>,
    name: Option<String>,
    avatar_version: Option<i64>,
    url: String,
    cover: f32,
    x: Option<f32>,
    y: Option<f32>,
    color: Option<u32>,
    show_label: Option<bool>,
    cutout: Option<bool>,
    seconds: Option<f32>,
    speed: Option<f32>,
) {
    let uid = user.unwrap_or_default();
    let av = avatar_version.unwrap_or(0);
    let avatar_bytes = if !uid.is_empty() && av > 0 { store.get(&format!("avatar/{uid}/{av}")).map(|(_, b)| b) } else { None };
    state.screen_ping.show_gif(crate::screen_ping::GifRequest {
        monitor,
        user_id: uid,
        display_name: name.unwrap_or_default(),
        avatar_version: av,
        avatar_bytes,
        url,
        cover,
        x: x.unwrap_or(0.5),
        y: y.unwrap_or(0.5),
        color: color.unwrap_or(0xffffff),
        show_label: show_label.unwrap_or(true),
        cutout: cutout.unwrap_or(false),
        seconds: seconds.unwrap_or(5.0),
        speed: speed.unwrap_or(1.0),
    });
}

#[tauri::command]
pub async fn gif_bytes(url: String) -> Out<tauri::ipc::Response> {
    let bytes = tauri::async_runtime::spawn_blocking(move || sealscreen_cloud::media::fetch_media(&url, 16_000_000))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))?;
    Ok(tauri::ipc::Response::new(bytes))
}
