//! Picture-in-picture: a small always-on-top window with the stream you are watching,
//! so it stays visible while you use other apps (or with Telinha minimized). The same
//! button that opens it brings the stream back into the app.

use crate::SealScreenApp;
use crate::ui::icons::{line, line_icon};
use crate::ui::stage::paint_stream_annotations;
use crate::ui::widgets::tip;
use gpui::{
    AnyWindowHandle, App, Context, FontWeight, IntoElement, Render, RenderImage, SharedString,
    WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowKind,
    WindowOptions, canvas, div, img, point, prelude::*, px, rgb, size,
};
use std::sync::Arc;

/// The open picture-in-picture window and whose stream it shows.
pub struct Pip {
    pub user_id: String,
    pub window: AnyWindowHandle,
}

pub struct PipView {
    app: WeakEntity<SealScreenApp>,
    user_id: String,
    handle: AnyWindowHandle,
    /// Frame painted last, freed from this window's atlas when the next one arrives.
    shown: Option<Arc<RenderImage>>,
    /// The mouse was over the window at the last draw, so the controls are showing.
    controls_shown: bool,
}

fn hwnd(window: &Window) -> Option<windows::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else { return None };
    Some(windows::Win32::Foundation::HWND(handle.hwnd.get() as *mut _))
}

/// Puts a window above every other one (Windows has no GPUI option for it) and takes
/// away its maximize box, so neither a double click on the top strip nor dragging it
/// to the top of the screen blows the little window up to the whole screen.
fn keep_on_top(window: &Window) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongPtrW, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, WS_MAXIMIZEBOX,
    };
    let Some(hwnd) = hwnd(window) else { return };
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_MAXIMIZEBOX.0 as isize));
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

/// The mouse is over the window, its edges included. Asked from Windows on every draw
/// because GPUI's hover tracking gets stuck after the window is moved or resized: the
/// press on the top strip or an edge never gets its release (Windows keeps it for the
/// move), and until another click GPUI reports nothing under the mouse.
fn cursor_over(window: &Window) -> bool {
    use windows::Win32::{
        Foundation::{POINT, RECT},
        UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect},
    };
    let Some(hwnd) = hwnd(window) else { return false };
    let (mut cursor, mut rect) = (POINT::default(), RECT::default());
    let known = unsafe { GetCursorPos(&mut cursor).is_ok() && GetWindowRect(hwnd, &mut rect).is_ok() };
    known && (rect.left..rect.right).contains(&cursor.x) && (rect.top..rect.bottom).contains(&cursor.y)
}

impl PipView {
    fn new(app: WeakEntity<SealScreenApp>, user_id: String, handle: AnyWindowHandle, cx: &mut Context<Self>) -> Self {
        // No redraw clock of its own: drawing reads the app, so GPUI redraws this
        // window whenever the app changes, even while the main window is minimized. Video
        // frames of its stream redraw it directly (see `refresh_pip`).
        //
        // Closed from its own buttons or by Windows (Alt+F4): forget it in the app.
        cx.on_release(|this: &mut Self, cx: &mut App| {
            if let Some(app) = this.app.upgrade() {
                let handle = this.handle;
                app.update(cx, |app, _| {
                    if app.pip.as_ref().is_some_and(|pip| pip.window.window_id() == handle.window_id()) {
                        app.pip = None;
                        app.update_watch_visibility();
                    }
                });
            }
        })
        .detach();
        Self { app, user_id, handle, shown: None, controls_shown: false }
    }

    /// Closes this window and shows the stream in the app again.
    fn return_to_app(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.remove_window();
        let Some(app) = self.app.upgrade() else { return };
        let Some(main) = app.read(cx).main_window else { return };
        let user = self.user_id.clone();
        let _ = main.update(cx, |_, window, cx| {
            window.activate_window();
            app.update(cx, |app, _| app.bring_stream_back(&user));
        });
    }

    fn close(&mut self, window: &mut Window) {
        window.remove_window();
    }
}

