use crate::SealScreenApp;
use crate::assets;
use crate::ui::anim;
use crate::ui::icons::{self, icon};
use crate::ui::theme::{
    BTN_H, FONT, FONT_MD, FONT_SM, Palette, rad, readable_name, ts, with_alpha,
};
use gpui::{
    AnyView, App, BoxShadow, Context, FontWeight, Render, RenderImage, SharedString, Window,
    WindowControlArea, div, img, point, prelude::*, px, rgb,
};
use std::sync::Arc;
use std::{cell::RefCell, collections::HashMap, time::Instant};

thread_local! {
    /// Buttons the mouse came onto or left: whether it is on, since when, and how lit
    /// the button was then (see `hover_level`).
    static HOVERS: RefCell<HashMap<gpui::ElementId, (bool, Instant, f32)>> = RefCell::default();
}

/// How long a button takes to light up or dim, at normal motion.
const HOVER_SECONDS: f32 = 0.16;
/// The sheen that crosses a main button when the mouse comes onto it.
const SHEEN_SECONDS: f32 = 0.55;

fn hover_now(on: bool, since: Instant, from: f32) -> f32 {
    let Some(speed) = anim::motion() else {
        return if on { 1. } else { 0. };
    };
    let t = since.elapsed().as_secs_f32() * speed / HOVER_SECONDS;
    if t < 1. {
        anim::animating();
    }
    let eased = anim::ease_out_cubic(t.min(1.));
    from + (if on { 1. } else { 0. } - from) * eased
}

/// How lit (0..1) button `id` is by the mouse, and how far its sheen has crossed
/// (`None` when not crossing, or for buttons without one); books frames while either
/// moves.
fn hover_level(id: &gpui::ElementId, has_sheen: bool) -> (f32, Option<f32>) {
    HOVERS.with(|hovers| {
        let Some(&(on, since, from)) = hovers.borrow().get(id) else {
            return (0., None);
        };
        let sheen = (has_sheen && on && !anim::calm())
            .then(|| anim::motion().map(|speed| since.elapsed().as_secs_f32() * speed / SHEEN_SECONDS))
            .flatten()
            .filter(|t| *t < 1.);
        if sheen.is_some() {
            anim::animating();
        }
        (hover_now(on, since, from), sheen)
    })
}

fn set_hover(id: gpui::ElementId, on: bool) {
    HOVERS.with(|hovers| {
        let mut hovers = hovers.borrow_mut();
        let from = hovers.get(&id).map_or(0., |&(was, since, from)| hover_now(was, since, from));
        if on || from > 0. {
            hovers.insert(id, (on, Instant::now(), from));
        } else {
            hovers.remove(&id);
        }
        // Buttons that are gone leave nothing behind for long.
        if hovers.len() > 64 {
            hovers.retain(|_, (on, since, _)| *on || since.elapsed().as_secs_f32() < 2.);
        }
    });
}

/// Draws `image` over its whole box, fitted like `img(..).object_fit(fit)` and rounded
/// by `corners`. Animated GIFs follow the wall clock and book a redraw only for their
/// next frame, and only while on screen.
///
/// GPUI's own `img` animates by redrawing the window on every display frame and
/// advancing at most one frame per redraw: on slow redraws GIFs fell behind, then
/// raced (up to the display's rate) to catch up, so they seemed to speed up the longer
/// they played, and any GIF kept the whole window drawing at full rate.
pub fn picture(image: Arc<RenderImage>, fit: gpui::ObjectFit, corners: gpui::Corners<gpui::Pixels>) -> gpui::Canvas<()> {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            if image.frame_count() == 0 || !anim::visible(window, bounds) {
                return;
            }
            assets::painted(&image);
            let (frame, next) = anim::gif_frame(window, &image);
            let fitted = fit.get_bounds(bounds, image.size(frame));
            let corners = corners.clamp_radii_for_quad_size(fitted.size);
            let _ = window.paint_image(fitted, corners, image, frame, false);
            if let Some(next) = next {
                anim::schedule(window, cx, next);
            }
        },
    )
    .size_full()
}

pub fn avatar(image: Option<Arc<RenderImage>>, px_size: f32) -> gpui::Div {
    let image = image.unwrap_or_else(assets::avatar_img);
    div()
        .size(px(px_size))
        .rounded_full()
        .overflow_hidden()
        .flex_shrink_0()
        .child(picture(image, gpui::ObjectFit::Cover, gpui::Corners::all(px(px_size))))
}

