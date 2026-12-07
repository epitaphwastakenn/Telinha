//! Discord-style profile card: a popout when clicking someone, and the live preview
//! inside the profile editor.

use crate::SealScreenApp;
use crate::ui::anim::ease_out_back;
use crate::ui::decorations::decorated_avatar;
use crate::ui::fonts::styled_name;
use crate::ui::icons::{self, icon};
use crate::ui::theme::{FONT, FONT_SM, Palette, mix, rad, readable_name, ts, with_alpha};
use crate::ui::widgets::{Tone, btn, elevation};
use gpui::{Context, FontWeight, RenderImage, div, prelude::*, px, rgb};
use std::sync::Arc;

pub const CARD_W: f32 = 320.;

pub struct ProfileCard {
    pub user_id: String,
    pub x: f32,
    pub y: f32,
    pub anim: f32,
    /// Height of the card as laid out (bio, roles and buttons change it), so it can be
    /// kept inside the window; 0 before its first frame.
    pub height: std::rc::Rc<std::cell::Cell<f32>>,
}

/// Everything a card shows, owned so it can come from a member, the signed-in user
/// or the unsaved editor draft.
pub struct ProfileInfo {
    pub banner: Option<Arc<RenderImage>>,
    pub banner_color: Option<u32>,
    pub display_name: String,
    pub username: String,
    pub name_color: Option<u32>,
    pub font: Option<String>,
    pub decoration: Option<String>,
    /// Profile theme id (see `profile_themes`).
    pub theme: Option<String>,
    pub bio: String,
    pub avatar: Option<Arc<RenderImage>>,
    pub role: Option<String>,
    /// The group's custom roles this person has (name, color).
    pub roles: Vec<(String, Option<u32>)>,
    pub status: Option<(String, u32)>,
}

pub(crate) fn role_label(role: &str) -> Option<(&'static str, u32)> {
    match role {
        "owner" => Some(("Dono do grupo", 0xF5B942)),
        "admin" => Some(("Admin", 0x60A5FA)),
        _ => None,
    }
}

/// Banner strip: the uploaded image (animated when it is a GIF), else the chosen
/// color, else a neutral gradient. Rounded itself because GPUI clips children to a
/// rectangle, not to the card's corners.
pub fn banner(info: &ProfileInfo, p: Palette) -> gpui::Div {
    banner_strip(info, p, BANNER_H, 16., crate::ui::anim::clock())
}

/// `banner` at any height, with top corners of `radius` (0 for square panels). Without
/// an image or color of its own, a themed profile shows its theme's scene, drawn at `t`.
pub fn banner_strip(info: &ProfileInfo, p: Palette, height: f32, radius: f32, t: f32) -> gpui::Div {
    let theme = crate::ui::profile_themes::find(info.theme.as_deref());
    if let (None, None, Some(theme)) = (&info.banner, info.banner_color, theme) {
        return theme.banner(height, f32::from(rad(radius)), t);
    }
    plain_banner(info.banner.as_ref(), info.banner_color, p, height, radius)
}

/// A profile's own banner, ignoring its theme: the image, else the color, else a
/// neutral gradient.
pub fn plain_banner(image: Option<&Arc<RenderImage>>, color: Option<u32>, p: Palette, height: f32, radius: f32) -> gpui::Div {
    let strip = div().h(px(height)).w_full().rounded_t(rad(radius)).overflow_hidden();
    match (image, color) {
        (Some(image), _) => {
            let r = rad(radius);
            let corners = gpui::Corners { top_left: r, top_right: r, bottom_right: px(0.), bottom_left: px(0.) };
            strip.child(crate::ui::widgets::picture(image.clone(), gpui::ObjectFit::Cover, corners))
        }
        (None, Some(color)) => strip.bg(gpui::linear_gradient(
            135.,
            gpui::linear_color_stop(rgb(mix(color, 0xFFFFFF, 0.12)), 0.),
            gpui::linear_color_stop(rgb(mix(color, p.panel, 0.45)), 1.),
        )),
        (None, None) => strip.bg(gpui::linear_gradient(
            160.,
            gpui::linear_color_stop(rgb(mix(p.elevated, 0xFFFFFF, 0.06)), 0.),
            gpui::linear_color_stop(rgb(p.base), 1.),
        )),
    }
}

pub const BANNER_H: f32 = 96.;
/// Avatar on the card, overlapping the banner from 16 px off the left edge.
const AVATAR: f32 = 84.;
/// The cutout around the card's avatar.
const AVATAR_RING: f32 = 5.;

/// Colors for content drawn on `info`'s card: its theme's, or the viewer's own.
pub fn card_palette(info: &ProfileInfo, p: Palette) -> Palette {
    crate::ui::profile_themes::find(info.theme.as_deref()).map_or(p, |theme| theme.palette(p))
}

