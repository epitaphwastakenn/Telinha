use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct User {
    pub id: String,
    pub username: String,
    pub display_name: String,
    #[serde(default)]
    pub avatar_version: i64,
    #[serde(default)]
    pub name_color: Option<u32>,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub decoration: Option<String>,
    /// Animated background behind the name in lists and on the user card.
    #[serde(default)]
    pub nameplate: Option<String>,
    /// Profile theme: colors and ambient art of the user card.
    #[serde(default)]
    pub profile_theme: Option<String>,
    #[serde(default)]
    pub name_font: Option<String>,
    #[serde(default)]
    pub avatar_animated: u8,
    #[serde(default)]
    pub banner_version: i64,
    #[serde(default)]
    pub banner_color: Option<u32>,
    #[serde(default)]
    pub banner_animated: u8,
}

/// Body of `PATCH /v1/me`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProfileUpdate {
    pub display_name: String,
    pub name_color: Option<u32>,
    pub bio: String,
    pub decoration: Option<String>,
    pub nameplate: Option<String>,
    pub profile_theme: Option<String>,
    pub name_font: Option<String>,
    pub banner_color: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Session {
    pub token: String,
    pub user: User,
    pub recovery_code: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct RecoveryCode {
    pub(crate) recovery_code: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GroupSummary {
    pub id: String,
    pub name: String,
    pub role: String,
    #[serde(default)]
    pub icon_version: i64,
}

/// A group you share with a friend.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct MutualGroup {
    pub id: String,
    pub name: String,
}

/// Someone on your friends list; `dm_id` is the private two-person room you share.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Friend {
    pub user: User,
    #[serde(default)]
    pub dm_id: Option<String>,
    #[serde(default)]
    pub since: i64,
    #[serde(default)]
    pub mutual_groups: Vec<MutualGroup>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct FriendRequest {
    pub user: User,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct FriendList {
    pub friends: Vec<Friend>,
    pub incoming: Vec<FriendRequest>,
    pub outgoing: Vec<FriendRequest>,
}

/// Answer to a friend request: `pending`, or `accepted` when they had already asked you.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FriendAdded {
    pub status: String,
    #[serde(default)]
    pub user: Option<User>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PendingInvite {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GroupList {
    pub groups: Vec<GroupSummary>,
    pub invites: Vec<PendingInvite>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Member {
    pub id: String,
    pub username: String,
    pub display_name: String,
    #[serde(default)]
    pub avatar_version: i64,
    #[serde(default)]
    pub name_color: Option<u32>,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub decoration: Option<String>,
    /// Animated background behind the name in lists and on the user card.
    #[serde(default)]
    pub nameplate: Option<String>,
    /// Profile theme: colors and ambient art of the user card.
    #[serde(default)]
    pub profile_theme: Option<String>,
    #[serde(default)]
    pub name_font: Option<String>,
    #[serde(default)]
    pub avatar_animated: u8,
    #[serde(default)]
    pub banner_version: i64,
    #[serde(default)]
    pub banner_color: Option<u32>,
    #[serde(default)]
    pub banner_animated: u8,
    pub role: String,
    /// Custom roles (ids from `Group::roles`); the built-in Admin is `role`.
    #[serde(default)]
    pub roles: Vec<String>,
}

/// A group's text channel (its own chat) or stream channel (its own stage).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Channel {
    pub id: String,
    /// `text` or `stream`.
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub position: i64,
    /// Only the owner, admins and `roles` may talk (send messages / share the screen).
    #[serde(default)]
    pub restricted: bool,
    #[serde(default)]
    pub roles: Vec<String>,
}

impl Channel {
    pub fn is_stream(&self) -> bool {
        self.kind == "stream"
    }
}

/// A role created by the group, on top of the built-in Admin.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Role {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color: Option<u32>,
    #[serde(default)]
    pub position: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub owner_id: String,
    #[serde(default)]
    pub icon_version: i64,
    /// `group`, or `dm` for a private conversation between two friends.
    #[serde(default = "group_kind")]
    pub kind: String,
    pub members: Vec<Member>,
    /// Empty in a private conversation (and from Workers before channels existed).
    #[serde(default)]
    pub channels: Vec<Channel>,
    #[serde(default)]
    pub roles: Vec<Role>,
}

fn group_kind() -> String {
    "group".into()
}

impl Group {
    pub fn is_dm(&self) -> bool {
        self.kind == "dm"
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Usage {
    pub month: String,
    pub reserved_bytes: u64,
    /// What the chat pictures keep in storage.
    #[serde(default)]
    pub images_bytes: u64,
    #[serde(default)]
    pub images_count: u64,
    /// Storage the pictures may take before the oldest are deleted.
    #[serde(default)]
    pub images_cap: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct InviteAccepted {
    pub group_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RealtimeSession {
    pub session_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SessionDescription {
    pub sdp: String,
    #[serde(rename = "type")]
    pub kind: String,
}

fn deserialize_opt_string<'de, D>(deserializer: D) -> std::result::Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    match opt {
        Some(serde_json::Value::String(s)) => Ok(Some(s)),
        Some(serde_json::Value::Number(n)) => Ok(Some(n.to_string())),
        Some(serde_json::Value::Bool(b)) => Ok(Some(b.to_string())),
        _ => Ok(None),
    }
}

fn deserialize_tracks_vec<'de, D>(
    deserializer: D,
) -> std::result::Result<Vec<RealtimeTrack>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt = Option::<Vec<RealtimeTrack>>::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct RealtimeTrack {
    #[serde(default, deserialize_with = "deserialize_opt_string")]
    pub mid: Option<String>,
    #[serde(
        default,
        rename = "trackName",
        deserialize_with = "deserialize_opt_string"
    )]
    pub track_name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_opt_string")]
    pub kind: Option<String>,
    #[serde(
        default,
        rename = "errorCode",
        deserialize_with = "deserialize_opt_string"
    )]
    pub error_code: Option<String>,
    #[serde(
        default,
        rename = "errorDescription",
        deserialize_with = "deserialize_opt_string"
    )]
    pub error_description: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RealtimeAnswer {
    #[serde(default)]
    pub session_description: Option<SessionDescription>,
    #[serde(default, deserialize_with = "deserialize_tracks_vec")]
    pub tracks: Vec<RealtimeTrack>,
    #[serde(
        default,
        rename = "subscription_id",
        deserialize_with = "deserialize_opt_string"
    )]
    pub subscription_id: Option<String>,
    #[serde(default)]
    pub quality: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct StreamInfo {
    pub user_id: String,
    pub display_name: String,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub video_track: String,
    #[serde(default)]
    pub audio_track: Option<String>,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub fps: u32,
    #[serde(default)]
    pub bitrate_kbps: u32,
    /// Stream channel it is live in (none in a private conversation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub camera_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_track: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low: Option<LowLayer>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct LowLayer {
    pub track: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
}

