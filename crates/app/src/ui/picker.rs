//! HSV color wheel: a hue ring around a saturation/value triangle.

use crate::SealScreenApp;
use crate::ui::anim::ease_out_back;
use crate::ui::icons::{self, icon};
use crate::ui::settings::parse_color;
use crate::ui::theme::{FONT_SM, Palette, rad, readable_name, ts, with_alpha};
use crate::ui::widgets::{Tone, btn, elevation};
use gpui::{Bounds, Context, FontWeight, Pixels, RenderImage, SharedString, div, prelude::*, px, rgb};
use std::{cell::Cell, f32::consts::PI, rc::Rc, sync::Arc};

const SIZE: f32 = 232.;
const RING: f32 = 22.;
const SAVED_MAX: usize = 12;

#[derive(Clone, Copy, PartialEq)]
pub enum PickerTarget {
    Accent,
    ProfileName,
    ProfileBanner,
    ThemeColor(usize),
    /// One of the two colors of the draft theme's gradient.
    GradientColor(usize),
    /// The color the photo backdrop fades into.
    FadeColor,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Ring,
    Triangle,
}

pub struct ColorPicker {
    pub target: PickerTarget,
    h: f32,
    s: f32,
    v: f32,
    original: Option<u32>,
    start: u32,
    anim: f32,
    drag: Option<Part>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    image: Option<(f32, Arc<RenderImage>)>,
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> u32 {
    let h = h.rem_euclid(360.) / 60.;
    let c = v * s;
    let x = c * (1. - (h % 2. - 1.).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    let m = v - c;
    let byte = |f: f32| ((f + m).clamp(0., 1.) * 255.).round() as u32;
    (byte(r) << 16) | (byte(g) << 8) | byte(b)
}

pub fn rgb_to_hsv(color: u32) -> (f32, f32, f32) {
    let [r, g, b] = [16, 8, 0].map(|shift| ((color >> shift) & 255) as f32 / 255.);
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    let h = if delta == 0. {
        0.
    } else if max == r {
        60. * ((g - b) / delta).rem_euclid(6.)
    } else if max == g {
        60. * ((b - r) / delta + 2.)
    } else {
        60. * ((r - g) / delta + 4.)
    };
    (h, if max == 0. { 0. } else { delta / max }, max)
}

fn center() -> f32 {
    SIZE / 2.
}
fn ring_outer() -> f32 {
    SIZE / 2. - 2.
}
fn ring_inner() -> f32 {
    ring_outer() - RING
}

/// Triangle vertices: pure hue (right), white (upper left), black (lower left).
fn vertices() -> [(f32, f32); 3] {
    let (c, r) = (center(), ring_inner() - 8.);
    let at = |deg: f32| {
        let a = deg * PI / 180.;
        (c + r * a.cos(), c - r * a.sin())
    };
    [at(0.), at(120.), at(240.)]
}

fn barycentric(x: f32, y: f32) -> (f32, f32, f32) {
    let [(x1, y1), (x2, y2), (x3, y3)] = vertices();
    let det = (y2 - y3) * (x1 - x3) + (x3 - x2) * (y1 - y3);
    let a = ((y2 - y3) * (x - x3) + (x3 - x2) * (y - y3)) / det;
    let b = ((y3 - y1) * (x - x3) + (x1 - x3) * (y - y3)) / det;
    (a, b, 1. - a - b)
}

fn wheel_image(hue: f32) -> image::RgbaImage {
    let n = SIZE as u32;
    let hue_rgb = hsv_to_rgb(hue, 1., 1.);
    let channel = |c: u32, shift: u32| ((c >> shift) & 255) as f32;
    let height = 1.5 * (ring_inner() - 8.);
    image::RgbaImage::from_fn(n, n, |px_x, px_y| {
        let (x, y) = (px_x as f32 + 0.5, px_y as f32 + 0.5);
        let (dx, dy) = (x - center(), center() - y);
        let d = (dx * dx + dy * dy).sqrt();
        let ring_alpha = (d - ring_inner() + 0.5).clamp(0., 1.) * (ring_outer() - d + 0.5).clamp(0., 1.);
        if ring_alpha > 0. {
            let color = hsv_to_rgb(dy.atan2(dx) * 180. / PI, 1., 1.);
            return image::Rgba([
                channel(color, 16) as u8,
                channel(color, 8) as u8,
                channel(color, 0) as u8,
                (ring_alpha * 255.) as u8,
            ]);
        }
        let (wh, ww, wb) = barycentric(x, y);
        let edge = wh.min(ww).min(wb) * height;
        let alpha = (edge + 0.5).clamp(0., 1.);
        if alpha <= 0. {
            return image::Rgba([0, 0, 0, 0]);
        }
        let (wh, ww) = (wh.clamp(0., 1.), ww.clamp(0., 1.));
        let mixed = |shift: u32| (wh * channel(hue_rgb, shift) + ww * 255.).clamp(0., 255.) as u8;
        image::Rgba([mixed(16), mixed(8), mixed(0), (alpha * 255.) as u8])
    })
}

fn hex(color: u32) -> String {
    format!("#{color:06X}")
}

impl SealScreenApp {
    fn picker_target_value(&self, target: PickerTarget) -> Option<u32> {
        match target {
            PickerTarget::Accent => Some(self.settings.accent_override.unwrap_or(self.palette().accent)),
            PickerTarget::ProfileName => parse_color(&self.profile_color).ok(),
            PickerTarget::ProfileBanner => parse_color(&self.profile_banner_color).ok(),
            PickerTarget::ThemeColor(i) => parse_color(&self.appearance_editor.colors[i]).ok(),
            PickerTarget::GradientColor(i) => {
                let light = self.settings.theme == crate::ui::theme::Theme::Light;
                self.current_gradient().map(|g| if light { g.light[i] } else { g.dark[i] })
            }
            PickerTarget::FadeColor => self
                .settings
                .backdrop
                .as_ref()
                .and_then(|b| b.fade_color)
                .or_else(|| self.photo_edge_color()),
        }
    }

    pub(crate) fn open_picker(&mut self, target: PickerTarget) {
        let original = match target {
            PickerTarget::Accent => self.settings.accent_override,
            // None: the image's own color, given back when the picker is cancelled.
            PickerTarget::FadeColor => self.settings.backdrop.as_ref().and_then(|b| b.fade_color),
            _ => self.picker_target_value(target),
        };
        let start = self.picker_target_value(target).unwrap_or(0xA78BFA);
        let (h, s, v) = rgb_to_hsv(start);
        self.picker = Some(ColorPicker {
            target,
            h,
            s,
            v,
            original,
            start,
            anim: 0.,
            drag: None,
            bounds: Default::default(),
            image: None,
        });
    }

    fn apply_picker_live(&mut self) {
        let Some((target, color)) = self.picker.as_ref().map(|p| (p.target, hsv_to_rgb(p.h, p.s, p.v)))
        else {
            return;
        };
        match target {
            PickerTarget::Accent => self.settings.accent_override = Some(color),
            PickerTarget::ProfileName => self.profile_color = hex(color),
            PickerTarget::ProfileBanner => self.profile_banner_color = hex(color),
            PickerTarget::ThemeColor(i) => self.appearance_editor.colors[i] = hex(color),
            PickerTarget::GradientColor(i) => {
                if let Some(colors) = self.gradient_colors_mut() {
                    colors[i] = color;
                }
            }
            PickerTarget::FadeColor => {
                if let Some(backdrop) = &mut self.settings.backdrop {
                    backdrop.fade_color = Some(color);
                }
            }
        }
    }

    pub(crate) fn close_picker(&mut self, apply: bool) {
        let Some(picker) = self.picker.take() else { return };
        let color = hsv_to_rgb(picker.h, picker.s, picker.v);
        if apply {
            if matches!(picker.target, PickerTarget::GradientColor(_) | PickerTarget::FadeColor) {
                self.settings.save();
            }
            if picker.target == PickerTarget::Accent {
                self.settings.accent_override = Some(color);
                self.settings.saved_accents.retain(|c| *c != color);
                self.settings.saved_accents.insert(0, color);
                self.settings.saved_accents.truncate(SAVED_MAX);
                self.settings.save();
            }
        } else {
            match picker.target {
                PickerTarget::Accent => self.settings.accent_override = picker.original,
                PickerTarget::ProfileName => {
                    self.profile_color = picker.original.map(hex).unwrap_or_default()
                }
                PickerTarget::ProfileBanner => {
                    self.profile_banner_color = picker.original.map(hex).unwrap_or_default()
                }
                PickerTarget::ThemeColor(i) => {
                    if let Some(original) = picker.original {
                        self.appearance_editor.colors[i] = hex(original);
                    }
                }
                PickerTarget::GradientColor(i) => {
                    if let (Some(original), Some(colors)) = (picker.original, self.gradient_colors_mut()) {
                        colors[i] = original;
                    }
                }
                PickerTarget::FadeColor => {
                    if let Some(backdrop) = &mut self.settings.backdrop {
                        backdrop.fade_color = picker.original;
                    }
                }
            }
        }
        if let Some((_, image)) = picker.image {
            self.stale_images.push(image);
        }
    }

    pub(crate) fn picker_dragging(&self) -> bool {
        self.picker.as_ref().is_some_and(|p| p.drag.is_some())
    }

    pub(crate) fn picker_end_drag(&mut self) {
        if let Some(picker) = &mut self.picker {
            picker.drag = None;
        }
    }

    /// Updates the color from a window-space cursor position.
    pub(crate) fn picker_pick(&mut self, x: f32, y: f32, start: bool) {
        let Some(picker) = &mut self.picker else { return };
        let bounds = picker.bounds.get();
        let (lx, ly) = (x - f32::from(bounds.left()), y - f32::from(bounds.top()));
        if start {
            let d = ((lx - center()).powi(2) + (ly - center()).powi(2)).sqrt();
            let (a, b, c) = barycentric(lx, ly);
            picker.drag = if d >= ring_inner() - 4. && d <= ring_outer() + 6. {
                Some(Part::Ring)
            } else if a.min(b).min(c) > -0.08 {
                Some(Part::Triangle)
            } else {
                None
            };
        }
        match picker.drag {
            Some(Part::Ring) => {
                picker.h = ((center() - ly).atan2(lx - center()) * 180. / PI).rem_euclid(360.);
            }
            Some(Part::Triangle) => {
                let (a, b, c) = barycentric(lx, ly);
                let (a, b, c) = (a.max(0.), b.max(0.), c.max(0.));
                let sum = (a + b + c).max(1e-5);
                let (wh, ww) = (a / sum, b / sum);
                picker.v = (wh + ww).clamp(0., 1.);
                picker.s = if picker.v > 1e-4 {
                    (wh / picker.v).clamp(0., 1.)
                } else {
                    picker.s
                };
            }
            None => return,
        }
        self.apply_picker_live();
    }

    fn picker_set(&mut self, color: u32) {
        if let Some(picker) = &mut self.picker {
            let (h, s, v) = rgb_to_hsv(color);
            if s > 0. {
                picker.h = h;
            }
            picker.s = s;
            picker.v = v;
        }
        self.apply_picker_live();
    }

    /// Advances the entrance animation and rebuilds the wheel when the hue changes.
    pub(crate) fn update_picker(&mut self, dt: f32) {
        let motion = self.settings.motion_speed();
        let Some(picker) = &mut self.picker else { return };
        crate::ui::anim::approach(&mut picker.anim, 1., 16., dt, motion);
        let stale = picker
            .image
            .as_ref()
            .is_none_or(|(hue, _)| (hue - picker.h).abs() > 0.25);
        if stale {
            let image = crate::assets::render_image(wheel_image(picker.h));
            if let Some((_, old)) = picker.image.replace((picker.h, image)) {
                self.stale_images.push(old);
            }
        }
    }

    pub(crate) fn picker_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let picker = self.picker.as_ref().unwrap();
        let color = hsv_to_rgb(picker.h, picker.s, picker.v);
        let anim = picker.anim;
        let shown = ease_out_back(anim);
        let bounds = picker.bounds.clone();
        let hue_angle = picker.h * PI / 180.;
        let ring_mid = (ring_inner() + ring_outer()) / 2.;
        let (hx, hy) = (
            center() + ring_mid * hue_angle.cos(),
            center() - ring_mid * hue_angle.sin(),
        );
        let [(x1, y1), (x2, y2), (x3, y3)] = vertices();
        let (wh, ww, wb) = (picker.s * picker.v, picker.v * (1. - picker.s), 1. - picker.v);
        let (sx, sy) = (wh * x1 + ww * x2 + wb * x3, wh * y1 + ww * y2 + wb * y3);
        let (title, subtitle) = match picker.target {
            PickerTarget::Accent => ("Cor de destaque", "Cores aplicadas ficam salvas em Suas cores."),
            PickerTarget::ProfileName => ("Cor do nome", "Todos no grupo verão seu nome nesta cor."),
            PickerTarget::ProfileBanner => ("Cor do banner", "Aparece no topo do seu cartão de perfil."),
            PickerTarget::ThemeColor(_) => ("Cor do tema", "Arraste no anel para o tom e no triângulo para o brilho."),
            PickerTarget::GradientColor(_) => ("Cor do gradiente", "Aparece atrás do vidro do app inteiro."),
            PickerTarget::FadeColor => ("Cor do esmaecer", "A cor em que a imagem se dissolve na borda."),
        };
        let original = picker.start;
        let marker = |x: f32, y: f32, size: f32, fill: u32| {
            div()
                .absolute()
                .left(px(x - size / 2.))
                .top(px(y - size / 2.))
                .size(px(size))
                .rounded_full()
                .border_2()
                .border_color(rgb(0xFFFFFF))
                .bg(rgb(fill))
                .shadow(elevation(0.8))
        };
        let wheel = div()
            .id("color-wheel")
            .relative()
            .size(px(SIZE))
            .flex_shrink_0()
            .cursor_pointer()
            .child(
                gpui::canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .when_some(picker.image.as_ref(), |d, (_, image)| {
                d.child(gpui::img(image.clone()).absolute().size_full())
            })
            .child(marker(hx, hy, 18., hsv_to_rgb(picker.h, 1., 1.)))
            .child(marker(sx, sy, 16., color))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                    this.picker_pick(f32::from(event.position.x), f32::from(event.position.y), true);
                    cx.notify();
                }),
            );
        let mut side = div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .h(px(84.))
                    .rounded(rad(12.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .flex()
                    // Halves round their own outer corners: GPUI clips children to a rectangle.
                    .child(
                        div()
                            .flex_1()
                            .rounded_l(rad(11.))
                            .bg(rgb(original))
                            .flex()
                            .items_end()
                            .p(px(6.))
                            .text_size(ts(10.))
                            .text_color(rgb(readable_name(0xFFFFFF, original)))
                            .child("Atual"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .rounded_r(rad(11.))
                            .bg(rgb(color))
                            .flex()
                            .items_end()
                            .p(px(6.))
                            .text_size(ts(10.))
                            .text_color(rgb(readable_name(0xFFFFFF, color)))
                            .child("Nova"),
                    ),
            );
        let quick: Vec<u32> = if picker.target == PickerTarget::Accent && !self.settings.saved_accents.is_empty() {
            self.settings.saved_accents.clone()
        } else {
            crate::ui::theme::ACCENT_SWATCHES.to_vec()
        };
        side = side
            .child(
                div()
                    .text_size(ts(FONT_SM - 1.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.muted))
                    .child(if picker.target == PickerTarget::Accent && !self.settings.saved_accents.is_empty() {
                        "SUAS CORES"
                    } else {
                        "SUGESTÕES"
                    }),
            )
            .child(div().flex().flex_wrap().gap(px(6.)).children(quick.into_iter().enumerate().map(
                |(i, swatch)| {
                    div()
                        .id(SharedString::from(format!("picker-quick-{i}")))
                        .size(px(22.))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(rgb(swatch))
                        .border_2()
                        .border_color(if swatch == color {
                            rgb(p.text)
                        } else {
                            gpui::rgba(p.glass_border)
                        })
                        .hover(|s| s.opacity(0.8))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.picker_set(swatch);
                            cx.notify();
                        }))
                },
            )));
        let modal = div()
            .id("picker-modal")
            .w(px(520.))
            .max_w(gpui::relative(0.95))
            .p_5()
            .rounded(rad(18.))
            .bg(with_alpha(p.panel, 0.99))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(1.3))
            .opacity(anim)
            .mt(px((1. - shown) * 16.))
            .text_color(rgb(p.text))
            .flex()
            .flex_col()
            .gap_4()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .size(px(34.))
                            .rounded(rad(10.))
                            .bg(with_alpha(color, 0.18))
                            .text_color(rgb(color))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(icons::PALETTE, 15.)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(div().text_size(ts(16.)).font_weight(FontWeight::BOLD).child(title))
                            .child(
                                div()
                                    .text_size(ts(FONT_SM))
                                    .text_color(rgb(p.muted))
                                    .child(subtitle),
                            ),
                    ),
            )
            .child(div().flex().gap_5().items_start().child(wheel).child(side))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        btn("picker-cancel", None, "Cancelar", p, Tone::Ghost)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_picker(false);
                                cx.notify();
                            })),
                    )
                    .child(
                        btn("picker-apply", Some(icons::CHECK), "Aplicar", p, Tone::Primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_picker(true);
                                cx.notify();
                            })),
                    ),
            );
        div()
            .id("picker-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(with_alpha(0, 0.35 * anim))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.close_picker(true);
                    cx.notify();
                }),
            )
            .child(modal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trips() {
        for color in [0xFF0000, 0x00FF00, 0x0000FF, 0x123456, 0xF4F4F5, 0x000000, 0xA78BFA] {
            let (h, s, v) = rgb_to_hsv(color);
            let back = hsv_to_rgb(h, s, v);
            for shift in [16, 8, 0] {
                let (a, b) = ((color >> shift) & 255, (back >> shift) & 255);
                assert!(a.abs_diff(b) <= 1, "{color:06X} -> {back:06X}");
            }
        }
    }

    #[test]
    fn triangle_vertices_map_to_hue_white_black() {
        let [hue, white, black] = vertices();
        assert_eq!(barycentric(hue.0, hue.1).0.round(), 1.);
        assert_eq!(barycentric(white.0, white.1).1.round(), 1.);
        assert_eq!(barycentric(black.0, black.1).2.round(), 1.);
    }
}

/// Small hue/saturation disc used as the "any color" button next to swatches.
pub fn wheel_icon() -> Arc<RenderImage> {
    static ICON: std::sync::OnceLock<Arc<RenderImage>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        let n = 64u32;
        let c = n as f32 / 2.;
        crate::assets::render_image(image::RgbaImage::from_fn(n, n, |x, y| {
            let (dx, dy) = (x as f32 + 0.5 - c, c - (y as f32 + 0.5));
            let d = (dx * dx + dy * dy).sqrt();
            let alpha = (c - d).clamp(0., 1.);
            let color = hsv_to_rgb(dy.atan2(dx) * 180. / PI, (d / c).powf(0.8).min(1.), 1.);
            image::Rgba([
                (color >> 16) as u8,
                (color >> 8) as u8,
                color as u8,
                (alpha * 255.) as u8,
            ])
        }))
    })
    .clone()
}