impl Render for PipView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(app) = self.app.upgrade() else {
            window.remove_window();
            return div().id("pip");
        };
        let (frame, name, muted, watching, p, aspect, ping_annot, laser_annots) = {
            let app = app.read(cx);
            let p = app.palette();
            let name = app
                .room_streams
                .values()
                .flatten()
                .find(|s| s.user_id == self.user_id)
                .map(|s| s.display_name.clone())
                .unwrap_or_default();
            let (ping_annot, laser_annots) = app.stage_annotations_for(&self.user_id, p);
            (
                app.frames.get(&self.user_id).cloned(),
                name,
                app.stream_muted.get(&self.user_id).copied().unwrap_or(false),
                app.watching.contains(&self.user_id),
                p,
                app.stream_aspect(&self.user_id),
                ping_annot,
                laser_annots,
            )
        };
        if !watching {
            // The stream ended or you stopped watching it.
            window.remove_window();
        }
        if let Some(frame) = &frame
            && !self.shown.as_ref().is_some_and(|shown| Arc::ptr_eq(shown, frame))
            && let Some(old) = self.shown.replace(frame.clone())
        {
            let _ = window.drop_image(old);
        }
        let hover = cursor_over(window);
        self.controls_shown = hover;
        let control = |id: &'static str, glyph: &'static str, color: u32| {
            div()
                .id(id)
                .size(px(32.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .bg(crate::ui::theme::with_alpha(0x000000, 0.55))
                .border_1()
                .border_color(crate::ui::theme::with_alpha(0xFFFFFF, 0.14))
                .hover(|s| s.bg(crate::ui::theme::with_alpha(0x000000, 0.8)))
                .child(line_icon(glyph, 16., color))
        };
        let has_annot = !ping_annot.is_empty() || !laser_annots.is_empty();
        div()
            .id("pip")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(0x000000))
            .text_color(rgb(0xFFFFFF))
            // Entering and leaving redraw the window by themselves; moving inside it
            // only needs a redraw when the controls should appear or hide.
            .on_mouse_move(cx.listener(|this, _: &gpui::MouseMoveEvent, window, cx| {
                if cursor_over(window) != this.controls_shown {
                    cx.notify();
                }
            }))
            .on_click(cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                if event.click_count() >= 2 {
                    this.return_to_app(window, cx);
                }
            }))
            .child(match frame {
                Some(frame) => img(frame)
                    .absolute()
                    .size_full()
                    .object_fit(gpui::ObjectFit::Contain)
                    .into_any_element(),
                None => div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(rgb(0xC8CCD4))
                    .child("Carregando a transmissão…")
                    .into_any_element(),
            })
            .when(has_annot, |d| {
                d.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            paint_stream_annotations(
                                bounds,
                                aspect,
                                &ping_annot,
                                &laser_annots,
                                window,
                            );
                            window.request_animation_frame();
                        },
                    )
                    .absolute()
                    .size_full(),
                )
            })
            // Top strip: drag the window around by it.
            .child(
                div()
                    .id("pip-drag")
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(34.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .window_control_area(WindowControlArea::Drag)
                    // A double click here is Windows' own (maximize) unless handled.
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                            if event.click_count >= 2 {
                                cx.stop_propagation();
                                this.return_to_app(window, cx);
                            }
                        }),
                    )
                    .opacity(if hover { 1. } else { 0. })
                    .bg(gpui::linear_gradient(
                        180.,
                        gpui::linear_color_stop(crate::ui::theme::with_alpha(0x000000, 0.7), 0.),
                        gpui::linear_color_stop(crate::ui::theme::with_alpha(0x000000, 0.), 1.),
                    ))
                    .child(div().size(px(7.)).rounded_full().bg(rgb(p.danger)))
                    .child(
                        div()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(name)),
                    ),
            )
            .when(hover, |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom(px(10.))
                        .right(px(10.))
                        .flex()
                        .gap(px(6.))
                        .child(
                            control("pip-mute", if muted { line::VOLUME_OFF } else { line::VOLUME }, if muted { p.danger } else { 0xFFFFFF })
                                .tooltip(tip(if muted { "Ativar som" } else { "Silenciar" }, p))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    let user = this.user_id.clone();
                                    if let Some(app) = this.app.upgrade() {
                                        app.update(cx, |app, _| app.toggle_stream_mute(&user));
                                    }
                                })),
                        )
                        .child(
                            control("pip-back", line::PIP, 0xFFFFFF)
                                .tooltip(tip("Voltar para o app", p))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.return_to_app(window, cx);
                                })),
                        )
                        .child(
                            control("pip-close", line::X, 0xFFFFFF)
                                .tooltip(tip("Fechar (o som continua)", p))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.close(window);
                                })),
                        ),
                )
            })
    }
}

