//! The column of round icons on the far left, like Discord's server list: Home
//! (friends and private conversations) on top, friends streaming to you, your groups,
//! and the button that creates or joins a group.

use crate::SealScreenApp;
use crate::ui::anim::pulse;
use crate::ui::decorations::decorated_avatar;
use crate::ui::friends::{Presence, badge};
use crate::ui::icons::{line, line_icon};
use crate::ui::theme::{Palette, SERVER_RAIL_W, mix};
use crate::ui::widgets::{brand, glow, group_color, tip_owned};
use crate::Field;
use gpui::{Context, FontWeight, RenderImage, SharedString, div, prelude::*, px, rgb};
use std::sync::Arc;

const TILE: f32 = 48.;

/// White pill on the rail's left edge: short when unread, a little taller on hover. The
/// selected one's tall pill slides between slots (`selected_pill`), so it has none here.
fn pill(group: SharedString, on: bool, unread: bool, p: Palette) -> gpui::Div {
    div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .flex()
        .items_center()
        .when(!on, |d| {
            d.child(
                div()
                    .w(px(4.))
                    .h(px(if unread { 8. } else { 0. }))
                    .rounded_r(px(4.))
                    .bg(rgb(p.text))
                    .group_hover(group, |s| s.h(px(20.))),
            )
        })
}

/// Pulsing red dot for "someone is live here".
fn live_dot(p: Palette, t: f32) -> gpui::Div {
    let beat = pulse(t, 0.9);
    div()
        .absolute()
        .right(px(-2.))
        .bottom(px(-2.))
        .size(px(16.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(p.danger))
        .border_3()
        .border_color(rgb(p.rail_solid()))
        .shadow(glow(p.danger, 0.3 + beat * 0.5, 8.))
}

/// Group picture or initials; round until hovered or selected, then a rounded square.
/// `size` is the tile's, normally `TILE` (it bounces when picked).
fn group_tile(name: &str, icon: Option<Arc<RenderImage>>, on: bool, group: SharedString, size: f32) -> gpui::Div {
    let radius = if on { 16. } else { size / 2. };
    let tile = div()
        .size(px(size))
        .flex_shrink_0()
        .overflow_hidden()
        .rounded(px(radius))
        .group_hover(group.clone(), |s| s.rounded(px(16.)));
    match icon {
        Some(icon) => tile.child(
            gpui::img(icon)
                .size(px(size))
                .rounded(px(radius))
                .object_fit(gpui::ObjectFit::Cover)
                .group_hover(group, |s| s.rounded(px(16.))),
        ),
        None => {
            let color = group_color(name);
            let mut words = name
                .split_whitespace()
                .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()));
            let initials: String = match (words.next(), words.next()) {
                (Some(a), Some(b)) => format!("{a}{b}"),
                (Some(a), None) => a.to_string(),
                _ => "G".into(),
            }
            .to_uppercase();
            tile.flex()
                .items_center()
                .justify_center()
                .bg(gpui::linear_gradient(
                    150.,
                    gpui::linear_color_stop(rgb(mix(color, 0xFFFFFF, 0.18)), 0.),
                    gpui::linear_color_stop(rgb(mix(color, 0x000000, 0.12)), 1.),
                ))
                .text_color(rgb(0xFFFFFF))
                .text_size(px(17.))
                .font_weight(FontWeight::BOLD)
                .child(initials)
        }
    }
}

impl SealScreenApp {
    /// Where a room sits on the rail, top to bottom: Home (with the private
    /// conversations) first, then the groups in order.
    pub(crate) fn rail_place(&self, home: bool, room: Option<&str>) -> usize {
        if home {
            return 0;
        }
        room.and_then(|id| self.groups.iter().position(|g| g.id == id)).map_or(0, |i| i + 1)
    }

    /// Size of a rail tile (`key`: "home" or a room) relative to normal: the one just
    /// picked squashes and springs back with a wobble.
    fn rail_pop_scale(&self, key: &str) -> f32 {
        let Some((popped, start)) = &self.rail_pop else { return 1. };
        if popped != key {
            return 1.;
        }
        let Some(t) = crate::ui::anim::elapsed(*start, self.settings.motion_speed()) else {
            return 1.;
        };
        if t >= 0.5 {
            return 1.;
        }
        crate::ui::anim::animating();
        1. - 0.2 * (-t * 9.).exp() * (t * 26.).cos()
    }

