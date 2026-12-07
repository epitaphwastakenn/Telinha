//! Compact animated dropdowns: the chosen option in a button that opens the list
//! below it. They replace the segmented controls with three or more options.

use crate::SealScreenApp;
use crate::ui::anim::{ease_out_cubic, progress};
use crate::ui::icons::{line, line_icon};
use crate::ui::theme::{FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::widgets::elevation;
use gpui::{Bounds, Context, FontWeight, Pixels, SharedString, div, point, prelude::*, px, rgb};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

thread_local! {
    /// Where each dropdown's button was drawn last, to open its list under it.
    static TRIGGERS: RefCell<HashMap<&'static str, Bounds<Pixels>>> = RefCell::default();
}

/// The open list: drawn over everything from the window's root (a dropdown inside a
/// dialog cannot draw it itself, dialogs being drawn last already).
pub struct DropdownMenu {
    pub id: &'static str,
    pub items: Vec<&'static str>,
    pub selected: usize,
    pub pick: Rc<dyn Fn(&mut SealScreenApp, usize)>,
}

/// Width of a dropdown and of its list.
pub const DROPDOWN_W: f32 = 210.;
/// How long the list takes to open, at normal motion.
const OPEN_SECONDS: f32 = 0.2;

impl SealScreenApp {
    /// Dropdown `id` showing `items[selected]`; `on_pick` receives the chosen index.
    pub(crate) fn dropdown(
        &self,
        id: &'static str,
        items: &[&'static str],
        selected: usize,
        p: Palette,
        cx: &mut Context<Self>,
        on_pick: impl Fn(&mut SealScreenApp, usize) + Clone + 'static,
    ) -> gpui::Div {
        self.dropdown_sized(id, items, selected, DROPDOWN_W, p, cx, on_pick)
    }

    /// `dropdown`, `width` wide.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dropdown_sized(
        &self,
        id: &'static str,
        items: &[&'static str],
        selected: usize,
        width: f32,
        p: Palette,
        cx: &mut Context<Self>,
        on_pick: impl Fn(&mut SealScreenApp, usize) + Clone + 'static,
    ) -> gpui::Div {
        let open = self.dropdown_open.filter(|(open, _)| *open == id).map(|(_, at)| at);
        let motion = self.settings.motion_speed();
        let shown = open.map_or(0., |at| ease_out_cubic(progress(at, OPEN_SECONDS, motion)));
        let label = items.get(selected).copied().unwrap_or("");
        let trigger = div()
            .id(SharedString::from(format!("{id}-dropdown")))
            .w(px(width))
            .h(px(34.))
            .pl_3()
            .pr(px(10.))
            .flex()
            .items_center()
            .gap_2()
            .rounded(rad(9.))
            .cursor_pointer()
            .bg(gpui::rgba(p.glass_elevated))
            .border_1()
            .border_color(if open.is_some() { rgb(p.accent) } else { gpui::rgba(p.glass_border) })
            .when(open.is_none(), move |d| d.hover(move |s| s.border_color(p.hover_border()).bg(p.hover())))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(ts(FONT_SM + 0.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(p.text))
                    .child(label),
            )
            .child(
                line_icon(line::CHEVRON_DOWN, 15., if open.is_some() { p.accent } else { p.muted })
                    .with_transformation(gpui::Transformation::rotate(gpui::radians(shown * std::f32::consts::PI))),
            )
            .child(
                gpui::canvas(move |bounds, _, _| TRIGGERS.with(|t| t.borrow_mut().insert(id, bounds)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .on_click(cx.listener({
                let items = items.to_vec();
                let on_pick = on_pick.clone();
                move |this, _, _, cx| {
                cx.stop_propagation();
                // The press that closed the list (outside it, on this button) is not
                // a request to open it again.
                let just_closed = this
                    .dropdown_closed
                    .is_some_and(|(closed, at)| closed == id && at.elapsed() < Duration::from_millis(300));
                if this.dropdown_open.is_some_and(|(open, _)| open == id) || just_closed {
                    this.dropdown_open = None;
                } else {
                    this.dropdown_open = Some((id, Instant::now()));
                    this.dropdown_menu = Some(DropdownMenu { id, items: items.clone(), selected, pick: Rc::new(on_pick.clone()) });
                }
                cx.notify();
            }}));
        div().relative().flex_shrink_0().child(trigger)
    }

    /// The open dropdown's list, under its button.
    pub(crate) fn dropdown_menu_view(&self, p: Palette, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (open, at) = self.dropdown_open?;
        let menu = self.dropdown_menu.as_ref().filter(|menu| menu.id == open)?;
        let trigger = TRIGGERS.with(|t| t.borrow().get(open).copied())?;
        let motion = self.settings.motion_speed();
        let shown = ease_out_cubic(progress(at, OPEN_SECONDS, motion));
        let id = menu.id;
        // Opens upward when there is no room below the button.
        let height = (menu.items.len() as f32 * 34. + 10.).min(340.);
        let up = f32::from(trigger.bottom()) + 6. + height > self.viewport_h - 8.
            && f32::from(trigger.top()) - 6. - height > 8.;
        let entries = menu.items.iter().enumerate().map(|(i, item)| {
            let on = i == menu.selected;
            let pick = menu.pick.clone();
            // Options arrive one after the other.
            let delay = i as f32 * 0.025;
            let t = match motion {
                Some(speed) => ease_out_cubic(((at.elapsed().as_secs_f32() * speed - delay) / OPEN_SECONDS).clamp(0., 1.)),
                None => 1.,
            };
            div()
                .id(SharedString::from(format!("{id}-option-{i}")))
                .h(px(32.))
                .px_2()
                .ml(px((1. - t) * -6.))
                .opacity(t)
                .flex()
                .items_center()
                .gap_2()
                .rounded(rad(7.))
                .cursor_pointer()
                .text_size(ts(FONT_SM + 0.5))
                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(rgb(if on { p.accent } else { p.text }))
                .when(on, |d| d.bg(with_alpha(p.accent, 0.12)))
                .hover(move |s| s.bg(p.hover()))
                .child(
                    div()
                        .w(px(16.))
                        .flex_shrink_0()
                        .flex()
                        .justify_center()
                        .when(on, |d| d.child(line_icon(line::CHECK, 14., p.accent))),
                )
                .child(div().flex_1().min_w(px(0.)).truncate().child(*item))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.dropdown_open = None;
                    this.dropdown_menu = None;
                    pick(this, i);
                    cx.notify();
                }))
        });
        let list = div()
            .id(SharedString::from(format!("{id}-menu")))
            .occlude()
            .when(!up, |d| d.mt(px(6. - (1. - shown) * 8.)))
            .when(up, |d| d.mb(px(6. - (1. - shown) * 8.)))
            .w(trigger.size.width)
            .max_h(px(340.))
            .overflow_y_scroll()
            .p(px(4.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .rounded(rad(11.))
            .bg(rgb(p.elevated))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(1.))
            .opacity(shown)
            .children(entries)
            .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                if this.dropdown_open.is_some_and(|(open, _)| open == id) {
                    this.dropdown_open = None;
                    this.dropdown_closed = Some((id, Instant::now()));
                    cx.notify();
                }
            }));
        Some(
            gpui::deferred(
                gpui::anchored()
                    .anchor(if up { gpui::Corner::BottomLeft } else { gpui::Corner::TopLeft })
                    .position(point(trigger.left(), if up { trigger.top() } else { trigger.bottom() }))
                    .snap_to_window_with_margin(px(8.))
                    .child(list),
            )
            .with_priority(1_900),
        )
    }

    /// A settings row: what it is on the left, its dropdown on the right.
    pub(crate) fn choice_row(
        &self,
        title: &'static str,
        description: &'static str,
        dropdown: gpui::Div,
        p: Palette,
    ) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap_4()
            .child(crate::ui::settings::row_text(title, description, p))
            .child(dropdown)
    }
}
