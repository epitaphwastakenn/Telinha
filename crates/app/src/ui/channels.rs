//! Channels and roles, like Discord: a group has text channels (each with its own
//! chat) and stream channels (each with its own stage). The owner and admins create
//! and rename them, create roles on top of the built-in Admin, and choose which roles
//! may talk in a channel (send messages, or share the screen on a stage).

use crate::ui::anim::{ease_out_back, ease_out_cubic};
use crate::ui::icons::{self, icon, line, line_icon};
use crate::ui::theme::{FONT, FONT_SM, Palette, rad, readable_name, ts, with_alpha};
use crate::ui::toast::ToastKind;
use crate::ui::widgets::{Tone, btn, elevation, section, segmented, tip, tip_owned};
use crate::{Field, Message, SealScreenApp};
use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, relative, rgb};
use sealscreen_cloud::{Channel, Group, Role, StreamInfo};
use std::collections::HashMap;
use std::thread;

pub const CHANNEL_NAME_MAX: usize = 32;
pub const ROLE_NAME_MAX: usize = 24;

/// Colors offered for roles.
pub const ROLE_COLORS: [u32; 10] = [
    0x1ABC9C, 0x2ECC71, 0x3498DB, 0x9B59B6, 0xE91E63, 0xF1C40F, 0xE67E22, 0xE74C3C, 0x95A5A6, 0x607D8B,
];

#[derive(Clone, Copy, PartialEq, Default)]
pub enum SettingsTab {
    #[default]
    Overview,
    Roles,
}

/// The dialog that creates a channel or edits one.
pub struct ChannelEditor {
    pub group_id: String,
    /// The channel being edited; None while creating one.
    pub channel_id: Option<String>,
    pub stream: bool,
    pub restricted: bool,
    pub roles: Vec<String>,
    pub delete_armed: bool,
    pub anim: f32,
}

/// The role form in group settings: a new role, or the one being edited.
#[derive(Default)]
pub struct RoleEditor {
    pub editing: Option<String>,
    pub color: Option<u32>,
    pub delete_armed: Option<String>,
}

/// Channels of one kind, in sidebar order.
pub fn channels_of(group: &Group, stream: bool) -> Vec<&Channel> {
    let mut list: Vec<&Channel> = group.channels.iter().filter(|c| c.is_stream() == stream).collect();
    list.sort_by_key(|c| c.position);
    list
}

/// Roles in the order they were created.
pub fn roles_of(group: &Group) -> Vec<&Role> {
    let mut list: Vec<&Role> = group.roles.iter().collect();
    list.sort_by_key(|r| r.position);
    list
}

/// Stream channel a stream is live in; streams from apps before channels existed
/// belong to the first one.
pub fn stream_channel_of(group: &Group, stream: &StreamInfo) -> Option<String> {
    stream
        .channel_id
        .clone()
        .or_else(|| channels_of(group, true).first().map(|c| c.id.clone()))
}

