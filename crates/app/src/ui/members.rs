use crate::SealScreenApp;
use crate::ui::anim::ease_out_back;
use crate::ui::icons::{self, icon};
use crate::ui::decorations::decorated_avatar;
use crate::ui::fonts::styled_name;
use crate::ui::sidebar::resize_handle;
use crate::ui::theme::{
    FONT, FONT_SM, Palette, RAIL_W, dn, rad, ts, with_alpha,
};
use crate::ui::widgets::{
    elevation, icon_btn, tip, tip_keys, tip_owned,
};
use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, rgb};
use sealscreen_cloud::Member;

fn role_label(role: &str) -> &'static str {
    match role {
        "owner" => "Dono",
        "admin" => "Admin",
        _ => "",
    }
}

struct Row<'a> {
    member: &'a Member,
    streaming: bool,
    color: u32,
    status: String,
    rank: u8,
}

impl SealScreenApp {
    fn member_rows<'a>(&'a self, group_id: &str, members: &'a [Member]) -> Vec<Row<'a>> {
        let online = self.room_online.get(group_id);
        let viewers = self.room_viewers.get(group_id);
        let me = self.me();
        let palette = self.palette();
        let mut rows: Vec<Row> = members
            .iter()
            .map(|member| {
                let is_me = me == Some(member.id.as_str());
                let is_online = is_me || online.is_some_and(|s| s.contains(&member.id));
                // Live in any of the group's stream channels.
                let streaming = is_online
                    && self
                        .room_streams
                        .get(group_id)
                        .is_some_and(|streams| streams.iter().any(|s| s.user_id == member.id));
                let watching = if is_online {
                    if is_me && !self.watching.is_empty() {
                        self.watching.iter().next().map(String::as_str)
                    } else {
                        viewers.and_then(|v| v.get(&member.id).map(String::as_str))
                    }
                } else {
                    None
                };
                let (status, color, rank) = if streaming {
                    let audience = viewers
                        .map(|v| v.values().filter(|t| **t == member.id).count())
                        .unwrap_or(0);
                    (
                        match audience {
                            0 => "Ao vivo".into(),
                            1 => "Ao vivo · 1 assistindo".into(),
                            n => format!("Ao vivo · {n} assistindo"),
                        },
                        palette.danger,
                        0u8,
                    )
                } else if let Some(target) = watching {
                    let name = members
                        .iter()
                        .find(|m| m.id == target)
                        .map(|m| m.display_name.as_str())
                        .or_else(|| {
                            self.streams
                                .iter()
                                .find(|s| s.user_id == target)
                                .map(|s| s.display_name.as_str())
                        })
                        .unwrap_or("transmissão");
                    (format!("Assistindo {name}"), palette.blue, 1)
                } else if is_online {
                    ("Online".into(), palette.green, 1)
                } else {
                    ("Offline".into(), palette.muted, 2)
                };
                Row {
                    member,
                    streaming,
                    color,
                    status,
                    rank,
                }
            })
            .collect();
        rows.sort_by_key(|r| r.rank);
        rows
    }

    /// Avatar with its decoration and a status dot.
    pub(crate) fn member_avatar(
        &self,
        member: &Member,
        status: u32,
        p: Palette,
        size: f32,
        t: f32,
    ) -> gpui::Div {
        let dot = (size * 0.32).max(9.);
        div()
            .relative()
            .flex_shrink_0()
            .child(decorated_avatar(
                self.avatar_for(&member.id),
                size,
                member.decoration.as_deref(),
                t,
            ))
            .child(
                div()
                    .absolute()
                    .right(px(-1.))
                    .bottom(px(-1.))
                    .size(px(dot))
                    .rounded_full()
                    .bg(rgb(status))
                    .border_2()
                    .border_color(rgb(p.panel)),
            )
    }