pub fn brand(px_size: f32) -> gpui::Div {
    div()
        .size(px(px_size))
        .flex_shrink_0()
        .overflow_hidden()
        .child(
            img(assets::brand_img())
                .size(px(px_size))
                .object_fit(gpui::ObjectFit::Contain),
        )
}

/// Soft colored glow, used for primary actions and live elements.
pub fn glow(color: u32, alpha: f32, blur: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: with_alpha(color, alpha).into(),
        offset: point(px(0.), px(blur * 0.25)),
        blur_radius: px(blur),
        spread_radius: px(0.),
    }]
}

/// Layered drop shadow for floating surfaces.
pub fn elevation(strength: f32) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: with_alpha(0, 0.18 * strength).into(),
            offset: point(px(0.), px(2.)),
            blur_radius: px(6.),
            spread_radius: px(0.),
        },
        BoxShadow {
            color: with_alpha(0, 0.32 * strength).into(),
            offset: point(px(0.), px(18.)),
            blur_radius: px(48.),
            spread_radius: px(-8.),
        },
    ]
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn btn(
    id: impl Into<gpui::ElementId>,
    glyph: Option<&'static str>,
    text: impl Into<SharedString>,
    p: Palette,
    tone: Tone,
) -> gpui::Stateful<gpui::Div> {
    let text: SharedString = text.into();
    let on_accent = readable_name(0xFFFFFF, p.accent);
    let id: gpui::ElementId = id.into();
    let filled = matches!(tone, Tone::Primary | Tone::Danger);
    let (lit, sheen) = hover_level(&id, filled);
    let lift = if anim::calm() { 0. } else { lit };
    let base = div()
        .id(id.clone())
        .relative()
        .overflow_hidden()
        .on_hover(move |hovered, window, _| {
            set_hover(id.clone(), *hovered);
            window.refresh();
        })
        // The light that eases in under the mouse, under the label.
        .child(
            div()
                .absolute()
                .inset_0()
                .bg(if filled { with_alpha(0xFFFFFF, 0.1) } else { p.hover() })
                .opacity(lit),
        )
        // A sheen crossing the main buttons once as the mouse arrives.
        .when_some(sheen, |d, t| {
            let x = gpui::relative(-0.3 + anim::ease_out_cubic(t) * 1.6);
            let fade = (1. - t).min(t * 4.).clamp(0., 1.);
            d.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(x)
                    .w(px(44.))
                    .flex()
                    .opacity(fade)
                    .child(div().w(px(22.)).h_full().bg(gpui::linear_gradient(
                        90.,
                        gpui::linear_color_stop(with_alpha(0xFFFFFF, 0.), 0.),
                        gpui::linear_color_stop(with_alpha(0xFFFFFF, 0.28), 1.),
                    )))
                    .child(div().w(px(22.)).h_full().bg(gpui::linear_gradient(
                        90.,
                        gpui::linear_color_stop(with_alpha(0xFFFFFF, 0.28), 0.),
                        gpui::linear_color_stop(with_alpha(0xFFFFFF, 0.), 1.),
                    ))),
            )
        })
        .top(px(-1.5 * lift))
        .cursor_pointer()
        .px(px(14.))
        .h(px(BTN_H))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .rounded(rad(10.))
        .text_size(ts(FONT))
        .font_weight(FontWeight::MEDIUM)
        .when_some(glyph, |d, g| d.child(icon(g, 13.)))
        .when(!text.is_empty(), |d| d.child(text));
    match tone {
        Tone::Primary => base
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(rgb(crate::ui::theme::mix(p.accent, 0xFFFFFF, 0.1)), 0.),
                gpui::linear_color_stop(rgb(p.accent), 1.),
            ))
            .border_1()
            .border_color(with_alpha(0xFFFFFF, 0.14))
            .text_color(rgb(on_accent))
            .shadow(glow(p.accent, 0.28 + 0.24 * lit, 14. + 8. * lift))
            .active(|s| s.opacity(0.82)),
        Tone::Danger => base
            .bg(rgb(p.danger))
            .border_1()
            .border_color(with_alpha(0xFFFFFF, 0.14))
            .text_color(rgb(0xFFFFFF))
            .shadow(glow(p.danger, 0.3 + 0.25 * lit, 14. + 8. * lift))
            .active(|s| s.opacity(0.82)),
        Tone::Secondary => base
            .bg(gpui::rgba(p.glass_elevated))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .text_color(rgb(p.text))
            .when(lit > 0.5, move |d| d.border_color(p.hover_border()))
            .when(lit > 0.01, move |d| d.shadow(glow(p.accent, 0.12 * lit, 10. * lift)))
            .active(move |s| s.bg(p.active())),
        Tone::Ghost => base
            .text_color(rgb(if lit > 0.5 { p.text } else { p.muted }))
            .active(move |s| s.bg(p.active())),
    }
}

