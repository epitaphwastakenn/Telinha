//! Signed-in layout, like Discord: the group rail, the channel column, the content
//! (friends page, a private conversation or a group's stage) and a right panel
//! (active friends, the friend's profile or the group's people).

use crate::SealScreenApp;
use crate::ui::anim::{ease_out_cubic, pulse};
use crate::ui::icons::{self, icon, line, line_icon};
use crate::ui::theme::{FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::widgets::{
    Tone, banner, brand, btn, glow, live_badge, loading_dots, tip, tip_keys, tip_owned,
};
use gpui::{Context, FontWeight, div, prelude::*, px, rgb};
use sealscreen_cloud::Group;

/// How the right-hand panel (people, friend profile, "Ativo agora") fits.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum RightPanel {
    #[default]
    Full,
    /// Only the thin rail with avatars (collapsed, or no room for the full panel).
    Rail,
    Hidden,
}

/// Widths of the signed-in layout for the current window, so small windows and
/// low resolutions keep every button visible instead of cutting them off.
#[derive(Clone, Copy, Default, Debug)]
pub struct Layout {
    pub sidebar: f32,
    pub right: RightPanel,
    pub right_w: f32,
    /// What is left for the header, stage and chat.
    pub content: f32,
}

impl Layout {
    /// Content narrower than this hides the header chips and secondary labels.
    pub fn tight(&self) -> bool {
        self.content < 700.
    }
    /// Narrower than this, header buttons show only their icons.
    pub fn compact(&self) -> bool {
        self.content < 540.
    }
}

/// Least room the content keeps before the right panel shrinks to a rail, and
/// before the rail disappears.
const CONTENT_FOR_PANEL: f32 = 440.;
const CONTENT_FOR_RAIL: f32 = 400.;

pub fn compute_layout(
    viewport: f32,
    sidebar_width: f32,
    members_width: f32,
    members_open: bool,
    members_anim: f32,
) -> Layout {
    use crate::ui::theme::{MEMBERS_MAX, MEMBERS_MIN, RAIL_W, SERVER_RAIL_W, SIDEBAR_MAX, SIDEBAR_MIN};
    let sidebar = sidebar_width
        .clamp(SIDEBAR_MIN, SIDEBAR_MAX)
        .min((viewport * 0.24).max(SIDEBAR_MIN));
    let free = viewport - SERVER_RAIL_W - sidebar;
    let panel = members_width
        .clamp(MEMBERS_MIN, MEMBERS_MAX)
        .min((viewport * 0.26).max(MEMBERS_MIN));
    let collapsed = !members_open && members_anim <= 0.01;
    let (right, right_w) = if !collapsed && free - panel >= CONTENT_FOR_PANEL {
        (RightPanel::Full, RAIL_W + (panel - RAIL_W) * members_anim)
    } else if free - RAIL_W >= CONTENT_FOR_RAIL {
        (RightPanel::Rail, RAIL_W)
    } else {
        (RightPanel::Hidden, 0.)
    };
    Layout { sidebar, right, right_w, content: free - right_w }
}

fn chip(color: u32, text: String, dot: bool, p: Palette) -> gpui::Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(5.))
        .px(px(8.))
        .h(px(22.))
        .rounded_full()
        .bg(if dot {
            with_alpha(color, 0.12)
        } else {
            gpui::rgba(p.glass_elevated)
        })
        .text_size(ts(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(if dot { color } else { p.muted }))
        .when(dot, |d| {
            d.child(div().size(px(6.)).rounded_full().bg(rgb(color)))
        })
        .child(text)
}

