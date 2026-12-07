//! Someone's full profile, like Discord's: opened from the avatar on their card, a
//! large dialog with their banner, decorated avatar, roles, bio and what we share.

use crate::SealScreenApp;
use crate::ui::anim::{approach, ease_out_back, ease_out_cubic, smoothstep};
use crate::ui::decorations::decorated_avatar;
use crate::ui::fonts::styled_name;
use crate::ui::friends::{Presence, format_date};
use crate::ui::icons::{self, icon, line, line_icon};
use crate::ui::profile_card::{ProfileInfo, banner_strip, card_palette, role_label};
use crate::ui::shell;
use crate::ui::theme::{FONT, FONT_SM, Palette, rad, readable_name, ts, with_alpha};
use crate::ui::widgets::{TITLEBAR_H, Tone, btn, elevation, glow, group_avatar, tip_keys};
use gpui::{Context, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px, rgb};

/// Largest size of the dialog; smaller windows get a smaller one.
const MAX_W: f32 = 600.;
const MAX_H: f32 = 540.;
/// Tallest banner, in the largest dialog.
const BANNER_H: f32 = 180.;
const AVATAR: f32 = 120.;
/// Cutout around the avatar.
const RING: f32 = 7.;
/// Side margin of the content.
const EDGE: f32 = 24.;

pub struct FullProfile {
    pub user_id: String,
    /// 0..1 as it opens, back to 0 as it closes.
    pub anim: f32,
    /// Fading out; dropped once `anim` reaches 0.
    pub closing: bool,
}