pub struct Tip {
    text: SharedString,
    keys: Option<SharedString>,
    p: Palette,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        div()
            .pl(px(8.))
            .pr(px(if self.keys.is_some() { 4. } else { 8. }))
            .py(px(4.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(rad(7.))
            .bg(rgb(p.elevated))
            .border_1()
            .border_color(rgb(p.border))
            .shadow(elevation(0.7))
            .text_size(ts(FONT_SM - 0.5))
            .text_color(rgb(p.text))
            .child(self.text.clone())
            .when_some(self.keys.clone(), |d, keys| d.child(kbd(keys, p)))
    }
}

/// Tooltip builder for `.tooltip(...)`.
pub fn tip(text: &'static str, p: Palette) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |_, cx| {
        cx.new(|_| Tip {
            text: text.into(),
            keys: None,
            p,
        })
        .into()
    }
}

/// Tooltip with a keyboard shortcut hint.
pub fn tip_keys(
    text: &'static str,
    keys: impl Into<SharedString>,
    p: Palette,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let keys: SharedString = keys.into();
    move |_, cx| {
        let keys = keys.clone();
        cx.new(|_| Tip {
            text: text.into(),
            // A shortcut left without keys shows none.
            keys: (!keys.is_empty()).then_some(keys),
            p,
        })
        .into()
    }
}

pub fn tip_owned(text: String, p: Palette) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = text.into();
    move |_, cx| {
        let text = text.clone();
        cx.new(|_| Tip {
            text,
            keys: None,
            p,
        })
        .into()
    }
}

