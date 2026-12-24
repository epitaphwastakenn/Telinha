use crate::http::agent;
use crate::live::{LiveRoomHandle, live_runtime, live_task, open_live_socket};
use crate::types::*;
use crate::{Appearance, secret, server};
use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io::Read;
use std::sync::Arc;

fn api_url() -> String {
    server::current().unwrap_or_default()
}

/// API path of a chat: `room` is a private conversation (`group`) or a group's text
/// channel (`group/channel`).
fn chat_path(room: &str) -> String {
    match room.split_once('/') {
        Some((group, channel)) => format!("/v1/groups/{group}/channels/{channel}"),
        None => format!("/v1/groups/{room}"),
    }
}

#[derive(Clone)]
pub struct Api {
    pub(crate) base: String,
    pub(crate) token: Option<String>,
}

impl Api {
    pub fn configured() -> bool {
        !api_url().is_empty()
    }
    pub fn has_session(&self) -> bool {
        self.token.is_some()
    }

    pub fn server(&self) -> &str {
        &self.base
    }

    pub fn load() -> Self {
        let token = secret::load();
        Self {
            base: api_url().trim_end_matches('/').into(),
            token,
        }
    }

    pub fn save_session(&mut self, session: &Session) -> Result<()> {
        secret::save(&session.token)?;
        self.token = Some(session.token.clone());
        Ok(())
    }

    pub fn adopt_session(&mut self, session: &Session) {
        self.token = Some(session.token.clone());
    }

    pub fn clear_session(&mut self) {
        secret::delete();
        self.token = None;
    }

    pub fn login(&mut self, username: &str, password: &str) -> Result<Session> {
        let session = self.post(
            "/v1/auth/login",
            &serde_json::json!({ "username": username, "password": password }),
        )?;
        self.save_session(&session)?;
        Ok(session)
    }

    pub fn recover(&self, username: &str, code: &str, password: &str) -> Result<String> {
        Ok(self
            .post::<_, RecoveryCode>(
                "/v1/auth/recover",
                &serde_json::json!({
                    "username": username, "recovery_code": code, "password": password,
                }),
            )?
            .recovery_code)
    }

    pub fn renew_recovery_code(&self, password: &str) -> Result<String> {
        Ok(self
            .post::<_, RecoveryCode>(
                "/v1/me/recovery-code",
                &serde_json::json!({ "password": password }),
            )?
            .recovery_code)
    }

    pub fn bootstrap(
        &mut self,
        bootstrap_token: &str,
        username: &str,
        display_name: &str,
        password: &str,
    ) -> Result<Session> {
        let session = self.post(
            "/v1/auth/bootstrap",
            &serde_json::json!({
                "bootstrap_token": bootstrap_token, "username": username,
                "display_name": display_name, "password": password
            }),
        )?;
        self.save_session(&session)?;
        Ok(session)
    }

    pub fn register(
        &mut self,
        invite_code: &str,
        username: &str,
        display_name: &str,
        password: &str,
    ) -> Result<Session> {
        let session = self.post(
            "/v1/auth/register",
            &serde_json::json!({
                "invite_code": invite_code, "username": username,
                "display_name": display_name, "password": password
            }),
        )?;
        self.save_session(&session)?;
        Ok(session)
    }

    pub fn me(&self) -> Result<User> {
        #[derive(Deserialize)]
        struct Me {
            user: User,
        }
        Ok(self.get::<Me>("/v1/me")?.user)
    }

    pub fn groups(&self) -> Result<GroupList> {
        self.get("/v1/groups")
    }
    pub fn group(&self, id: &str) -> Result<Group> {
        self.get(&format!("/v1/groups/{id}"))
    }
    pub fn usage(&self) -> Result<Usage> {
        self.get("/v1/usage")
    }

    pub fn friends(&self) -> Result<FriendList> {
        self.get("/v1/friends")
    }

    /// Sends a friend request to `username` (with or without the leading @).
    pub fn add_friend(&self, username: &str) -> Result<FriendAdded> {
        self.post("/v1/friends", &serde_json::json!({ "username": username }))
    }

    pub fn accept_friend(&self, user_id: &str) -> Result<()> {
        let _: serde_json::Value = self.post(
            &format!("/v1/friends/{user_id}/accept"),
            &serde_json::json!({}),
        )?;
        Ok(())
    }