/// Spaces collapsed like the server does.
pub fn clean_name(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn check_box(on: bool, p: Palette) -> gpui::Div {
    div()
        .size(px(18.))
        .flex_shrink_0()
        .rounded(rad(5.))
        .border_2()
        .border_color(rgb(if on { p.accent } else { p.muted }))
        .when(on, |d| d.bg(rgb(p.accent)))
        .flex()
        .items_center()
        .justify_center()
        .when(on, |d| d.child(line_icon(line::CHECK, 12., readable_name(0xFFFFFF, p.accent))))
}

/// Round role color (a ring when the role has none).
pub fn role_dot(color: Option<u32>, size: f32, p: Palette) -> gpui::Div {
    let dot = div().size(px(size)).flex_shrink_0().rounded_full();
    match color {
        Some(color) => dot.bg(rgb(color)),
        None => dot.border_2().border_color(rgb(p.muted)),
    }
}

impl SealScreenApp {
    /// Applies a change to a group wherever a copy of it lives.
    fn edit_group(&mut self, group_id: &str, mut edit: impl FnMut(&mut Group)) {
        if let Some(group) = self.group_cache.get_mut(group_id) {
            edit(group);
        }
        if let Some(group) = self.selected.as_mut().filter(|g| g.id == group_id) {
            edit(group);
        }
    }

    fn group_by_id(&self, group_id: &str) -> Option<&Group> {
        self.selected
            .as_ref()
            .filter(|g| g.id == group_id)
            .or_else(|| self.group_cache.get(group_id))
    }

    /// The owner or an admin of the open group (private conversations have neither).
    pub(crate) fn is_manager(&self) -> bool {
        self.selected.as_ref().is_some_and(|g| !g.is_dm()) && self.my_role().is_some_and(|r| r != "member")
    }

    /// The open group's text channel: the last one opened, else the first.
    pub(crate) fn current_text_channel(&self) -> Option<&Channel> {
        let group = self.selected.as_ref().filter(|g| !g.is_dm())?;
        let list = channels_of(group, false);
        let remembered = self.chat.text_channel.get(&group.id);
        list.iter().find(|c| Some(&c.id) == remembered).or(list.first()).copied()
    }

    /// Id of the open group's stage channel (also before its channel list arrives,
    /// when a live stream already told which one to open).
    pub(crate) fn stage_channel_id(&self) -> Option<String> {
        let group = self.selected.as_ref().filter(|g| !g.is_dm())?;
        let remembered = self.chat.stream_channel.get(&group.id);
        let list = channels_of(group, true);
        if list.is_empty() {
            return remembered.cloned();
        }
        remembered
            .filter(|id| list.iter().any(|c| &c.id == *id))
            .cloned()
            .or_else(|| list.first().map(|c| c.id.clone()))
    }

    pub(crate) fn current_stream_channel(&self) -> Option<&Channel> {
        let id = self.stage_channel_id()?;
        self.selected.as_ref()?.channels.iter().find(|c| c.id == id)
    }

    /// Key of the open chat: a private conversation (`group`) or a group's text
    /// channel (`group/channel`), as the API client expects.
    pub(crate) fn open_chat_key(&self) -> Option<String> {
        let group = self.selected.as_ref()?;
        if group.is_dm() {
            return Some(group.id.clone());
        }
        self.current_text_channel().map(|c| format!("{}/{}", group.id, c.id))
    }

    /// Name of the stream channel `user_id` is live in, for "Grupo · canal" labels.
    pub(crate) fn stream_place(&self, group_id: &str, user_id: &str) -> Option<String> {
        let group = self.group_by_id(group_id)?;
        let stream = self.room_streams.get(group_id)?.iter().find(|s| s.user_id == user_id)?;
        let channel = stream_channel_of(group, stream)?;
        group.channels.iter().find(|c| c.id == channel).map(|c| c.name.clone())
    }

    /// Everyone talks in an open channel; in a restricted one, the owner, admins and
    /// whoever has one of its roles.
    pub(crate) fn can_talk(&self, channel: &Channel) -> bool {
        if !channel.restricted {
            return true;
        }
        self.selected
            .as_ref()
            .and_then(|g| g.members.iter().find(|m| Some(m.id.as_str()) == self.me()))
            .is_some_and(|me| me.role != "member" || me.roles.iter().any(|r| channel.roles.contains(r)))
    }

    /// Whether the open chat takes your messages.
    pub(crate) fn chat_writable(&self) -> bool {
        self.current_text_channel().is_none_or(|c| self.can_talk(c))
    }

    /// Unread messages in all of a group's text channels, for the rail.
    pub(crate) fn group_unread(&self, group_id: &str) -> u32 {
        let prefix = format!("{group_id}/");
        self.chat
            .unread
            .iter()
            .filter(|(key, _)| key.as_str() == group_id || key.starts_with(&prefix))
            .map(|(_, n)| *n)
            .sum()
    }

    /// Unread mentions and replies to you in a group's text channels, for the rail.
    pub(crate) fn group_mentions(&self, group_id: &str) -> u32 {
        let prefix = format!("{group_id}/");
        self.chat
            .mentions
            .iter()
            .filter(|(key, _)| key.starts_with(&prefix))
            .map(|(_, n)| *n)
            .sum()
    }

    /// Opens a channel of the open group: a text channel's chat or a stream channel's stage.
    pub(crate) fn open_channel(&mut self, channel_id: &str) {
        let Some(group) = self.selected.as_ref() else { return };
        let Some(channel) = group.channels.iter().find(|c| c.id == channel_id) else { return };
        let (group_id, stream) = (group.id.clone(), channel.is_stream());
        let memory = if stream { &mut self.chat.stream_channel } else { &mut self.chat.text_channel };
        memory.insert(group_id, channel_id.to_string());
        self.chat.stage_view = stream;
        self.chat.picker = None;
        self.chat.stick = true;
        self.stream_menu = None;
        self.refresh_streams();
        self.chat_room_changed();
        self.update_watch_visibility();
    }

    /// Opens the stage where `user_id` is live (in the open group).
    pub(crate) fn show_stream_channel(&mut self, user_id: &str) {
        let Some(group) = self.selected.as_ref().filter(|g| !g.is_dm()) else { return };
        let channel = self
            .room_streams
            .get(&group.id)
            .and_then(|streams| streams.iter().find(|s| s.user_id == user_id))
            .and_then(|stream| stream_channel_of(group, stream));
        match channel {
            Some(channel) if group.channels.iter().any(|c| c.id == channel) => self.open_channel(&channel),
            Some(channel) => {
                // The channel list has not arrived yet: remember it for when it does.
                let group_id = group.id.clone();
                self.chat.stream_channel.insert(group_id, channel);
                self.show_stage(true);
                self.refresh_streams();
            }
            None => self.show_stage(true),
        }
    }

    /// Streams on the open stage: in a group, only the open stream channel's.
    pub(crate) fn refresh_streams(&mut self) {
        let Some(group) = self.selected.as_ref() else {
            self.streams.clear();
            return;
        };
        let all = self.room_streams.get(&group.id).cloned().unwrap_or_default();
        let streams = match self.stage_channel_id() {
            Some(stage) if !group.is_dm() => all
                .into_iter()
                .filter(|s| stream_channel_of(group, s).is_none_or(|c| c == stage))
                .collect(),
            _ => all,
        };
        self.streams = streams;
    }

    /// `channels.updated`: the group's new channel list.
    pub(crate) fn apply_channels(&mut self, group_id: &str, channels: Vec<Channel>) {
        self.edit_group(group_id, |group| group.channels = channels.clone());
        self.channels_changed(group_id);
    }

    /// `roles.updated`: roles, who has them and the channels that list them.
    pub(crate) fn apply_roles(
        &mut self,
        group_id: &str,
        roles: Option<Vec<Role>>,
        member_roles: Option<HashMap<String, Vec<String>>>,
        channels: Option<Vec<Channel>>,
    ) {
        self.edit_group(group_id, |group| {
            if let Some(roles) = &roles {
                group.roles = roles.clone();
            }
            if let Some(assigned) = &member_roles {
                for member in &mut group.members {
                    member.roles = assigned.get(&member.id).cloned().unwrap_or_default();
                }
            }
            if let Some(channels) = &channels {
                group.channels = channels.clone();
            }
        });
        if self
            .role_editor
            .editing
            .as_ref()
            .is_some_and(|id| !self.group_by_id(group_id).is_some_and(|g| g.roles.iter().any(|r| &r.id == id)))
        {
            self.cancel_role_edit();
        }
        self.channels_changed(group_id);
    }

    /// After a group's channels changed: its stage, its chat and open dialogs follow.
    fn channels_changed(&mut self, group_id: &str) {
        if self.selected.as_ref().is_some_and(|g| g.id == group_id) {
            self.refresh_streams();
            if self.sync_chat_room() && self.active_field == Field::Chat {
                self.set_field(self.idle_field());
            }
            self.update_watch_visibility();
        }
        let gone = self.channel_editor.as_ref().is_some_and(|editor| {
            editor.group_id == group_id
                && editor.channel_id.as_ref().is_some_and(|id| {
                    !self.group_by_id(group_id).is_some_and(|g| g.channels.iter().any(|c| &c.id == id))
                })
        });
        if gone {
            self.close_channel_editor();
        }
    }

    // ------------------------------------------------------------ channel dialog

    pub(crate) fn open_channel_editor(&mut self, stream: bool, channel_id: Option<String>) {
        let Some(group) = self.selected.as_ref().filter(|g| !g.is_dm()) else { return };
        let channel = channel_id
            .as_ref()
            .and_then(|id| group.channels.iter().find(|c| &c.id == id));
        self.channel_name = channel.map(|c| c.name.clone()).unwrap_or_default();
        self.channel_editor = Some(ChannelEditor {
            group_id: group.id.clone(),
            stream: channel.map_or(stream, Channel::is_stream),
            restricted: channel.is_some_and(|c| c.restricted),
            roles: channel.map(|c| c.roles.clone()).unwrap_or_default(),
            channel_id: channel.map(|c| c.id.clone()),
            delete_armed: false,
            anim: 0.,
        });
        self.profile_card = None;
        self.member_menu = None;
        self.set_field(Field::ChannelName);
        self.select_all();
    }

    pub(crate) fn close_channel_editor(&mut self) {
        self.channel_editor = None;
        self.set_field(self.idle_field());
    }

    pub(crate) fn save_channel(&mut self) {
        let Some(editor) = &self.channel_editor else { return };
        let name = clean_name(&self.channel_name);
        if name.is_empty() {
            return;
        }
        let (group_id, stream, restricted) = (editor.group_id.clone(), editor.stream, editor.restricted);
        let roles = if restricted { editor.roles.clone() } else { Vec::new() };
        match editor.channel_id.clone() {
            Some(channel_id) => {
                // The room event brings the change to everyone; show it here right away.
                let (n, r) = (name.clone(), roles.clone());
                self.edit_group(&group_id, |group| {
                    if let Some(channel) = group.channels.iter_mut().find(|c| c.id == channel_id) {
                        channel.name = n.clone();
                        channel.restricted = restricted;
                        channel.roles = r.clone();
                    }
                });
                self.group_action(String::new(), move |api| {
                    api.update_channel(&group_id, &channel_id, &name, restricted, &roles)
                });
            }
            None => {
                let (api, tx) = (self.api.clone(), self.tx.clone());
                thread::spawn(move || {
                    let kind = if stream { "stream" } else { "text" };
                    let result = api
                        .create_channel(&group_id, kind, &name, restricted, &roles)
                        .map_err(|e| crate::ui::friends::friendly(e.to_string()));
                    let _ = tx.send(Message::ChannelCreated(group_id, result));
                });
            }
        }
        self.close_channel_editor();
    }

    pub(crate) fn channel_created(&mut self, group_id: String, result: Result<Channel, String>) {
        match result {
            Ok(channel) => {
                let id = channel.id.clone();
                self.edit_group(&group_id, |group| {
                    if !group.channels.iter().any(|c| c.id == channel.id) {
                        group.channels.push(channel.clone());
                    }
                });
                if self.selected.as_ref().is_some_and(|g| g.id == group_id) {
                    self.open_channel(&id);
                }
            }
            Err(error) => self.toast(ToastKind::Error, error),
        }
    }

    fn delete_edited_channel(&mut self) {
        let Some(editor) = self.channel_editor.as_mut() else { return };
        if !editor.delete_armed {
            editor.delete_armed = true;
            return;
        }
        let (group_id, Some(channel_id)) = (editor.group_id.clone(), editor.channel_id.clone()) else { return };
        let name = self.channel_name.clone();
        self.close_channel_editor();
        self.group_action(format!("Canal \"{}\" excluído.", clean_name(&name)), move |api| {
            api.delete_channel(&group_id, &channel_id)
        });
    }

    pub(crate) fn channel_editor_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.channel_editor.as_ref().unwrap();
        let group = self.group_by_id(&editor.group_id);
        let roles: Vec<&Role> = group.map(roles_of).unwrap_or_default();
        let original = editor
            .channel_id
            .as_ref()
            .and_then(|id| group.and_then(|g| g.channels.iter().find(|c| &c.id == id)));
        let anim = editor.anim;
        let name = clean_name(&self.channel_name);
        let allowed = if editor.restricted { editor.roles.clone() } else { Vec::new() };
        let changed = !name.is_empty()
            && original.is_none_or(|c| {
                c.name != name || c.restricted != editor.restricted || (editor.restricted && c.roles != allowed)
            });
        let title = match (original.is_some(), editor.stream) {
            (true, _) => "Configurações do canal",
            (false, false) => "Criar canal de texto",
            (false, true) => "Criar canal de transmissão",
        };
        let glyph = if editor.stream { line::STAGE } else { line::HASH };
        let mut who = div().flex().flex_col().gap_2().child(section(
            if editor.stream { "QUEM PODE TRANSMITIR AQUI" } else { "QUEM PODE MANDAR MENSAGENS AQUI" },
            p,
        ));
        who = who.child(segmented(
            "channel-who",
            &["Todos", "Só alguns cargos"],
            usize::from(editor.restricted),
            p,
            cx,
            |this, i| {
                if let Some(editor) = this.channel_editor.as_mut() {
                    editor.restricted = i == 1;
                }
            },
        ));
        if editor.restricted {
            let row = |id: SharedString| {
                div()
                    .id(id)
                    .h(px(38.))
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_3()
                    .rounded(rad(8.))
                    .text_size(ts(FONT))
            };
            let mut list = div()
                .id("channel-roles")
                .max_h(px(220.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    row("channel-role-admin".into())
                        .opacity(0.75)
                        .child(check_box(true, p))
                        .child(line_icon(line::SHIELD, 15., p.accent))
                        .child(div().flex_1().child("Dono e Admin"))
                        .child(div().text_size(ts(11.)).text_color(rgb(p.muted)).child("sempre podem")),
                );
            for role in &roles {
                let on = editor.roles.contains(&role.id);
                let id = role.id.clone();
                list = list.child(
                    row(SharedString::from(format!("channel-role-{}", role.id)))
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.hover()))
                        .child(check_box(on, p))
                        .child(role_dot(role.color, 12., p))
                        .child(div().flex_1().min_w(px(0.)).truncate().child(role.name.clone()))
                        .on_click(cx.listener(move |this, _, _, _| {
                            if let Some(editor) = this.channel_editor.as_mut() {
                                if !editor.roles.contains(&id) {
                                    editor.roles.push(id.clone());
                                } else {
                                    editor.roles.retain(|r| *r != id);
                                }
                            }
                        })),
                );
            }
            who = who.child(list);
            if roles.is_empty() {
                who = who.child(
                    div()
                        .p_3()
                        .rounded(rad(10.))
                        .bg(with_alpha(p.accent, 0.08))
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .text_size(ts(FONT_SM))
                                .text_color(rgb(p.text))
                                .child("Este grupo ainda não tem cargos além de Admin. Crie cargos para escolher quem mais pode falar aqui."),
                        )
                        .child(
                            btn("channel-make-roles", None, "Criar cargos", p, Tone::Secondary)
                                .h(px(30.))
                                .on_click(cx.listener(|this, _, _, _| {
                                    this.close_channel_editor();
                                    this.open_group_settings();
                                    this.set_settings_tab(SettingsTab::Roles);
                                })),
                        ),
                );
            }
        }
        who = who.child(div().text_size(ts(FONT_SM)).text_color(rgb(p.muted)).child(match (editor.stream, editor.restricted) {
            (false, false) => "Todo mundo do grupo pode ler e mandar mensagens.",
            (false, true) => "Todo mundo lê; só quem estiver marcado manda mensagens.",
            (true, false) => "Todo mundo do grupo pode assistir e compartilhar a tela.",
            (true, true) => "Todo mundo assiste; só quem estiver marcado compartilha a tela.",
        }));
        let armed = editor.delete_armed;
        let modal = div()
            .id("channel-editor")
            .w(px(480.))
            .max_w(relative(0.94))
            .p_6()
            .rounded(rad(18.))
            .bg(with_alpha(p.panel, 0.99))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(1.2))
            .opacity(ease_out_cubic(anim))
            .mt(px((1. - ease_out_back(anim)) * 20.))
            .text_color(rgb(p.text))
            .flex()
            .flex_col()
            .gap_5()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .size(px(36.))
                            .rounded(rad(10.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(p.hover())
                            .child(line_icon(glyph, 19., p.accent)),
                    )
                    .child(div().flex_1().text_size(ts(20.)).font_weight(FontWeight::BOLD).child(title))
                    .child(
                        div()
                            .id("channel-editor-close")
                            .size(px(32.))
                            .rounded(rad(9.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .text_color(rgb(p.muted))
                            .hover(move |s| s.bg(p.hover()).text_color(rgb(p.text)))
                            .child(icon(icons::CLOSE, 12.))
                            .on_click(cx.listener(|this, _, _, _| this.close_channel_editor())),
                    ),
            )
            .child(self.field_input("channel-name", Field::ChannelName, "NOME DO CANAL", false, p, cx))
            .child(who)
            .when(original.is_some(), |d| {
                d.child(
                    div()
                        .p_3()
                        .rounded(rad(12.))
                        .border_1()
                        .border_color(with_alpha(p.danger, 0.4))
                        .bg(with_alpha(p.danger, 0.06))
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            // Wraps beside the button instead of pushing it out of the dialog.
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_size(ts(FONT_SM))
                                .text_color(rgb(if armed { p.danger } else { p.muted }))
                                .child(match (editor.stream, armed) {
                                    (false, false) => "Excluir o canal apaga todas as mensagens dele.",
                                    (true, false) => "Excluir o canal tira o palco da lista. Quem estiver transmitindo nele precisa parar antes.",
                                    (_, true) => "Tem certeza? Isso não pode ser desfeito.",
                                }),
                        )
                        .child(
                            btn(
                                "channel-delete",
                                Some(icons::DELETE),
                                if armed { "Excluir de vez" } else { "Excluir canal" },
                                p,
                                if armed { Tone::Danger } else { Tone::Secondary },
                            )
                            .h(px(32.))
                            .on_click(cx.listener(|this, _, _, _| this.delete_edited_channel())),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        btn("channel-cancel", None, "Cancelar", p, Tone::Secondary)
                            .on_click(cx.listener(|this, _, _, _| this.close_channel_editor())),
                    )
                    .child(
                        btn(
                            "channel-save",
                            Some(icons::CHECK),
                            if original.is_some() { "Salvar" } else { "Criar canal" },
                            p,
                            Tone::Primary,
                        )
                        .opacity(if changed { 1. } else { 0.4 })
                        .when(changed, |d| d.on_click(cx.listener(|this, _, _, _| this.save_channel()))),
                    ),
            );
        div()
            .id("channel-editor-backdrop")
            .absolute()
            .top(px(40.))
            .left_0()
            .right_0()
            .bottom_0()
            .occlude()
            .bg(with_alpha(0, 0.45 * anim))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _, _| this.close_channel_editor()))
            .child(modal)
    }

    // ------------------------------------------------------------ roles

    pub(crate) fn set_settings_tab(&mut self, tab: SettingsTab) {
        self.group_settings_tab = tab;
        self.group_delete_confirm = false;
        self.role_editor.delete_armed = None;
        self.set_field(match tab {
            SettingsTab::Overview => Field::GroupRename,
            SettingsTab::Roles => Field::RoleName,
        });
    }

    pub(crate) fn edit_role(&mut self, role_id: &str) {
        let Some(role) = self.selected.as_ref().and_then(|g| g.roles.iter().find(|r| r.id == role_id)) else {
            return;
        };
        self.role_name = role.name.clone();
        self.role_editor.color = role.color;
        self.role_editor.editing = Some(role.id.clone());
        self.role_editor.delete_armed = None;
        self.set_field(Field::RoleName);
    }

    pub(crate) fn cancel_role_edit(&mut self) {
        self.role_editor.editing = None;
        self.role_editor.color = None;
        self.role_name.clear();
        if self.active_field == Field::RoleName {
            self.set_field(Field::RoleName);
        }
    }

    pub(crate) fn save_role(&mut self) {
        let name = clean_name(&self.role_name);
        let Some(group_id) = self.selected.as_ref().map(|g| g.id.clone()) else { return };
        if name.is_empty() {
            return;
        }
        if ["admin", "dono"].contains(&name.to_lowercase().as_str()) {
            self.toast(ToastKind::Error, format!("\"{name}\" já é um cargo do grupo."));
            return;
        }
        let color = self.role_editor.color;
        match self.role_editor.editing.clone() {
            Some(role_id) => {
                let (n, id) = (name.clone(), role_id.clone());
                self.edit_group(&group_id, |group| {
                    if let Some(role) = group.roles.iter_mut().find(|r| r.id == id) {
                        role.name = n.clone();
                        role.color = color;
                    }
                });
                self.group_action(String::new(), move |api| api.update_role(&group_id, &role_id, &name, color));
            }
            None => {
                self.group_action(format!("Cargo \"{name}\" criado."), move |api| {
                    api.create_role(&group_id, &name, color)
                });
            }
        }
        self.cancel_role_edit();
    }

    fn delete_role(&mut self, role_id: String) {
        if self.role_editor.delete_armed.as_deref() != Some(role_id.as_str()) {
            self.role_editor.delete_armed = Some(role_id);
            return;
        }
        let Some(group) = self.selected.as_ref() else { return };
        let group_id = group.id.clone();
        let name = group.roles.iter().find(|r| r.id == role_id).map(|r| r.name.clone()).unwrap_or_default();
        self.role_editor.delete_armed = None;
        if self.role_editor.editing.as_deref() == Some(role_id.as_str()) {
            self.cancel_role_edit();
        }
        let id = role_id.clone();
        self.edit_group(&group_id, |group| {
            group.roles.retain(|r| r.id != id);
            for member in &mut group.members {
                member.roles.retain(|r| *r != id);
            }
            for channel in &mut group.channels {
                channel.roles.retain(|r| *r != id);
            }
        });
        self.group_action(format!("Cargo \"{name}\" excluído."), move |api| api.delete_role(&group_id, &role_id));
    }

    /// Gives or takes a custom role (member menu).
    pub(crate) fn toggle_member_role(&mut self, user_id: &str, role_id: &str) {
        let Some(group) = self.selected.as_ref() else { return };
        let group_id = group.id.clone();
        let Some(mut roles) = group.members.iter().find(|m| m.id == user_id).map(|m| m.roles.clone()) else {
            return;
        };
        if roles.iter().any(|r| r == role_id) {
            roles.retain(|r| r != role_id);
        } else {
            roles.push(role_id.to_string());
        }
        let (uid, list) = (user_id.to_string(), roles.clone());
        self.edit_group(&group_id, |group| {
            if let Some(member) = group.members.iter_mut().find(|m| m.id == uid) {
                member.roles = list.clone();
            }
        });
        self.group_action(String::new(), move |api| api.set_member_roles(&group_id, &uid, &roles));
    }

    /// Custom roles of a member, as (name, color) in role order.
    pub(crate) fn member_role_tags(&self, group: &Group, roles: &[String]) -> Vec<(String, Option<u32>)> {
        roles_of(group)
            .into_iter()
            .filter(|r| roles.contains(&r.id))
            .map(|r| (r.name.clone(), r.color))
            .collect()
    }

    /// "Cargos" tab of the group settings.
    pub(crate) fn roles_tab(&self, group: &Group, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let admins = group.members.iter().filter(|m| m.role == "admin").count();
        let people = |n: usize| match n {
            0 => "ninguém".to_string(),
            1 => "1 pessoa".to_string(),
            n => format!("{n} pessoas"),
        };
        let row = |id: SharedString| {
            div()
                .id(id)
                .min_h(px(50.))
                .px_3()
                .py_2()
                .flex()
                .items_center()
                .gap_3()
                .rounded(rad(10.))
                .bg(gpui::rgba(p.glass_elevated))
                .border_1()
                .border_color(gpui::rgba(p.glass_border))
        };
        let mut list = div()
            .id("roles-list")
            .max_h(px(380.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                row("role-admin".into())
                    .child(line_icon(line::SHIELD, 18., p.accent))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Admin"))
                                    .child(
                                        div()
                                            .px(px(6.))
                                            .rounded(rad(4.))
                                            .bg(with_alpha(p.accent, 0.14))
                                            .text_size(ts(10.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.accent))
                                            .child("CARGO BASE"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(ts(FONT_SM))
                                    .text_color(rgb(p.muted))
                                    .child("Gerencia o grupo, os canais e os cargos. Fala e transmite em qualquer canal."),
                            ),
                    )
                    .child(div().text_size(ts(FONT_SM)).text_color(rgb(p.muted)).child(people(admins))),
            );
        for role in roles_of(group) {
            let count = group.members.iter().filter(|m| m.roles.contains(&role.id)).count();
            let editing = self.role_editor.editing.as_deref() == Some(role.id.as_str());
            let armed = self.role_editor.delete_armed.as_deref() == Some(role.id.as_str());
            let (edit_id, delete_id) = (role.id.clone(), role.id.clone());
            let action = |id: String, glyph: &'static str, color: u32| {
                div()
                    .id(SharedString::from(id))
                    .size(px(30.))
                    .rounded(rad(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.hover()))
                    .child(line_icon(glyph, 15., color))
            };
            list = list.child(
                row(SharedString::from(format!("role-{}", role.id)))
                    .when(editing, |d| d.border_color(with_alpha(p.accent, 0.6)))
                    .child(role_dot(role.color, 14., p))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(role.color.map_or(p.text, |c| readable_name(c, p.panel))))
                                    .truncate()
                                    .child(role.name.clone()),
                            )
                            .child(div().text_size(ts(FONT_SM)).text_color(rgb(p.muted)).child(people(count))),
                    )
                    .child(
                        action(format!("role-edit-{}", role.id), line::PENCIL, p.muted)
                            .tooltip(tip("Editar", p))
                            .on_click(cx.listener(move |this, _, _, _| this.edit_role(&edit_id))),
                    )
                    .child(
                        action(format!("role-delete-{}", role.id), line::TRASH, p.danger)
                            .when(armed, |d| d.bg(with_alpha(p.danger, 0.2)))
                            .tooltip(tip(if armed { "Clique de novo para excluir" } else { "Excluir cargo" }, p))
                            .on_click(cx.listener(move |this, _, _, _| this.delete_role(delete_id.clone()))),
                    ),
            );
        }
        let editing = self.role_editor.editing.is_some();
        let name = clean_name(&self.role_name);
        let color = self.role_editor.color;
        let swatch = |id: String, value: Option<u32>| {
            let on = color == value;
            div()
                .id(SharedString::from(id))
                .size(px(26.))
                .flex_shrink_0()
                .rounded_full()
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .border_2()
                .border_color(if on { rgb(p.text) } else { gpui::rgba(0) })
                .child(role_dot(value, 18., p))
                .on_click(cx.listener(move |this, _, _, _| this.role_editor.color = value))
        };
        let mut swatches = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .child(swatch("role-color-none".into(), None).tooltip(tip("Sem cor", p)));
        for (i, value) in ROLE_COLORS.iter().enumerate() {
            swatches = swatches.child(swatch(format!("role-color-{i}"), Some(*value)));
        }
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(list)
            .child(
                div()
                    .p_4()
                    .rounded(rad(12.))
                    .bg(with_alpha(p.base, 0.35))
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(section(if editing { "EDITAR CARGO" } else { "NOVO CARGO" }, p))
                    .child(self.field_input("role-name", Field::RoleName, "", false, p, cx))
                    .child(swatches)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w(px(0.))
                                    .when(!name.is_empty(), |d| {
                                        d.child(role_dot(color, 10., p)).child(
                                            div()
                                                .text_size(ts(FONT_SM))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(color.map_or(p.text, |c| readable_name(c, p.panel))))
                                                .truncate()
                                                .child(name.clone()),
                                        )
                                    }),
                            )
                            .when(editing, |d| {
                                d.child(
                                    btn("role-cancel", None, "Cancelar", p, Tone::Secondary)
                                        .h(px(32.))
                                        .on_click(cx.listener(|this, _, _, _| this.cancel_role_edit())),
                                )
                            })
                            .child(
                                btn(
                                    "role-save",
                                    Some(if editing { icons::CHECK } else { icons::ADD }),
                                    if editing { "Salvar" } else { "Criar cargo" },
                                    p,
                                    Tone::Primary,
                                )
                                .h(px(32.))
                                .opacity(if name.is_empty() { 0.4 } else { 1. })
                                .when(!name.is_empty(), |d| d.on_click(cx.listener(|this, _, _, _| this.save_role()))),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(ts(FONT_SM))
                    .text_color(rgb(p.muted))
                    .child("Para dar um cargo a alguém, clique com o botão direito na pessoa em Pessoas. Para escolher quem fala em um canal, use a engrenagem ao lado do nome dele."),
            )
    }

    /// Tooltip for a channel that only some roles may talk in.
    pub(crate) fn restricted_tip(channel: &Channel, p: Palette) -> impl Fn(&mut gpui::Window, &mut gpui::App) -> gpui::AnyView + 'static {
        tip_owned(
            if channel.is_stream() {
                "Só alguns cargos podem transmitir aqui".to_string()
            } else {
                "Só alguns cargos podem mandar mensagens aqui".to_string()
            },
            p,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(id: &str, kind: &str, position: i64) -> Channel {
        Channel { id: id.into(), kind: kind.into(), name: id.into(), position, restricted: false, roles: Vec::new() }
    }

    fn group(channels: Vec<Channel>) -> Group {
        Group {
            id: "g".into(),
            name: "Filmes".into(),
            owner_id: "u".into(),
            icon_version: 0,
            kind: "group".into(),
            members: Vec::new(),
            channels,
            roles: Vec::new(),
        }
    }

    #[test]
    fn channels_keep_their_order_and_kind() {
        let g = group(vec![
            channel("palco", "stream", 0),
            channel("avisos", "text", 1),
            channel("chat", "text", 0),
            channel("cinema", "stream", 1),
        ]);
        let names = |stream| channels_of(&g, stream).iter().map(|c| c.id.clone()).collect::<Vec<_>>();
        assert_eq!(names(false), ["chat", "avisos"]);
        assert_eq!(names(true), ["palco", "cinema"]);
    }

    #[test]
    fn streams_without_a_channel_go_to_the_first_stage() {
        let g = group(vec![channel("cinema", "stream", 1), channel("palco", "stream", 0)]);
        let mut stream: StreamInfo = serde_json::from_str(r#"{"user_id":"u","display_name":"Ana"}"#).unwrap();
        assert_eq!(stream_channel_of(&g, &stream).as_deref(), Some("palco"));
        stream.channel_id = Some("cinema".into());
        assert_eq!(stream_channel_of(&g, &stream).as_deref(), Some("cinema"));
        assert_eq!(stream_channel_of(&group(Vec::new()), &StreamInfo { channel_id: None, ..stream }), None);
    }

    #[test]
    fn names_are_cleaned_like_the_server() {
        assert_eq!(clean_name("  avisos   gerais "), "avisos gerais");
        assert_eq!(clean_name("   "), "");
    }
}
