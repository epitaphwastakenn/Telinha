//! The invite dialog, like Discord's "Convidar amigos": the group's code in a big field
//! with its copy button, how many people it lets in, and how long it lasts. Codes come
//! from the server and work for 24 hours.

use crate::SealScreenApp;
use crate::ui::anim::{clock, ease_out_back, ease_out_cubic, progress, redraw_at};
use crate::ui::icons::{self, icon, line, line_icon};
use crate::ui::shell;
use crate::ui::theme::{FONT, FONT_SM, Palette, mix, rad, readable_name, ts, with_alpha};
use crate::ui::toast::ToastKind;
use crate::ui::widgets::{
    TITLEBAR_H, Tone, btn, elevation, glow, group_avatar, loading_dots, tip, tip_keys,
};
use gpui::{ClipboardItem, Context, FontWeight, div, prelude::*, px, relative, rgb};
use std::time::{Duration, Instant};

/// How long the server keeps a code working.
const VALID_SECONDS: u64 = 24 * 3600;
/// Most people a group holds (the server's limit).
const GROUP_MAX: usize = 25;
/// How long the copy button says "Copiado!".
const COPIED_SECONDS: f32 = 1.6;
/// The swap between "Copiar" and "Copiado!".
const SWAP_SECONDS: f32 = 0.2;
/// Width of the dialog.
const DIALOG_W: f32 = 460.;

/// What the invite dialog keeps besides the code itself (`SealScreenApp::invite_code`).
#[derive(Default)]
pub struct InviteState {
    /// The code being made: for which group, with how many uses.
    pub(crate) asked: Option<(String, u8)>,
    /// When the shown code was made, and how many uses it allows.
    pub(crate) made: Option<(Instant, u8)>,
    /// When the code was copied last.
    pub(crate) copied: Option<Instant>,
    /// When the number of uses last changed, and which way (1 up, -1 down).
    pub(crate) stepped: Option<(Instant, f32)>,
}

/// "1 uso", "3 usos".
fn uses_label(n: u8) -> String {
    if n == 1 { "1 uso".into() } else { format!("{n} usos") }
}

/// How long a code made `age` ago still works, as the hint says it; `None` once expired.
fn validity(age: Duration) -> Option<String> {
    let left = Duration::from_secs(VALID_SECONDS).checked_sub(age)?;
    Some(match left.as_secs().div_ceil(3600) {
        24.. => "O código vale por 24 horas".into(),
        hours @ 2.. => format!("O código vale por mais {hours} horas"),
        _ => "O código vale por menos de 1 hora".into(),
    })
}

/// How far the copy button is into "Copiado!": past 1 as it lands, back to 0 once read.
fn copied_level(copied: Option<Instant>, motion: Option<f32>) -> f32 {
    let Some(at) = copied else { return 0. };
    let held = Duration::from_secs_f32(COPIED_SECONDS);
    if at.elapsed() < held {
        redraw_at(at + held);
        ease_out_back(progress(at, SWAP_SECONDS, motion))
    } else {
        1. - ease_out_cubic(progress(at + held, SWAP_SECONDS, motion))
    }
}

impl SealScreenApp {
    /// A new code arrived: copied at once, and shown in the dialog when it is for the
    /// open group.
    pub(crate) fn invite_made(&mut self, code: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
        let asked = self.invite_state.asked.take();
        let here = asked
            .as_ref()
            .is_none_or(|(group, _)| self.selected.as_ref().is_some_and(|g| &g.id == group));
        if here {
            let now = Instant::now();
            self.invite_state.made = Some((now, asked.map_or(self.invite_uses, |(_, uses)| uses)));
            self.invite_state.copied = Some(now);
            self.invite_code = Some(code);
        }
        // The dialog's button says it was copied; closed meanwhile, a toast does.
        if !(here && self.invite_menu_open) {
            self.toast(ToastKind::Success, "Convite criado e copiado para a área de transferência.");
        }
    }