    pub(crate) fn members_handle(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        resize_handle("members-resize-handle", false, self.resizing_members, p)
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.resizing_members = true;
                    cx.notify();
                }),
            )
            .on_click(cx.listener(|this, event: &gpui::ClickEvent, _, _| {
                if event.click_count() >= 2 {
                    this.members_open = true;
                    this.members_width = 280.;
                    this.settings.members_width = 280.;
                    this.settings.save();
                }
            }))
    }

    pub(crate) fn members_view(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(group) = &self.selected else {
            return div().id("members-empty");
        };
        let compact = self.layout.right == crate::ui::room::RightPanel::Rail;
        let rows = self.member_rows(&group.id, &group.members);
        let can_manage = group.owner_id == self.me().unwrap_or_default();
        let my_role = group
            .members
            .iter()
            .find(|m| Some(m.id.as_str()) == self.me())
            .map(|m| m.role.clone())
            .unwrap_or_default();
        let online = rows.iter().filter(|r| r.rank < 2).count();
        // The owner and admins give custom roles to anyone, themselves included.
        let gives_roles = my_role != "member" && !group.roles.is_empty();
        let menu_h = 110. + if gives_roles { 30. + 32. * group.roles.len() as f32 } else { 0. };

        if compact {
            let rail = div()
                .id("members-rail")
                .relative()
                .w(px(RAIL_W))
                .flex_shrink_0()
                .h_full()
                .py_2()
                .gap_2()
                .bg(p.channel_bg())
                .border_color(gpui::rgba(p.glass_border))
                .border_l(px(1.))
                .flex()
                .flex_col()
                .items_center()
                .child(self.members_handle(p, cx))
                .child(
                    icon_btn("expand_members", icons::PEOPLE, p, false)
                        .size(px(36.))
                        .tooltip(tip_keys("Mostrar pessoas", crate::ui::shortcuts::shown("pessoas"), p))
                        .on_click(cx.listener(|this, _, _, _| this.toggle_members())),
                )
                .child(
                    div()
                        .text_size(ts(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.green))
                        .child(format!("{online}/{}", rows.len())),
                );
            let mut list = div()
                .id("members-rail-list")
                .flex()
                .flex_col()
                .gap(px(8.))
                .pt_1()
                .flex_1()
                .w_full()
                .overflow_y_scroll()
                .items_center();
            for row in &rows {
                list = list.child(
                    div()
                        .id(SharedString::from(format!("mrail-{}", row.member.id)))
                        .on_hover(self.track_art_hover(format!("mrail-{}", row.member.id), cx))
                        .cursor_pointer()
                        .when(row.rank == 2, |d| d.opacity(0.45))
                        .tooltip(tip_owned(
                            format!("{} · {}", row.member.display_name, row.status),
                            p,
                        ))
                        .on_click(cx.listener({
                            let id = row.member.id.clone();
                            move |this, event: &gpui::ClickEvent, _, _| {
                                let at = event.position();
                                this.open_profile_card(id.clone(), f32::from(at.x), f32::from(at.y));
                            }
                        }))
                        .child(self.member_avatar(row.member, row.color, p, 32., self.art_t_of(&format!("mrail-{}", row.member.id)))),
                );
            }
            return rail.child(list);
        }

        let fade = self.members_anim;
        let panel = div()
            .id("members-panel")
            .flex_shrink_0()
            .relative()
            .w(px(self.layout.right_w))
            .h_full()
            .p(px(10.))
            .gap(px(8.))
            .bg(p.channel_bg())
            .flex()
            .flex_col()
            .border_color(gpui::rgba(p.glass_border))
            .border_l(px(1.))
            .child(self.members_handle(p, cx))
            .child(
                div()
                    .h(px(32.))
                    .opacity(fade)
                    .flex()
                    .items_center()
                    .gap_2()
                    .pl_1()
                    .child(
                        div()
                            .text_size(ts(FONT))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text))
                            .child("Pessoas"),
                    )
                    .child(
                        div()
                            .px(px(6.))
                            .rounded_full()
                            .bg(with_alpha(p.green, 0.14))
                            .text_size(ts(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.green))
                            .child(format!("{online} online")),
                    )
                    .child(div().flex_1())
                    .child(
                        icon_btn("collapse_members", icons::FORWARD, p, false)
                            .tooltip(tip_keys("Recolher", crate::ui::shortcuts::shown("pessoas"), p))
                            .on_click(cx.listener(|this, _, _, _| this.toggle_members())),
                    ),
            );

        let mut list = div()
            .id("members-list")
            .flex()
            .flex_col()
            .gap(px(2.))
            .flex_1()
            .min_h(px(0.))
            .opacity(fade)
            .overflow_y_scroll();
        let mut last_rank = 99u8;
        for row in &rows {
            if row.rank != last_rank {
                last_rank = row.rank;
                let count = rows.iter().filter(|r| r.rank == row.rank).count();
                let label = match row.rank {
                    0 => "AO VIVO",
                    1 => "ONLINE",
                    _ => "OFFLINE",
                };
                list = list.child(
                    div()
                        .pt(px(10.))
                        .pb(px(4.))
                        .px_1()
                        .flex()
                        .gap_1()
                        .text_size(ts(9.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(if row.rank == 0 { p.danger } else { p.muted }))
                        .child(label)
                        .child(div().opacity(0.7).child(format!("— {count}"))),
                );
            }
            let target_id = row.member.id.clone();
            let watch_id = row.member.id.clone();
            let is_me = self.me() == Some(row.member.id.as_str());
            let can_watch = row.streaming && !is_me && !self.watching.contains(&row.member.id);
            // Owners manage everyone but themselves; admins can only remove members.
            let manageable = !is_me
                && row.member.role != "owner"
                && (can_manage || (my_role == "admin" && row.member.role == "member"));
            let card_id = row.member.id.clone();
            let base_role = role_label(&row.member.role);
            // Without Dono/Admin, the first custom role shows in its color.
            let custom = self.member_role_tags(group, &row.member.roles).into_iter().next();
            let (role, role_color) = match (base_role, custom) {
                ("", Some((name, color))) => (name, color),
                (label, _) => (label.to_string(), None),
            };
            let art_key = format!("member-{}", row.member.id);
            let art_t = self.art_t_of(&art_key);
            list = list.child(
                div()
                    .id(SharedString::from(format!("member-{}", row.member.id)))
                    .relative()
                    .children(crate::ui::nameplates::nameplate(row.member.nameplate.as_deref(), 10., art_t))
                    .on_hover(self.track_art_hover(art_key, cx))
                    .h(dn(46.))
                    .flex_shrink_0()
                    .px_2()
                    .rounded(rad(10.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .when(row.rank == 2, |d| d.opacity(0.5))
                    .hover(move |s| s.bg(p.hover()))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, _| {
                        let at = event.position();
                        this.open_profile_card(card_id.clone(), f32::from(at.x), f32::from(at.y));
                    }))
                    .when(manageable || gives_roles, |d| {
                        d.on_mouse_down(
                            gpui::MouseButton::Right,
                            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                                let viewport = window.viewport_size();
                                let (x, y) =
                                    (f32::from(event.position.x), f32::from(event.position.y));
                                let (width, height, edge) = (230.0, menu_h, 8.0);
                                this.member_menu_x = x.clamp(
                                    edge,
                                    (f32::from(viewport.width) - width - edge).max(edge),
                                );
                                this.member_menu_y = y.clamp(
                                    edge,
                                    (f32::from(viewport.height) - height - edge).max(edge),
                                );
                                this.member_menu = Some(target_id.clone());
                                this.member_menu_anim = 0.;
                                this.member_kick_confirm = false;
                                this.profile_card = None;
                                this.invite_menu_open = false;
                                cx.notify();
                            }),
                        )
                    })
                    .child(self.member_avatar(row.member, row.color, p, 30., art_t))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        styled_name(
                                            row.member.display_name.clone(),
                                            row.member.name_font.as_deref(),
                                            FONT,
                                        )
                                        .min_w(px(0.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(self.name_color_for(
                                            &row.member.id,
                                            p.panel,
                                            p.text,
                                        )))
                                        .truncate(),
                                    )
                                    .when(row.member.role == "owner", |d| {
                                        d.child(crate::ui::icons::line_icon(
                                            crate::ui::icons::line::CROWN,
                                            13.,
                                            0xF5B942,
                                        ))
                                    })
                                    .when(is_me, |d| {
                                        d.child(
                                            div()
                                                .flex_shrink_0()
                                                .text_size(ts(10.))
                                                .text_color(rgb(p.muted))
                                                .child("(você)"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(ts(10.5))
                                    .text_color(rgb(row.color))
                                    .truncate()
                                    .child(row.status.clone()),
                            ),
                    )
                    .when(!role.is_empty(), |d| {
                        d.child(
                            div()
                                .flex_shrink_0()
                                .px(px(5.))
                                .rounded(rad(4.))
                                .max_w(px(90.))
                                .truncate()
                                .bg(if row.member.role == "owner" {
                                    with_alpha(0xF5B942, 0.16)
                                } else if let Some(color) = role_color {
                                    with_alpha(color, 0.16)
                                } else {
                                    gpui::rgba(p.glass_elevated)
                                })
                                .text_size(ts(9.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if row.member.role == "owner" {
                                    rgb(0xF5B942)
                                } else if let Some(color) = role_color {
                                    rgb(crate::ui::theme::readable_name(color, p.panel))
                                } else {
                                    rgb(p.muted)
                                })
                                .child(role),
                        )
                    })
                    .when(can_watch, |d| {
                        d.child(
                            div()
                                .id(SharedString::from(format!("watch-member-{watch_id}")))
                                .flex_shrink_0()
                                .size(px(26.))
                                .rounded(rad(7.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(rgb(p.danger))
                                .bg(with_alpha(p.danger, 0.12))
                                .hover(move |s| s.bg(with_alpha(p.danger, 0.25)))
                                .tooltip(tip("Assistir", p))
                                .child(icon(icons::EYE, 12.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.watch_stream(watch_id.clone());
                                })),
                        )
                    }),
            );
        }
        panel.child(list)
    }

    pub(crate) fn member_role_menu(
        &self,
        user_id: &str,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(member) = self
            .selected
            .as_ref()
            .and_then(|group| group.members.iter().find(|member| member.id == user_id))
        else {
            return div();
        };
        let anim = ease_out_back(self.member_menu_anim);
        let group = self.selected.as_ref().unwrap();
        let my_role = self.my_role().unwrap_or("member");
        let is_me = self.me() == Some(member.id.as_str());
        // Owners manage everyone but themselves; admins can only remove members.
        let manageable = !is_me
            && member.role != "owner"
            && (my_role == "owner" || (my_role == "admin" && member.role == "member"));
        let roles = crate::ui::channels::roles_of(group);
        let gives_roles = my_role != "member" && !roles.is_empty();
        let promote = member.role == "member";
        let target = member.id.clone();
        let kick_target = member.id.clone();
        let kick_name = member.display_name.clone();
        let confirm = self.member_kick_confirm;
        let is_owner = self
            .selected
            .as_ref()
            .is_some_and(|g| Some(g.owner_id.as_str()) == self.me())
            && manageable;
        let mut role_rows = div().flex().flex_col();
        if gives_roles {
            role_rows = role_rows.child(
                div()
                    .px_2()
                    .pt_1()
                    .pb(px(2.))
                    .text_size(ts(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.muted))
                    .child("CARGOS"),
            );
            for role in &roles {
                let on = member.roles.contains(&role.id);
                let (user, role_id) = (member.id.clone(), role.id.clone());
                role_rows = role_rows.child(
                    div()
                        .id(SharedString::from(format!("member-role-{}", role.id)))
                        .h(px(32.))
                        .px_2()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(rad(8.))
                        .cursor_pointer()
                        .text_size(ts(FONT))
                        .hover(move |s| s.bg(p.hover()))
                        .child(crate::ui::channels::role_dot(role.color, 10., p))
                        .child(div().flex_1().min_w(px(0.)).truncate().child(role.name.clone()))
                        .child(
                            div()
                                .size(px(16.))
                                .rounded(rad(4.))
                                .border_2()
                                .border_color(rgb(if on { p.accent } else { p.muted }))
                                .when(on, |d| d.bg(rgb(p.accent)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(on, |d| {
                                    d.child(crate::ui::icons::line_icon(
                                        crate::ui::icons::line::CHECK,
                                        11.,
                                        crate::ui::theme::readable_name(0xFFFFFF, p.accent),
                                    ))
                                }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_member_role(&user, &role_id);
                            cx.notify();
                        })),
                );
            }
        }
        div()
            .absolute()
            .left(px(self.member_menu_x))
            .top(px(self.member_menu_y + (1. - anim) * -6.))
            .opacity(self.member_menu_anim)
            .w(px(230.))
            .p(px(6.))
            .rounded(rad(12.))
            .bg(with_alpha(p.panel, 0.985))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(1.))
            .occlude()
            .flex()
            .flex_col()
            .gap_1()
            .text_color(rgb(p.text))
            .child(
                div()
                    .px_2()
                    .pt_1()
                    .pb(px(6.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_b_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .child(crate::ui::widgets::avatar(self.avatar_for(&member.id), 22.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(ts(FONT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(self.name_color_for(&member.id, p.panel, p.text)))
                            .truncate()
                            .child(member.display_name.clone()),
                    ),
            )
            .child(role_rows)
            .when(is_owner, |d| {
                d.child(
                    div()
                        .id("change-member-role")
                        .h(px(34.))
                        .px_2()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(rad(8.))
                        .cursor_pointer()
                        .text_size(ts(FONT))
                        .hover(move |s| s.bg(p.hover()))
                        .child(
                            div()
                                .text_color(rgb(p.accent))
                                .child(icon(if promote { "{E734}" } else { "{E8F8}" }, 13.)),
                        )
                        .child(if promote {
                            "Tornar administrador"
                        } else {
                            "Remover administrador"
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_member_role(
                                target.clone(),
                                if promote { "admin" } else { "member" },
                            );
                            cx.notify();
                        })),
                )
            })
            .when(manageable, |d| d.child(
                div()
                    .id("kick-member")
                    .h(px(34.))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(rad(8.))
                    .cursor_pointer()
                    .text_size(ts(FONT))
                    .text_color(rgb(p.danger))
                    .when(confirm, |d| d.bg(with_alpha(p.danger, 0.15)).font_weight(FontWeight::SEMIBOLD))
                    .hover(move |s| s.bg(with_alpha(p.danger, 0.12)))
                    .child(icon(icons::SIGN_OUT, 13.))
                    .child(if confirm { "Confirmar expulsão" } else { "Expulsar do grupo" })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        // First click arms, second click kicks: removing someone is disruptive.
                        if !this.member_kick_confirm {
                            this.member_kick_confirm = true;
                        } else {
                            this.kick_member(kick_target.clone(), kick_name.clone());
                        }
                        cx.notify();
                    })),
            ))
    }
}
