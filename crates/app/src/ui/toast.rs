//! Transient notifications that slide in at the bottom-right corner.

use crate::SealScreenApp;
use crate::ui::anim::{approach, ease_out_back};
use crate::ui::icons::{self, icon};
use crate::ui::theme::{FONT, Palette, rad, ts, with_alpha};
use crate::ui::widgets::elevation;
use gpui::{Context, SharedString, div, prelude::*, px, relative, rgb};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

pub struct Toast {
    id: u64,
    kind: ToastKind,
    text: String,
    born: Instant,
    anim: f32,
    closing: bool,
}

impl Toast {
    fn lifetime(&self) -> Duration {
        match self.kind {
            ToastKind::Error => Duration::from_millis(7000),
            _ => Duration::from_millis(3800),
        }
    }
}

impl SealScreenApp {
    pub(crate) fn toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        let text = text.into();
        if let Some(existing) = self.toasts.iter_mut().find(|t| t.text == text && !t.closing) {
            existing.born = Instant::now();
            return;
        }
        self.toast_seq += 1;
        self.toasts.push(Toast {
            id: self.toast_seq,
            kind,
            text,
            born: Instant::now(),
            anim: 0.,
            closing: false,
        });
        while self.toasts.iter().filter(|t| !t.closing).count() > 4 {
            if let Some(oldest) = self.toasts.iter_mut().find(|t| !t.closing) {
                oldest.closing = true;
            }
        }
    }

    pub(crate) fn update_toasts(&mut self, dt: f32) {
        let motion = self.settings.motion_speed();
        for toast in &mut self.toasts {
            if toast.born.elapsed() > toast.lifetime() {
                toast.closing = true;
            }
            let target = if toast.closing { 0. } else { 1. };
            approach(&mut toast.anim, target, 14., dt, motion);
        }
        self.toasts.retain(|t| !(t.closing && t.anim <= 0.01));
    }

    pub(crate) fn toasts_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        // Each toast shows its remaining time as a shrinking bar.
        crate::ui::anim::ambient();
        let mut stack = div()
            .absolute()
            .right(px(16.))
            .bottom(px(16.))
            .w(px(340.))
            .max_w(relative(0.9))
            .flex()
            .flex_col()
            .items_end()
            .gap_2();
        for toast in &self.toasts {
            let (color, glyph) = match toast.kind {
                ToastKind::Info => (p.accent, icons::INFO),
                ToastKind::Success => (p.green, icons::SUCCESS),
                ToastKind::Error => (p.danger, icons::ERROR),
            };
            let shown = if toast.closing {
                toast.anim
            } else {
                ease_out_back(toast.anim)
            };
            let id = toast.id;
            let progress = 1.
                - (toast.born.elapsed().as_secs_f32() / toast.lifetime().as_secs_f32()).min(1.);
            stack = stack.child(
                div()
                    .id(SharedString::from(format!("toast-{id}")))
                    .occlude()
                    .relative()
                    .w_full()
                    .overflow_hidden()
                    .ml(px((1. - shown) * 60.))
                    .opacity(toast.anim)
                    .rounded(rad(12.))
                    .bg(with_alpha(p.panel, 0.97))
                    .border_1()
                    .border_color(with_alpha(color, 0.45))
                    .shadow(elevation(1.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(t) = this.toasts.iter_mut().find(|t| t.id == id) {
                            t.closing = true;
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .px_3()
                            .py(px(10.))
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .child(
                                div()
                                    .mt(px(1.))
                                    .size(px(22.))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(with_alpha(color, 0.16))
                                    .text_color(rgb(color))
                                    .child(icon(glyph, 12.)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .pt(px(2.))
                                    .text_size(ts(FONT))
                                    .text_color(rgb(p.text))
                                    .child(toast.text.clone()),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .bottom_0()
                            .h(px(2.))
                            .w(relative(progress))
                            .bg(with_alpha(color, 0.6)),
                    ),
            );
        }
        stack
    }
}