impl SealScreenApp {
    /// The app's ambient light: soft glows in the accent and two neighbouring hues that
    /// drift slowly behind the glass, a little brighter while a stream is on screen.
    pub(crate) fn app_light(&self, p: Palette) -> Option<gpui::Div> {
        if !self.settings.ambient {
            return None;
        }
        let strength = [0.5, 0.5, 0.8, 1.15][usize::from(self.settings.ambient_level.min(3))];
        let live = !self.frames.is_empty() || self.sharing;
        let still = self.settings.still_art || self.settings.motion_speed().is_none();
        // The drift is slow enough to follow whatever else redraws the window: the
        // light never asks for frames of its own.
        let t = if still { 0. } else { self.start_time.elapsed().as_secs_f32() };
        let t = if crate::ui::anim::calm() { t * 0.5 } else { t };
        let accent = p.accent;
        Some(
            div().absolute().inset_0().child(
                gpui::canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        use crate::ui::art::wave;
                        let mut pen = crate::ui::art::Pen::new(window, bounds);
                        let (w, h) = (pen.w, pen.h);
                        if !(w > 8. && h > 8.) {
                            return;
                        }
                        let (hue, saturation, value) = crate::ui::picker::rgb_to_hsv(accent);
                        let colors = [
                            accent,
                            crate::ui::picker::hsv_to_rgb((hue + 38.) % 360., saturation, value),
                            crate::ui::picker::hsv_to_rgb((hue + 322.) % 360., saturation * 0.85, value),
                        ];
                        let boost = if live { 1.35 } else { 1. };
                        for (i, color) in colors.into_iter().enumerate() {
                            let f = i as f32;
                            let x = w * (0.12 + 0.76 * wave(t * 0.045 + f * 2.1));
                            // Two lights along the top, one low.
                            let y = if i == 2 { h * (0.86 + 0.08 * wave(t * 0.05)) } else { h * (0.04 + 0.1 * wave(t * 0.06 + f * 1.3)) };
                            let alpha = strength * boost * (0.22 + 0.07 * wave(t * 0.25 + f * 1.7)) * if i == 2 { 0.7 } else { 1. };
                            pen.glow_box(x, y, w * 0.34, h * 0.3, color, alpha);
                        }
                    },
                )
                .size_full(),
            ),
        )
    }

    /// Soft accent wash behind the top of a surface.
    pub(crate) fn ambient(&self, p: Palette, height: f32) -> Option<gpui::Div> {
        self.settings.ambient.then(|| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(height))
                .bg(gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(with_alpha(p.accent, 0.11), 0.),
                    gpui::linear_color_stop(with_alpha(p.accent, 0.), 1.),
                ))
        })
    }

    /// Start/stop sharing, shown in the header of groups and private conversations.
    pub(crate) fn share_button(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let t = self.start_time.elapsed().as_secs_f32();
        let compact = self.layout.compact();
        let preparing = self.loading && self.stream_stop.is_some() && !self.sharing;
        let other_room = self.sharing_group.as_deref() != self.selected.as_ref().map(|g| g.id.as_str());
        let other_channel = !other_room
            && self.selected.as_ref().is_some_and(|g| !g.is_dm())
            && self.sharing_channel.is_some()
            && self.sharing_channel != self.stage_channel_id();
        // Restricted stage: only some roles may share here.
        let locked = if self.sharing { None } else { self.current_stream_channel().filter(|c| !self.can_talk(c)) };
        if preparing {
            btn("share", None, "", p, Tone::Secondary)
                .h(px(32.))
                .when(!compact, |d| d.w(px(150.)))
                .child(loading_dots(t, p.accent))
                .when(!compact, |d| d.child("Preparando"))
        } else if self.sharing {
            let label = match (compact, other_room, other_channel) {
                (true, _, _) => "",
                (false, true, _) => "Parar (em outra sala)",
                (false, false, true) => "Parar (em outro canal)",
                (false, false, false) => "Parar transmissão",
            };
            btn("share", Some(icons::STOP), label, p, Tone::Danger)
                .h(px(32.))
                .when(compact, |d| d.w(px(36.)).px_0())
        } else if let Some(channel) = locked {
            return btn("share", None, "", p, Tone::Secondary)
                .h(px(32.))
                .opacity(0.6)
                .when(compact, |d| d.w(px(36.)).px_0())
                .child(line_icon(line::LOCK, 15., p.muted))
                .when(!compact, |d| d.child("Compartilhar tela"))
                .tooltip(tip_owned(format!("Só alguns cargos podem transmitir em {}", channel.name), p));
        } else {
            btn("share", None, "", p, Tone::Primary)
                .h(px(32.))
                .when(compact, |d| d.w(px(36.)).px_0())
                .child(line_icon(line::SHARE, 15., crate::ui::theme::readable_name(0xFFFFFF, p.accent)))
                .when(!compact, |d| d.child("Compartilhar tela"))
        }
        .tooltip(tip_keys(
            if self.sharing {
                "Encerrar sua transmissão"
            } else if self.dm_partner().is_some() {
                "Só este amigo vai poder assistir"
            } else {
                "Escolher tela e áudio"
            },
            crate::ui::shortcuts::shown("compartilhar"),
            p,
        ))
        .on_click(cx.listener(|this, _, _, _| this.toggle_share()))
    }

    /// Discord-style bar on top of a group's stage.
    fn group_header(&self, group: &Group, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let (tight, compact) = (self.layout.tight(), self.layout.compact());
        let can_invite = group
            .members
            .iter()
            .find(|member| Some(member.id.as_str()) == self.me())
            .is_some_and(|member| member.role != "member");
        let remaining = 25usize.saturating_sub(group.members.len()).max(1) as u8;
        let online = self.room_online.get(&group.id).map_or(0, |s| s.len()).max(1);
        let channel = if self.chat.stage_view { self.current_stream_channel() } else { self.current_text_channel() };
        let title = channel.map_or_else(
            || if self.chat.stage_view { "palco".to_string() } else { "chat".to_string() },
            |c| c.name.clone(),
        );
        let restricted = channel.filter(|c| c.restricted).cloned();
        div()
            .h(px(48.))
            .flex_shrink_0()
            .px_4()
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(gpui::rgba(p.glass_border))
            .overflow_hidden()
            .child(line_icon(if self.chat.stage_view { line::STAGE } else { line::HASH }, 20., p.muted))
            .child(
                div()
                    .flex_shrink()
                    .min_w(px(40.))
                    .text_size(ts(15.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.text))
                    .truncate()
                    .child(title),
            )
            .when_some(restricted, |d, channel| {
                d.child(
                    div()
                        .id("header-restricted")
                        .flex_shrink_0()
                        .tooltip(SealScreenApp::restricted_tip(&channel, p))
                        .child(line_icon(line::LOCK, 14., p.muted)),
                )
            })
            // Chips sit in a shrinking box, so they are clipped before any button.
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .when(!tight, |d| {
                        d.child(div().w(px(1.)).h(px(22.)).flex_shrink_0().bg(gpui::rgba(p.glass_border)))
                            .child(chip(
                                p.muted,
                                match group.members.len() {
                                    1 => "1 integrante".into(),
                                    n => format!("{n} integrantes"),
                                },
                                false,
                                p,
                            ))
                            .child(chip(p.green, format!("{online} online"), true, p))
                            .when(!self.streams.is_empty(), |d| {
                                d.child(chip(p.danger, format!("{} ao vivo", self.streams.len()), true, p))
                            })
                    }),
            )
            .when(can_invite, |d| {
                d.child(
                    btn("invite", None, "", p, Tone::Secondary)
                        .h(px(32.))
                        .when(compact, |d| d.w(px(36.)).px_0().tooltip(tip("Convidar", p)))
                        .child(line_icon(line::USER_PLUS, 15., p.text))
                        .when(!compact, |d| d.child("Convidar"))
                        .when(self.invite_menu_open, |d| {
                            d.border_color(with_alpha(p.accent, 0.6)).bg(p.active())
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.invite_uses = this.invite_uses.clamp(1, remaining);
                            this.invite_menu_open = !this.invite_menu_open;
                            this.member_menu = None;
                            cx.notify();
                        })),
                )
            })
            .child(self.share_button(p, cx))
    }

    /// Stage of the open group or private conversation, with its header and status bar.
    fn room_content(
        &self,
        group: &Group,
        p: Palette,
        fullscreen: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let t = self.start_time.elapsed().as_secs_f32();
        let preparing = self.loading && self.stream_stop.is_some() && !self.sharing;
        let header = if fullscreen {
            None
        } else if let Some(friend) = self.dm_partner() {
            Some(self.dm_header(friend, p, cx))
        } else {
            Some(self.group_header(group, p, cx))
        };
        // Groups switch between #chat and the stage; a private conversation keeps its
        // chat under the stage while someone there is live, unless the viewer let the
        // stage grow over it.
        let dm_live = self.dm_live();
        let cover = if dm_live && !fullscreen { ease_out_cubic(self.chat.dm_hidden_anim) } else { 0. };
        // Switching between them slides (`room_swap`), and the frame the old one is
        // captured in still draws it.
        let stage_view = self.room_swap.shown(self.chat.stage_view);
        let chat_shown = !fullscreen && if group.is_dm() { cover < 1. } else { !stage_view };
        let stage_shown = fullscreen || (!group.is_dm() && stage_view) || dm_live;
        let chat_room = if stage_view == self.chat.stage_view {
            self.drawn_chat_room().map(str::to_string)
        } else {
            // The text channel's chat, kept while the stage takes over.
            self.text_chat_room().map(str::to_string)
        };
        // Built only when shown: the stage's idle glow keeps redrawing the window.
        let body = stage_shown.then(|| {
            let mut body = div()
                .relative()
                .min_h(px(0.))
                .min_w(px(0.))
                .flex()
                .flex_col()
                .when(!chat_shown, |d| d.flex_1())
                .when(chat_shown, |d| {
                    // Growing over the chat, it may pass the room's height (the header
                    // takes some): let it shrink to what is left.
                    d.h(gpui::relative(0.58 + 0.42 * cover))
                        .when(cover == 0., |d| d.flex_shrink_0())
                        .border_b_1()
                        .border_color(gpui::rgba(p.glass_border))
                })
                .when(!fullscreen, |d| d.gap_3().p_4())
                .when_some(self.ambient(p, 220.).filter(|_| !fullscreen), |d, glow| d.child(glow));
            if let Some(code) = self.recovery_code.clone().filter(|_| !fullscreen) {
                body = body.child(
                    banner("Salve seu código de recuperação. Ele só aparece uma vez.", p).child(
                        btn("recovery", Some(icons::COPY), "Copiar código", p, Tone::Secondary)
                            .h(px(28.))
                            .text_size(ts(11.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(code.clone()));
                                this.recovery_code = None;
                            })),
                    ),
                );
            }
            body = body.child(self.stage(p, fullscreen, cx));
            if !fullscreen && self.settings.status_bar {
                let used = self
                    .usage
                    .as_ref()
                    .map(|usage| usage.reserved_bytes as f64 / 1_000_000_000.)
                    .unwrap_or(0.);
                let mine = self
                    .streams
                    .iter()
                    .find(|s| self.me() == Some(s.user_id.as_str()));
                let status = if let Some(mine) = mine {
                    format!(
                        "{}×{} · {} FPS · {} kbps",
                        mine.width, mine.height, mine.fps, mine.bitrate_kbps
                    )
                } else if preparing {
                    "Conectando ao servidor de mídia…".into()
                } else if !self.watching.is_empty() {
                    match self.watching.len() {
                        1 => "Assistindo 1 transmissão".into(),
                        n => format!("Assistindo {n} transmissões"),
                    }
                } else if !self.streams.is_empty() {
                    "Escolha uma transmissão para assistir".into()
                } else if let Some(friend) = self.dm_partner() {
                    format!("Conversa privada com {}", friend.user.display_name)
                } else {
                    "Pronto para compartilhar".into()
                };
                let indicator = if self.sharing {
                    live_badge(p, pulse(t, 0.55), "AO VIVO")
                } else {
                    div()
                        .size(px(7.))
                        .rounded_full()
                        .bg(rgb(if self.watching.is_empty() { p.muted } else { p.blue }))
                };
                body = body.child(
                    div()
                        .h(px(34.))
                        .flex_shrink_0()
                        .px_3()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(rad(10.))
                        .bg(with_alpha(p.base, 0.3))
                        .border_1()
                        .border_color(gpui::rgba(p.glass_border))
                        .child(indicator)
                        .child(div().text_size(ts(11.5)).text_color(rgb(p.text)).child(status))
                        .child(div().flex_1())
                        .when(self.dm_partner().is_some(), |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_size(ts(11.))
                                    .text_color(rgb(p.accent))
                                    .child(line_icon(line::LOCK, 11., p.accent))
                                    .child("Só vocês dois"),
                            )
                        })
                        .when(!self.layout.tight(), |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(ts(11.))
                                    .text_color(rgb(p.muted))
                                    .child(icon(icons::CLOUD, 11.))
                                    .child(format!("Tráfego do app: {used:.1} / 1000 GB")),
                            )
                        }),
                );
            }
            body
        });
        div()
            .id("room-content")
            .relative()
            .flex_1()
            .h_full()
            .min_h(px(0.))
            .min_w(px(0.))
            .flex()
            .flex_col()
            .bg(p.content_bg())
            .children(header)
            .child(
                // Everything under the header: it comes in from the side of the view
                // picked when a group swaps its chat and stage. Clipped, so nothing slides
                // over the header.
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(self.room_swap.area.cover())
                    .child(
                        div()
                            .relative()
                            .left(px(self.room_swap.incoming(self.settings.motion_speed())))
                            .flex_1()
                            .min_h(px(0.))
                            .flex()
                            .flex_col()
                            .children(body)
                            .when(chat_shown, |d| match chat_room {
                                // Clipped while the stage slides over it.
                                Some(room) if cover > 0. => d.child(
                                    div()
                                        .flex_1()
                                        .min_h(px(0.))
                                        .flex()
                                        .flex_col()
                                        .overflow_hidden()
                                        .child(self.chat_view(&room, p, cx)),
                                ),
                                Some(room) => d.child(self.chat_view(&room, p, cx)),
                                // The group's channels are still on their way.
                                None => d.child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(loading_dots(t, p.accent)),
                                ),
                            }),
                    ),
            )
    }

    /// What the content area of the open room shows, for `room_swap`: a group's chat
    /// (false) or stage (true). `None` where nothing swaps (Home, private conversations,
    /// full screen).
    pub(crate) fn swap_key(&self, fullscreen: bool) -> Option<(String, bool)> {
        let group = self.selected.as_ref().filter(|g| !self.home && !g.is_dm() && !fullscreen)?;
        Some((group.id.clone(), self.chat.stage_view))
    }

    /// Shown when there is no group yet and Home is not open.
    fn no_group_view(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.start_time.elapsed().as_secs_f32();
        let float = (t * 1.3).sin() * 5.;
        div()
            .relative()
            .flex_1()
            .h_full()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .p_4()
            .text_center()
            .bg(p.content_bg())
            .when_some(self.ambient(p, 260.), |d, glow| d.child(glow))
            .child(
                div()
                    .mt(px(float))
                    .mb(px(-float))
                    .size(px(120.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(with_alpha(p.accent, 0.08))
                    .border_1()
                    .border_color(with_alpha(p.accent, 0.25))
                    .shadow(glow(p.accent, 0.25 + 0.15 * pulse(t, 0.4), 40.))
                    .child(brand(72.)),
            )
            .child(
                div()
                    .mt_3()
                    .text_size(ts(26.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.text))
                    .child("Um lugar para assistir juntos"),
            )
            .child(
                div()
                    .max_w(px(420.))
                    .text_size(ts(14.))
                    .text_color(rgb(p.muted))
                    .child("Crie um grupo, chame seus amigos com um código de convite e compartilhe sua tela com áudio."),
            )
            .child(
                btn("first-group", Some(icons::ADD), "Criar um grupo", p, Tone::Primary)
                    .mt_3()
                    .h(px(40.))
                    .px_5()
                    .on_click(cx.listener(|this, _, window, _| {
                        this.create_group_open = true;
                        this.create_group_anim = 0.;
                        this.set_field(crate::Field::GroupName);
                        this.focus.focus(window);
                    })),
            )
            .child(
                div()
                    .text_size(ts(FONT_SM))
                    .text_color(rgb(p.muted))
                    .child("Recebeu um convite? Ele aparece em Amigos → Pendentes."),
            )
    }

    pub(crate) fn room_view(
        &self,
        p: Palette,
        fullscreen: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        if fullscreen && let Some(group) = &self.selected {
            return div().size_full().child(self.room_content(group, p, true, cx));
        }
        // Discord's left side: the group rail and the channel column, with the profile
        // card spanning both at the bottom. The column's background runs to the bottom,
        // behind the card. Each is a single layer of glass, so the column matches the
        // members panel on the right: the rail's color stays beside the column, not under
        // it, except outside the column's rounded corner.
        let corner = f32::from(crate::ui::theme::rad(12.));
        let rail_color = p.rail_bg();
        let left = div()
            .relative()
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(px(crate::ui::theme::SERVER_RAIL_W))
                    .bg(rail_color),
            )
            .child(
                gpui::canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        // The rail's color outside the column's rounded top-left corner.
                        let origin = bounds.origin;
                        let at = |x: f32, y: f32| origin + gpui::point(px(x), px(y));
                        let mut path = gpui::PathBuilder::fill();
                        path.move_to(at(0., 0.));
                        path.line_to(at(corner, 0.));
                        path.arc_to(
                            gpui::point(px(corner), px(corner)),
                            px(0.),
                            false,
                            false,
                            at(0., corner),
                        );
                        path.close();
                        if let Ok(path) = path.build() {
                            window.paint_path(path, rail_color);
                        }
                    },
                )
                .absolute()
                .top_0()
                .left(px(crate::ui::theme::SERVER_RAIL_W))
                .size(px(corner)),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(crate::ui::theme::SERVER_RAIL_W))
                    .right_0()
                    .bg(p.channel_bg())
                    .rounded_tl(crate::ui::theme::rad(12.))
                    .border_t_1()
                    .border_l_1()
                    .border_color(gpui::rgba(p.glass_border)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .child(self.rail(p, cx))
                    .child(self.sidebar(p, cx)),
            )
            .child(self.user_card(p, cx));
        // Everything right of the channel column changes with the page: when it does, the
        // content rises in from the rail's side, then the right panel just after it, over
        // the old page falling away (`page`). Clipped, so nothing slides over the title bar.
        let motion = self.settings.motion_speed();
        let (content_y, content_alpha) = self.page.entrance(1, motion);
        let (panel_y, panel_alpha) = self.page.entrance(2, motion);
        let panel = |panel: gpui::AnyElement| {
            div()
                .relative()
                .top(px(panel_y))
                .opacity(panel_alpha)
                .h_full()
                .flex()
                .flex_shrink_0()
                .child(panel)
        };
        let mut main = div()
            .relative()
            .flex_1()
            .h_full()
            .min_w(px(0.))
            .flex()
            .overflow_hidden()
            .child(self.page.main.cover());
        let mut share_modal = None;
        match &self.selected {
            None if self.home => {
                main = main.child(
                    div()
                        .relative()
                        .top(px(content_y))
                        .opacity(content_alpha)
                        .flex_1()
                        .h_full()
                        .min_w(px(0.))
                        .flex()
                        .bg(p.content_bg())
                        .child(self.friends_page(p, cx)),
                );
                if self.layout.right != RightPanel::Hidden {
                    main = main.child(panel(self.active_now_panel(p, cx)));
                }
            }
            None => main = main.child(self.no_group_view(p, cx).top(px(content_y)).opacity(content_alpha)),
            Some(group) => {
                main = main.child(
                    self.room_content(group, p, false, cx).top(px(content_y)).opacity(content_alpha),
                );
                if self.layout.right != RightPanel::Hidden {
                    main = match self.dm_partner() {
                        Some(friend) => main.child(panel(self.dm_profile_panel(friend, p, cx))),
                        None if !group.is_dm() => {
                            main.child(panel(self.members_view(p, cx).into_any_element()))
                        }
                        None => main,
                    };
                }
                share_modal = self.share_modal(p, cx);
            }
        }
        let mut layout = div()
            .relative()
            .flex()
            .size_full()
            .min_h(px(0.))
            .child(left)
            .child(main)
            .children(share_modal);
        if let Some(profile) = self.profile_modal(p, cx) {
            layout = layout.child(profile);
        }
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_keeps_content_usable_at_any_width() {
        // Full HD: everything at its chosen width.
        let wide = compute_layout(1920., 260., 280., true, 1.);
        assert_eq!(wide.right, RightPanel::Full);
        assert_eq!(wide.sidebar, 260.);
        assert!(!wide.tight());
        // ~1070 px (the reported screenshots): panel stays, header goes compact.
        let laptop = compute_layout(1070., 260., 280., true, 1.);
        assert_eq!(laptop.right, RightPanel::Full);
        assert!(laptop.content >= CONTENT_FOR_PANEL && laptop.compact());
        // Narrower: the panel becomes its thin rail, then disappears.
        assert_eq!(compute_layout(900., 260., 280., true, 1.).right, RightPanel::Rail);
        let small = compute_layout(700., 420., 500., true, 1.);
        assert_eq!(small.right, RightPanel::Hidden);
        assert_eq!(small.sidebar, crate::ui::theme::SIDEBAR_MIN);
        assert!(small.content >= 400.);
        // A collapsed panel is a rail wherever it fits.
        assert_eq!(compute_layout(1920., 260., 280., false, 0.).right, RightPanel::Rail);
        for width in (700..=2560).step_by(10) {
            let layout = compute_layout(width as f32, 300., 320., true, 1.);
            assert!(layout.content >= 400., "{width}px deixa {} px", layout.content);
        }
    }
}
