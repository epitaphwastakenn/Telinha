//! The column between the group rail and the content, like Discord's channel list:
//! on Home it lists friends' private conversations; in a group, its text channels and
//! its stream channels with who is live on each. Your own profile and the live-stream
//! status sit at the bottom.

use crate::ui::anim::pulse;
use crate::ui::decorations::status_avatar;
use crate::ui::fonts::styled_name;
use crate::ui::friends::{FriendsTab, Presence, badge};
use crate::ui::icons::{self, line, line_icon};
use crate::ui::theme::{FONT, FONT_SM, Palette, dn, rad, ts, with_alpha};
use crate::ui::widgets::{avatar, glow, tip, tip_keys, tip_owned};
use crate::{Field, SealScreenApp};
use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, rgb};

/// Draggable edge shared by the sidebar and the members panel.
pub(crate) fn resize_handle(
    id: &'static str,
    right_edge: bool,
    active: bool,
    p: Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .absolute()
        .top_0()
        .bottom_0()
        .when(right_edge, |d| d.right(px(-4.)))
        .when(!right_edge, |d| d.left(px(-4.)))
        .w(px(8.))
        .cursor_col_resize()
        .flex()
        .justify_center()
        .group("resize")
        .child(
            div()
                .w(px(2.))
                .h_full()
                .rounded_full()
                .when(active, |d| d.bg(rgb(p.accent)).shadow(glow(p.accent, 0.6, 8.)))
                .group_hover("resize", move |s| s.bg(with_alpha(p.accent, 0.7))),
        )
}