    /// Declines, cancels or ends a friendship (which also closes the private room).
    pub fn remove_friend(&self, user_id: &str) -> Result<()> {
        self.empty(agent().delete(&format!("{}/v1/friends/{user_id}", self.base)))
    }

    /// Newest chat messages of a room (see `chat_path`), or the page before `before` (time, id).
    pub fn messages(&self, room: &str, before: Option<(i64, &str)>) -> Result<MessagePage> {
        let mut request = agent().get(&format!("{}{}/messages", self.base, chat_path(room)));
        if let Some((time, id)) = before {
            request = request
                .query("before", &time.to_string())
                .query("before_id", id);
        }
        self.send(request)
    }

    /// Sends a message; `reply` names the message it answers and whether its author is
    /// pinged.
    pub fn send_message(
        &self,
        room: &str,
        content: &str,
        gif: Option<&GifResult>,
        nonce: &str,
        reply: Option<(&str, bool)>,
    ) -> Result<ChatMessage> {
        #[derive(Deserialize)]
        struct Sent {
            message: ChatMessage,
        }
        let mut body = serde_json::json!({ "content": content, "gif": gif, "nonce": nonce });
        if let Some((id, ping)) = reply {
            body["reply_to"] = id.into();
            body["reply_ping"] = ping.into();
        }
        Ok(self
            .post::<_, Sent>(&format!("{}/messages", chat_path(room)), &body)?
            .message)
    }

