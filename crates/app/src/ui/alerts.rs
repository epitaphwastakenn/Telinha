//! Message alerts, like Discord's: what pings you, the unread counts, the sound, the
//! toast inside the app or from Windows, the taskbar button flashing orange and the
//! count over it (and in the window title).

use crate::notify::{Alert, Badge};
use crate::ui::mentions;
use crate::ui::toast::ToastKind;
use crate::SealScreenApp;
use gpui::Window;
use sealscreen_cloud::ChatMessage;

/// Characters of a message shown in its toast.
const PREVIEW: usize = 180;

/// `Settings::group_alerts`: every group message alerts.
pub const GROUP_ALERTS_ALL: u8 = 0;

/// A private conversation's chat (group chats are keyed `group/channel`).
fn is_private(room: &str) -> bool {
    !room.contains('/')
}

impl SealScreenApp {
    /// Whether `message` pings you: it mentions you, or answers you with the ping on.
    pub(crate) fn pings_me(&self, message: &ChatMessage) -> bool {
        let Some(me) = self.me() else { return false };
        mentions::mentions(&message.content, me)
            || (message.reply_ping && message.reply.as_ref().is_some_and(|reply| reply.author_id == me))
    }

    /// A message from someone else arrived in `room`: counts it as unread unless it is
    /// on screen, and alerts as the settings ask (always for private conversations and
    /// pings).
    pub(crate) fn message_alert(&mut self, room: &str, message: &ChatMessage) {
        if self.window_active && self.chat_room() == Some(room) {
            return;
        }
        let pinged = self.pings_me(message);
        *self.chat.unread.entry(room.to_string()).or_default() += 1;
        if pinged {
            *self.chat.mentions.entry(room.to_string()).or_default() += 1;
        }
        let private = is_private(room);
        if !(private || pinged || self.settings.group_alerts == GROUP_ALERTS_ALL) {
            return;
        }
        crate::sfx::play(crate::sfx::MESSAGE);
        let (title, body) = self.alert_text(room, message);
        if self.window_active {
            if private || pinged {
                self.toast(ToastKind::Info, format!("{title}: {body}"));
            }
            return;
        }
        if self.settings.taskbar_flash {
            crate::notify::flash(self.hwnd);
        }
        if self.settings.desktop_alerts {
            let avatar = message
                .author
                .as_ref()
                .filter(|author| author.avatar_version > 0)
                .map(|author| (author.id.clone(), author.avatar_version));
            let alert = Alert { room: room.to_string(), title, body, avatar };
            self.notifier.show(alert, self.api.clone());
        }
    }

    /// Toast title and text: "Ana", or "Ana (#geral, Filmes)" in a group, and the
    /// message with its mentions spelled out.
    fn alert_text(&self, room: &str, message: &ChatMessage) -> (String, String) {
        let author = self
            .mention_name(&message.author_id)
            .or_else(|| message.author.as_ref().map(|a| a.display_name.clone()))
            .unwrap_or_else(|| "Alguém".into());
        let title = match room.split_once('/') {
            Some((group, channel)) => {
                let channel = self
                    .group_cache
                    .get(group)
                    .or(self.selected.as_ref().filter(|g| g.id == group))
                    .and_then(|g| g.channels.iter().find(|c| c.id == channel))
                    .map(|c| format!("#{}, ", c.name))
                    .unwrap_or_default();
                format!("{author} ({channel}{})", self.group_name(group))
            }
            None => author,
        };
        let text = self.shown_text(&message.content).text;
        let mut body: String = text.trim().chars().take(PREVIEW).collect();
        if text.trim().chars().count() > PREVIEW {
            body.push('…');
        }
        if body.is_empty() {
            body = if message.image.is_some() {
                "Enviou uma imagem".into()
            } else if message.gif.is_some() {
                "Enviou um GIF".into()
            } else {
                "Enviou uma mensagem".into()
            };
        }
        if message.reply_to.is_some() && self.pings_me(message) && !mentions::mentions(&message.content, self.me().unwrap_or_default()) {
            body = format!("Respondeu você: {body}");
        }
        (title, body)
    }

    /// The open chat was seen: its unread count goes, and its toasts leave the
    /// notification center.
    pub(crate) fn mark_read(&mut self, room: &str) {
        self.chat.mentions.remove(room);
        if self.chat.unread.remove(room).is_some() {
            self.notifier.clear(room);
        }
    }

    /// The window came to the front or went to the back.
    pub(crate) fn window_activated(&mut self, active: bool) {
        self.window_active = active;
        if active && let Some(room) = self.chat_room().map(str::to_string) {
            self.mark_read(&room);
        }
    }

    /// What the taskbar badge and the window title count: the unread messages that
    /// alert (private ones, pings, and group ones when all of them alert). Other
    /// unread messages only light a dot.
    pub(crate) fn alert_badge(&self) -> Badge {
        let all = self.settings.group_alerts == GROUP_ALERTS_ALL;
        let mut badge = Badge::default();
        for (room, &unread) in &self.chat.unread {
            let counted = if is_private(room) || all {
                unread
            } else {
                self.chat.mentions.get(room).copied().unwrap_or(0).min(unread)
            };
            badge.count += counted;
            badge.dot |= counted < unread;
        }
        badge
    }

    /// Puts the unread count over the taskbar button and in the window title, like
    /// Discord's "(3) Discord".
    pub(crate) fn sync_taskbar(&mut self, window: &mut Window) {
        let badge = self.alert_badge();
        let shown = if self.settings.taskbar_badge { badge } else { Badge::default() };
        self.taskbar.set(self.hwnd, shown);
        let title = if badge.count > 0 { format!("({}) Telinha", badge.count) } else { "Telinha".to_string() };
        if self.window_title != title {
            window.set_window_title(&title);
            self.window_title = title;
        }
    }

    /// Menus and viewers that would cover the chat a toast opens. Dialogs holding
    /// unsaved work (the profile, a theme being edited) stay.
    fn close_overlays(&mut self) {
        self.close_image_viewer();
        self.chat.menu = None;
        self.chat.picker = None;
        self.profile_card = None;
        if self.group_settings_open {
            self.close_group_settings();
        }
        if self.settings_open && !self.appearance_editor.editing {
            self.close_appearance();
        }
    }

    /// A toast was clicked: brings the window up on its chat.
    pub(crate) fn alert_clicked(&mut self, room: String, window: &mut Window) {
        let (group, channel) = match room.split_once('/') {
            Some((group, channel)) => (group.to_string(), Some(channel.to_string())),
            None => (room.clone(), None),
        };
        let known = self.groups.iter().any(|g| g.id == group) || self.dm_rooms.contains(&group);
        if self.user.is_some() && known {
            self.close_overlays();
            if let Some(channel) = &channel {
                self.chat.text_channel.insert(group.clone(), channel.clone());
            }
            if self.selected.as_ref().map(|g| g.id.as_str()) != Some(group.as_str()) {
                self.select_group(group.clone());
            }
            match channel {
                Some(channel) if self.selected.as_ref().is_some_and(|g| g.channels.iter().any(|c| c.id == channel)) => {
                    self.open_channel(&channel)
                }
                Some(_) => {
                    // The channel list is still on its way: the remembered channel opens.
                    self.chat.stage_view = false;
                    self.chat_room_changed();
                }
                None if self.chat.dm_hidden => self.toggle_dm_chat(),
                None => {}
            }
        }
        window.activate_window();
    }
}