/// The card itself (without positioning), `CARD_W` wide.
pub fn card_body(info: &ProfileInfo, p: Palette, t: f32) -> gpui::Div {
    let theme = crate::ui::profile_themes::find(info.theme.as_deref());
    let p = card_palette(info, p);
    let name_color = info
        .name_color
        .map(|c| readable_name(c, p.panel))
        .unwrap_or(p.text);
    let avatar_size = AVATAR;
    let mut body = div()
        .px_4()
        .pt(px(avatar_size / 2. + 14.))
        .pb_4()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .child(
                    styled_name(info.display_name.clone(), info.font.as_deref(), 20.)
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(name_color)),
                )
                .child(
                    div()
                        .text_size(ts(FONT_SM + 0.5))
                        .text_color(rgb(p.muted))
                        .child(format!("@{}", info.username)),
                ),
        );
    let role = info.role.as_deref().and_then(role_label);
    if role.is_some() || info.status.is_some() || !info.roles.is_empty() {
        body = body.child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .when_some(role, |d, (label, color)| {
                    d.child(
                        div()
                            .px(px(8.))
                            .h(px(22.))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .rounded_full()
                            .bg(with_alpha(color, 0.14))
                            .text_size(ts(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(color))
                            .child(icon(icons::STAR, 9.))
                            .child(label),
                    )
                })
                .children(info.roles.iter().map(|(name, color)| {
                    div()
                        .px(px(8.))
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .rounded_full()
                        .bg(gpui::rgba(p.glass_elevated))
                        .border_1()
                        .border_color(gpui::rgba(p.glass_border))
                        .text_size(ts(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child(crate::ui::channels::role_dot(*color, 8., p))
                        .child(name.clone())
                }))
                .when_some(info.status.clone(), |d, (label, color)| {
                    d.child(
                        div()
                            .px(px(8.))
                            .h(px(22.))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .rounded_full()
                            .bg(gpui::rgba(p.glass_elevated))
                            .text_size(ts(11.))
                            .text_color(rgb(p.text))
                            .child(div().size(px(7.)).rounded_full().bg(rgb(color)))
                            .child(label),
                    )
                }),
        );
    }
    body = body.child(
        div()
            .p_3()
            .rounded(rad(10.))
            .bg(with_alpha(p.base, 0.45))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(ts(FONT_SM - 1.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.muted))
                    .child("SOBRE MIM"),
            )
            .child(
                div()
                    .text_size(ts(FONT))
                    .text_color(rgb(if info.bio.is_empty() { p.muted } else { p.text }))
                    .child(if info.bio.is_empty() {
                        "Nenhuma descrição ainda.".to_string()
                    } else {
                        info.bio.clone()
                    }),
            ),
    );
    let card = div().relative().w(px(CARD_W)).rounded(rad(16.)).border_1().text_color(rgb(p.text));
    let card = match theme {
        Some(theme) => {
            let mut shadows = elevation(1.2);
            shadows.extend(crate::ui::widgets::glow(theme.accent, 0.22, 34.));
            card.bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(rgb(theme.top), 0.),
                gpui::linear_color_stop(rgb(theme.bottom), 1.),
            ))
            .border_color(with_alpha(theme.accent, 0.45))
            .shadow(shadows)
            .child(theme.ambience(f32::from(rad(16.)), t))
        }
        None => card.bg(rgb(p.panel)).border_color(gpui::rgba(p.glass_border)).shadow(elevation(1.2)),
    };
    // The cutout around the avatar matches the card right under the banner.
    let cutout = theme.map_or(p.panel, |theme| theme.at(0.28));
    card.child(banner(info, p))
        .child(
            div()
                .absolute()
                .top(px(BANNER_H - avatar_size / 2.))
                .left(px(16.))
                .p(px(AVATAR_RING))
                .rounded_full()
                .bg(rgb(cutout))
                .child(decorated_avatar(
                    info.avatar.clone(),
                    avatar_size,
                    info.decoration.as_deref(),
                    t,
                )),
        )
        .child(body)
}