pub fn kbd(text: impl Into<SharedString>, p: Palette) -> gpui::Div {
    div()
        .px(px(6.))
        .h(px(20.))
        .flex()
        .items_center()
        .rounded(rad(5.))
        .bg(gpui::rgba(p.glass_elevated))
        .border_1()
        .border_b(px(2.))
        .border_color(gpui::rgba(p.glass_border))
        .text_size(ts(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(p.muted))
        .child(text.into())
}

fn win_btn(
    id: &'static str,
    glyph: &'static str,
    area: WindowControlArea,
    close: bool,
    p: Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(46.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(p.muted))
        .window_control_area(area)
        .hover(move |s| {
            if close {
                s.bg(rgb(0xC42B1C)).text_color(rgb(0xFFFFFF))
            } else {
                s.bg(gpui::rgba(p.glass_elevated)).text_color(rgb(p.text))
            }
        })
        .child(icon(glyph, 10.))
}

pub struct TitleInfo {
    pub subtitle: Option<String>,
    pub live: bool,
    pub pulse: f32,
    pub maximized: bool,
    /// How dark it is laid over, matching the dialogs that dim the window below it.
    pub scrim: f32,
}

/// Height of the title bar, and width of its three window buttons.
pub const TITLEBAR_H: f32 = 40.;
pub const WINDOW_BUTTONS_W: f32 = 3. * 46.;

pub fn titlebar(p: Palette, info: TitleInfo) -> gpui::Div {
    div()
        .relative()
        .h(px(TITLEBAR_H))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        // Same surface as the group rail below it, with no line between them, like
        // Discord.
        .bg(p.rail_bg())
        .child(
            div()
                .id("title-drag")
                .flex_1()
                .min_w(px(0.))
                .h_full()
                .px_3()
                .flex()
                .items_center()
                .gap_2()
                .window_control_area(WindowControlArea::Drag)
                .child(brand(20.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(ts(FONT))
                        .text_color(rgb(p.text))
                        .child("Telinha"),
                )
                .when_some(info.subtitle, |d, subtitle| {
                    d.child(div().text_color(gpui::rgba(p.glass_border)).child("/"))
                        .child(
                            div()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(ts(FONT_SM))
                                .text_color(rgb(p.muted))
                                .child(subtitle),
                        )
                })
                .when(info.live, |d| {
                    d.child(live_badge(p, info.pulse, "TRANSMITINDO"))
                }),
        )
        .child(win_btn("win-min", icons::CHROME_MIN, WindowControlArea::Min, false, p))
        .child(win_btn(
            "win-max",
            if info.maximized { "\u{E923}" } else { icons::CHROME_MAX },
            WindowControlArea::Max,
            false,
            p,
        ))
        .child(win_btn("win-close", icons::CHROME_CLOSE, WindowControlArea::Close, true, p))
        // Only drawn over: dragging and the window buttons still work under it.
        .when(info.scrim > 0.001, |d| {
            d.child(div().absolute().inset_0().bg(with_alpha(0, info.scrim)))
        })
}

/// Pulsing "live" pill.
pub fn live_badge(p: Palette, pulse: f32, label: &'static str) -> gpui::Div {
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(5.))
        .px(px(7.))
        .h(px(18.))
        .rounded(rad(5.))
        .bg(with_alpha(p.danger, 0.16 + pulse * 0.08))
        .border_1()
        .border_color(with_alpha(p.danger, 0.35 + pulse * 0.25))
        .child(
            div()
                .size(px(6.))
                .rounded_full()
                .bg(rgb(p.danger))
                .shadow(glow(p.danger, 0.4 + pulse * 0.5, 6.)),
        )
        .child(
            div()
                .text_size(ts(9.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.danger))
                .child(label),
        )
}

pub fn section(label: &'static str, p: Palette) -> gpui::Div {
    div()
        .text_size(ts(FONT_SM - 1.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(p.muted))
        .child(label)
}

pub fn banner(text: impl Into<SharedString>, p: Palette) -> gpui::Div {
    div()
        .px_3()
        .py_2()
        .rounded(rad(12.))
        .flex()
        .items_center()
        .gap_2()
        .bg(with_alpha(p.accent, 0.1))
        .border_1()
        .border_color(with_alpha(p.accent, 0.45))
        .child(div().text_color(rgb(p.accent)).child(icon(icons::INFO, 14.)))
        .child(
            div()
                .flex_1()
                .text_size(ts(FONT_MD - 1.))
                .text_color(rgb(p.text))
                .child(text.into()),
        )
}

pub fn icon_btn(
    id: impl Into<gpui::ElementId>,
    glyph: &'static str,
    p: Palette,
    on: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(32.))
        .rounded(rad(9.))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .cursor_pointer()
        .text_color(rgb(if on { p.accent } else { p.muted }))
        .when(on, move |d| d.bg(p.active()))
        .hover(move |s| s.bg(p.hover()).text_color(rgb(p.text)))
        .active(|s| s.opacity(0.72))
        .child(icon(glyph, 14.))
}

pub fn group_color(name: &str) -> u32 {
    const TILES: [u32; 8] = [
        0x3B6FD9, 0x6D5AE0, 0x1F9A6B, 0xC45C2A, 0x2E8A9A, 0xB44572, 0x5A7A38, 0x8A5A2E,
    ];
    let hash = name
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    TILES[hash as usize % TILES.len()]
}

pub fn group_glyph(name: &str, size: f32) -> gpui::Div {
    let color = group_color(name);
    let mut chars = name
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()));
    let initials = match (chars.next(), chars.next()) {
        (Some(a), Some(b)) => format!("{a}{b}").to_uppercase(),
        (Some(_a), None) => {
            let mut rest = name.chars().filter(|c| c.is_alphanumeric());
            let a = rest.next().unwrap_or('G');
            format!("{}{}", a, rest.next().unwrap_or(a)).to_uppercase()
        }
        _ => "G".into(),
    };
    div()
        .size(px(size))
        .rounded(rad(size * 0.3))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::linear_gradient(
            150.,
            gpui::linear_color_stop(rgb(crate::ui::theme::mix(color, 0xFFFFFF, 0.18)), 0.),
            gpui::linear_color_stop(rgb(crate::ui::theme::mix(color, 0x000000, 0.12)), 1.),
        ))
        .border_1()
        .border_color(with_alpha(0xFFFFFF, 0.12))
        .text_color(rgb(0xFFFFFF))
        .text_size(ts((size * 0.36).max(10.)))
        .font_weight(FontWeight::BOLD)
        .child(initials)
}

