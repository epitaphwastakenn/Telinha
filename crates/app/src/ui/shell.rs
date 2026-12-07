//! The frame shared by the big dialogs (settings, profile and group settings): a wide
//! window like Discord's, with a categorized column on the left and the page on the right.

use crate::ui::anim::ease_out_cubic;
use crate::ui::icons::{self, icon};
use crate::ui::motion::Slider;
use crate::ui::theme::{FONT, FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::widgets::elevation;
use gpui::{FontWeight, SharedString, div, prelude::*, px, relative, rgb};

pub const NAV_W: f32 = 248.;

/// How much the app behind a dialog is blurred, and how much a dialog's glass blurs.
const SCRIM_BLUR: f32 = 7.;
const GLASS_BLUR: f32 = 30.;

/// Frosted glass: what is behind this element's area shows blurred by `blur`, inside
/// corners of `radius` and `inset` from its edges (to leave a border crisp). Make it
/// the element's first child, over its translucent background.
pub fn frost(blur: f32, radius: f32, inset: f32) -> gpui::Div {
    div().absolute().top(px(inset)).left(px(inset)).right(px(inset)).bottom(px(inset)).child(
        gpui::canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                window.paint_backdrop_blur(bounds, gpui::Corners::all(px(radius.max(0.))), px(blur));
            },
        )
        .size_full(),
    )
}

/// The app behind a dialog, dimmed and softly blurred but still in sight; `anim` 0..1
/// fades it in. The first child of the dialog's backdrop.
pub fn scrim(anim: f32) -> gpui::Div {
    frost(SCRIM_BLUR * ease_out_cubic(anim), 0., 0.)
}

/// Dimming of the app behind a dialog.
pub fn scrim_color(anim: f32) -> gpui::Rgba {
    with_alpha(0, 0.36 * anim)
}

/// A dialog's frosted glass, `radius` round, faded in with `anim`.
pub fn glass(anim: f32, radius: f32) -> gpui::Div {
    frost(GLASS_BLUR * ease_out_cubic(anim), radius - 1., 1.)
}

/// The dialog window: fills most of the app, up to a comfortable reading size.
pub fn frame(id: &'static str, anim: f32, p: Palette) -> gpui::Stateful<gpui::Div> {
    let eased = ease_out_cubic(anim);
    div()
        .id(id)
        .opacity(eased)
        .mt(px((1. - eased) * 24.))
        .w(px(1160.))
        .max_w(relative(0.94))
        .h(relative(0.92))
        .max_h(px(980.))
        .relative()
        .rounded(rad(16.))
        .overflow_hidden()
        .bg(with_alpha(p.content_solid(), 0.58))
        .border_1()
        .border_color(gpui::rgba(p.glass_border))
        .shadow(elevation(1.2))
        .flex()
        .text_color(rgb(p.text))
        .child(glass(anim, f32::from(rad(16.))))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// The left column; its first child is usually `nav_header`. The selected `nav_item`
/// takes `slider.target.cover()`, and the highlight slides to it.
pub fn nav(id: &'static str, slider: &Slider, p: Palette) -> gpui::Stateful<gpui::Div> {
    slider.mark(true);
    div()
        .id(id)
        .w(px(NAV_W))
        .flex_shrink_0()
        .h_full()
        .px(px(10.))
        .py_3()
        .flex()
        .flex_col()
        .gap(px(2.))
        .overflow_y_scroll()
        // Inside the dialog's rounded corners (GPUI clips square).
        .rounded_l(rad(16.))
        .bg(with_alpha(p.channel_solid(), 0.32))
        .border_r_1()
        .border_color(gpui::rgba(p.glass_border))
        .child(slider.origin.corner())
        .children(slider.highlight().map(|selected| {
            selected.rounded(rad(8.)).bg(with_alpha(p.accent, 0.18)).child(
                div()
                    .absolute()
                    .left(px(-10.))
                    .top(px(8.))
                    .bottom(px(8.))
                    .w(px(3.))
                    .rounded_r(px(3.))
                    .bg(rgb(p.accent)),
            )
        }))
}

/// Who or what is being configured, on top of the column.
pub fn nav_header(
    id: &'static str,
    picture: gpui::Div,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    p: Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .mb_2()
        .p_2()
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(rad(10.))
        .child(picture)
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .child(
                    div()
                        .text_size(ts(FONT + 1.))
                        .font_weight(FontWeight::BOLD)
                        .truncate()
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_size(ts(FONT_SM))
                        .text_color(rgb(p.muted))
                        .truncate()
                        .child(subtitle.into()),
                ),
        )
}