/// Small rounded tag (status, role).
fn pill(p: Palette) -> gpui::Div {
    div()
        .px(px(9.))
        .h(px(24.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .text_size(ts(FONT_SM - 0.5))
        .text_color(rgb(p.text))
}

/// Uppercase title over a part of the profile.
fn label(text: impl Into<SharedString>, p: Palette) -> gpui::Div {
    div()
        .text_size(ts(FONT_SM - 1.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(p.muted))
        .child(text.into())
}

impl SealScreenApp {
    /// Opens `user_id`'s full profile in place of their card.
    pub(crate) fn open_full_profile(&mut self, user_id: String) {
        self.profile_card = None;
        self.member_menu = None;
        self.full_profile = Some(FullProfile { user_id, anim: 0., closing: false });
    }

    /// Fades the full profile out.
    pub(crate) fn close_full_profile(&mut self) {
        if let Some(profile) = &mut self.full_profile {
            profile.closing = true;
        }
    }

    /// Whether a full profile is open (and not on its way out).
    pub(crate) fn full_profile_open(&self) -> bool {
        self.full_profile.as_ref().is_some_and(|profile| !profile.closing)
    }

    pub(crate) fn update_full_profile(&mut self, dt: f32) {
        let motion = self.settings.motion_speed();
        let Some(profile) = &mut self.full_profile else { return };
        let (target, rate) = if profile.closing { (0., 22.) } else { (1., 15.) };
        approach(&mut profile.anim, target, rate, dt, motion);
        if profile.closing && profile.anim <= 0. {
            self.full_profile = None;
        }
    }

    /// Buttons on a full profile: watch a friend who is live, message a friend, answer
    /// or send a friend request; our own opens the profile editor.
    fn full_profile_actions(
        &self,
        user_id: &str,
        info: &ProfileInfo,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::Stateful<gpui::Div>> {
        let id = user_id.to_string();
        if self.me() == Some(user_id) {
            return vec![
                btn("full-profile-edit", Some(icons::EDIT), "Editar perfil", p, Tone::Secondary)
                    .on_click(cx.listener(|this, _, _, _| {
                        this.full_profile = None;
                        this.open_profile();
                    })),
            ];
        }
        if let Some(friend) = self.friend(user_id) {
            let mut buttons = Vec::new();
            if let Presence::Live { room, .. } = self.presence(friend) {
                let id = id.clone();
                buttons.push(
                    btn("full-profile-watch", None, "", p, Tone::Secondary)
                        .child(line_icon(line::LIVE, 15., p.danger))
                        .child("Assistir")
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.close_full_profile();
                            this.watch_friend(id.clone(), room.clone());
                        })),
                );
            }
            buttons.push(
                btn("full-profile-message", None, "", p, Tone::Primary)
                    .child(line_icon(line::MESSAGE, 15., readable_name(0xFFFFFF, p.accent)))
                    .child("Mensagem")
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.close_full_profile();
                        this.open_dm(&id);
                    })),
            );
            return buttons;
        }
        if let Some(request) = self.friends.incoming.iter().find(|r| r.user.id == user_id) {
            let name = request.user.display_name.clone();
            return vec![
                btn("full-profile-accept", Some(icons::CHECK), "Aceitar pedido de amizade", p, Tone::Primary)
                    .on_click(cx.listener(move |this, _, _, _| this.accept_friend(id.clone(), name.clone()))),
            ];
        }
        if self.friends.outgoing.iter().any(|r| r.user.id == user_id) {
            return vec![btn("full-profile-pending", None, "Pedido enviado", p, Tone::Secondary).opacity(0.7)];
        }
        let username = info.username.clone();
        vec![
            btn("full-profile-add", None, "", p, Tone::Secondary)
                .child(line_icon(line::USER_PLUS, 15., p.text))
                .child("Adicionar amigo")
                .on_click(cx.listener(move |this, _, _, _| this.request_friendship(username.clone(), true))),
        ]
    }

    /// Bio, how long we are friends, the person's roles and the groups we share.
    fn full_profile_details(&self, user_id: &str, info: &ProfileInfo, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let friend = self.friend(user_id);
        let mut about = div()
            .p_4()
            .rounded(rad(12.))
            .bg(with_alpha(p.base, 0.45))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div().flex().flex_col().gap_1().child(label("SOBRE MIM", p)).child(
                    div()
                        .text_size(ts(FONT + 0.5))
                        .text_color(rgb(if info.bio.is_empty() { p.muted } else { p.text }))
                        .child(if info.bio.is_empty() {
                            "Nenhuma descrição ainda.".to_string()
                        } else {
                            info.bio.clone()
                        }),
                ),
            );
        if let Some(since) = friend.map(|f| f.since).filter(|since| *since > 0) {
            about = about.child(
                div().flex().flex_col().gap_1().child(label("AMIGOS DESDE", p)).child(
                    div()
                        .text_size(ts(FONT + 0.5))
                        .text_color(rgb(p.text))
                        .child(format_date(since)),
                ),
            );
        }
        if !info.roles.is_empty() {
            about = about.child(
                div().flex().flex_col().gap(px(6.)).child(label("CARGOS", p)).child(
                    div().flex().flex_wrap().gap(px(6.)).children(info.roles.iter().map(|(name, color)| {
                        pill(p)
                            .bg(gpui::rgba(p.glass_elevated))
                            .border_1()
                            .border_color(gpui::rgba(p.glass_border))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(crate::ui::channels::role_dot(*color, 8., p))
                            .child(name.clone())
                    })),
                ),
            );
        }
        let mut details = div().flex().flex_col().gap_3().child(about);
        let shared = friend.map(|f| f.mutual_groups.as_slice()).unwrap_or_default();
        if !shared.is_empty() {
            let mut groups = div().flex().flex_col().gap(px(2.));
            for group in shared {
                let id = group.id.clone();
                groups = groups.child(
                    div()
                        .id(SharedString::from(format!("full-profile-group-{}", group.id)))
                        .h(px(40.))
                        .px_2()
                        .mx(px(-8.))
                        .rounded(rad(8.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.hover()))
                        .child(group_avatar(&group.name, self.group_icon_for(&group.id), 28.))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_size(ts(FONT))
                                .truncate()
                                .child(group.name.clone()),
                        )
                        .child(icon(icons::FORWARD, 10.).text_color(rgb(p.muted)))
                        .on_click(cx.listener(move |this, _, _, _| {
                            if this.groups.iter().any(|g| g.id == id) {
                                this.close_full_profile();
                                this.select_group(id.clone());
                            }
                        })),
                );
            }
            details = details.child(
                div()
                    .p_4()
                    .rounded(rad(12.))
                    .bg(with_alpha(p.base, 0.45))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(label(format!("GRUPOS EM COMUM — {}", shared.len()), p))
                    .child(groups),
            );
        }
        details
    }

    pub(crate) fn full_profile_view(&self, window: &Window, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((profile, info)) = self
            .full_profile
            .as_ref()
            .and_then(|profile| Some((profile, self.profile_info(&profile.user_id)?)))
        else {
            return div().id("full-profile-backdrop");
        };
        let anim = profile.anim;
        let eased = ease_out_cubic(anim);
        let t = self.start_time.elapsed().as_secs_f32();
        let theme = crate::ui::profile_themes::find(info.theme.as_deref());
        // Content sits on the dialog, so it takes its (possibly themed) colors.
        let cp = card_palette(&info, p);
        let surface = theme.map_or(p.content_solid(), |_| cp.panel);
        // Under the title bar, which dims along with the rest (see `titlebar_scrim`).
        let top = if window.is_fullscreen() { 0. } else { TITLEBAR_H };
        let viewport = window.viewport_size();
        let w = MAX_W.min(f32::from(viewport.width) - 32.).max(360.);
        let h = MAX_H.min(f32::from(viewport.height) - top - 32.).max(380.);
        let banner_h = (h * 0.33).clamp(120., BANNER_H);
        let radius = f32::from(rad(18.));
        // The cutout around the avatar matches the dialog right under the banner.
        let cutout = theme.map_or(surface, |theme| theme.at(banner_h / h));
        let name_color = info.name_color.map(|c| readable_name(c, surface)).unwrap_or(cp.text);

        // The avatar pops in, centered on the banner's lower edge.
        let size = AVATAR * (0.8 + 0.2 * ease_out_back(anim));
        let ring = size + RING * 2.;
        let center = EDGE + RING + AVATAR / 2.;
        let avatar = div()
            .absolute()
            .top(px(banner_h - ring / 2.))
            .left(px(center - ring / 2.))
            .p(px(RING))
            .rounded_full()
            .bg(rgb(cutout))
            .child(decorated_avatar(info.avatar.clone(), size, info.decoration.as_deref(), t))
            .when_some(info.status.as_ref().map(|(_, color)| *color), |d, color| {
                // On the avatar's edge, at its lower right.
                let dot = size * 0.2;
                let outer = dot + 10.;
                let offset = RING + size / 2. * (1. - std::f32::consts::FRAC_1_SQRT_2) - outer / 2.;
                d.child(
                    div()
                        .absolute()
                        .right(px(offset))
                        .bottom(px(offset))
                        .p(px(5.))
                        .rounded_full()
                        .bg(rgb(cutout))
                        .child(div().size(px(dot)).rounded_full().bg(rgb(color))),
                )
            });

        let user_id = profile.user_id.clone();
        let actions = self.full_profile_actions(&user_id, &info, cp, cx);
        // Beside the avatar, under the banner: the buttons, on the right.
        let header = div()
            .flex_shrink_0()
            .h(px(AVATAR / 2. + RING + 6.))
            .pl(px(EDGE + AVATAR + RING * 2. + 16.))
            .pr(px(EDGE))
            .pt(px(14.))
            .flex()
            .justify_end()
            .items_start()
            .gap_2()
            .children(actions);

        let role = info.role.as_deref().and_then(role_label);
        let identity = div()
            .flex_shrink_0()
            .px(px(EDGE))
            .pt_2()
            .pb_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .w_full()
                    .min_w(px(0.))
                    .child(
                        styled_name(info.display_name.clone(), info.font.as_deref(), 26.)
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(name_color)),
                    )
                    .child(
                        div()
                            .text_size(ts(FONT + 1.))
                            .text_color(rgb(cp.muted))
                            .child(format!("@{}", info.username)),
                    ),
            )
            .when(info.status.is_some() || role.is_some(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .when_some(info.status.clone(), |d, (text, color)| {
                            d.child(
                                pill(cp)
                                    .bg(gpui::rgba(cp.glass_elevated))
                                    .child(div().size(px(8.)).rounded_full().bg(rgb(color)))
                                    .child(text),
                            )
                        })
                        .when_some(role, |d, (text, color)| {
                            d.child(
                                pill(cp)
                                    .bg(with_alpha(color, 0.14))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(color))
                                    .child(icon(icons::STAR, 9.))
                                    .child(text),
                            )
                        }),
                )
            });

        let body = div()
            // Per person, so one profile's scrolling doesn't carry over to the next.
            .id(SharedString::from(format!("full-profile-body-{user_id}")))
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .px(px(EDGE))
            .pb(px(EDGE))
            .child(self.full_profile_details(&user_id, &info, cp, cx));

        let close = div()
            .id("full-profile-close")
            .absolute()
            .top(px(12.))
            .right(px(12.))
            .size(px(32.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(with_alpha(0x000000, 0.45))
            .hover(|s| s.bg(with_alpha(0x000000, 0.7)))
            .tooltip(tip_keys("Fechar", "Esc", p))
            .child(line_icon(line::X, 16., 0xFFFFFF))
            .on_click(cx.listener(|this, _, _, _| this.close_full_profile()));

        // Text and sections come in a beat after the dialog.
        let content = smoothstep(0.3, 1., anim);
        let modal = div()
            .id("full-profile")
            .relative()
            .w(px(w))
            .h(px(h))
            .flex_shrink_0()
            .opacity(eased)
            .mt(px((1. - eased) * 28.))
            .rounded(rad(18.))
            .overflow_hidden()
            .border_1()
            .flex()
            .flex_col()
            .text_color(rgb(cp.text))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .map(|d| match theme {
                Some(theme) => {
                    let mut shadows = elevation(1.4);
                    shadows.extend(glow(theme.accent, 0.26, 48.));
                    d.bg(gpui::linear_gradient(
                        180.,
                        gpui::linear_color_stop(rgb(theme.top), 0.),
                        gpui::linear_color_stop(rgb(theme.bottom), 1.),
                    ))
                    .border_color(with_alpha(theme.accent, 0.45))
                    .shadow(shadows)
                    .child(theme.ambience(radius, t))
                }
                None => d
                    .bg(with_alpha(surface, 0.82))
                    .border_color(gpui::rgba(p.glass_border))
                    .shadow(elevation(1.4))
                    .child(shell::glass(anim, radius)),
            })
            .child(banner_strip(&info, cp, banner_h, 18., t).flex_shrink_0())
            .child(header)
            .child(div().flex_shrink_0().opacity(content).child(identity))
            .child(div().flex_1().min_h(px(0.)).flex().flex_col().opacity(content).child(body))
            .child(avatar)
            .child(close);

        div()
            .id("full-profile-backdrop")
            .absolute()
            .top(px(top))
            .left_0()
            .right_0()
            .bottom_0()
            .when(!profile.closing, |d| {
                d.occlude().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, _| this.close_full_profile()),
                )
            })
            .bg(shell::scrim_color(anim))
            .child(shell::scrim(anim))
            .flex()
            .items_center()
            .justify_center()
            .child(modal)
    }
}