impl SealScreenApp {
    /// Opens the stream of `user_id` in picture-in-picture, or closes it if it is there.
    pub(crate) fn toggle_pip(&mut self, user_id: String, cx: &mut Context<Self>) {
        if let Some(pip) = self.pip.take() {
            let _ = pip.window.update(cx, |_, window, _| window.remove_window());
            self.update_watch_visibility();
            if pip.user_id == user_id {
                return;
            }
        }
        let name = self
            .room_streams
            .values()
            .flatten()
            .find(|s| s.user_id == user_id)
            .map(|s| s.display_name.clone())
            .unwrap_or_else(|| "Transmissão".into());
        // Bottom-right corner of the main screen, above the taskbar.
        let screen = cx
            .primary_display()
            .map(|display| display.bounds())
            .unwrap_or(gpui::Bounds::new(point(px(0.), px(0.)), size(px(1280.), px(800.))));
        let (width, height) = (px(420.), px(236.));
        let origin = point(
            screen.origin.x + screen.size.width - width - px(24.),
            screen.origin.y + screen.size.height - height - px(72.),
        );
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(gpui::Bounds::new(origin, size(width, height)))),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(format!("{name} · Telinha").into()),
                appears_transparent: true,
                ..Default::default()
            }),
            focus: false,
            show: true,
            kind: WindowKind::Normal,
            is_movable: true,
            is_resizable: true,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Opaque,
            window_min_size: Some(size(px(240.), px(135.))),
            ..Default::default()
        };
        let app = cx.entity().downgrade();
        // GPUI draws a new window before `open_window` returns, and drawing the
        // picture-in-picture view reads this app. We are inside an update of the app
        // here, where reading it panics (and aborts the whole app), so the window
        // opens once this update is over.
        cx.defer(move |cx| {
            let view_app = app.clone();
            let user = user_id.clone();
            let opened = cx.open_window(options, move |window, cx| {
                keep_on_top(window);
                let handle = Window::window_handle(window);
                cx.new(|cx| PipView::new(view_app, user, handle, cx))
            });
            let Some(app) = app.upgrade() else {
                if let Ok(handle) = opened {
                    let _ = handle.update(cx, |_, window, _| window.remove_window());
                }
                return;
            };
            app.update(cx, |app, cx| {
                match opened {
                    Ok(handle) => {
                        // Two quick clicks may have opened another one meanwhile.
                        if let Some(old) = app.pip.replace(Pip { user_id, window: handle.into() }) {
                            let _ = old.window.update(cx, |_, window, _| window.remove_window());
                        }
                        app.update_watch_visibility();
                    }
                    Err(error) => app.toast(
                        crate::ui::toast::ToastKind::Error,
                        format!("Não foi possível destacar a tela: {error}"),
                    ),
                }
                cx.notify();
            });
        });
    }

    /// "Voltar para o app": opens the stream's room on its stage.
    pub(crate) fn bring_stream_back(&mut self, user_id: &str) {
        self.pip = None;
        if let Some(room) = self.watch_rooms.get(user_id).cloned() {
            if self.selected.as_ref().map(|g| g.id.as_str()) != Some(room.as_str()) {
                self.select_group(room);
            }
            self.show_stream_channel(user_id);
        }
        self.update_watch_visibility();
    }

    pub(crate) fn pip_user(&self) -> Option<&str> {
        self.pip.as_ref().map(|pip| pip.user_id.as_str())
    }
}