impl SealScreenApp {
    /// Friendship button under someone else's card: message a friend, accept their
    /// request, or send one to a group member.
    fn card_friend_actions(&self, user_id: &str, p: Palette, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let id = user_id.to_string();
        let button = if self.friend(user_id).is_some() {
            btn("card-message", None, "", p, Tone::Primary)
                .w_full()
                .child(crate::ui::icons::line_icon(
                    crate::ui::icons::line::MESSAGE,
                    15.,
                    crate::ui::theme::readable_name(0xFFFFFF, p.accent),
                ))
                .child("Abrir conversa privada")
                .on_click(cx.listener(move |this, _, _, _| {
                    this.profile_card = None;
                    this.open_dm(&id);
                }))
        } else if let Some(request) = self.friends.incoming.iter().find(|r| r.user.id == user_id) {
            let name = request.user.display_name.clone();
            btn("card-accept", Some(icons::CHECK), "Aceitar pedido de amizade", p, Tone::Primary)
                .w_full()
                .on_click(cx.listener(move |this, _, _, _| {
                    this.profile_card = None;
                    this.accept_friend(id.clone(), name.clone());
                }))
        } else if self.friends.outgoing.iter().any(|r| r.user.id == user_id) {
            btn("card-pending", None, "Pedido de amizade enviado", p, Tone::Secondary)
                .w_full()
                .opacity(0.7)
        } else {
            let username = self
                .selected
                .as_ref()
                .and_then(|g| g.members.iter().find(|m| m.id == user_id))
                .map(|m| m.username.clone())?;
            btn("card-add-friend", None, "", p, Tone::Secondary)
                .w_full()
                .child(crate::ui::icons::line_icon(crate::ui::icons::line::USER_PLUS, 15., p.text))
                .child("Adicionar amigo")
                .on_click(cx.listener(move |this, _, _, _| {
                    this.profile_card = None;
                    this.request_friendship(username.clone(), true);
                }))
        };
        Some(div().child(button))
    }

    /// What the card shows for `user_id`, from the selected group, our own profile or
    /// the friends list.
    pub(crate) fn profile_info(&self, user_id: &str) -> Option<ProfileInfo> {
        let member = self
            .selected
            .as_ref()
            .and_then(|g| g.members.iter().find(|m| m.id == user_id));
        let is_me = self.me() == Some(user_id);
        let online = is_me
            || self
                .selected
                .as_ref()
                .and_then(|g| self.room_online.get(&g.id))
                .is_some_and(|set| set.contains(user_id));
        let streaming = self.streams.iter().any(|s| s.user_id == user_id);
        if let Some(friend) = self.friend(user_id) {
            // Friends: where they are across every room, not just the open one.
            let presence = self.presence(friend);
            let status = Some(self.presence_label(&presence, self.palette()));
            let user = &friend.user;
            return Some(ProfileInfo {
                banner: self.banner_for(&user.id, user.banner_version),
                banner_color: user.banner_color,
                display_name: user.display_name.clone(),
                username: user.username.clone(),
                name_color: user.name_color,
                font: user.name_font.clone(),
                decoration: user.decoration.clone(),
                theme: user.profile_theme.clone(),
                bio: user.bio.clone(),
                avatar: self.avatar_for(&user.id),
                role: member
                    .filter(|_| !self.selected.as_ref().is_some_and(|g| g.is_dm()))
                    .map(|m| m.role.clone()),
                roles: self.card_roles(member),
                status,
            });
        }
        let status = Some(if streaming {
            ("Ao vivo".to_string(), self.palette().danger)
        } else if online {
            ("Online".to_string(), self.palette().green)
        } else {
            ("Offline".to_string(), self.palette().muted)
        });
        if let Some(m) = member {
            return Some(ProfileInfo {
                banner: self.banner_for(&m.id, m.banner_version),
                banner_color: m.banner_color,
                display_name: m.display_name.clone(),
                username: m.username.clone(),
                name_color: m.name_color,
                font: m.name_font.clone(),
                decoration: m.decoration.clone(),
                theme: m.profile_theme.clone(),
                bio: m.bio.clone(),
                avatar: self.avatar_for(&m.id),
                role: Some(m.role.clone()),
                roles: self.card_roles(Some(m)),
                status,
            });
        }
        if let Some(user) = self.known_user(user_id).filter(|_| self.me() != Some(user_id)) {
            // Someone from a pending friend request.
            return Some(ProfileInfo {
                banner: self.banner_for(&user.id, user.banner_version),
                banner_color: user.banner_color,
                display_name: user.display_name.clone(),
                username: user.username.clone(),
                name_color: user.name_color,
                font: user.name_font.clone(),
                decoration: user.decoration.clone(),
                theme: user.profile_theme.clone(),
                bio: user.bio.clone(),
                avatar: self.avatar_for(&user.id),
                role: None,
                roles: Vec::new(),
                status: None,
            });
        }
        let user = self.user.as_ref().filter(|u| u.id == user_id)?;
        Some(ProfileInfo {
            banner: self.banner_for(&user.id, user.banner_version),
            banner_color: user.banner_color,
            display_name: user.display_name.clone(),
            username: user.username.clone(),
            name_color: user.name_color,
            font: user.name_font.clone(),
            decoration: user.decoration.clone(),
            theme: user.profile_theme.clone(),
            bio: user.bio.clone(),
            avatar: self.avatar_for(&user.id),
            role: None,
            roles: Vec::new(),
            status,
        })
    }