/// A row in the column: icon, label and optional trailing elements.
fn nav_item(
    id: impl Into<SharedString>,
    glyph: &'static str,
    label: impl Into<SharedString>,
    on: bool,
    p: Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .h(dn(40.))
        .flex_shrink_0()
        .px(px(10.))
        .rounded(rad(6.))
        .flex()
        .items_center()
        .gap(px(12.))
        .cursor_pointer()
        .text_size(ts(FONT + 1.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(if on { p.text } else { p.muted }))
        .when(on, |d| d.bg(p.active()))
        .when(!on, move |d| d.hover(move |s| s.bg(p.hover()).text_color(rgb(p.text))))
        .child(line_icon(glyph, 20., if on { p.text } else { p.muted }))
        .child(div().flex_1().min_w(px(0.)).truncate().child(label.into()))
}

fn section(label: impl Into<SharedString>, p: Palette) -> gpui::Div {
    div()
        .pt(px(16.))
        .pb(px(4.))
        .px(px(8.))
        .flex()
        .items_center()
        .text_size(ts(11.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(p.muted))
        .child(div().flex_1().child(label.into()))
}

impl SealScreenApp {
    /// Width of the channel column (it resizes but never collapses).
    pub(crate) fn sidebar_shown_width(&self) -> f32 {
        self.layout.sidebar
    }

    pub(crate) fn sidebar(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let handle = resize_handle("sidebar-resize", true, self.resizing_sidebar, p)
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.resizing_sidebar = true;
                    cx.notify();
                }),
            )
            .on_click(cx.listener(|this, event: &gpui::ClickEvent, _, _| {
                if event.click_count() >= 2 {
                    this.sidebar_width = 260.;
                    this.settings.sidebar_width = 260.;
                    this.settings.save();
                }
            }));
        let (header, body) = if self.home {
            (self.home_header(p, cx), self.home_channels(p, cx))
        } else {
            (self.group_header_bar(p, cx), self.group_channels(p, cx))
        };
        div()
            .relative()
            .h_full()
            .flex_shrink_0()
            .w(px(self.sidebar_shown_width()))
            .flex()
            .flex_col()
            // The background is painted by the left side (room_view), down to the bottom.
            .pt(px(1.))
            .pl(px(1.))
            .child(self.page.column.cover())
            .child(handle)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child({
                        // A new page's column rises in first (see `page`).
                        let (y, alpha) = self.page.entrance(0, self.settings.motion_speed());
                        div()
                            .relative()
                            .top(px(y))
                            .opacity(alpha)
                            .flex_1()
                            .min_h(px(0.))
                            .flex()
                            .flex_col()
                            .child(header)
                            .child(body)
                    }),
            )
    }

    fn home_header(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .h(px(48.))
            .flex_shrink_0()
            .px(px(10.))
            .flex()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(gpui::rgba(p.glass_border))
            .child(
                div()
                    .id("find-conversation")
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(rad(6.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .cursor_pointer()
                    .bg(p.rail_bg())
                    .text_size(ts(FONT_SM))
                    .text_color(rgb(p.muted))
                    .hover(move |s| s.text_color(rgb(p.text)))
                    .tooltip(tip_keys("Buscar amigos", crate::ui::shortcuts::shown("buscar"), p))
                    .child(line_icon(line::SEARCH, 14., p.muted))
                    .child(div().truncate().child("Encontrar ou começar uma conversa"))
                    .on_click(cx.listener(|this, _, _, _| {
                        this.go_home();
                        if this.friends_tab == FriendsTab::Add {
                            this.friends_tab = FriendsTab::All;
                        }
                        this.set_field(Field::Search);
                        this.select_all();
                    })),
            )
    }

    fn home_channels(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = self.start_time.elapsed().as_secs_f32();
        let on_friends = self.selected.is_none();
        let requests = self.friends.incoming.len() + self.pending_invites.len();
        let open_room = self.selected.as_ref().map(|g| g.id.clone());
        let mut body = div()
            .id("home-channels")
            .flex_1()
            .min_h(px(0.))
            .px(px(8.))
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .overflow_y_scroll()
            .child(
                nav_item(
                    "home-friends",
                    line::USERS,
                    "Amigos",
                    on_friends && self.friends_tab != FriendsTab::Add,
                    p,
                )
                .when(requests > 0, |d| d.child(badge(requests, p)))
                .on_click(cx.listener(|this, _, _, _| {
                    this.go_home();
                    if this.friends_tab == FriendsTab::Add {
                        this.friends_tab = FriendsTab::Online;
                        this.set_field(Field::Search);
                    }
                })),
            )
            .child(
                nav_item(
                    "home-add-friend",
                    line::USER_PLUS,
                    "Adicionar amigo",
                    on_friends && self.friends_tab == FriendsTab::Add,
                    p,
                )
                .on_click(cx.listener(|this, _, _, _| {
                    this.go_home();
                    this.friends_tab = FriendsTab::Add;
                    this.set_field(Field::AddFriend);
                })),
            )
            .child(
                section("MENSAGENS DIRETAS", p).child(
                    div()
                        .id("dm-add")
                        .cursor_pointer()
                        .tooltip(tip("Adicionar amigo", p))
                        .child(line_icon(line::PLUS, 15., p.muted))
                        .on_click(cx.listener(|this, _, _, _| {
                            this.go_home();
                            this.friends_tab = FriendsTab::Add;
                            this.set_field(Field::AddFriend);
                        })),
                ),
            );
        let groups = self.whereabouts();
        let mut friends: Vec<_> = self
            .friends
            .friends
            .iter()
            .filter(|f| f.dm_id.is_some())
            .map(|f| (f, self.presence_in(f, &groups)))
            .collect();
        friends.sort_by_cached_key(|(friend, presence)| {
            let rank = match presence {
                Presence::Live { private: true, .. } => 0,
                Presence::Live { .. } | Presence::Online => 1,
                Presence::Offline => 2,
            };
            (rank, friend.user.display_name.to_lowercase())
        });
        if friends.is_empty() {
            body = body.child(
                div()
                    .px(px(8.))
                    .pt_2()
                    .text_size(ts(FONT_SM))
                    .text_color(rgb(p.muted))
                    .child("Seus amigos aparecem aqui. Cada um tem uma conversa privada para vocês transmitirem só entre si."),
            );
        }
        for (friend, presence) in friends {
            let user = &friend.user;
            let room = friend.dm_id.clone().unwrap_or_default();
            let on = open_room.as_deref() == Some(room.as_str());
            let (label, color) = self.presence_label(&presence, p);
            let live_here = matches!(presence, Presence::Live { private: true, .. });
            let offline = presence == Presence::Offline;
            let unread = self.dm_unread(&room);
            let user_id = user.id.clone();
            let menu_id = user.id.clone();
            let art_key = format!("dm-row-{room}");
            let art_t = self.art_t_of(&art_key);
            body = body.child(
                div()
                    .id(SharedString::from(format!("dm-row-{room}")))
                    .on_hover(self.track_art_hover(art_key, cx))
                    .relative()
                    .children(
                        crate::ui::nameplates::nameplate(user.nameplate.as_deref(), 6., art_t)
                            .map(|plate| plate.when(offline && !on, |d| d.opacity(0.45))),
                    )
                    .h(dn(44.))
                    .flex_shrink_0()
                    .px(px(8.))
                    .rounded(rad(6.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .cursor_pointer()
                    .when(on, |d| d.bg(p.active()))
                    .when(!on, move |d| d.hover(move |s| s.bg(p.hover())))
                    .on_click(cx.listener(move |this, _, _, _| this.open_dm(&user_id)))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                            let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                            this.open_friend_menu(menu_id.clone(), x, y, window);
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .when(offline && !on, |d| d.opacity(0.55))
                            .child(status_avatar(
                                self.avatar_for(&user.id),
                                32.,
                                user.decoration.as_deref(),
                                art_t,
                                color,
                                p.channel_solid(),
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                styled_name(user.display_name.clone(), user.name_font.as_deref(), FONT + 1.)
                                    .font_weight(if unread > 0 { FontWeight::BOLD } else { FontWeight::MEDIUM })
                                    .text_color(rgb(if on || unread > 0 {
                                        p.text
                                    } else if offline {
                                        p.muted
                                    } else {
                                        self.name_color_for(&user.id, p.channel_solid(), p.text)
                                    }))
                                    .truncate(),
                            )
                            .when(!offline, |d| {
                                d.child(
                                    div()
                                        .text_size(ts(11.))
                                        .text_color(rgb(if live_here { p.danger } else { p.muted }))
                                        .truncate()
                                        .child(label),
                                )
                            }),
                    )
                    .when(unread > 0, |d| d.child(badge(unread as usize, p)))
                    .when(live_here, |d| {
                        let beat = pulse(t, 0.9);
                        d.child(
                            div()
                                .opacity(0.6 + beat * 0.4)
                                .child(line_icon(line::LIVE, 16., p.danger)),
                        )
                    }),
            );
        }
        body
    }

    /// Group name at the top of the column (opens group settings for managers).
    fn group_header_bar(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let name = self.selected.as_ref().map_or_else(String::new, |g| g.name.clone());
        let manager = self.my_role().is_some_and(|role| role != "member");
        let open_settings = cx.listener(|this, _, _, _| this.open_group_settings());
        div()
            .h(px(48.))
            .flex_shrink_0()
            .pl(px(8.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(gpui::rgba(p.glass_border))
            .child(
                div()
                    .id("group-title")
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(34.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(rad(6.))
                    .when(manager, move |d| {
                        d.cursor_pointer()
                            .hover(move |s| s.bg(p.hover()))
                            .tooltip(tip("Configurações do grupo", p))
                            .on_click(open_settings)
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(ts(15.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text))
                            .truncate()
                            .child(name),
                    )
                    .when(manager, |d| {
                        d.child(icons::icon(icons::SETTINGS, 13.).text_color(rgb(p.muted)))
                    }),
            )
    }

    fn group_channels(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let can_invite = self.my_role().is_some_and(|role| role != "member");
        let manager = self.is_manager();
        let mut body = div()
            .id("group-channels")
            .flex_1()
            .min_h(px(0.))
            .px(px(8.))
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .overflow_y_scroll()
            .when(can_invite, |d| {
                d.child(
                    nav_item("group-invite", line::USER_PLUS, "Convidar pessoas", self.invite_menu_open, p)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let remaining = this
                                .selected
                                .as_ref()
                                .map_or(1, |g| 25usize.saturating_sub(g.members.len()).max(1) as u8);
                            this.invite_uses = this.invite_uses.clamp(1, remaining);
                            this.invite_menu_open = !this.invite_menu_open;
                            this.member_menu = None;
                            cx.notify();
                        })),
                )
            });
        let Some(group) = self.selected.as_ref() else { return body };
        let open_text = (!self.chat.stage_view)
            .then(|| self.current_text_channel().map(|c| c.id.clone()))
            .flatten();
        let open_stage = self.chat.stage_view.then(|| self.stage_channel_id()).flatten();
        // "+" next to a section title, for the owner and admins.
        let add = |id: &'static str, stream: bool, cx: &mut Context<Self>| {
            div()
                .id(id)
                .cursor_pointer()
                .tooltip(tip(if stream { "Criar canal de transmissão" } else { "Criar canal de texto" }, p))
                .child(line_icon(line::PLUS, 15., p.muted))
                .on_click(cx.listener(move |this, _, window, _| {
                    this.open_channel_editor(stream, None);
                    this.focus.focus(window);
                }))
        };
        // A channel row: icon, name, lock when only some roles talk, badges and (for
        // managers) the gear that edits it.
        let row = |channel: &sealscreen_cloud::Channel, on: bool, cx: &mut Context<Self>| {
            let hover = SharedString::from(format!("channel-row-{}", channel.id));
            let (open_id, edit_id, stream) = (channel.id.clone(), channel.id.clone(), channel.is_stream());
            nav_item(
                format!("channel-{}", channel.id),
                if stream { line::STAGE } else { line::HASH },
                channel.name.clone(),
                on,
                p,
            )
            .group(hover.clone())
            .on_click(cx.listener(move |this, _, _, _| this.open_channel(&open_id)))
            .when(channel.restricted, |d| {
                d.child(
                    div()
                        .id(SharedString::from(format!("channel-lock-{}", channel.id)))
                        .flex_shrink_0()
                        .tooltip(SealScreenApp::restricted_tip(channel, p))
                        .child(line_icon(line::LOCK, 13., p.muted)),
                )
            })
            .when(manager, |d| {
                d.child(
                    div()
                        .id(SharedString::from(format!("channel-gear-{}", channel.id)))
                        .size(px(22.))
                        .flex_shrink_0()
                        .rounded(rad(5.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .opacity(if on { 1. } else { 0. })
                        .group_hover(hover, |s| s.opacity(1.))
                        .hover(move |s| s.bg(p.hover()))
                        .tooltip(tip("Editar canal", p))
                        .child(line_icon(line::GEAR, 14., p.muted))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.open_channel_editor(stream, Some(edit_id.clone()));
                            this.focus.focus(window);
                        })),
                )
            })
        };
        body = body.child(
            section("CANAIS DE TEXTO", p).when(manager, |d| d.child(add("add-text-channel", false, cx))),
        );
        for channel in crate::ui::channels::channels_of(group, false) {
            let on = open_text.as_deref() == Some(channel.id.as_str());
            let unread = self
                .chat
                .unread
                .get(&format!("{}/{}", group.id, channel.id))
                .copied()
                .unwrap_or(0);
            body = body.child(
                row(channel, on, cx)
                    .when(unread > 0 && !on, |d| d.font_weight(FontWeight::BOLD).text_color(rgb(p.text)))
                    .when(unread > 0 && !on, |d| d.child(badge(unread as usize, p))),
            );
        }
        body = body.child(
            section("TRANSMISSÕES", p).when(manager, |d| d.child(add("add-stream-channel", true, cx))),
        );
        let all = self.room_streams.get(&group.id).cloned().unwrap_or_default();
        for channel in crate::ui::channels::channels_of(group, true) {
            let on = open_stage.as_deref() == Some(channel.id.as_str());
            let here: Vec<_> = all
                .iter()
                .filter(|s| crate::ui::channels::stream_channel_of(group, s).as_deref() == Some(channel.id.as_str()))
                .collect();
            let live = here.len();
            body = body.child(row(channel, on, cx).when(live > 0, |d| {
                d.child(
                    div()
                        .px(px(6.))
                        .h(px(18.))
                        .flex_shrink_0()
                        .rounded(rad(5.))
                        .flex()
                        .items_center()
                        .bg(rgb(p.danger))
                        .text_size(ts(10.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xFFFFFF))
                        .child(format!("{live} AO VIVO")),
                )
            }));
            for stream in here {
                let id = stream.user_id.clone();
                let is_me = self.me() == Some(id.as_str());
                let watching = self.watching.contains(&id);
                let toggle = id.clone();
                body = body.child(
                    div()
                        .id(SharedString::from(format!("stage-stream-{id}")))
                        .ml(px(30.))
                        .h(dn(34.))
                        .flex_shrink_0()
                        .px(px(8.))
                        .rounded(rad(6.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .cursor_pointer()
                        .when(watching, |d| d.bg(p.hover()))
                        .hover(move |s| s.bg(p.hover()))
                        .tooltip(tip_owned(
                            if watching {
                                "Parar de assistir".to_string()
                            } else if is_me {
                                "Ver prévia da sua tela".to_string()
                            } else {
                                format!("Assistir {}", stream.display_name)
                            },
                            p,
                        ))
                        .on_click(cx.listener(move |this, _, window, _| {
                            if this.watching.contains(&toggle) {
                                this.stop_watching(&toggle, window);
                            } else {
                                this.watch_stream(toggle.clone());
                            }
                        }))
                        .child(avatar(self.avatar_for(&id), 22.))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_size(ts(FONT))
                                .text_color(rgb(if watching { p.text } else { p.muted }))
                                .truncate()
                                .child(if is_me { "Você".to_string() } else { stream.display_name.clone() }),
                        )
                        .child(line_icon(
                            if watching { line::EYE } else { line::LIVE },
                            14.,
                            if watching { p.accent } else { p.danger },
                        )),
                );
            }
        }
        if group.channels.is_empty() {
            let t = self.start_time.elapsed().as_secs_f32();
            body = body.child(div().px(px(10.)).py_2().child(crate::ui::widgets::loading_dots(t, p.muted)));
        }
        body
    }

    /// Profile card at the bottom-left, spanning the rail and the column like Discord's:
    /// your stream (while live) on top, then avatar, name and quick buttons.
    pub(crate) fn user_card(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let user = self.user.as_ref().unwrap();
        let t = self.start_time.elapsed().as_secs_f32();
        let art_t = self.art_t_of("user-card");
        let card_hover = self.track_art_hover("user-card", cx);
        let quick = |id: &'static str, on: bool, danger: bool| {
            div()
                .id(id)
                .size(px(32.))
                .flex_shrink_0()
                .rounded(rad(8.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(on, move |d| d.bg(with_alpha(if danger { p.danger } else { p.accent }, 0.16)))
                .hover(move |s| s.bg(p.hover()))
        };
        let live = self.sharing_group.clone().filter(|_| self.sharing).map(|room| {
            let place = match self.friend_by_dm(&room) {
                Some(friend) => format!("Só para {}", friend.user.display_name),
                None => match self.me().and_then(|me| self.stream_place(&room, me)) {
                    Some(channel) => format!("{} · {channel}", self.group_name(&room)),
                    None => self.group_name(&room),
                },
            };
            div()
                .flex()
                .items_center()
                .gap_2()
                .pb(px(8.))
                .mb(px(4.))
                .border_b_1()
                .border_color(gpui::rgba(p.glass_border))
                .child(
                    div()
                        .size(px(32.))
                        .flex_shrink_0()
                        .rounded(rad(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(with_alpha(p.green, 0.12))
                        .child(div().opacity(0.6 + pulse(t, 0.8) * 0.4).child(line_icon(line::SHARE, 18., p.green))),
                )
                .child(
                    div()
                        .id("live-panel-room")
                        .flex_1()
                        .min_w(px(0.))
                        .cursor_pointer()
                        .tooltip(tip("Ir para a transmissão", p))
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.select_group(room.clone())
                        }))
                        .child(
                            div()
                                .text_size(ts(FONT_SM + 0.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(p.green))
                                .child("Tela compartilhada"),
                        )
                        .child(
                            div()
                                .text_size(ts(11.))
                                .text_color(rgb(p.muted))
                                .truncate()
                                .hover(move |s| s.text_color(rgb(p.text)).underline())
                                .child(place),
                        ),
                )
                .child(
                    quick("live-panel-stop", false, true)
                        .tooltip(tip_keys("Parar transmissão", crate::ui::shortcuts::shown("compartilhar"), p))
                        .child(line_icon(line::X, 18., p.danger))
                        .on_click(cx.listener(|this, _, _, _| this.toggle_share())),
                )
        });
        // Streams you still watch from another room (sound on, video paused unless it
        // is in picture-in-picture): where they are, and quick controls.
        let open = self.selected.as_ref().map(|g| g.id.as_str());
        let stage = self.selected.as_ref().is_some_and(|g| g.is_dm() || self.chat.stage_view);
        let away: Vec<(String, String, String)> = self
            .watching
            .iter()
            .filter(|user| self.me() != Some(user.as_str()))
            .filter_map(|user| {
                let room = self.watch_rooms.get(user)?;
                if open == Some(room.as_str()) && stage && self.streams.iter().any(|s| &s.user_id == user) {
                    return None;
                }
                let name = self
                    .room_streams
                    .get(room)
                    .and_then(|s| s.iter().find(|s| &s.user_id == user))
                    .map(|s| s.display_name.clone())
                    .unwrap_or_default();
                let place = match self.friend_by_dm(room) {
                    Some(_) => "Conversa privada".to_string(),
                    None => match self.stream_place(room, user) {
                        Some(channel) => format!("{} · {channel}", self.group_name(room)),
                        None => self.group_name(room),
                    },
                };
                Some((user.clone(), name, place))
            })
            .collect();
        let watching_rows = away.into_iter().map(|(user, name, place)| {
            let (back, pip, stop) = (user.clone(), user.clone(), user.clone());
            let in_pip = self.pip_user() == Some(user.as_str());
            div()
                .flex()
                .items_center()
                .gap_2()
                .pb(px(8.))
                .mb(px(4.))
                .border_b_1()
                .border_color(gpui::rgba(p.glass_border))
                .child(
                    div()
                        .size(px(32.))
                        .flex_shrink_0()
                        .rounded(rad(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(with_alpha(p.accent, 0.14))
                        .child(line_icon(line::EYE, 17., p.accent)),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("away-{user}")))
                        .flex_1()
                        .min_w(px(0.))
                        .cursor_pointer()
                        .tooltip(tip("Ir para a transmissão", p))
                        .on_click(cx.listener(move |this, _, _, _| this.bring_stream_back(&back)))
                        .child(
                            div()
                                .text_size(ts(FONT_SM + 0.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(p.accent))
                                .truncate()
                                .child(format!("Assistindo {name}")),
                        )
                        .child(
                            div()
                                .text_size(ts(11.))
                                .text_color(rgb(p.muted))
                                .truncate()
                                .child(if in_pip { format!("{place} · em janela destacada") } else { format!("{place} · só o som") }),
                        ),
                )
                .child(
                    quick("away-pip", in_pip, false)
                        .id(SharedString::from(format!("away-pip-{user}")))
                        .tooltip(tip(if in_pip { "Voltar para o app" } else { "Destacar tela" }, p))
                        .child(line_icon(line::PIP, 17., if in_pip { p.accent } else { p.muted }))
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_pip(pip.clone(), cx))),
                )
                .child(
                    quick("away-stop", false, true)
                        .id(SharedString::from(format!("away-stop-{user}")))
                        .tooltip(tip("Parar de assistir", p))
                        .child(line_icon(line::X, 17., p.danger))
                        .on_click(cx.listener(move |this, _, window, _| this.stop_watching(&stop, window))),
                )
        });
        // Your profile theme (or banner color) tints the card.
        let tint = crate::ui::profile_themes::find(user.profile_theme.as_deref())
            .map(|theme| theme.accent)
            .or(user.banner_color)
            .unwrap_or(p.accent);
        div()
            .id("user-card")
            .on_hover(card_hover)
            .relative()
            .flex_shrink_0()
            .m(px(8.))
            .p(px(8.))
            .rounded(rad(12.))
            .bg(gpui::linear_gradient(
                90.,
                gpui::linear_color_stop(rgb(p.panel), 0.35),
                gpui::linear_color_stop(rgb(crate::ui::theme::mix(p.panel, tint, 0.28)), 1.),
            ))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(crate::ui::widgets::elevation(0.5))
            .flex()
            .flex_col()
            .children(crate::ui::nameplates::nameplate(user.nameplate.as_deref(), 12., art_t))
            .children(live)
            .children(watching_rows)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .id("open-profile")
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .items_center()
                            .gap_2()
                            .p(px(3.))
                            .rounded(rad(8.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.hover()))
                            .tooltip(tip_keys("Editar perfil", crate::ui::shortcuts::shown("perfil"), p))
                            .on_click(cx.listener(|this, _, _, _| this.open_profile()))
                            .child(status_avatar(
                                self.avatar_for(&user.id),
                                34.,
                                user.decoration.as_deref(),
                                art_t,
                                if self.sharing { p.danger } else { p.green },
                                p.panel,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(
                                        styled_name(user.display_name.clone(), user.name_font.as_deref(), FONT + 0.5)
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(self.name_color_for(&user.id, p.panel, p.text)))
                                            .truncate(),
                                    )
                                    .child(
                                        div()
                                            .text_size(ts(11.))
                                            .text_color(rgb(if self.sharing { p.danger } else { p.muted }))
                                            .truncate()
                                            .child(if self.sharing {
                                                "Transmitindo agora".to_string()
                                            } else {
                                                format!("@{}", user.username)
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        quick("settings", self.settings_open, false)
                            .tooltip(tip_keys("Configurações", crate::ui::shortcuts::shown("configuracoes"), p))
                            .child(icons::icon(icons::SETTINGS, 15.).text_color(rgb(if self.settings_open {
                                p.accent
                            } else {
                                p.muted
                            })))
                            .on_click(cx.listener(|this, _, _, _| this.toggle_settings())),
                    ),
            )
    }
}
