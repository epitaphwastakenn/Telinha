//! "Novidades" modal shown once after an update (and from Settings → Conta).

use crate::SealScreenApp;
use crate::changelog::{Release, Section};
use crate::ui::anim::{ease_out_back, ease_out_cubic, pulse};
use crate::ui::icons::{self, icon};
use crate::ui::theme::{FONT, FONT_SM, Palette, mix, rad, ts, with_alpha};
use crate::ui::widgets::{Tone, brand, btn, elevation, glow};
use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, relative, rgb};

fn section_style(section: Section, p: Palette) -> (&'static str, &'static str, u32) {
    match section {
        Section::New => ("NOVIDADES", icons::STAR, p.accent),
        Section::Improved => ("MELHORIAS", icons::BOLT, p.blue),
        Section::Fixed => ("CORREÇÕES", icons::REPAIR, p.green),
    }
}

impl SealScreenApp {
    pub(crate) fn open_changelog(&mut self, releases: Vec<Release>) {
        if releases.is_empty() {
            return;
        }
        self.changelog = Some(releases);
        self.changelog_anim = 0.;
    }

    pub(crate) fn close_changelog(&mut self) {
        self.changelog = None;
    }

    fn release_view(&self, release: &Release, first: bool, p: Palette) -> gpui::Div {
        let mut body = div().flex().flex_col().gap_4();
        if !first {
            body = body.child(
                div()
                    .pt_2()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().h(px(1.)).flex_1().bg(gpui::rgba(p.glass_border)))
                    .child(
                        div()
                            .text_size(ts(FONT_SM))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.muted))
                            .child(format!("v{} · {}", release.version, release.date)),
                    )
                    .child(div().h(px(1.)).flex_1().bg(gpui::rgba(p.glass_border))),
            );
        }
        if !first && !release.headline.is_empty() {
            body = body.child(
                div()
                    .text_size(ts(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(release.headline.clone()),
            );
        }
        for (section, items) in &release.sections {
            let (label, glyph, color) = section_style(*section, p);
            let mut list = div().flex().flex_col().gap_2();
            for item in items {
                list = list.child(match (section, &item.title) {
                    // New features get a card, like Discord's highlights.
                    (Section::New, Some(title)) => div()
                        .p_3()
                        .flex()
                        .gap_3()
                        .rounded(rad(12.))
                        .bg(with_alpha(color, 0.07))
                        .border_1()
                        .border_color(with_alpha(color, 0.22))
                        .child(
                            div()
                                .size(px(32.))
                                .flex_shrink_0()
                                .rounded(rad(10.))
                                .bg(with_alpha(color, 0.16))
                                .text_color(rgb(color))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(glyph, 14.)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .text_size(ts(FONT + 0.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title.clone()),
                                )
                                .child(
                                    div()
                                        .mt(px(2.))
                                        .text_size(ts(FONT_SM + 0.5))
                                        .text_color(rgb(p.muted))
                                        .child(item.text.clone()),
                                ),
                        ),
                    _ => div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .child(
                            div()
                                .mt(px(6.))
                                .size(px(6.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(rgb(color)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_size(ts(FONT))
                                .text_color(rgb(p.text))
                                .when_some(item.title.clone(), |d, title| {
                                    d.child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(title),
                                    )
                                })
                                .child(
                                    div()
                                        .text_color(rgb(if item.title.is_some() {
                                            p.muted
                                        } else {
                                            p.text
                                        }))
                                        .child(item.text.clone()),
                                ),
                        ),
                });
            }
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(ts(FONT_SM - 1.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(color))
                            .child(label)
                            .child(div().h(px(1.)).flex_1().bg(with_alpha(color, 0.25))),
                    )
                    .child(list),
            );
        }
        body
    }

    pub(crate) fn changelog_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let releases = self.changelog.as_ref().unwrap();
        let latest = &releases[0];
        let anim = self.changelog_anim;
        let shown = ease_out_back(anim);
        let t = self.start_time.elapsed().as_secs_f32();
        let mut content = div().flex().flex_col().gap_5();
        for (index, release) in releases.iter().enumerate() {
            content = content.child(self.release_view(release, index == 0, p));
        }
        let banner = div()
            .relative()
            .flex_shrink_0()
            .h(px(150.))
            .overflow_hidden()
            // GPUI clips children to a rectangle, not to the modal's rounded corners,
            // so the banner rounds itself and keeps its decorations off the corners.
            .rounded_t(rad(20.))
            .bg(gpui::linear_gradient(
                135.,
                gpui::linear_color_stop(rgb(mix(p.accent, p.panel, 0.35)), 0.),
                gpui::linear_color_stop(rgb(mix(p.purple, p.panel, 0.55)), 1.),
            ))
            .child(
                // Soft light blobs drifting behind the title.
                div()
                    .absolute()
                    .left(px(-40. + pulse(t, 0.07) * 30.))
                    .top(px(40.))
                    .size(px(200.))
                    .rounded_full()
                    .bg(with_alpha(0xFFFFFF, 0.08)),
            )
            .child(
                div()
                    .absolute()
                    .right(px(-30. + pulse(t, 0.05) * 25.))
                    .bottom(px(-90.))
                    .size(px(220.))
                    .rounded_full()
                    .bg(with_alpha(0x000000, 0.12)),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .px_6()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .size(px(64.))
                            .flex_shrink_0()
                            .rounded(rad(18.))
                            .bg(with_alpha(0xFFFFFF, 0.14))
                            .border_1()
                            .border_color(with_alpha(0xFFFFFF, 0.25))
                            .shadow(glow(0xFFFFFF, 0.1 + 0.1 * pulse(t, 0.5), 24.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(brand(42.)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_color(rgb(0xFFFFFF))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_size(ts(24.))
                                            .font_weight(FontWeight::BOLD)
                                            .child("Novidades"),
                                    )
                                    .child(
                                        div()
                                            .px(px(8.))
                                            .py(px(2.))
                                            .rounded_full()
                                            .bg(with_alpha(0xFFFFFF, 0.2))
                                            .text_size(ts(FONT_SM))
                                            .font_weight(FontWeight::BOLD)
                                            .child(format!("v{}", latest.version)),
                                    ),
                            )
                            .child(
                                div()
                                    .mt_1()
                                    .text_size(ts(FONT + 1.))
                                    .text_color(with_alpha(0xFFFFFF, 0.9))
                                    .child(latest.headline.clone()),
                            )
                            .when(!latest.date.is_empty(), |d| {
                                d.child(
                                    div()
                                        .mt_1()
                                        .text_size(ts(FONT_SM))
                                        .text_color(with_alpha(0xFFFFFF, 0.7))
                                        .child(latest.date.clone()),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .id("changelog-close")
                    .absolute()
                    .top(px(12.))
                    .right(px(12.))
                    .size(px(30.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(with_alpha(0x000000, 0.2))
                    .text_color(rgb(0xFFFFFF))
                    .hover(|s| s.bg(with_alpha(0x000000, 0.35)))
                    .child(icon(icons::CLOSE, 10.))
                    .on_click(cx.listener(|this, _, _, _| this.close_changelog())),
            );
        let modal = div()
            .id("changelog-modal")
            .w(px(560.))
            .max_w(relative(0.94))
            .max_h(relative(0.9))
            .rounded(rad(20.))
            .overflow_hidden()
            .bg(with_alpha(p.panel, 0.99))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(1.4))
            .opacity(ease_out_cubic(anim))
            .mt(px((1. - shown) * 30.))
            .text_color(rgb(p.text))
            .flex()
            .flex_col()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(banner)
            .child(
                div()
                    .id(SharedString::from("changelog-scroll"))
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px_6()
                    .py_5()
                    .child(content),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px_6()
                    .py_4()
                    .flex()
                    .items_center()
                    .gap_3()
                    .border_t_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .child(
                        div()
                            .flex_1()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.muted))
                            .child("Reveja quando quiser em Configurações → Conta."),
                    )
                    .child(
                        btn("changelog-ok", Some(icons::CHECK), "Entendi", p, Tone::Primary)
                            .px_5()
                            // The accent glow would spill past the modal onto the translucent backdrop.
                            .shadow(elevation(0.4))
                            .on_click(cx.listener(|this, _, _, _| this.close_changelog())),
                    ),
            );
        div()
            .id("changelog-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(with_alpha(0, 0.55 * anim))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, _| this.close_changelog()),
            )
            .child(modal)
    }
}