    fn generate_invite(&mut self) {
        if self.invite_state.asked.is_some() {
            return;
        }
        // People may have joined since the limit was picked.
        let members = self.selected.as_ref().map_or(0, |g| g.members.len());
        let remaining = GROUP_MAX.saturating_sub(members).max(1) as u8;
        self.invite_uses = self.invite_uses.clamp(1, remaining);
        self.create_invite();
    }

    fn copy_invite(&mut self, cx: &mut Context<Self>) {
        let Some(code) = self.invite_code.clone() else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(code));
        let now = Instant::now();
        // Copied again while it still says so: it keeps saying so, for longer.
        let saying = self
            .invite_state
            .copied
            .is_some_and(|at| at.elapsed().as_secs_f32() < COPIED_SECONDS);
        self.invite_state.copied = Some(if saying {
            now.checked_sub(Duration::from_secs_f32(SWAP_SECONDS)).unwrap_or(now)
        } else {
            now
        });
        cx.notify();
    }

    fn step_invite_uses(&mut self, by: i8, max: u8) {
        let uses = self.invite_uses.clamp(1, max);
        let next = uses.saturating_add_signed(by).clamp(1, max);
        if next != uses {
            self.invite_uses = next;
            self.invite_state.stepped = Some((Instant::now(), f32::from(by.signum())));
        }
    }

    /// The invite dialog over the open group, faded and risen in with `invite_anim`.
    pub(crate) fn invite_dialog(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let anim = self.invite_anim;
        let open = self.invite_menu_open;
        let motion = self.settings.motion_speed();
        let state = &self.invite_state;
        let (name, group_id, members) = self
            .selected
            .as_ref()
            .map(|g| (g.name.clone(), g.id.clone(), g.members.len()))
            .unwrap_or_default();
        let remaining = GROUP_MAX.saturating_sub(members).max(1) as u8;
        let full = members >= GROUP_MAX;
        let uses = self.invite_uses.clamp(1, remaining);
        let busy = state.asked.as_ref().is_some_and(|(group, _)| *group == group_id);
        let expired = self.invite_code.is_some()
            && state.made.is_some_and(|(at, _)| validity(at.elapsed()).is_none());
        let has_code = self.invite_code.is_some() && !expired;
        // Making a new one, the field says so instead of showing the old code.
        let code = self.invite_code.clone().filter(|_| has_code && !busy);
        let made_uses = state.made.map_or(uses, |(_, n)| n);
        // The limit changed since the code was made: only a new code takes it.
        let stale = code.is_some() && made_uses != uses;
        let on_accent = readable_name(0xFFFFFF, p.accent);
        let on_green = readable_name(0xFFFFFF, p.green);

        let shown = if open { ease_out_back(anim) } else { anim };
        // Opening, the parts follow one another in; closing, they leave together.
        let part = |i: f32| {
            if !open {
                return 1.;
            }
            let delay = i * 0.1;
            ease_out_cubic(((anim - delay) / (1. - delay)).clamp(0., 1.))
        };
        let enter = |d: gpui::Div, i: f32| {
            let t = part(i);
            d.relative().opacity(t).top(px((1. - t) * 10.))
        };

        let close = div()
            .id("invite-close")
            .flex_shrink_0()
            .size(px(32.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(p.hover()))
            .active(|s| s.opacity(0.7))
            .tooltip(tip_keys("Fechar", "Esc", p))
            .child(line_icon(line::X, 17., p.muted))
            .on_click(cx.listener(|this, _, _, cx| {
                this.invite_menu_open = false;
                cx.notify();
            }));
        let header = div()
            .flex_shrink_0()
            .px_5()
            .pt_5()
            .pb_4()
            .flex()
            .items_center()
            .gap(px(14.))
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .child(group_avatar(&name, self.group_icon_for(&group_id), 48.))
                    .child(
                        div()
                            .absolute()
                            .right(px(-6.))
                            .bottom(px(-6.))
                            .size(px(24.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(rgb(p.accent))
                            .border_2()
                            .border_color(rgb(p.panel))
                            .shadow(glow(p.accent, 0.35, 10.))
                            .child(line_icon(line::USER_PLUS, 12., on_accent)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.muted))
                            .child("Convidar amigos para"),
                    )
                    .child(
                        div()
                            .text_size(ts(19.))
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(name.clone()),
                    ),
            )
            .child(close);

        // The code's field: the code (or what is going on) and the main action.
        let level = copied_level(state.copied, motion);
        let lit = level.clamp(0., 1.);
        let (reveal, sweep) = state.made.filter(|_| code.is_some()).map_or((1., 1.), |(at, _)| {
            (ease_out_cubic(progress(at, 0.28, motion)), progress(at, 0.6, motion))
        });
        let content = if busy {
            div()
                .text_size(ts(FONT + 0.5))
                .text_color(rgb(p.muted))
                .child("Gerando um código…")
        } else if let Some(code) = &code {
            div()
                .relative()
                .left(px((1. - reveal) * -12.))
                .opacity(reveal)
                .truncate()
                .font_family("Consolas")
                .text_size(ts(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child(code.clone())
        } else {
            div()
                .truncate()
                .text_size(ts(FONT + 0.5))
                .text_color(rgb(p.muted))
                .child(if expired {
                    "Este código expirou"
                } else if full {
                    "O grupo está cheio"
                } else {
                    "Nenhum código ainda"
                })
        };
        let label = |text: &'static str, glyph: &'static str, color: u32| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(7.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(color))
                .child(line_icon(glyph, 15., color))
                .child(text)
        };
        let action = if busy {
            btn("invite-generate", None, "", p, Tone::Primary)
                .w(px(132.))
                .opacity(0.75)
                .child(loading_dots(clock(), on_accent))
        } else if code.is_some() {
            btn("invite-copy", None, "", p, Tone::Primary)
                .w(px(118.))
                .when(lit > 0.001, |d| d.shadow(glow(mix(p.accent, p.green, lit), 0.32, 14.)))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .opacity(lit)
                        .bg(gpui::linear_gradient(
                            180.,
                            gpui::linear_color_stop(rgb(mix(p.green, 0xFFFFFF, 0.12)), 0.),
                            gpui::linear_color_stop(rgb(p.green), 1.),
                        )),
                )
                .child(label("Copiar", line::COPY, on_accent).top(px(-18. * level)).opacity(1. - lit))
                .child(label("Copiado!", line::CHECK, on_green).top(px(18. * (1. - level))).opacity(lit))
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.copy_invite(cx);
                }))
        } else {
            btn("invite-generate", Some(icons::LINK), "Gerar código", p, Tone::Primary)
                .w(px(132.))
                .when(full, |d| d.opacity(0.45))
                .when(!full, |d| {
                    d.on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.generate_invite();
                        cx.notify();
                    }))
                })
        };
        let field = div()
            .id("invite-code-field")
            .relative()
            .overflow_hidden()
            .h(px(54.))
            .pl(px(14.))
            .pr(px(9.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(rad(13.))
            .bg(with_alpha(p.base, 0.5))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            // A sheen crosses the field as a new code lands in it.
            .when(sweep < 1., |d| {
                let x = relative(-0.25 + ease_out_cubic(sweep) * 1.45);
                let fade = (1. - sweep).min(sweep * 4.).clamp(0., 1.);
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(x)
                        .w(px(96.))
                        .flex()
                        .opacity(fade)
                        .child(div().w(px(48.)).h_full().bg(gpui::linear_gradient(
                            90.,
                            gpui::linear_color_stop(with_alpha(p.accent, 0.), 0.),
                            gpui::linear_color_stop(with_alpha(p.accent, 0.24), 1.),
                        )))
                        .child(div().w(px(48.)).h_full().bg(gpui::linear_gradient(
                            90.,
                            gpui::linear_color_stop(with_alpha(p.accent, 0.24), 0.),
                            gpui::linear_color_stop(with_alpha(p.accent, 0.), 1.),
                        ))),
                )
            })
            // Ringed in green while the button says "Copiado!".
            .when(lit > 0.001, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(rad(13.))
                        .border_1()
                        .border_color(rgb(p.green))
                        .bg(with_alpha(p.green, 0.06))
                        .opacity(lit),
                )
            })
            .child(line_icon(line::LINK, 17., if code.is_some() { p.accent } else { p.muted }))
            .child(div().flex_1().min_w(px(0.)).child(content))
            .child(action)
            .when(code.is_some(), |d| {
                d.cursor_pointer()
                    .hover(move |s| s.border_color(p.hover_border()))
                    .tooltip(tip("Clique para copiar", p))
                    .on_click(cx.listener(|this, _, _, cx| this.copy_invite(cx)))
            });

        let (hint, hint_color) = if full && code.is_none() {
            ("O grupo já tem 25 integrantes, o máximo.".to_string(), p.danger)
        } else if let (Some(_), Some((at, n))) = (&code, state.made) {
            (
                format!("{} · {}", validity(at.elapsed()).unwrap_or_default(), uses_label(n)),
                p.muted,
            )
        } else {
            (format!("O código vai valer por 24 horas · {}", uses_label(uses)), p.muted)
        };
        let hint = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .px_1()
            .text_size(ts(FONT_SM))
            .text_color(rgb(hint_color))
            .child(line_icon(line::CLOCK, 13., hint_color))
            .child(div().flex_1().min_w(px(0.)).truncate().child(hint));

        // Max uses: a compact stepper whose number rolls the way it went.
        let (rolled, way) = state
            .stepped
            .map_or((1., 0.), |(at, way)| (ease_out_cubic(progress(at, 0.18, motion)), way));
        let step = |id: &'static str, glyph: &'static str, enabled: bool| {
            div()
                .id(id)
                .size(px(28.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(p.text))
                .opacity(if enabled { 1. } else { 0.35 })
                .when(enabled, move |d| {
                    d.cursor_pointer()
                        .hover(move |s| s.bg(p.hover()).text_color(rgb(p.accent)))
                        .active(|s| s.opacity(0.7))
                })
                .child(icon(glyph, 10.))
        };
        let stepper = div()
            .flex_shrink_0()
            .h(px(36.))
            .px(px(4.))
            .flex()
            .items_center()
            .rounded_full()
            .bg(with_alpha(p.base, 0.45))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .child(step("invite-minus", "\u{E738}", uses > 1).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.step_invite_uses(-1, remaining);
                    cx.notify();
                },
            )))
            .child(
                div()
                    .w(px(32.))
                    .h(px(28.))
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .relative()
                            .top(px((1. - rolled) * 12. * way))
                            .opacity(0.3 + 0.7 * rolled)
                            .text_size(ts(16.))
                            .font_weight(FontWeight::BOLD)
                            .child(format!("{uses}")),
                    ),
            )
            .child(step("invite-plus", icons::ADD, uses < remaining).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.step_invite_uses(1, remaining);
                    cx.notify();
                },
            )));
        let options = div()
            .p(px(12.))
            .flex()
            .items_center()
            .gap_3()
            .rounded(rad(13.))
            .bg(gpui::rgba(p.glass_elevated))
            .border_1()
            .border_color(if stale { with_alpha(p.accent, 0.45) } else { gpui::rgba(p.glass_border) })
            .child(
                div()
                    .flex_shrink_0()
                    .size(px(34.))
                    .rounded(rad(10.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(p.hover())
                    .child(line_icon(line::USERS, 17., p.accent)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .text_size(ts(FONT + 0.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Máximo de usos"),
                    )
                    .child(
                        div()
                            .text_size(ts(FONT_SM - 0.5))
                            .text_color(rgb(if stale { p.accent } else { p.muted }))
                            .truncate()
                            .child(if stale {
                                "Gere um novo código para aplicar".to_string()
                            } else if uses == 1 {
                                "Só 1 pessoa pode entrar com ele".to_string()
                            } else {
                                format!("Até {uses} pessoas podem entrar com ele")
                            }),
                    ),
            )
            .child(stepper);

        let body = div()
            .px_5()
            .pb_5()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(enter(
                div()
                    .flex()
                    .items_center()
                    .px_1()
                    .text_size(ts(10.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.muted))
                    .child(div().flex_1().child("CÓDIGO DE CONVITE"))
                    .child(format!("{members}/{GROUP_MAX} INTEGRANTES")),
                1.,
            ))
            .child(enter(div().child(field), 1.))
            .child(enter(hint, 2.))
            .child(enter(div().mt(px(6.)).child(options), 3.));

        let footer = div()
            .flex_shrink_0()
            .px_5()
            .py(px(12.))
            .flex()
            .items_center()
            .gap_3()
            .border_t_1()
            .border_color(gpui::rgba(p.glass_border))
            .bg(with_alpha(p.base, 0.22))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(ts(FONT_SM - 0.5))
                    .text_color(rgb(p.muted))
                    .child("Seus amigos entram pelo + da barra de grupos."),
            )
            .when(has_code, |d| {
                d.child(
                    btn(
                        "invite-regenerate",
                        Some(icons::REFRESH),
                        "Gerar novo código",
                        p,
                        if stale { Tone::Primary } else { Tone::Secondary },
                    )
                    .h(px(32.))
                    .px(px(12.))
                    .when(busy || full, |d| d.opacity(0.45))
                    .when(!busy && !full, |d| {
                        d.on_click(cx.listener(|this, _, _, cx| {
                            this.generate_invite();
                            cx.notify();
                        }))
                    }),
                )
            });

        let radius = 18.;
        let dialog = div()
            .id("invite-dialog")
            .relative()
            .overflow_hidden()
            .w(px(DIALOG_W))
            .max_w(relative(0.94))
            .rounded(rad(radius))
            .bg(with_alpha(p.panel, 0.74))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(1.3))
            .opacity(ease_out_cubic(anim))
            .top(px((1. - shown) * 22.))
            .text_color(rgb(p.text))
            .flex()
            .flex_col()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(shell::glass(anim, f32::from(rad(radius))))
            // The accent glowing faintly behind the header.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(130.))
                    // GPUI clips square: the light keeps to the rounded corners itself.
                    .rounded_t(rad(radius))
                    .bg(gpui::linear_gradient(
                        180.,
                        gpui::linear_color_stop(with_alpha(p.accent, 0.16), 0.),
                        gpui::linear_color_stop(with_alpha(p.accent, 0.), 1.),
                    )),
            )
            .child(enter(header, 0.))
            .child(body)
            .child(enter(footer, 4.));
        div()
            .id("invite-backdrop")
            .absolute()
            .top(px(TITLEBAR_H))
            .left_0()
            .right_0()
            .bottom_0()
            .bg(shell::scrim_color(anim))
            .child(shell::scrim(anim))
            .flex()
            .items_center()
            .justify_center()
            .when(open, |d| {
                d.occlude().on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.invite_menu_open = false;
                        cx.notify();
                    }),
                )
            })
            .child(dialog)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_count_down_their_day() {
        assert_eq!(validity(Duration::ZERO).unwrap(), "O código vale por 24 horas");
        assert_eq!(
            validity(Duration::from_secs(5 * 3600)).unwrap(),
            "O código vale por mais 19 horas"
        );
        assert_eq!(
            validity(Duration::from_secs(23 * 3600 + 60)).unwrap(),
            "O código vale por menos de 1 hora"
        );
        assert!(validity(Duration::from_secs(VALID_SECONDS + 1)).is_none());
        assert_eq!(uses_label(1), "1 uso");
        assert_eq!(uses_label(7), "7 usos");
    }
}