/// A GIF attached to a chat message.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ChatGif {
    pub url: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub title: String,
    /// The Worker's signature, so the GIF can be favorited and sent again (missing
    /// from Workers older than GIF favorites).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sig: String,
}

impl ChatGif {
    /// The GIF as a picker entry, for favorites; None without a signature.
    pub fn gif_result(&self) -> Option<GifResult> {
        (!self.sig.is_empty()).then(|| GifResult {
            id: self.url.clone(),
            title: self.title.clone(),
            url: self.url.clone(),
            width: self.width,
            height: self.height,
            preview: self.url.clone(),
            preview_width: self.width,
            preview_height: self.height,
            sig: self.sig.clone(),
        })
    }
}

/// A GIF from the picker (Klipy through the Worker), signed so it can be sent.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct GifResult {
    pub id: String,
    #[serde(default)]
    pub title: String,
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub preview: String,
    pub preview_width: u32,
    pub preview_height: u32,
    pub sig: String,
}

impl GifResult {
    pub fn chat_gif(&self) -> ChatGif {
        ChatGif {
            url: self.url.clone(),
            width: self.width,
            height: self.height,
            title: self.title.clone(),
            sig: self.sig.clone(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GifPage {
    pub gifs: Vec<GifResult>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Reaction {
    pub emoji: String,
    pub users: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChatMessage {
    pub id: String,
    pub author_id: String,
    /// Profile at the time it was read (also for people who left the group).
    #[serde(default)]
    pub author: Option<User>,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub gif: Option<ChatGif>,
    pub created_at: i64,
    #[serde(default)]
    pub edited_at: Option<i64>,
    #[serde(default)]
    pub reactions: Vec<Reaction>,
    /// Echo of the sender's nonce, to replace its pending copy.
    #[serde(default)]
    pub nonce: Option<String>,
    /// The message this one answers, kept even after that one is deleted.
    #[serde(default)]
    pub reply_to: Option<String>,
    /// Whether the reply pings the author of the message it answers.
    #[serde(default = "default_true")]
    pub reply_ping: bool,
    /// The answered message as it was read, for the preview above the reply (None once
    /// it is deleted).
    #[serde(default)]
    pub reply: Option<ReplyPreview>,
    /// A picture sent with it.
    #[serde(default)]
    pub image: Option<ChatImage>,
}

/// A picture sent in chat. The full picture and a small preview of it are fetched with
/// `Api::chat_image`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ChatImage {
    pub id: String,
    pub width: u32,
    pub height: u32,
    /// Bytes the picture and its preview take in storage.
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub animated: bool,
    /// Among the newest pictures of its group (or private conversation): those show by
    /// themselves, older ones wait to be asked for.
    #[serde(default = "default_true")]
    pub recent: bool,
    /// Deleted to keep the pictures of everyone under the storage cap (the oldest go).
    #[serde(default)]
    pub removed: bool,
}

/// A picture ready to send: compressed, with its preview.
pub struct ImageUpload {
    pub image: Vec<u8>,
    pub preview: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

fn default_true() -> bool {
    true
}

/// The start of a message that was replied to.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ReplyPreview {
    pub author_id: String,
    #[serde(default)]
    pub author: Option<User>,
    #[serde(default)]
    pub content: String,
    /// It has a GIF.
    #[serde(default)]
    pub gif: bool,
    /// It has a picture.
    #[serde(default)]
    pub image: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MessagePage {
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub has_more: bool,
    /// Messages stored in this chat, and how many it keeps before the oldest go.
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub limit: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
pub struct RoomEvent {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub online: Vec<String>,
    #[serde(default)]
    pub streams: Vec<StreamInfo>,
    #[serde(default)]
    pub stream: Option<StreamInfo>,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    /// Stage ping or laser pointer coordinates (0.0..=1.0 within the stream's frame).
    #[serde(default)]
    pub x: Option<f32>,
    #[serde(default)]
    pub y: Option<f32>,
    #[serde(default)]
    pub color: Option<u32>,
    #[serde(default)]
    pub style: Option<u8>,
    #[serde(default)]
    pub pts: Vec<(f32, f32)>,
    /// Persistent stage drawing (`stage.draw` / `stage.draw.clear`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_all: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draw_locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed: Vec<String>,
    /// Floating live reaction emoji (`stage.react`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gif: Option<ChatGif>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutout: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f32>,
    #[serde(default)]
    pub viewers: std::collections::HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watching: Option<std::collections::HashMap<String, Vec<String>>>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub avatar_version: i64,
    #[serde(default)]
    pub name_color: Option<u32>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub decoration: Option<String>,
    /// Animated background behind the name in lists and on the user card.
    #[serde(default)]
    pub nameplate: Option<String>,
    /// Profile theme: colors and ambient art of the user card.
    #[serde(default)]
    pub profile_theme: Option<String>,
    #[serde(default)]
    pub name_font: Option<String>,
    #[serde(default)]
    pub avatar_animated: u8,
    #[serde(default)]
    pub banner_version: i64,
    #[serde(default)]
    pub banner_color: Option<u32>,
    #[serde(default)]
    pub banner_animated: u8,
    /// Group rename or icon change (`group.updated`).
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub icon_version: i64,
    /// Chat: `message.created` / `message.updated`.
    #[serde(default)]
    pub message: Option<ChatMessage>,
    /// Chat: `message.deleted` / `reactions.updated`.
    #[serde(default)]
    pub message_id: Option<String>,
    #[serde(default)]
    pub reactions: Option<Vec<Reaction>>,
    /// Chat: oldest messages deleted to stay under the limit.
    #[serde(default)]
    pub trimmed: Vec<String>,
    /// Chat: messages now stored in the room.
    #[serde(default)]
    pub total: Option<u32>,
    /// Chat events of a group: the text channel they belong to.
    #[serde(default)]
    pub channel_id: Option<String>,
    /// `channels.updated` / `roles.updated`: the whole new list.
    #[serde(default)]
    pub channels: Option<Vec<Channel>>,
    #[serde(default)]
    pub roles: Option<Vec<Role>>,
    #[serde(default)]
    pub member_roles: Option<std::collections::HashMap<String, Vec<String>>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_from_older_workers_have_no_channels() {
        let group: Group = serde_json::from_str(
            r#"{"id":"g","name":"Filmes","owner_id":"u","members":[{"id":"u","username":"ana","display_name":"Ana","role":"owner"}]}"#,
        )
        .unwrap();
        assert!(group.channels.is_empty() && group.roles.is_empty() && group.members[0].roles.is_empty());
        let stream: StreamInfo = serde_json::from_str(r#"{"user_id":"u","display_name":"Ana"}"#).unwrap();
        assert_eq!(stream.channel_id, None);
        // Streams without a channel are sent as before.
        assert!(!serde_json::to_string(&stream).unwrap().contains("channel_id"));
    }

    #[test]
    fn room_events_preserve_stage_drawings() {
        let draw: RoomEvent = serde_json::from_str(
            r#"{"type":"stage.draw","user_id":"u1","target":"u2","stroke_id":"s-1","pts":[[0.25,0.5],[0.3,0.6]],"color":16730990,"width":2,"done":true}"#,
        )
        .unwrap();
        assert_eq!(draw.kind, "stage.draw");
        assert_eq!(draw.stroke_id.as_deref(), Some("s-1"));
        assert_eq!(draw.width, Some(2));
        assert_eq!(draw.done, Some(true));
        assert_eq!(draw.pts.len(), 2);

        let clear: RoomEvent = serde_json::from_str(
            r#"{"type":"stage.draw.clear","user_id":"u2","target":"u2","clear_all":true}"#,
        )
        .unwrap();
        assert_eq!(clear.kind, "stage.draw.clear");
        assert_eq!(clear.clear_all, Some(true));
    }
}