    /// Sends a message with a picture, as a form: the fields, the picture and its preview.
    pub fn send_image_message(
        &self,
        room: &str,
        content: &str,
        nonce: &str,
        reply: Option<(&str, bool)>,
        upload: &ImageUpload,
    ) -> Result<ChatMessage> {
        #[derive(Deserialize)]
        struct Sent {
            message: ChatMessage,
        }
        let mut payload = serde_json::json!({
            "content": content, "nonce": nonce, "width": upload.width, "height": upload.height,
        });
        if let Some((id, ping)) = reply {
            payload["reply_to"] = id.into();
            payload["reply_ping"] = ping.into();
        }
        let boundary = format!("telinha-{}-{}", nonce, upload.image.len());
        let mut body = Vec::with_capacity(upload.image.len() + upload.preview.len() + 1024);
        let mut part = |name: &str, file: Option<&str>, bytes: &[u8]| {
            body.extend_from_slice(format!("--{boundary}
Content-Disposition: form-data; name=\"{name}\"").as_bytes());
            if let Some(file) = file {
                body.extend_from_slice(format!("; filename=\"{file}\"
Content-Type: application/octet-stream").as_bytes());
            }
            body.extend_from_slice(b"

");
            body.extend_from_slice(bytes);
            body.extend_from_slice(b"
");
        };
        part("payload", None, payload.to_string().as_bytes());
        part("image", Some("imagem"), &upload.image);
        part("preview", Some("previa"), &upload.preview);
        body.extend_from_slice(format!("--{boundary}--
").as_bytes());
        let mut request = agent().post(&format!("{}{}/messages", self.base, chat_path(room)))
            .set("Content-Type", &format!("multipart/form-data; boundary={boundary}"));
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        Ok(parse::<Sent>(request.send_bytes(&body))?.message)
    }

    /// A picture of a chat (`preview`: its small version), at most `max_bytes`.
    pub fn chat_image(&self, room: &str, id: &str, preview: bool, max_bytes: u64) -> Result<Vec<u8>> {
        let mut request = agent().get(&format!("{}{}/images/{id}", self.base, chat_path(room)));
        if preview {
            request = request.query("preview", "1");
        }
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let response = request.call()?;
        let mut bytes = Vec::new();
        response.into_reader().take(max_bytes + 1).read_to_end(&mut bytes)?;
        anyhow::ensure!(bytes.len() as u64 <= max_bytes, "imagem grande demais");
        Ok(bytes)
    }

    pub fn edit_message(&self, room: &str, id: &str, content: &str) -> Result<()> {
        let _: serde_json::Value = self.patch(
            &format!("{}/messages/{id}", chat_path(room)),
            &serde_json::json!({ "content": content }),
        )?;
        Ok(())
    }

    pub fn delete_message(&self, room: &str, id: &str) -> Result<()> {
        self.empty(agent().delete(&format!("{}{}/messages/{id}", self.base, chat_path(room))))
    }

    pub fn react(&self, room: &str, id: &str, emoji: &str, add: bool) -> Result<()> {
        let _: serde_json::Value = self.post(
            &format!("{}/messages/{id}/reactions", chat_path(room)),
            &serde_json::json!({ "emoji": emoji, "add": add }),
        )?;
        Ok(())
    }

    /// Tells the room you are typing (shown for a few seconds).
    pub fn typing(&self, room: &str) -> Result<()> {
        self.empty(agent().post(&format!("{}{}/typing", self.base, chat_path(room))))
    }

    /// Creates a text or stream channel (owner and admins).
    pub fn create_channel(
        &self,
        group_id: &str,
        kind: &str,
        name: &str,
        restricted: bool,
        roles: &[String],
    ) -> Result<Channel> {
        #[derive(Deserialize)]
        struct Created {
            channel: Channel,
        }
        Ok(self
            .post::<_, Created>(
                &format!("/v1/groups/{group_id}/channels"),
                &serde_json::json!({ "kind": kind, "name": name, "restricted": restricted, "roles": roles }),
            )?
            .channel)
    }

    /// Renames a channel and sets who may talk in it.
    pub fn update_channel(
        &self,
        group_id: &str,
        channel_id: &str,
        name: &str,
        restricted: bool,
        roles: &[String],
    ) -> Result<()> {
        let _: serde_json::Value = self.patch(
            &format!("/v1/groups/{group_id}/channels/{channel_id}"),
            &serde_json::json!({ "name": name, "restricted": restricted, "roles": roles }),
        )?;
        Ok(())
    }

    /// Deletes a channel and, for a text channel, its messages.
    pub fn delete_channel(&self, group_id: &str, channel_id: &str) -> Result<()> {
        self.empty(agent().delete(&format!(
            "{}/v1/groups/{group_id}/channels/{channel_id}",
            self.base
        )))
    }

    pub fn create_role(&self, group_id: &str, name: &str, color: Option<u32>) -> Result<()> {
        let _: serde_json::Value = self.post(
            &format!("/v1/groups/{group_id}/roles"),
            &serde_json::json!({ "name": name, "color": color }),
        )?;
        Ok(())
    }

    pub fn update_role(&self, group_id: &str, role_id: &str, name: &str, color: Option<u32>) -> Result<()> {
        let _: serde_json::Value = self.patch(
            &format!("/v1/groups/{group_id}/roles/{role_id}"),
            &serde_json::json!({ "name": name, "color": color }),
        )?;
        Ok(())
    }

    pub fn delete_role(&self, group_id: &str, role_id: &str) -> Result<()> {
        self.empty(agent().delete(&format!("{}/v1/groups/{group_id}/roles/{role_id}", self.base)))
    }

    /// Replaces the custom roles of a member.
    pub fn set_member_roles(&self, group_id: &str, user_id: &str, roles: &[String]) -> Result<()> {
        let _: serde_json::Value = self.put(
            &format!("/v1/groups/{group_id}/members/{user_id}/roles"),
            &serde_json::json!({ "roles": roles }),
        )?;
        Ok(())
    }

    /// Trending GIFs when `query` is empty, search results otherwise.
    pub fn gifs(&self, query: &str, page: u32) -> Result<GifPage> {
        self.send(
            agent().get(&format!("{}/v1/gifs", self.base))
                .query("q", query)
                .query("page", &page.to_string()),
        )
    }

    pub fn create_group(&self, name: &str) -> Result<GroupSummary> {
        self.post("/v1/groups", &serde_json::json!({ "name": name }))
    }

    pub fn invite_code(&self, group_id: &str, max_uses: u8) -> Result<String> {
        #[derive(Deserialize)]
        struct Invite {
            code: String,
        }
        Ok(self
            .post::<_, Invite>(
                &format!("/v1/groups/{group_id}/invites"),
                &serde_json::json!({ "max_uses": max_uses }),
            )?
            .code)
    }

    pub fn update_member(&self, group_id: &str, user_id: &str, role: &str) -> Result<()> {
        let _: serde_json::Value = self.patch(
            &format!("/v1/groups/{group_id}/members/{user_id}"),
            &serde_json::json!({ "role": role }),
        )?;
        Ok(())
    }

    pub fn accept_invite(&self, code: &str) -> Result<InviteAccepted> {
        self.post(
            &format!("/v1/invites/{code}/accept"),
            &serde_json::json!({}),
        )
    }

    pub fn appearance(&self) -> Result<Option<Appearance>> {
        #[derive(Deserialize)]
        struct Saved {
            appearance: Option<Appearance>,
        }
        Ok(self.get::<Saved>("/v1/me/appearance")?.appearance)
    }

    pub fn save_appearance(&self, appearance: &Appearance) -> Result<()> {
        appearance.validate()?;
        let _: serde_json::Value = self.patch("/v1/me/appearance", appearance)?;
        Ok(())
    }

    pub fn update_profile(&self, profile: &ProfileUpdate) -> Result<User> {
        #[derive(Deserialize)]
        struct Me {
            user: User,
        }
        Ok(self.patch::<_, Me>("/v1/me", profile)?.user)
    }

    /// Uploads the profile banner (PNG or GIF).
    pub fn update_banner(&self, image: &[u8]) -> Result<User> {
        #[derive(Deserialize)]
        struct Me {
            user: User,
        }
        let mut request = agent().put(&format!("{}/v1/me/banner", self.base))
            .set("content-type", "application/octet-stream");
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        Ok(parse::<Me>(request.send_bytes(image))?.user)
    }

    pub fn remove_banner(&self) -> Result<()> {
        self.empty(agent().delete(&format!("{}/v1/me/banner", self.base)))
    }

    pub fn banner(&self, user_id: &str, version: i64) -> Result<Vec<u8>> {
        let mut request = agent().get(&format!("{}/v1/banners/{user_id}/{version}", self.base));
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let mut bytes = Vec::new();
        request.call()?.into_reader().read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    pub fn rename_group(&self, group_id: &str, name: &str) -> Result<()> {
        let _: serde_json::Value = self.patch(
            &format!("/v1/groups/{group_id}"),
            &serde_json::json!({ "name": name }),
        )?;
        Ok(())
    }

    pub fn update_group_icon(&self, group_id: &str, png: &[u8]) -> Result<()> {
        let mut request = agent().put(&format!("{}/v1/groups/{group_id}/icon", self.base))
            .set("content-type", "image/png");
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        parse::<serde_json::Value>(request.send_bytes(png))?;
        Ok(())
    }

    pub fn group_icon(&self, group_id: &str, version: i64) -> Result<Vec<u8>> {
        let mut request = agent().get(&format!("{}/v1/groups/{group_id}/icon/{version}", self.base));
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let mut bytes = Vec::new();
        request.call()?.into_reader().read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// Kicks `user_id` out of the group (owner, or admin removing a member).
    pub fn remove_member(&self, group_id: &str, user_id: &str) -> Result<()> {
        self.empty(agent().delete(&format!(
            "{}/v1/groups/{group_id}/members/{user_id}",
            self.base
        )))
    }

    pub fn delete_group(&self, group_id: &str) -> Result<()> {
        self.empty(agent().delete(&format!("{}/v1/groups/{group_id}", self.base)))
    }

    pub fn update_avatar(&self, png: &[u8]) -> Result<User> {
        #[derive(Deserialize)]
        struct Me {
            user: User,
        }
        let mut request =
            agent().put(&format!("{}/v1/me/avatar", self.base)).set("content-type", "image/png");
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        Ok(parse::<Me>(request.send_bytes(png))?.user)
    }

    pub fn avatar(&self, user_id: &str, version: i64) -> Result<Vec<u8>> {
        let mut request = agent().get(&format!("{}/v1/avatars/{user_id}/{version}", self.base));
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let response = request.call()?;
        let mut bytes = Vec::new();
        response.into_reader().read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    pub fn logout(&mut self) -> Result<()> {
        self.empty(agent().post(&format!("{}/v1/auth/logout", self.base)))?;
        self.clear_session();
        Ok(())
    }

    pub fn realtime_session(&self, group_id: &str) -> Result<RealtimeSession> {
        self.post(
            &format!("/v1/groups/{group_id}/realtime/session"),
            &serde_json::json!({}),
        )
    }

    pub fn publish(
        &self,
        group_id: &str,
        session_id: &str,
        description: SessionDescription,
        tracks: &[serde_json::Value],
        width: u32,
        height: u32,
        fps: u32,
        bitrate_kbps: u32,
        low: Option<&LowLayer>,
    ) -> Result<RealtimeAnswer> {
        self.post(
            &format!("/v1/groups/{group_id}/realtime/publish"),
            &serde_json::json!({
                "session_id": session_id, "session_description": description, "tracks": tracks,
                "width": width, "height": height, "fps": fps, "bitrate_kbps": bitrate_kbps,
                "defer_activation": true, "low": low
            }),
        )
    }

    pub fn activate_publisher(&self, group_id: &str, stream: &StreamInfo) -> Result<()> {
        let _: serde_json::Value =
            self.post(&format!("/v1/groups/{group_id}/realtime/activate"), stream)?;
        Ok(())
    }

    /// Tells the room that this viewer decoded the first frame of `publisher_id`.
    pub fn stream_ready(&self, group_id: &str, publisher_id: &str) -> Result<()> {
        let mut request = agent().post(&format!(
            "{}/v1/groups/{group_id}/realtime/ready",
            self.base
        ));
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        request.send_json(serde_json::json!({ "publisher_id": publisher_id }))?;
        Ok(())
    }

    pub fn subscribe(
        &self,
        group_id: &str,
        session_id: &str,
        publisher_id: &str,
        low: bool,
    ) -> Result<RealtimeAnswer> {
        self.post(
            &format!("/v1/groups/{group_id}/realtime/subscribe"),
            &serde_json::json!({
                "session_id": session_id,
                "publisher_id": publisher_id,
                "quality": if low { "low" } else { "high" },
            }),
        )
    }

    pub fn subscribe_audio(
        &self,
        group_id: &str,
        session_id: &str,
        publisher_id: &str,
    ) -> Result<RealtimeAnswer> {
        self.post(
            &format!("/v1/groups/{group_id}/realtime/subscribe/audio"),
            &serde_json::json!({
                "session_id": session_id,
                "publisher_id": publisher_id,
            }),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn publish_camera(
        &self,
        group_id: &str,
        session_id: &str,
        description: SessionDescription,
        mid: &str,
        track_name: &str,
        width: u32,
        height: u32,
        channel_id: Option<&str>,
    ) -> Result<RealtimeAnswer> {
        self.post(
            &format!("/v1/groups/{group_id}/realtime/camera"),
            &serde_json::json!({ "session_id": session_id, "session_description": description, "mid": mid, "track_name": track_name, "width": width, "height": height, "channel_id": channel_id }),
        )
    }

    pub fn close_camera(&self, group_id: &str, session_id: &str, mid: &str) -> Result<serde_json::Value> {
        self.send_json(agent().request("DELETE", &format!("{}/v1/groups/{group_id}/realtime/sessions/{session_id}/tracks", self.base)),
            &serde_json::json!({ "tracks": [{ "mid": mid }], "camera": true }))
    }

    pub fn subscribe_camera(&self, group_id: &str, session_id: &str, publisher_id: &str) -> Result<RealtimeAnswer> {
        self.post(&format!("/v1/groups/{group_id}/realtime/subscribe/camera"), &serde_json::json!({ "session_id": session_id, "publisher_id": publisher_id }))
    }

    pub fn renegotiate(
        &self,
        group_id: &str,
        session_id: &str,
        description: SessionDescription,
    ) -> Result<serde_json::Value> {
        self.put(
            &format!("/v1/groups/{group_id}/realtime/renegotiate"),
            &serde_json::json!({ "session_id": session_id, "session_description": description }),
        )
    }

    pub fn close_publisher(
        &self,
        group_id: &str,
        session_id: &str,
        mids: &[String],
    ) -> Result<serde_json::Value> {
        self.send_json(agent().request("DELETE", &format!("{}/v1/groups/{group_id}/realtime/sessions/{session_id}/tracks", self.base)),
            &serde_json::json!({ "tracks": mids.iter().map(|mid| serde_json::json!({ "mid": mid })).collect::<Vec<_>>(), "publishing": true }))
    }

    pub fn close_subscriber(
        &self,
        group_id: &str,
        session_id: &str,
        mids: &[String],
        subscription_id: &str,
        publisher_id: &str,
    ) -> Result<serde_json::Value> {
        self.send_json(agent().request("DELETE", &format!("{}/v1/groups/{group_id}/realtime/sessions/{session_id}/tracks", self.base)),
            &serde_json::json!({ "tracks": mids.iter().map(|mid| serde_json::json!({ "mid": mid })).collect::<Vec<_>>(), "subscription_id": subscription_id, "publisher_id": publisher_id }))
    }

    /// Like `close_subscriber`, for pausing video nobody is looking at: the room is not
    /// told you stopped watching (your audio keeps playing).
    pub fn pause_subscriber(
        &self,
        group_id: &str,
        session_id: &str,
        mids: &[String],
        subscription_id: &str,
        publisher_id: &str,
    ) -> Result<serde_json::Value> {
        self.send_json(agent().request("DELETE", &format!("{}/v1/groups/{group_id}/realtime/sessions/{session_id}/tracks", self.base)),
            &serde_json::json!({ "tracks": mids.iter().map(|mid| serde_json::json!({ "mid": mid })).collect::<Vec<_>>(), "subscription_id": subscription_id, "publisher_id": publisher_id, "paused": true }))
    }

    pub fn live_events(&self, group_id: &str) -> Result<crossbeam_channel::Receiver<Result<RoomEvent, String>>> {
        let (tx, rx) = crossbeam_channel::unbounded();
        self.spawn_live_room(group_id, move |event| tx.send(event).is_ok())?.detach();
        Ok(rx)
    }

    /// The live connection as channels (the GPUI app): events in, payloads out. The
    /// connection ends when the receiver is dropped; the flag is kept for the old
    /// signature and does nothing, sends go out as soon as they are queued.
    pub fn live_room(
        &self,
        group_id: &str,
    ) -> Result<(
        crossbeam_channel::Receiver<Result<RoomEvent, String>>,
        crossbeam_channel::Sender<String>,
        Arc<std::sync::atomic::AtomicBool>,
    )> {
        let (tx, rx) = crossbeam_channel::unbounded();
        let handle = self.spawn_live_room(group_id, move |event| tx.send(event).is_ok())?;
        let (out_tx, out_rx) = crossbeam_channel::bounded::<String>(64);
        std::thread::spawn(move || {
            while let Ok(payload) = out_rx.recv() {
                handle.send(payload);
            }
            handle.detach();
        });
        Ok((rx, out_tx, Arc::new(std::sync::atomic::AtomicBool::new(false))))
    }

    /// Opens the live connection of `group_id` on the shared live runtime: every event
    /// goes to `on_event` (returning `false` ends the connection), reconnecting with
    /// `x-resume` when it drops.
    pub fn spawn_live_room(
        &self,
        group_id: &str,
        on_event: impl Fn(Result<RoomEvent, String>) -> bool + Send + Sync + 'static,
    ) -> Result<LiveRoomHandle> {
        self.spawn_room(group_id, false, on_event)
    }

    pub fn spawn_passive_room(
        &self,
        group_id: &str,
        on_event: impl Fn(Result<RoomEvent, String>) -> bool + Send + Sync + 'static,
    ) -> Result<LiveRoomHandle> {
        self.spawn_room(group_id, true, on_event)
    }

    fn spawn_room(
        &self,
        group_id: &str,
        passive: bool,
        on_event: impl Fn(Result<RoomEvent, String>) -> bool + Send + Sync + 'static,
    ) -> Result<LiveRoomHandle> {
        let token = self.token.clone().context("sessão ausente")?;
        let url = format!("{}/v1/groups/{group_id}/live", self.base)
            .replacen("https://", "wss://", 1)
            .replacen("http://", "ws://", 1);
        let (outbound, outbound_rx) = tokio::sync::mpsc::channel(256);
        let (stop, stop_rx) = tokio::sync::watch::channel(false);
        let connect = move |resume| {
            let (url, token) = (url.clone(), token.clone());
            async move { open_live_socket(&url, &token, resume, passive).await }
        };
        live_runtime().spawn(live_task(connect, outbound_rx, stop_rx, passive, on_event));
        Ok(LiveRoomHandle { outbound, stop: Some(stop) })
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.send(agent().get(&format!("{}{}", self.base, path)))
    }

    fn post<B: Serialize, T: DeserializeOwned>(&self, path: &str, value: &B) -> Result<T> {
        let request = agent().post(&format!("{}{}", self.base, path));
        self.send_json(request, value)
    }

    fn patch<B: Serialize, T: DeserializeOwned>(&self, path: &str, value: &B) -> Result<T> {
        self.send_json(
            agent().request("PATCH", &format!("{}{}", self.base, path)),
            value,
        )
    }

    fn put<B: Serialize, T: DeserializeOwned>(&self, path: &str, value: &B) -> Result<T> {
        self.send_json(agent().put(&format!("{}{}", self.base, path)), value)
    }

    fn empty(&self, mut request: ureq::Request) -> Result<()> {
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        match request.call() {
            Ok(response) => {
                // A connection only goes back to the pool once its body is read to the end.
                let _ = std::io::copy(&mut response.into_reader().take(64 * 1024), &mut std::io::sink());
                Ok(())
            }
            Err(ureq::Error::Status(status, response)) => {
                let text = response.into_string().unwrap_or_default();
                let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                let msg = value
                    .get("error")
                    .or_else(|| value.get("errorDescription"))
                    .or_else(|| value.get("message"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("falha na Cloudflare");
                Err(anyhow!("{msg} (HTTP {status})"))
            }
            Err(error) => Err(error.into()),
        }
    }

    fn send<T: DeserializeOwned>(&self, mut request: ureq::Request) -> Result<T> {
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        parse(request.call())
    }

    fn send_json<B: Serialize, T: DeserializeOwned>(
        &self,
        mut request: ureq::Request,
        value: &B,
    ) -> Result<T> {
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        parse(request.send_json(value))
    }
}

fn parse<T: DeserializeOwned>(response: Result<ureq::Response, ureq::Error>) -> Result<T> {
    match response {
        Ok(response) => {
            let status = response.status();
            let text = response
                .into_string()
                .context("falha ao ler resposta da Cloudflare")?;
            serde_json::from_str(&text).with_context(|| {
                format!("resposta inválida da Cloudflare (status {status}): {text}")
            })
        }
        Err(ureq::Error::Status(status, response)) => {
            let text = response.into_string().unwrap_or_default();
            let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            let msg = value
                .get("error")
                .or_else(|| value.get("errorDescription"))
                .or_else(|| value.get("message"))
                .and_then(|v| v.as_str())
                .unwrap_or("falha na Cloudflare");
            Err(anyhow!("{msg} (HTTP {status})"))
        }
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_paths_name_the_channel() {
        assert_eq!(chat_path("dm-1"), "/v1/groups/dm-1");
        assert_eq!(chat_path("g-1/c-2"), "/v1/groups/g-1/channels/c-2");
    }

    /// Against a local Worker: `TELINHA_TEST_API` (its address), `TELINHA_TEST_TOKEN` (a
    /// session there) and `TELINHA_TEST_ROOM` (a group it belongs to). Never touches the
    /// session saved on this computer.
    #[test]
    #[ignore = "needs a local Worker"]
    fn sends_and_reads_a_picture() {
        let var = |name: &str| std::env::var(name).unwrap();
        let api = Api { base: var("TELINHA_TEST_API"), token: Some(var("TELINHA_TEST_TOKEN")) };
        let room = var("TELINHA_TEST_ROOM");
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
        jpeg.extend(std::iter::repeat_n(7u8, 5000));
        let png = vec![137, 80, 78, 71, 13, 10, 26, 10, 1, 2, 3];
        let upload = ImageUpload { image: jpeg.clone(), preview: png.clone(), width: 1920, height: 1080 };
        let sent = api.send_image_message(&room, "olha \"isso\"", "n-1", None, &upload).unwrap();
        assert_eq!(sent.content, "olha \"isso\"");
        assert_eq!(sent.nonce.as_deref(), Some("n-1"));
        let image = sent.image.unwrap();
        assert_eq!((image.width, image.height, image.bytes, image.recent), (1920, 1080, 5015, true));
        assert_eq!(api.chat_image(&room, &image.id, false, 10_000).unwrap(), jpeg);
        assert_eq!(api.chat_image(&room, &image.id, true, 10_000).unwrap(), png);
        assert!(api.chat_image(&room, &image.id, false, 100).is_err());
        let page = api.messages(&room, None).unwrap();
        assert_eq!(page.messages.last().unwrap().image.as_ref().unwrap().id, image.id);
    }
}
