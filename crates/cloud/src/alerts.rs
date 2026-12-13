use crate::types::{ChatMessage, StreamInfo};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    pub room: String,
    pub title: String,
    pub body: String,
}

pub struct Place<'a> {
    pub group: &'a str,
    pub name: &'a str,
    pub private: bool,
    pub channel: Option<(&'a str, Option<&'a str>)>,
}

impl Place<'_> {
    pub fn room(&self) -> String {
        match self.channel {
            Some((id, _)) if !self.private => format!("{}/{id}", self.group),
            _ => self.group.to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preferences {
    pub shown: bool,
    pub every_message: bool,
    pub live: bool,
    pub quiet: bool,
    muted: HashMap<String, i64>,
}

fn until(value: &Value, now: i64) -> bool {
    match value.as_f64() {
        Some(at) => at == 0.0 || at > now as f64,
        None => false,
    }
}

impl Preferences {
    pub fn read(settings: &Value, now: i64) -> Self {
        let flag = |key: &str, default: bool| settings.get(key).and_then(Value::as_bool).unwrap_or(default);
        let muted = settings.get("muted_rooms").and_then(Value::as_object).map(|rooms| rooms.iter().filter(|(_, at)| until(at, now)).map(|(room, at)| (room.clone(), at.as_f64().unwrap_or(0.0) as i64)).collect()).unwrap_or_default();
        Self {
            shown: flag("desktop_alerts", true),
            every_message: settings.get("group_alerts").and_then(Value::as_i64).unwrap_or(0) == 0,
            live: flag("live_alerts", true),
            quiet: settings.get("dnd_until").is_some_and(|at| until(at, now)),
            muted,
        }
    }

    pub fn muted(&self, room: &str) -> bool {
        self.muted.contains_key(room) || room.split_once('/').is_some_and(|(group, _)| self.muted.contains_key(group))
    }
}

fn tokens(content: &str) -> Vec<(usize, usize, &str)> {
    let mut found = Vec::new();
    let mut search = 0;
    while let Some(at) = content[search..].find("<@") {
        let start = search + at;
        let rest = &content[start + 2..];
        match rest.find('>') {
            Some(len) if (1..=64).contains(&len) && rest[..len].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') => {
                search = start + 2 + len + 1;
                found.push((start, search, &rest[..len]));
            }
            _ => search = start + 2,
        }
    }
    found
}

pub fn mentions(content: &str, user: &str) -> bool {
    tokens(content).iter().any(|(_, _, id)| *id == user)
}

pub fn render(content: &str, name: &dyn Fn(&str) -> Option<String>) -> String {
    let mut text = String::new();
    let mut last = 0;
    for (start, end, id) in tokens(content) {
        text.push_str(&content[last..start]);
        text.push('@');
        text.push_str(&name(id).unwrap_or_else(|| "alguém".into()));
        last = end;
    }
    text.push_str(&content[last..]);
    text
}

pub fn pings(message: &ChatMessage, me: &str) -> bool {
    mentions(&message.content, me) || (message.reply_ping && message.reply.as_ref().is_some_and(|reply| reply.author_id == me))
}

pub fn message_alert(me: &str, place: &Place, message: &ChatMessage, name: &dyn Fn(&str) -> Option<String>, preferences: &Preferences) -> Option<Alert> {
    if message.author_id == me || !preferences.shown {
        return None;
    }
    let room = place.room();
    let pinged = pings(message, me);
    if !(place.private || pinged || preferences.every_message) {
        return None;
    }
    if preferences.quiet || (preferences.muted(&room) && !pinged) {
        return None;
    }
    let author = name(&message.author_id).or_else(|| message.author.as_ref().map(|author| author.display_name.clone())).unwrap_or_else(|| "Alguém".into());
    let title = if place.private {
        author
    } else {
        match place.channel.and_then(|(_, name)| name) {
            Some(channel) => format!("{author} (#{channel}, {})", place.name),
            None => format!("{author} ({})", place.name),
        }
    };
    let text = render(&message.content, name).split_whitespace().collect::<Vec<_>>().join(" ");
    let limit = 180;
    let mut body: String = text.chars().take(limit).collect();
    if text.chars().count() > limit {
        body.push('…');
    }
    if body.is_empty() {
        body = if message.image.is_some() { "Enviou uma imagem" } else if message.gif.is_some() { "Enviou um GIF" } else { "Enviou uma mensagem" }.into();
    }
    if message.reply_to.is_some() && pinged && !mentions(&message.content, me) {
        body = format!("Respondeu você: {body}");
    }
    Some(Alert { room, title, body })
}

pub fn stream_alert(me: &str, place: &Place, stream: &StreamInfo, preferences: &Preferences) -> Option<Alert> {
    if stream.user_id == me || !preferences.shown || !preferences.live || preferences.quiet || preferences.muted(place.group) {
        return None;
    }
    let body = if place.private { format!("{} está transmitindo só para você.", stream.display_name) } else { format!("{} começou a transmitir em {}.", stream.display_name, place.name) };
    Some(Alert { room: place.group.to_string(), title: "Ao vivo agora".into(), body })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn message(author: &str, content: &str) -> ChatMessage {
        serde_json::from_value(json!({ "id": "m1", "author_id": author, "content": content, "created_at": 1, "author": { "id": author, "username": author, "display_name": "Ana" } })).unwrap()
    }

    fn names(id: &str) -> Option<String> {
        match id {
            "me" => Some("Marina".into()),
            "ana" => Some("Ana".into()),
            _ => None,
        }
    }

    #[test]
    fn group_messages_follow_the_settings() {
        let place = Place { group: "g1", name: "Filmes", private: false, channel: Some(("c1", Some("geral"))) };
        let all = Preferences::read(&json!({}), 1000);
        let alert = message_alert("me", &place, &message("ana", "oi   <@me>,\nvem <@x>"), &names, &all).unwrap();
        assert_eq!(alert, Alert { room: "g1/c1".into(), title: "Ana (#geral, Filmes)".into(), body: "oi @Marina, vem @alguém".into() });
        assert_eq!(message_alert("me", &place, &message("me", "oi"), &names, &all), None);

        let pings_only = Preferences::read(&json!({ "group_alerts": 1 }), 1000);
        assert_eq!(message_alert("me", &place, &message("ana", "oi"), &names, &pings_only), None);
        assert!(message_alert("me", &place, &message("ana", "<@me>"), &names, &pings_only).is_some());

        let muted = Preferences::read(&json!({ "muted_rooms": { "g1": 0, "g2": 500 } }), 1000);
        assert!(muted.muted("g1/c1") && !muted.muted("g2/c9"));
        assert_eq!(message_alert("me", &place, &message("ana", "oi"), &names, &muted), None);
        assert!(message_alert("me", &place, &message("ana", "<@me>"), &names, &muted).is_some());

        let quiet = Preferences::read(&json!({ "dnd_until": 2000 }), 1000);
        assert_eq!(message_alert("me", &place, &message("ana", "<@me>"), &names, &quiet), None);
        assert!(!Preferences::read(&json!({ "dnd_until": 900 }), 1000).quiet);
        let off = Preferences::read(&json!({ "desktop_alerts": false }), 1000);
        assert_eq!(message_alert("me", &place, &message("ana", "<@me>"), &names, &off), None);
    }

    #[test]
    fn private_messages_replies_and_empty_bodies() {
        let place = Place { group: "d1", name: "Ana", private: true, channel: None };
        let pings_only = Preferences::read(&json!({ "group_alerts": 1 }), 1000);
        let alert = message_alert("me", &place, &message("ana", ""), &names, &pings_only).unwrap();
        assert_eq!(alert, Alert { room: "d1".into(), title: "Ana".into(), body: "Enviou uma mensagem".into() });

        let group = Place { group: "g1", name: "Filmes", private: false, channel: Some(("c1", None)) };
        let mut reply = message("ana", "claro");
        reply.reply_to = Some("m0".into());
        reply.reply = serde_json::from_value(json!({ "author_id": "me", "content": "vamos?" })).ok();
        let alert = message_alert("me", &group, &reply, &names, &pings_only).unwrap();
        assert_eq!((alert.title.as_str(), alert.body.as_str()), ("Ana (Filmes)", "Respondeu você: claro"));
        reply.reply_ping = false;
        assert_eq!(message_alert("me", &group, &reply, &names, &pings_only), None);

        let long = "a".repeat(200);
        let alert = message_alert("me", &place, &message("ana", &long), &names, &pings_only).unwrap();
        assert_eq!(alert.body.chars().count(), 181);
    }

    #[test]
    fn streams_alert_unless_muted_or_own() {
        let stream: StreamInfo = serde_json::from_value(json!({ "user_id": "ana", "display_name": "Ana" })).unwrap();
        let group = Place { group: "g1", name: "Filmes", private: false, channel: None };
        let on = Preferences::read(&json!({}), 1000);
        assert_eq!(stream_alert("me", &group, &stream, &on).unwrap().body, "Ana começou a transmitir em Filmes.");
        assert_eq!(stream_alert("ana", &group, &stream, &on), None);
        assert_eq!(stream_alert("me", &group, &stream, &Preferences::read(&json!({ "live_alerts": false }), 1000)), None);
        assert_eq!(stream_alert("me", &group, &stream, &Preferences::read(&json!({ "muted_rooms": { "g1": 0 } }), 1000)), None);
    }
}