    fn card_roles(&self, member: Option<&sealscreen_cloud::Member>) -> Vec<(String, Option<u32>)> {
        match (self.selected.as_ref().filter(|g| !g.is_dm()), member) {
            (Some(group), Some(member)) => self.member_role_tags(group, &member.roles),
            _ => Vec::new(),
        }
    }

    pub(crate) fn open_profile_card(&mut self, user_id: String, x: f32, y: f32) {
        if self.profile_card.as_ref().is_some_and(|c| c.user_id == user_id) {
            self.profile_card = None;
            return;
        }
        self.member_menu = None;
        self.profile_card = Some(ProfileCard {
            user_id,
            x,
            y,
            anim: 0.,
            height: Default::default(),
        });
    }

    /// Over the card's avatar: opens the full profile, ringed while hovered.
    fn card_avatar_button(&self, user_id: &str, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let id = user_id.to_string();
        // The ring hugs the avatar, inside its cutout.
        let ring = 2.;
        let inset = AVATAR_RING - ring;
        div()
            .id("card-avatar")
            .absolute()
            .top(px(BANNER_H - AVATAR / 2. + inset))
            .left(px(16. + inset))
            .size(px(AVATAR + ring * 2.))
            .rounded_full()
            .cursor_pointer()
            .border_2()
            .border_color(with_alpha(p.accent, 0.))
            .hover(move |s| s.border_color(with_alpha(p.accent, 0.8)).bg(with_alpha(0xFFFFFF, 0.08)))
            .tooltip(crate::ui::widgets::tip("Ver perfil", p))
            .on_click(cx.listener(move |this, _, _, _| this.open_full_profile(id.clone())))
    }

    pub(crate) fn update_profile_card(&mut self, dt: f32) {
        let motion = self.settings.motion_speed();
        if let Some(card) = &mut self.profile_card {
            crate::ui::anim::approach(&mut card.anim, 1., 16., dt, motion);
        }
    }

    pub(crate) fn profile_card_view(
        &self,
        viewport: gpui::Size<gpui::Pixels>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let card = self.profile_card.as_ref().unwrap();
        let t = self.start_time.elapsed().as_secs_f32();
        let is_me = self.me() == Some(card.user_id.as_str());
        let info = self.profile_info(&card.user_id);
        // Buttons sit on the card, so they take its (possibly themed) colors.
        let cp = info.as_ref().map_or(p, |info| card_palette(info, p));
        let actions = (!is_me).then(|| self.card_friend_actions(&card.user_id, cp, cx)).flatten();
        let content = match info {
            Some(info) => card_body(&info, p, t)
                .child(self.card_avatar_button(&card.user_id, cp, cx))
                .when_some(actions, |d, actions| d.child(div().px_4().pb_4().child(actions)))
                .when(is_me, |d| {
                d.child(
                    div().px_4().pb_4().child(
                        btn("card-edit-profile", Some(icons::EDIT), "Editar perfil", cp, Tone::Secondary)
                            .w_full()
                            .on_click(cx.listener(|this, _, _, _| {
                                this.profile_card = None;
                                this.open_profile();
                            })),
                    ),
                )
            }),
            None => div(),
        };
        // Open beside the mouse, flipped to the other side or pushed up to stay inside
        // the window. Its real height is known from the first frame on (it shows from
        // transparent, so the first guess never shows).
        let (width, edge) = (CARD_W, 10.);
        let height = match card.height.get() {
            0. => 360.,
            measured => measured,
        };
        let (vw, vh) = (f32::from(viewport.width), f32::from(viewport.height));
        let x = if card.x + 12. + width < vw - edge {
            card.x + 12.
        } else {
            card.x - 12. - width
        }
        .clamp(edge, (vw - width - edge).max(edge));
        let y = (card.y - 60.).min(vh - height - edge).max(50.);
        let measured = card.height.clone();
        let shown = ease_out_back(card.anim);
        div()
            .id("profile-card-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, _| this.profile_card = None),
            )
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(|this, _, _, _| this.profile_card = None),
            )
            .child(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y + (1. - shown) * 10.))
                    .opacity(card.anim)
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(content)
                    .child(
                        gpui::canvas(
                            move |bounds, window, _| {
                                let height = f32::from(bounds.size.height);
                                if (measured.get() - height).abs() > 0.5 {
                                    measured.set(height);
                                    window.refresh();
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    ),
            )
    }
}