/// Three bouncing dots, driven by elapsed seconds. They book their next frame while
/// painted on screen, not while built: a list builds the ones scrolled out of view too.
pub fn loading_dots(t: f32, color: u32) -> gpui::Div {
    const HZ: f32 = 1.4;
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .children((0..3).map(|i| {
            let phase = anim::pulse_value(t - i as f32 * 0.16, HZ);
            div()
                .size(px(5.))
                .mb(px(phase * 4.))
                .rounded_full()
                .bg(with_alpha(color, 0.35 + phase * 0.65))
        }))
        .child(
            gpui::canvas(|_, _, _| {}, |bounds, _, window, cx| anim::pulse_frame(window, cx, bounds, HZ))
                .absolute()
                .size_full(),
        )
}

/// iOS-style switch.
pub fn switch(on: bool, p: Palette) -> gpui::Div {
    div()
        .w(px(38.))
        .h(px(22.))
        .flex_shrink_0()
        .rounded_full()
        .p(px(3.))
        .flex()
        .when(on, |d| d.justify_end())
        .bg(if on {
            rgb(p.accent)
        } else {
            gpui::rgba(p.glass_border)
        })
        .when(on, |d| d.shadow(glow(p.accent, 0.35, 10.)))
        .child(
            div()
                .size(px(16.))
                .rounded_full()
                .bg(rgb(if on {
                    readable_name(0xFFFFFF, p.accent)
                } else {
                    0xFFFFFF
                }))
                .shadow(elevation(0.5)),
        )
}

/// Segmented control; `on_pick` receives the chosen index.
pub fn segmented(
    id: &'static str,
    items: &[&'static str],
    selected: usize,
    p: Palette,
    cx: &mut Context<SealScreenApp>,
    on_pick: impl Fn(&mut SealScreenApp, usize) + Clone + 'static,
) -> gpui::Div {
    div()
        .p(px(3.))
        .flex()
        .gap(px(3.))
        .rounded(rad(11.))
        .bg(with_alpha(p.base, 0.45))
        .border_1()
        .border_color(gpui::rgba(p.glass_border))
        .children(items.iter().enumerate().map(|(i, label)| {
            let on = i == selected;
            let pick = on_pick.clone();
            div()
                .id(SharedString::from(format!("{id}-{i}")))
                .flex_1()
                .h(px(30.))
                .px_2()
                .flex()
                .items_center()
                .justify_center()
                .rounded(rad(8.))
                .cursor_pointer()
                .text_size(ts(FONT_SM))
                .font_weight(if on {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(rgb(if on { p.text } else { p.muted }))
                .when(on, |d| {
                    d.bg(rgb(p.elevated))
                        .border_1()
                        .border_color(with_alpha(p.accent, 0.5))
                        .shadow(elevation(0.35))
                })
                .when(!on, move |d| d.hover(move |s| s.text_color(rgb(p.text)).bg(p.hover())))
                .child(*label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    pick(this, i);
                    cx.notify();
                }))
        }))
}

/// Round rainbow button that opens the color wheel. When a custom color (one not in
/// the swatches) is active it shows in the middle with a selection ring.
pub fn color_wheel(
    id: &'static str,
    size: f32,
    custom: Option<u32>,
    p: Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .relative()
        .size(px(size))
        .flex_shrink_0()
        .rounded_full()
        .cursor_pointer()
        .border_2()
        .border_color(if custom.is_some() {
            rgb(p.text)
        } else {
            gpui::rgba(0)
        })
        .hover(|s| s.opacity(0.85))
        .child(
            img(crate::ui::picker::wheel_icon())
                .absolute()
                .inset_0()
                .size_full()
                .rounded_full(),
        )
        .when_some(custom, |d, color| {
            d.child(
                div()
                    .absolute()
                    .inset(px(size * 0.22))
                    .rounded_full()
                    .bg(rgb(color))
                    .border_2()
                    .border_color(rgb(0xFFFFFF)),
            )
        })
}

/// Group icon when one was uploaded, otherwise the colored initials tile.
pub fn group_avatar(name: &str, icon: Option<Arc<RenderImage>>, size: f32) -> gpui::Div {
    match icon {
        Some(icon) => div()
            .size(px(size))
            .flex_shrink_0()
            .rounded(rad(size * 0.3))
            .overflow_hidden()
            .child(
                img(icon)
                    .size(px(size))
                    .rounded(rad(size * 0.3))
                    .object_fit(gpui::ObjectFit::Cover),
            ),
        None => group_glyph(name, size),
    }
}