pub fn nav_label(label: &'static str, p: Palette) -> gpui::Div {
    div()
        .flex_shrink_0()
        .px_2()
        .pt_4()
        .pb(px(6.))
        .text_size(ts(FONT_SM - 1.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(p.muted))
        .child(label)
}

pub fn nav_divider(p: Palette) -> gpui::Div {
    div()
        .flex_shrink_0()
        .mx_2()
        .my_2()
        .h(px(1.))
        .bg(gpui::rgba(p.glass_border))
}

pub fn nav_item(
    id: impl Into<SharedString>,
    glyph: &'static str,
    label: &'static str,
    on: bool,
    danger: bool,
    p: Palette,
) -> gpui::Stateful<gpui::Div> {
    let color = if danger { p.danger } else { p.accent };
    div()
        .id(id.into())
        .relative()
        .h(px(34.))
        .flex_shrink_0()
        .px_2()
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(rad(8.))
        .cursor_pointer()
        .text_size(ts(FONT + 0.5))
        .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
        .text_color(rgb(if danger {
            p.danger
        } else if on {
            p.text
        } else {
            p.muted
        }))
        // The selected one's background is the nav's sliding highlight.
        .when(!on, move |d| {
            d.hover(move |s| {
                s.bg(with_alpha(color, 0.1))
                    .text_color(rgb(if danger { p.danger } else { p.text }))
            })
        })
        .child(
            div()
                .w(px(18.))
                .flex()
                .justify_center()
                .text_color(rgb(if on || danger { color } else { p.muted }))
                .child(icon(glyph, 14.)),
        )
        .child(div().flex_1().min_w(px(0.)).truncate().child(label))
}

/// Round close button with "ESC" under it, like Discord's.
pub fn close_button(id: &'static str, p: Palette) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .group("shell-close")
        .flex_shrink_0()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.))
        .cursor_pointer()
        .child(
            div()
                .size(px(34.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .border_2()
                .border_color(gpui::rgba(p.glass_border))
                .text_color(rgb(p.muted))
                .group_hover("shell-close", move |s| {
                    s.bg(p.hover()).border_color(p.hover_border()).text_color(rgb(p.text))
                })
                .child(icon(icons::CLOSE, 11.)),
        )
        .child(
            div()
                .text_size(ts(10.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.muted))
                .child("ESC"),
        )
}

/// Title and description on top of a page, with the close button on the right.
pub fn page_header(
    title: &'static str,
    description: &'static str,
    leading: Option<gpui::Stateful<gpui::Div>>,
    close: gpui::Stateful<gpui::Div>,
    p: Palette,
) -> gpui::Div {
    div()
        .flex_shrink_0()
        .px(px(36.))
        .pt(px(28.))
        .pb_4()
        .flex()
        .items_start()
        .gap_3()
        .children(leading)
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .child(
                    div()
                        .text_size(ts(22.))
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                )
                .when(!description.is_empty(), |d| {
                    d.child(
                        div()
                            .mt(px(2.))
                            .text_size(ts(FONT))
                            .text_color(rgb(p.muted))
                            .child(description),
                    )
                }),
        )
        .child(close)
}

/// A titled block of a page; the first one on a page has no line above it.
pub fn block(title: &'static str, description: &'static str, p: Palette) -> gpui::Div {
    div()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .child(
                    div()
                        .text_size(ts(FONT + 2.))
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                )
                .when(!description.is_empty(), |d| {
                    d.child(
                        div()
                            .mt(px(2.))
                            .text_size(ts(FONT_SM + 0.5))
                            .text_color(rgb(p.muted))
                            .child(description),
                    )
                }),
        )
}

/// Line between the blocks of a page.
pub fn rule(p: Palette) -> gpui::Div {
    div().flex_shrink_0().h(px(1.)).bg(gpui::rgba(p.glass_border))
}