    /// The selected slot's tall pill, wherever it has slid to: it leaves one slot and
    /// stretches into the next, like Discord's.
    fn selected_pill(&self, p: Palette) -> Option<gpui::Div> {
        self.rail_slider.highlight().map(|slot| {
            slot.child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(4.))
                    .bottom(px(4.))
                    .w(px(4.))
                    .rounded_r(px(4.))
                    .bg(rgb(p.text)),
            )
        })
    }

    pub(crate) fn rail(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.start_time.elapsed().as_secs_f32();
        let selected = self.selected.as_ref().map(|g| g.id.as_str());
        let home_on = self.home;
        self.rail_slider.mark(
            home_on || selected.is_some_and(|id| self.groups.iter().any(|g| g.id == id)),
        );
        let alerts = self.friends.incoming.len() + self.pending_invites.len();
        let home_group = SharedString::from("rail-home");
        let slot = |id: SharedString, group: SharedString| {
            div()
                .id(id)
                .group(group)
                .relative()
                .w(px(SERVER_RAIL_W))
                .h(px(TILE))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
        };
        let mut rail = div()
            .id("group-rail")
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .pt(px(12.))
            .pb(px(12.))
            .overflow_y_scroll()
            .child(self.rail_slider.origin.corner())
            .children(self.selected_pill(p))
            .child(
                slot("rail-home".into(), home_group.clone())
                    .tooltip(tip_owned("Mensagens diretas e amigos".into(), p))
                    .when(home_on, |d| d.child(self.rail_slider.target.cover()))
                    .child(pill(home_group.clone(), home_on, false, p))
                    .child(
                        div()
                            .relative()
                            .size(px(TILE * self.rail_pop_scale("home")))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(if home_on { 16. } else { TILE / 2. }))
                            .bg(if home_on { rgb(p.accent).into() } else { p.channel_bg() })
                            .group_hover(home_group, move |s| s.rounded(px(16.)).bg(rgb(p.accent)))
                            .child(brand(30.))
                            .when(alerts > 0, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .right(px(-4.))
                                        .bottom(px(-4.))
                                        .p(px(3.))
                                        .rounded_full()
                                        .bg(p.rail_bg())
                                        .child(badge(alerts, p)),
                                )
                            }),
                    )
                    .on_click(cx.listener(|this, _, _, _| this.go_home())),
            );
        // Friends streaming to you or with unread messages get a shortcut, like DMs on Discord.
        let groups = self.whereabouts();
        for friend in &self.friends.friends {
            let Some(room) = friend.dm_id.clone() else { continue };
            let live = matches!(self.presence_in(friend, &groups), Presence::Live { private: true, .. });
            let unread = self.dm_unread(&room);
            if (!live && unread == 0) || selected == Some(room.as_str()) {
                continue;
            }
            let group = SharedString::from(format!("rail-dm-{room}"));
            let user = &friend.user;
            rail = rail.child(
                slot(format!("rail-dm-{room}").into(), group.clone())
                    .tooltip(tip_owned(
                        if live {
                            format!("{} está transmitindo para você", user.display_name)
                        } else {
                            format!("{} · mensagens novas", user.display_name)
                        },
                        p,
                    ))
                    .child(pill(group, false, unread > 0, p))
                    .child(
                        div()
                            .relative()
                            .child(decorated_avatar(self.avatar_for(&user.id), TILE, None, t))
                            .when(live, |d| d.child(live_dot(p, t)))
                            .when(unread > 0, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .right(px(-4.))
                                        .bottom(px(-4.))
                                        .p(px(3.))
                                        .rounded_full()
                                        .bg(p.rail_bg())
                                        .child(badge(unread as usize, p)),
                                )
                            }),
                    )
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.select_group(room.clone())
                    })),
            );
        }
        rail = rail.child(
            div()
                .w(px(32.))
                .h(px(2.))
                .flex_shrink_0()
                .rounded_full()
                .bg(gpui::rgba(p.glass_border)),
        );
        for group in &self.groups {
            let on = !self.home && selected == Some(group.id.as_str());
            let (online, live) = (
                self.room_online.get(&group.id).map_or(0, |s| s.len()),
                self.room_streams.get(&group.id).map_or(0, |s| s.len()),
            );
            let hover = SharedString::from(format!("rail-group-{}", group.id));
            let id = group.id.clone();
            // Mentions and replies to you count on the icon, like on Discord.
            let mentions = self.group_mentions(&group.id);
            rail = rail.child(
                slot(format!("rail-slot-{}", group.id).into(), hover.clone())
                    .tooltip(tip_owned(
                        format!(
                            "{} · {online} online{}",
                            group.name,
                            if live > 0 { format!(" · {live} ao vivo") } else { String::new() }
                        ),
                        p,
                    ))
                    .when(on, |d| d.child(self.rail_slider.target.cover()))
                    .child(pill(hover.clone(), on, self.group_unread(&group.id) > 0, p))
                    .child(
                        div()
                            .relative()
                            .child(group_tile(
                                &group.name,
                                self.group_icon_for(&group.id),
                                on,
                                hover,
                                TILE * self.rail_pop_scale(&group.id),
                            ))
                            .when(live > 0, |d| d.child(live_dot(p, t)))
                            .when(mentions > 0, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .right(px(-4.))
                                        .bottom(px(-4.))
                                        .p(px(3.))
                                        .rounded_full()
                                        .bg(p.rail_bg())
                                        .child(badge(mentions as usize, p)),
                                )
                            }),
                    )
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.select_group(id.clone())
                    })),
            );
        }
        let add_group = SharedString::from("rail-add");
        let rail = rail.child(
            slot("rail-add".into(), add_group.clone())
                .tooltip(tip_owned("Criar ou entrar em um grupo".into(), p))
                .child(
                    div()
                        .size(px(TILE))
                        .rounded(px(if self.create_group_open { 16. } else { TILE / 2. }))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(if self.create_group_open { rgb(p.green).into() } else { p.channel_bg() })
                        .group_hover(add_group.clone(), move |s| s.rounded(px(16.)).bg(rgb(p.green)))
                        .child(
                            line_icon(line::PLUS, 22., if self.create_group_open { 0xFFFFFF } else { p.green })
                                .group_hover(add_group, |s| s.text_color(rgb(0xFFFFFF))),
                        ),
                )
                .on_click(cx.listener(|this, _, window, _| {
                    this.create_group_open = true;
                    this.create_group_anim = 0.;
                    this.set_field(Field::GroupName);
                    this.focus.focus(window);
                })),
        );
        div()
            .w(px(SERVER_RAIL_W))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .child(rail)
    }
}
