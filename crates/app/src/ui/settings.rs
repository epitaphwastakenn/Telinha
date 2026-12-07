use crate::sfx;
use crate::ui::anim::ease_out_cubic;
use crate::ui::backdrop::GradientPaint;
use crate::ui::icons::{self, icon};
use crate::ui::profile_card::{ProfileInfo, banner_strip};
use crate::ui::shell;
use crate::ui::theme::{
    ACCENT_SWATCHES, FONT, FONT_SM, Fade, PRESET_NAMES, Palette, PhotoBackdrop, Settings, Theme, ThemeColors,
    ThemeDesign, ThemeGradient, default_gradient, mix, preset, rad, readable_name, ts, with_alpha,
};
use crate::ui::toast::ToastKind;
use crate::ui::widgets::{
    Tone, avatar, btn, elevation, glow, kbd, section, segmented, switch, tip,
};
use crate::{AudioShareMode, Field, SealScreenApp};
use crossbeam_channel::{Receiver, bounded};
use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, relative, rgb};
use sealscreen_cloud::{Api, Appearance};

pub(crate) enum AppearanceResult {
    Saved,
    Loaded(Appearance),
}

pub(crate) struct AppearanceEditor {
    pub editing: bool,
    pub mode: Theme,
    pub name: String,
    pub colors: [String; 7],
    pub(crate) design: ThemeDesign,
    pending: Option<Receiver<Result<AppearanceResult, String>>>,
}

impl Default for AppearanceEditor {
    fn default() -> Self {
        Self {
            editing: false,
            mode: Theme::Dark,
            name: String::new(),
            colors: Default::default(),
            design: preset(0),
            pending: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Appearance,
    Background,
    Interface,
    Streaming,
    Notifications,
    Sounds,
    Shortcuts,
    Account,
}

impl Page {
    /// (icon, name, description)
    fn info(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Page::Account => (
                icons::PERSON,
                "Minha conta",
                "Seu perfil, sessão e informações do app.",
            ),
            Page::Appearance => (
                icons::PALETTE,
                "Tema",
                "Modo, tema, cor de destaque e sincronização com a conta.",
            ),
            Page::Background => (
                icons::PHOTO,
                "Fundo",
                "Foto, GIF ou gradiente atrás do vidro, e quanto o vidro deixa passar.",
            ),
            Page::Interface => (
                icons::SLIDERS,
                "Interface",
                "Texto, cantos, densidade e animações.",
            ),
            Page::Streaming => (
                icons::VIDEO,
                "Transmissão",
                "Qualidade e áudio padrão ao compartilhar.",
            ),
            Page::Notifications => (
                icons::BELL,
                "Notificações",
                "Avisos do Windows, a barra de tarefas e quais mensagens avisam.",
            ),
            Page::Sounds => (
                icons::VOLUME,
                "Sons",
                "Efeitos sonoros e volume das notificações.",
            ),
            Page::Shortcuts => (
                icons::KEYBOARD,
                "Atalhos",
                "Tudo que dá para fazer sem o mouse.",
            ),
        }
    }
}

/// The pages by category, in the order of the column on the left.
const NAV: [(&str, &[Page]); 3] = [
    ("CONTA", &[Page::Account]),
    ("PERSONALIZAÇÃO", &[Page::Appearance, Page::Background, Page::Interface]),
    ("APP", &[Page::Streaming, Page::Notifications, Page::Sounds, Page::Shortcuts]),
];

pub const SLIDER_COUNT: usize = 32;

#[derive(Clone, Copy, PartialEq)]
pub enum SliderKind {
    Glass = 0,
    TextScale = 1,
    SoundVolume = 2,
    MessageVolume = 3,
    /// The theme draft's gradient: angle in steps of 5°, and start, end and strength in
    /// percent.
    GradientAngle = 4,
    GradientStart = 5,
    GradientEnd = 6,
    GradientStrength = 7,
    /// The photo backdrop: strength and position in percent, blur in points, zoom in
    /// percent.
    PhotoStrength = 8,
    PhotoBlur = 9,
    PhotoZoom = 10,
    PhotoX = 11,
    PhotoY = 12,
    /// The photo's look: pixel size (1 to 12), dots, grain, saturation, brightness,
    /// how far the fade reaches and the vignette, in percent.
    PhotoPixel = 13,
    PhotoDither = 14,
    PhotoGrain = 15,
    PhotoSaturation = 16,
    PhotoBrightness = 17,
    PhotoFadeSize = 18,
    PhotoVignette = 19,
    /// The fade's angle in steps of 5°, how far the photo drifts with the mouse and its
    /// duotone, in percent.
    PhotoFadeAngle = 20,
    PhotoParallax = 21,
    PhotoDuotone = 22,
    /// More of the photo's effects, in percent (the hue in percent of a full turn).
    PhotoHalftone = 23,
    PhotoScanlines = 24,
    PhotoPosterize = 25,
    PhotoChroma = 26,
    PhotoGlitch = 27,
    PhotoEdges = 28,
    PhotoBloom = 29,
    PhotoHue = 30,
    PhotoInvert = 31,
}

impl SliderKind {
    /// (min, max, keyboard step)
    pub fn range(self) -> (u8, u8, u8) {
        match self {
            Self::Glass => (30, 100, 1),
            Self::TextScale => (85, 130, 5),
            Self::SoundVolume | Self::MessageVolume => (0, 100, 5),
            Self::GradientAngle | Self::PhotoFadeAngle => (0, 72, 1),
            Self::PhotoBlur => (0, 40, 2),
            Self::PhotoZoom => (100, 250, 5),
            Self::PhotoPixel => (1, 12, 1),
            Self::PhotoSaturation => (0, 200, 5),
            Self::PhotoBrightness => (50, 150, 5),
            Self::PhotoFadeSize => (10, 100, 5),
            Self::GradientStart
            | Self::GradientEnd
            | Self::GradientStrength
            | Self::PhotoStrength
            | Self::PhotoX
            | Self::PhotoY
            | Self::PhotoDither
            | Self::PhotoGrain
            | Self::PhotoVignette
            | Self::PhotoParallax
            | Self::PhotoDuotone
            | Self::PhotoHalftone
            | Self::PhotoScanlines
            | Self::PhotoPosterize
            | Self::PhotoChroma
            | Self::PhotoGlitch
            | Self::PhotoEdges
            | Self::PhotoBloom
            | Self::PhotoHue
            | Self::PhotoInvert => (0, 100, 5),
        }
    }

    /// The value shown beside the slider.
    pub fn label(self, value: u8) -> String {
        match self {
            Self::GradientAngle | Self::PhotoFadeAngle => format!("{}°", u32::from(value) * 5),
            Self::PhotoBlur => value.to_string(),
            Self::PhotoPixel => format!("{value}×"),
            Self::PhotoHue => format!("{}°", u32::from(value) * 360 / 100),
            _ => format!("{value}%"),
        }
    }

    /// Changing it styles the photo's pixels again (off the UI thread, once let go).
    pub fn restyles_photo(self) -> bool {
        matches!(
            self,
            Self::PhotoBlur
                | Self::PhotoPixel
                | Self::PhotoDither
                | Self::PhotoGrain
                | Self::PhotoSaturation
                | Self::PhotoBrightness
                | Self::PhotoDuotone
                | Self::PhotoHalftone
                | Self::PhotoScanlines
                | Self::PhotoPosterize
                | Self::PhotoChroma
                | Self::PhotoGlitch
                | Self::PhotoEdges
                | Self::PhotoBloom
                | Self::PhotoHue
                | Self::PhotoInvert
        )
    }
}

pub(crate) fn parse_color(value: &str) -> anyhow::Result<u32> {
    let hex = value.trim().strip_prefix('#').unwrap_or(value.trim());
    anyhow::ensure!(
        hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()),
        "Use uma cor no formato #RRGGBB."
    );
    Ok(u32::from_str_radix(hex, 16)?)
}

/// Miniature of the app drawn with a theme's colors: the group rail, the channel
/// column and a chat.
/// With a `gradient`, the columns are glass over it, as in the app.
fn preview(c: ThemeColors, gradient: Option<GradientPaint>, height: f32) -> gpui::Div {
    let surfaces = Palette::custom(c);
    let glass = |color: u32| if gradient.is_some() { with_alpha(color, 0.7) } else { rgb(color) };
    let line = |width: f32, color: u32| {
        div()
            .w(relative(width))
            .h(px(4.))
            .flex_shrink_0()
            .rounded_full()
            .bg(rgb(color))
    };
    let message = |width: f32, name: u32| {
        div()
            .flex()
            .gap(px(5.))
            .child(
                div()
                    .size(px(11.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(rgb(mix(c.muted, c.elevated, 0.5))),
            )
            .child(
                div()
                    .flex_1()
                    .pt(px(1.))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(line(0.3, name))
                    .child(line(width, c.muted)),
            )
    };
    let tile = |color: u32, radius: f32| {
        div()
            .size(px(9.))
            .flex_shrink_0()
            .rounded(px(radius))
            .bg(rgb(color))
    };
    div()
        .h(px(height))
        .w_full()
        .rounded(rad(8.))
        .overflow_hidden()
        .border_1()
        .border_color(rgb(c.border))
        .bg(rgb(surfaces.rail_solid()))
        .relative()
        .flex()
        .children(gradient.map(GradientPaint::fill))
        .child(
            div()
                .w(px(19.))
                .relative()
                .bg(glass(surfaces.rail_solid()))
                .flex_shrink_0()
                .h_full()
                .pt(px(6.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .child(tile(c.accent, 3.))
                .child(tile(c.elevated, 5.))
                .child(tile(c.elevated, 5.)),
        )
        .child(
            div()
                .w(relative(0.26))
                .flex_shrink_0()
                .h_full()
                .relative()
                .bg(glass(surfaces.channel_solid()))
                .p(px(6.))
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(line(0.6, c.text))
                .child(
                    div()
                        .h(px(9.))
                        .flex_shrink_0()
                        .rounded(px(3.))
                        .bg(with_alpha(c.accent, 0.25)),
                )
                .child(line(0.85, c.muted))
                .child(line(0.55, c.muted)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .h_full()
                .relative()
                .bg(glass(surfaces.content_solid()))
                .p(px(7.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(message(0.8, c.text))
                .child(message(0.5, c.accent))
                .child(div().flex_1())
                .child(
                    div()
                        .h(px(10.))
                        .flex_shrink_0()
                        .rounded(px(4.))
                        .bg(rgb(c.elevated))
                        .border_1()
                        .border_color(rgb(c.border)),
                ),
        )
}

/// Round mark of a chosen option; empty while `on` is false.
fn radio(on: bool, p: Palette) -> gpui::Div {
    div()
        .size(px(18.))
        .flex_shrink_0()
        .rounded_full()
        .border_2()
        .border_color(if on { rgb(p.accent) } else { gpui::rgba(p.glass_border) })
        .flex()
        .items_center()
        .justify_center()
        .when(on, |d| d.child(div().size(px(8.)).rounded_full().bg(rgb(p.accent))))
}

fn card(p: Palette) -> gpui::Div {
    div()
        .p_4()
        .rounded(rad(14.))
        .bg(with_alpha(p.elevated, 0.45))
        .border_1()
        .border_color(gpui::rgba(p.glass_border))
        .flex()
        .flex_col()
        .gap_3()
}

pub(crate) fn row_text(title: &'static str, description: &'static str, p: Palette) -> gpui::Div {
    div()
        .flex_1()
        .min_w(px(0.))
        .child(
            div()
                .text_size(ts(FONT))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child(title),
        )
        .when(!description.is_empty(), |d| {
            d.child(
                div()
                    .mt(px(2.))
                    .text_size(ts(FONT_SM))
                    .text_color(rgb(p.muted))
                    .child(description),
            )
        })
}

impl SealScreenApp {
    pub(crate) fn slider_value(&self, kind: SliderKind) -> u8 {
        let percent = |v: f32| (v * 100.).round() as u8;
        let gradient = self.current_gradient();
        let photo = self.settings.backdrop.as_ref();
        match kind {
            SliderKind::Glass => self.settings.glass_opacity,
            SliderKind::TextScale => self.settings.text_scale,
            SliderKind::SoundVolume => self.settings.sound_volume,
            SliderKind::MessageVolume => self.message_volume(),
            SliderKind::GradientAngle => gradient.map_or(0, |g| (g.angle / 5.).round() as u8),
            SliderKind::GradientStart => gradient.map_or(0, |g| percent(g.start)),
            SliderKind::GradientEnd => gradient.map_or(100, |g| percent(g.end)),
            SliderKind::GradientStrength => gradient.map_or(0, |g| percent(g.strength)),
            SliderKind::PhotoStrength => photo.map_or(100, |b| b.strength),
            SliderKind::PhotoBlur => photo.map_or(0, |b| b.blur),
            SliderKind::PhotoZoom => photo.map_or(100, |b| b.zoom),
            SliderKind::PhotoX => photo.map_or(50, |b| b.x),
            SliderKind::PhotoY => photo.map_or(50, |b| b.y),
            SliderKind::PhotoPixel => photo.map_or(1, |b| b.pixel),
            SliderKind::PhotoDither => photo.map_or(0, |b| b.dither),
            SliderKind::PhotoGrain => photo.map_or(0, |b| b.grain),
            SliderKind::PhotoSaturation => photo.map_or(100, |b| b.saturation),
            SliderKind::PhotoBrightness => photo.map_or(100, |b| b.brightness),
            SliderKind::PhotoFadeSize => photo.map_or(45, |b| b.fade_size),
            SliderKind::PhotoVignette => photo.map_or(0, |b| b.vignette),
            SliderKind::PhotoFadeAngle => photo.and_then(|b| b.fade_degrees()).map_or(36, |degrees| (degrees / 5) as u8),
            SliderKind::PhotoParallax => photo.map_or(40, |b| b.parallax_amount),
            SliderKind::PhotoDuotone => photo.map_or(0, |b| b.duotone),
            SliderKind::PhotoHalftone => photo.map_or(0, |b| b.halftone),
            SliderKind::PhotoScanlines => photo.map_or(0, |b| b.scanlines),
            SliderKind::PhotoPosterize => photo.map_or(0, |b| b.posterize),
            SliderKind::PhotoChroma => photo.map_or(0, |b| b.chroma),
            SliderKind::PhotoGlitch => photo.map_or(0, |b| b.glitch),
            SliderKind::PhotoEdges => photo.map_or(0, |b| b.edges),
            SliderKind::PhotoBloom => photo.map_or(0, |b| b.bloom),
            SliderKind::PhotoHue => photo.map_or(0, |b| b.hue),
            SliderKind::PhotoInvert => photo.map_or(0, |b| b.invert),
        }
    }

    pub(crate) fn set_slider_value(&mut self, kind: SliderKind, value: u8) {
        let (min, max, _) = kind.range();
        let value = value.clamp(min, max);
        let fraction = f32::from(value) / 100.;
        match kind {
            SliderKind::Glass => self.settings.glass_opacity = value,
            SliderKind::TextScale => self.settings.text_scale = value,
            SliderKind::SoundVolume => {
                self.settings.sound_volume = value;
                self.apply_sound_settings();
            }
            SliderKind::MessageVolume => {
                self.settings.message_volume = Some(value);
                self.apply_sound_settings();
            }
            SliderKind::PhotoFadeAngle => {
                if let Some(photo) = &mut self.settings.backdrop {
                    photo.fade_angle = Some(u16::from(value) * 5 % 360);
                }
            }
            SliderKind::GradientAngle
            | SliderKind::GradientStart
            | SliderKind::GradientEnd
            | SliderKind::GradientStrength => {
                let Some(gradient) = self.current_gradient_mut() else { return };
                match kind {
                    SliderKind::GradientAngle => gradient.angle = f32::from(value) * 5.,
                    // The first color always gives way before the second is reached.
                    SliderKind::GradientStart => gradient.start = fraction.min(gradient.end - 0.01).max(0.),
                    SliderKind::GradientEnd => gradient.end = fraction.max(gradient.start + 0.01).min(1.),
                    _ => gradient.strength = fraction,
                }
            }
            SliderKind::PhotoStrength
            | SliderKind::PhotoBlur
            | SliderKind::PhotoZoom
            | SliderKind::PhotoX
            | SliderKind::PhotoY
            | SliderKind::PhotoPixel
            | SliderKind::PhotoDither
            | SliderKind::PhotoGrain
            | SliderKind::PhotoSaturation
            | SliderKind::PhotoBrightness
            | SliderKind::PhotoFadeSize
            | SliderKind::PhotoVignette
            | SliderKind::PhotoParallax
            | SliderKind::PhotoDuotone
            | SliderKind::PhotoHalftone
            | SliderKind::PhotoScanlines
            | SliderKind::PhotoPosterize
            | SliderKind::PhotoChroma
            | SliderKind::PhotoGlitch
            | SliderKind::PhotoEdges
            | SliderKind::PhotoBloom
            | SliderKind::PhotoHue
            | SliderKind::PhotoInvert => {
                let Some(photo) = &mut self.settings.backdrop else { return };
                *match kind {
                    SliderKind::PhotoHalftone => &mut photo.halftone,
                    SliderKind::PhotoScanlines => &mut photo.scanlines,
                    SliderKind::PhotoPosterize => &mut photo.posterize,
                    SliderKind::PhotoChroma => &mut photo.chroma,
                    SliderKind::PhotoGlitch => &mut photo.glitch,
                    SliderKind::PhotoEdges => &mut photo.edges,
                    SliderKind::PhotoBloom => &mut photo.bloom,
                    SliderKind::PhotoHue => &mut photo.hue,
                    SliderKind::PhotoInvert => &mut photo.invert,
                    SliderKind::PhotoParallax => &mut photo.parallax_amount,
                    SliderKind::PhotoDuotone => &mut photo.duotone,
                    SliderKind::PhotoStrength => &mut photo.strength,
                    SliderKind::PhotoBlur => &mut photo.blur,
                    SliderKind::PhotoZoom => &mut photo.zoom,
                    SliderKind::PhotoX => &mut photo.x,
                    SliderKind::PhotoPixel => &mut photo.pixel,
                    SliderKind::PhotoDither => &mut photo.dither,
                    SliderKind::PhotoGrain => &mut photo.grain,
                    SliderKind::PhotoSaturation => &mut photo.saturation,
                    SliderKind::PhotoBrightness => &mut photo.brightness,
                    SliderKind::PhotoFadeSize => &mut photo.fade_size,
                    SliderKind::PhotoVignette => &mut photo.vignette,
                    _ => &mut photo.y,
                } = value;
            }
        }
    }

    pub(crate) fn set_slider_from_cursor(&mut self, kind: SliderKind, x: f32) {
        let bounds = self.slider_bounds[kind as usize].get();
        let width = f32::from(bounds.size.width).max(1.);
        let fraction = ((x - f32::from(bounds.left())) / width).clamp(0., 1.);
        let (min, max, _) = kind.range();
        let mut value = f32::from(min) + fraction * f32::from(max - min);
        if kind == SliderKind::TextScale {
            value = (value / 5.).round() * 5.;
        }
        self.set_slider_value(kind, value.round() as u8);
    }

    pub(crate) fn finish_slider_drag(&mut self) {
        match self.slider_drag.take() {
            Some(SliderKind::SoundVolume) if self.settings.sounds => {
                sfx::preview("FixedAStream.mp3", self.settings.sound_volume)
            }
            Some(SliderKind::MessageVolume) if self.settings.sounds => {
                sfx::preview(sfx::MESSAGE, self.message_volume())
            }
            _ => {}
        }
        self.settings.save();
    }

    /// Volume of the message sound (the general one until it is set apart).
    pub(crate) fn message_volume(&self) -> u8 {
        self.settings.message_volume.unwrap_or(self.settings.sound_volume)
    }

    fn apply_sound_settings(&self) {
        sfx::configure(
            self.settings.sounds,
            self.settings.sound_volume,
            self.message_volume(),
            self.settings.sound_events,
        );
    }

    fn slider(
        &self,
        kind: SliderKind,
        label: String,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (min, max, _) = kind.range();
        let value = self.slider_value(kind);
        let position = f32::from(value - min) / f32::from(max - min);
        let bounds = self.slider_bounds[kind as usize].clone();
        let active = self.slider_drag == Some(kind) || self.slider_focus == Some(kind);
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .id(SharedString::from(format!("slider-{}", kind as usize)))
                    .relative()
                    .flex_1()
                    .h(px(28.))
                    .cursor_pointer()
                    .child(
                        gpui::canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(11.))
                            .w_full()
                            .h(px(6.))
                            .rounded_full()
                            .bg(gpui::rgba(p.glass_border)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(11.))
                            .w(relative(position))
                            .h(px(6.))
                            .rounded_full()
                            .bg(gpui::linear_gradient(
                                90.,
                                gpui::linear_color_stop(with_alpha(p.accent, 0.55), 0.),
                                gpui::linear_color_stop(rgb(p.accent), 1.),
                            )),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(5.))
                            .left(relative(position))
                            .ml(px(-9.))
                            .size(px(18.))
                            .rounded_full()
                            .bg(rgb(0xFFFFFF))
                            .border_2()
                            .border_color(rgb(p.accent))
                            .shadow(if active {
                                glow(p.accent, 0.7, 12.)
                            } else {
                                elevation(0.5)
                            }),
                    )
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                            this.slider_drag = Some(kind);
                            this.slider_focus = Some(kind);
                            this.set_slider_from_cursor(kind, f32::from(event.position.x));
                            cx.notify();
                        }),
                    ),
            )
            .child(
                div()
                    .w(px(52.))
                    .flex_shrink_0()
                    .text_right()
                    .text_size(ts(FONT))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(if active { p.accent } else { p.text }))
                    .child(label),
            )
    }

    fn toggle_row(
        &self,
        id: &'static str,
        title: &'static str,
        description: &'static str,
        on: bool,
        p: Palette,
        cx: &mut Context<Self>,
        toggle: impl Fn(&mut Self) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py(px(10.))
            .mx(px(-12.))
            .rounded(rad(10.))
            .cursor_pointer()
            .hover(move |s| s.bg(p.hover()))
            .child(row_text(title, description, p))
            .child(switch(on, p))
            .on_click(cx.listener(move |this, _, _, cx| {
                toggle(this);
                this.settings.save();
                cx.notify();
            }))
    }

    pub(crate) fn load_theme_editor(&mut self) {
        let design = self.settings.current_design();
        self.appearance_editor.mode = self.settings.theme;
        let colors = if self.settings.theme == Theme::Light {
            design.light
        } else {
            design.dark
        };
        self.appearance_editor.name = design.name.clone();
        self.appearance_editor.colors = colors.values().map(|c| format!("#{c:06X}"));
        self.appearance_editor.design = design;
        self.set_field(Field::ThemeName);
    }

    pub(crate) fn draft_theme(&self) -> anyhow::Result<ThemeDesign> {
        let mut design = self.appearance_editor.design.clone();
        design.name = self.appearance_editor.name.trim().into();
        let mut values = [0; 7];
        for (i, text) in self.appearance_editor.colors.iter().enumerate() {
            values[i] = parse_color(text)?;
        }
        if self.appearance_editor.mode == Theme::Light {
            design.light = ThemeColors::from_values(values);
        } else {
            design.dark = ThemeColors::from_values(values);
        }
        design.validate()?;
        Ok(design)
    }

    /// The gradient of the theme being edited.
    pub(crate) fn draft_gradient(&self) -> Option<ThemeGradient> {
        self.appearance_editor.design.gradient
    }

    /// The gradient of the theme in use, edited on the Fundo page.
    pub(crate) fn current_gradient(&self) -> Option<ThemeGradient> {
        self.settings.design.as_ref().and_then(|design| design.gradient)
    }

    fn current_gradient_mut(&mut self) -> Option<&mut ThemeGradient> {
        self.settings.design.as_mut().and_then(|design| design.gradient.as_mut())
    }

    /// Gives the theme in use a gradient made from its colors, or takes it away. The
    /// theme editor picks it up from there, so saving the theme keeps it.
    fn toggle_gradient(&mut self) {
        if self.settings.design.is_none() {
            self.settings.design = Some(self.settings.current_design());
        }
        let Some(design) = self.settings.design.as_mut() else { return };
        design.gradient = match design.gradient {
            Some(_) => None,
            None => Some(default_gradient(design.dark, design.light)),
        };
        self.appearance_editor.design.gradient = design.gradient;
    }

    /// The pair of gradient colors for the mode in use: light or dark (OLED darkens it).
    pub(crate) fn gradient_colors_mut(&mut self) -> Option<&mut [u32; 2]> {
        let light = self.settings.theme == Theme::Light;
        self.current_gradient_mut().map(|g| if light { &mut g.light } else { &mut g.dark })
    }

    /// A slider with its title above it.
    fn slider_row(
        &self,
        title: &'static str,
        kind: SliderKind,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(ts(FONT_SM))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(p.muted))
                    .child(title),
            )
            .child(self.slider(kind, kind.label(self.slider_value(kind)), p, cx))
    }

    /// The gradient of the theme in use: on or off, its two colors and how it runs.
    fn gradient_editor(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let gradient = self.current_gradient();
        let light = self.settings.theme == Theme::Light;
        let mut block = card(p).child(self.toggle_row(
            "toggle-gradient",
            "Gradiente do tema",
            "Fica atrás do vidro de todo o app. Cada tema guarda o seu, e Escuro e Claro têm cores próprias.",
            gradient.is_some(),
            p,
            cx,
            |this| this.toggle_gradient(),
        ));
        let Some(gradient) = gradient else { return block };
        let colors = if light { gradient.light } else { gradient.dark };
        let tile = |i: usize, label: &'static str| {
            div()
                .id(SharedString::from(format!("pick-gradient-{i}")))
                .flex_1()
                .flex()
                .items_center()
                .gap_2()
                .p(px(6.))
                .rounded(rad(10.))
                .cursor_pointer()
                .bg(gpui::rgba(p.glass_elevated))
                .border_1()
                .border_color(gpui::rgba(p.glass_border))
                .hover(move |s| s.border_color(p.hover_border()).bg(p.hover()))
                .on_click(cx.listener(move |this, _, _, _| {
                    this.open_picker(crate::ui::picker::PickerTarget::GradientColor(i))
                }))
                .child(
                    div()
                        .size(px(28.))
                        .rounded(rad(7.))
                        .bg(rgb(colors[i]))
                        .border_1()
                        .border_color(with_alpha(0xFFFFFF, 0.15)),
                )
                .child(
                    div()
                        .text_size(ts(FONT_SM))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(p.text))
                        .child(label),
                )
        };
        let mode = self.settings.theme;
        block = block
            .child(
                div()
                    .relative()
                    .h(px(64.))
                    .rounded(rad(10.))
                    .overflow_hidden()
                    .bg(rgb(p.base))
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .child(GradientPaint::of(&gradient, mode).fill()),
            )
            .child(div().flex().gap_2().child(tile(0, "Cor inicial")).child(tile(1, "Cor final")))
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_x_4()
                    .gap_y_3()
                    .child(self.slider_row("Ângulo", SliderKind::GradientAngle, p, cx))
                    .child(self.slider_row("Intensidade", SliderKind::GradientStrength, p, cx))
                    .child(self.slider_row("Começa em", SliderKind::GradientStart, p, cx))
                    .child(self.slider_row("Termina em", SliderKind::GradientEnd, p, cx)),
            );
        block
    }

    fn use_design(&mut self, design: ThemeDesign) {
        self.appearance_editor.editing = false;
        self.settings.design = Some(design);
        self.settings.save();
        self.load_theme_editor();
    }

    pub(crate) fn close_appearance(&mut self) {
        if self.slider_drag.is_some() {
            self.finish_slider_drag();
        }
        self.slider_focus = None;
        if self.appearance_editor.editing {
            self.appearance_editor.editing = false;
            self.load_theme_editor();
            self.settings_page_anim = 0.;
            return;
        }
        self.settings_open = false;
        self.set_field(self.idle_field());
    }

    pub(crate) fn save_custom_theme(&mut self) {
        let result = (|| -> anyhow::Result<()> {
            let design = self.draft_theme()?;
            if let Some(saved) = self
                .settings
                .custom_themes
                .iter_mut()
                .find(|t| t.name == design.name)
            {
                *saved = design.clone();
            } else {
                anyhow::ensure!(
                    self.settings.custom_themes.len() < 24,
                    "Limite de 24 temas. Exclua um antes de criar outro."
                );
                self.settings.custom_themes.push(design.clone());
            }
            self.settings.theme = self.appearance_editor.mode;
            self.use_design(design);
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.settings_page_anim = 0.;
                self.toast(ToastKind::Success, "Tema salvo neste computador.")
            }
            Err(e) => self.toast(ToastKind::Error, e.to_string()),
        }
    }

    fn theme_job(
        &mut self,
        job: impl FnOnce(Api) -> anyhow::Result<AppearanceResult> + Send + 'static,
    ) {
        let (tx, rx) = bounded(1);
        let (api, wake) = (self.api.clone(), self.tx.clone());
        self.appearance_editor.pending = Some(rx);
        self.toast(ToastKind::Info, "Sincronizando aparência…");
        std::thread::spawn(move || {
            let _ = tx.send(job(api).map_err(|e| e.to_string()));
            wake.wake();
        });
    }

    /// Takes the result of the appearance sync, if it came. Returns whether it did.
    pub(crate) fn poll_appearance(&mut self) -> bool {
        let result = self
            .appearance_editor
            .pending
            .as_ref()
            .and_then(|rx| rx.try_recv().ok());
        let Some(result) = result else { return false };
        self.appearance_editor.pending = None;
        match result {
            Ok(AppearanceResult::Saved) => {
                self.toast(ToastKind::Success, "Aparência salva na sua conta.")
            }
            Ok(AppearanceResult::Loaded(appearance)) => {
                self.settings.theme = appearance.mode;
                self.settings.custom_themes = appearance.custom_themes;
                self.use_design(appearance.design);
                self.toast(
                    ToastKind::Success,
                    "Aparência da conta carregada neste computador.",
                );
            }
            Err(error) => self.toast(ToastKind::Error, error),
        }
        true
    }

    fn open_page(&mut self, page: Page) {
        if self.settings_page != page {
            self.settings_page = page;
            self.settings_page_anim = 0.;
            self.slider_focus = None;
        }
        if self.appearance_editor.editing {
            self.appearance_editor.editing = false;
            self.load_theme_editor();
        }
    }

    /// Light, dark or OLED, each shown as a miniature of the current theme in that mode.
    fn mode_picker(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let editing = self.appearance_editor.editing;
        let selected_mode = if editing {
            self.appearance_editor.mode
        } else {
            self.settings.theme
        };
        let design = if editing {
            self.draft_theme()
                .unwrap_or_else(|_| self.appearance_editor.design.clone())
        } else {
            self.settings.current_design()
        };
        let auto = self.settings.auto_theme && !editing;
        let columns = if self.viewport_w < 900. { 2 } else { 4 };
        let mut modes = div().grid().grid_cols(columns).gap_3();
        // Automático first: half light, half dark, as Windows decides.
        modes = modes.child(
            div()
                .id("mode-auto")
                .p(px(8.))
                .rounded(rad(12.))
                .flex()
                .flex_col()
                .gap_2()
                .cursor_pointer()
                .bg(with_alpha(p.elevated, if auto { 0.8 } else { 0.4 }))
                .border_1()
                .border_color(if auto { rgb(p.accent) } else { gpui::rgba(p.glass_border) })
                .when(!auto, move |d| d.hover(move |s| s.border_color(p.hover_border())))
                .child(
                    div()
                        .relative()
                        .h(px(74.))
                        .rounded(rad(8.))
                        .overflow_hidden()
                        .child(preview(design.colors(Theme::Light), design.gradient.as_ref().map(|g| GradientPaint::of(g, Theme::Light)), 74.))
                        .child(
                            div().absolute().top_0().bottom_0().right_0().w(relative(0.5)).overflow_hidden().child(
                                div().absolute().top_0().right_0().w(relative(2.)).child(preview(
                                    design.colors(Theme::Dark),
                                    design.gradient.as_ref().map(|g| GradientPaint::of(g, Theme::Dark)),
                                    74.,
                                )),
                            ),
                        ),
                )
                .child(
                    div()
                        .px(px(2.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .child(div().text_size(ts(FONT)).font_weight(FontWeight::SEMIBOLD).child("Automático"))
                                .child(div().text_size(ts(FONT_SM - 1.)).text_color(rgb(p.muted)).truncate().child("Segue o Windows")),
                        )
                        .child(radio(auto, p)),
                )
                .on_click(cx.listener(|this, event: &gpui::ClickEvent, window, _| {
                    if this.appearance_editor.editing {
                        return;
                    }
                    this.settings.auto_theme = true;
                    this.settings.save();
                    this.reveal_theme(event.position());
                    this.follow_windows_theme(window);
                    this.load_theme_editor();
                })),
        );
        for (mode, label, hint) in [
            (Theme::Light, "Claro", "Fundo claro"),
            (Theme::Dark, "Escuro", "Fundo escuro"),
            (Theme::Oled, "OLED", "Preto absoluto"),
        ] {
            let on = selected_mode == mode && !auto;
            modes = modes.child(
                div()
                    .id(label)
                    .p(px(8.))
                    .rounded(rad(12.))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .cursor_pointer()
                    .bg(with_alpha(p.elevated, if on { 0.8 } else { 0.4 }))
                    .border_1()
                    .border_color(if on {
                        rgb(p.accent)
                    } else {
                        gpui::rgba(p.glass_border)
                    })
                    .when(!on, move |d| d.hover(move |s| s.border_color(p.hover_border())))
                    .child(preview(
                        design.colors(mode),
                        design.gradient.as_ref().map(|g| GradientPaint::of(g, mode)),
                        74.,
                    ))
                    .child(
                        div()
                            .px(px(2.))
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(
                                        div()
                                            .text_size(ts(FONT))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(label),
                                    )
                                    .child(
                                        div()
                                            .text_size(ts(FONT_SM - 1.))
                                            .text_color(rgb(p.muted))
                                            .truncate()
                                            .child(hint),
                                    ),
                            )
                            .child(radio(on, p)),
                    )
                    .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, _| {
                        this.reveal_theme(event.position());
                        if this.appearance_editor.editing {
                            match this.draft_theme() {
                                Ok(design) => {
                                    this.appearance_editor.colors = (if mode == Theme::Light {
                                        design.light
                                    } else {
                                        design.dark
                                    })
                                    .values()
                                    .map(|c| format!("#{c:06X}"));
                                    this.appearance_editor.design = design;
                                    this.appearance_editor.mode = mode;
                                }
                                Err(e) => this.toast(ToastKind::Error, e.to_string()),
                            }
                        } else {
                            this.settings.theme = mode;
                            this.settings.auto_theme = false;
                            this.settings.save();
                            this.load_theme_editor();
                        }
                    })),
            );
        }
        modes
    }

    fn theme_card(
        &self,
        id: SharedString,
        design: &ThemeDesign,
        custom: Option<usize>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let on = self.settings.design.as_ref() == Some(design);
        let chosen = design.clone();
        let colors = design.colors(self.settings.theme);
        div()
            .id(id)
            .p(px(8.))
            .rounded(rad(12.))
            .bg(with_alpha(p.elevated, if on { 0.8 } else { 0.4 }))
            .border_1()
            .border_color(if on {
                rgb(p.accent)
            } else {
                gpui::rgba(p.glass_border)
            })
            .when(!on, move |d| d.hover(move |s| s.border_color(p.hover_border())))
            .cursor_pointer()
            .child(preview(
                colors,
                design.gradient.as_ref().map(|g| GradientPaint::of(g, self.settings.theme)),
                82.,
            ))
            .child(
                div()
                    .mt_2()
                    .px(px(2.))
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .size(px(12.))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(rgb(colors.accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(ts(FONT))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(design.name.clone()),
                    )
                    .when_some(custom, |d, index| {
                        d.child(
                            div()
                                .id(SharedString::from(format!("delete-theme-{index}")))
                                .size(px(24.))
                                .rounded(rad(7.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(rgb(p.muted))
                                .hover(move |s| {
                                    s.bg(with_alpha(p.danger, 0.15)).text_color(rgb(p.danger))
                                })
                                .tooltip(tip("Excluir tema", p))
                                .child(icon(icons::DELETE, 12.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if index < this.settings.custom_themes.len() {
                                        let removed = this.settings.custom_themes.remove(index);
                                        this.settings.save();
                                        this.toast(
                                            ToastKind::Info,
                                            format!("Tema \"{}\" excluído.", removed.name),
                                        );
                                    }
                                })),
                        )
                    })
                    .child(radio(on, p)),
            )
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, _| {
                this.reveal_theme(event.position());
                // A theme brings its own accent; a color picked before would clash with it.
                this.settings.accent_override = None;
                this.use_design(chosen.clone());
            }))
    }

    fn accent_picker(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let theme_accent = self
            .settings
            .design
            .as_ref()
            .map(|d| d.colors(self.settings.theme).accent)
            .unwrap_or(p.accent);
        let current = self.settings.accent_override;
        let swatch = |id: SharedString, color: u32, on: bool, label: &'static str| {
            div()
                .id(id)
                .size(px(30.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .border_2()
                .border_color(if on { rgb(p.text) } else { gpui::rgba(0) })
                .tooltip(tip(label, p))
                .child(
                    div()
                        .size(px(22.))
                        .rounded_full()
                        .bg(rgb(color))
                        .when(on, |d| d.shadow(glow(color, 0.6, 10.)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(readable_name(0xFFFFFF, color)))
                        .when(on, |d| d.child(icon(icons::CHECK, 10.))),
                )
        };
        let mut row = div().flex().flex_wrap().items_center().gap(px(6.)).child(
            swatch(
                "accent-theme".into(),
                theme_accent,
                current.is_none(),
                "Cor do tema",
            )
            .on_click(cx.listener(|this, event: &gpui::ClickEvent, _, _| {
                this.reveal_theme(event.position());
                this.settings.accent_override = None;
                this.settings.save();
            })),
        );
        row = row.child(div().w(px(1.)).h(px(20.)).mx_1().bg(gpui::rgba(p.glass_border)));
        for (i, color) in ACCENT_SWATCHES.into_iter().enumerate() {
            row = row.child(
                swatch(
                    SharedString::from(format!("accent-{i}")),
                    color,
                    current == Some(color),
                    "Usar esta cor",
                )
                .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, _| {
                    this.reveal_theme(event.position());
                    this.settings.accent_override = Some(color);
                    this.settings.save();
                })),
            );
        }
        let mut saved = div().flex().flex_wrap().items_center().gap(px(6.)).child(
            div()
                .mr_1()
                .text_size(ts(FONT_SM - 1.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.muted))
                .child("SUAS CORES"),
        );
        for (i, color) in self.settings.saved_accents.iter().copied().enumerate() {
            saved = saved.child(
                swatch(
                    SharedString::from(format!("saved-accent-{i}")),
                    color,
                    current == Some(color),
                    "Clique direito para remover",
                )
                .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, _| {
                    this.reveal_theme(event.position());
                    this.settings.accent_override = Some(color);
                    this.settings.save();
                }))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |this, _, _, cx| {
                        this.settings.saved_accents.retain(|c| *c != color);
                        this.settings.save();
                        cx.notify();
                    }),
                ),
            );
        }
        saved = saved.child(
            crate::ui::widgets::color_wheel("accent-custom", 30., None, p)
                .tooltip(tip("Escolher outra cor", p))
                .on_click(cx.listener(|this, _, _, _| {
                    this.open_picker(crate::ui::picker::PickerTarget::Accent)
                })),
        );
        div().flex().flex_col().gap_3().child(row).child(saved)
    }

    fn appearance_page(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let busy = self.appearance_editor.pending.is_some();
        let columns = match self.viewport_w {
            w if w < 820. => 2,
            w if w < 1040. => 3,
            _ => 4,
        };
        let mut themes = div().grid().grid_cols(columns).gap_3();
        for index in 0..PRESET_NAMES.len() {
            themes = themes.child(self.theme_card(
                SharedString::from(format!("preset-{index}")),
                &preset(index),
                None,
                p,
                cx,
            ));
        }
        for (index, theme) in self.settings.custom_themes.iter().enumerate() {
            themes = themes.child(self.theme_card(
                SharedString::from(format!("custom-{index}")),
                theme,
                Some(index),
                p,
                cx,
            ));
        }
        let theme_actions = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                btn("new-theme", Some(icons::ADD), "Criar tema", p, Tone::Secondary)
                    .h(px(32.))
                    .on_click(cx.listener(|this, _, _, _| {
                        this.load_theme_editor();
                        this.appearance_editor.name = "Meu tema".into();
                        this.set_field(Field::ThemeName);
                        this.select_all();
                        this.appearance_editor.editing = true;
                        this.settings_page_anim = 0.;
                    })),
            )
            .child(
                btn("edit-theme", Some(icons::EDIT), "Editar atual", p, Tone::Secondary)
                    .h(px(32.))
                    .on_click(cx.listener(|this, _, _, _| {
                        this.load_theme_editor();
                        this.appearance_editor.editing = true;
                        this.settings_page_anim = 0.;
                    })),
            )
            .child(
                btn("import-theme", Some(icons::DOWNLOAD), "Importar", p, Tone::Secondary)
                    .h(px(32.))
                    .tooltip(tip("Lê o JSON de um tema da área de transferência", p))
                    .on_click(cx.listener(|this, event: &gpui::ClickEvent, _, cx| {
                        let result = (|| -> anyhow::Result<ThemeDesign> {
                            let text = cx
                                .read_from_clipboard()
                                .and_then(|i| i.text())
                                .ok_or_else(|| anyhow::anyhow!("Copie o JSON de um tema primeiro."))?;
                            anyhow::ensure!(text.len() <= 32768, "O tema é grande demais.");
                            let design: ThemeDesign = serde_json::from_str(&text)?;
                            design.validate()?;
                            Ok(design)
                        })();
                        match result {
                            Ok(design) => {
                                this.reveal_theme(event.position());
                                this.use_design(design);
                                this.save_custom_theme();
                            }
                            Err(e) => this.toast(ToastKind::Error, e.to_string()),
                        }
                    })),
            );
        let sync = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                btn("save-account-theme", Some(icons::UPLOAD), "Salvar na conta", p, Tone::Secondary)
                    .h(px(32.))
                    .opacity(if busy { 0.4 } else { 1. })
                    .when(!busy, |d| {
                        d.on_click(cx.listener(|this, _, _, _| match this.draft_theme() {
                            Ok(design) => {
                                let appearance = Appearance {
                                    mode: this.settings.theme,
                                    design: design.clone(),
                                    custom_themes: this.settings.custom_themes.clone(),
                                };
                                this.use_design(design);
                                this.theme_job(move |api| {
                                    api.save_appearance(&appearance)?;
                                    Ok(AppearanceResult::Saved)
                                });
                            }
                            Err(e) => this.toast(ToastKind::Error, e.to_string()),
                        }))
                    }),
            )
            .child(
                btn("load-account-theme", Some(icons::DOWNLOAD), "Carregar da conta", p, Tone::Secondary)
                    .h(px(32.))
                    .opacity(if busy { 0.4 } else { 1. })
                    .when(!busy, |d| {
                        d.on_click(cx.listener(|this, _, _, _| {
                            this.theme_job(|api| {
                                let appearance = api.appearance()?.ok_or_else(|| {
                                    anyhow::anyhow!("Nenhuma aparência salva na conta.")
                                })?;
                                appearance.validate()?;
                                Ok(AppearanceResult::Loaded(appearance))
                            });
                        }))
                    }),
            );
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                shell::block("Modo", "Claro, escuro, preto absoluto para telas OLED, ou o mesmo que o Windows.", p)
                    .child(self.mode_picker(p, cx)),
            )
            .child(shell::rule(p))
            .child(
                shell::block(
                    "Tema",
                    "Cada tema traz a própria cor de destaque. Crie os seus ou importe de alguém.",
                    p,
                )
                .child(themes)
                .child(theme_actions),
            )
            .child(shell::rule(p))
            .child(
                shell::block(
                    "Cor de destaque",
                    "Troca a cor do tema em botões, seleção e indicadores. Escolher outro tema volta para a cor dele.",
                    p,
                )
                .child(self.accent_picker(p, cx)),
            )
            .child(shell::rule(p))
            .child(
                shell::block(
                    "Sincronizar com a conta",
                    "Leve sua aparência e seus temas para outros computadores.",
                    p,
                )
                .child(sync),
            )
    }

    /// What lies behind the glass, and how much the glass lets through.
    fn background_page(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let glass = self.settings.glass_opacity;
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                shell::block(
                    "Foto ou GIF",
                    "Uma imagem sua atrás do vidro, no lugar do gradiente. GIFs ficam animados.",
                    p,
                )
                .child(self.photo_settings(p, cx)),
            )
            .child(shell::rule(p))
            .child(
                shell::block(
                    "Gradiente",
                    if self.settings.backdrop.is_some() {
                        "Aparece quando não há foto. Com uma foto escolhida, ela fica por cima."
                    } else {
                        "Duas cores, um ângulo e onde elas se encontram."
                    },
                    p,
                )
                .child(self.gradient_editor(p, cx)),
            )
            .child(shell::rule(p))
            .child(
                shell::block(
                    "Vidro",
                    "Quanto os painéis cobrem o que está atrás deles: a foto, o gradiente ou a área de trabalho. O modo e as cores do tema tingem o que aparece.",
                    p,
                )
                .child(self.slider(
                    SliderKind::Glass,
                    if glass >= 100 {
                        "Sólido".into()
                    } else {
                        format!("{glass}%")
                    },
                    p,
                    cx,
                )),
            )
    }

    /// The background as the app shows it, in a miniature of the window: the photo (or
    /// gradient) with its look, fade and vignette, under the glass of the title bar,
    /// the rail and the columns. It follows every change; a button holds the settings
    /// out of the way to see the real thing.
    fn background_preview(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let height = 150.;
        let aspect = (self.viewport_w / self.viewport_h.max(1.)).clamp(1., 2.4);
        let width = height * aspect;
        let scale = height / self.viewport_h.max(1.);
        let bar = |length: f32, color: u32| {
            div()
                .h(px(3.))
                .w(relative(length))
                .flex_shrink_0()
                .rounded_full()
                .bg(with_alpha(color, 0.75))
        };
        // Whole pixels, or the photo shows through a seam between the columns.
        let column = |points: f32, surface: gpui::Rgba| {
            div()
                .w(px((points * scale).round()))
                .h_full()
                .flex_shrink_0()
                .bg(surface)
                .p(px(5.))
                .flex()
                .flex_col()
                .gap(px(4.))
        };
        let tile = |color: u32| div().size(px(9.)).rounded_full().flex_shrink_0().bg(with_alpha(color, 0.8));
        let app = div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .child(div().h(px((40. * scale).round())).flex_shrink_0().bg(p.rail_bg()))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .child(
                        column(crate::ui::theme::RAIL_W, p.rail_bg())
                            .items_center()
                            .child(tile(p.accent))
                            .child(tile(p.elevated))
                            .child(tile(p.elevated)),
                    )
                    .child(
                        column(self.settings.sidebar_width, p.channel_bg())
                            .child(bar(0.7, p.text))
                            .child(div().h(px(8.)).flex_shrink_0().rounded(px(3.)).bg(with_alpha(p.accent, 0.25)))
                            .child(bar(0.8, p.muted))
                            .child(bar(0.55, p.muted)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .bg(p.content_bg())
                            .p(px(6.))
                            .flex()
                            .flex_col()
                            .gap(px(5.))
                            .child(bar(0.35, p.text))
                            .child(bar(0.8, p.muted))
                            .child(bar(0.6, p.muted))
                            .child(div().flex_1())
                            .child(div().h(px(10.)).flex_shrink_0().rounded(px(4.)).bg(with_alpha(p.elevated, 0.85))),
                    )
                    .when(self.members_open, |d| {
                        d.child(
                            column(self.members_width, p.channel_bg())
                                .child(bar(0.6, p.muted))
                                .child(bar(0.45, p.muted))
                                .child(bar(0.5, p.muted)),
                        )
                    }),
            );
        let window = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .flex_shrink_0()
            .rounded(rad(10.))
            .overflow_hidden()
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            // Where the desktop would show through.
            .bg(rgb(p.base))
            .children(self.backdrop_view(self.gradient(), gpui::size(px(width), px(height))))
            .child(app);
        let peek = btn("background-peek", Some(icons::EYE), "Segure para ver no app", p, Tone::Secondary)
            .h(px(32.))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.settings_peek = true;
                    cx.notify();
                }),
            );
        div()
            .flex_shrink_0()
            .px(px(36.))
            .pb_4()
            .flex()
            .items_center()
            .gap_5()
            .child(window)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .text_size(ts(FONT + 1.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text))
                            .child("Prévia"),
                    )
                    .child(
                        div()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.muted))
                            .child("Seu fundo como fica no app, com o vidro e os efeitos. Muda enquanto você mexe nos ajustes abaixo."),
                    )
                    .child(peek),
            )
    }

    /// Picking, framing and removing the photo backdrop.
    fn photo_settings(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let choose = |id: &'static str, label: &'static str| {
            btn(id, Some(icons::UPLOAD), label, p, Tone::Secondary)
                .h(px(32.))
                .on_click(cx.listener(|this, _, _, cx| this.choose_photo(cx)))
        };
        let Some(backdrop) = &self.settings.backdrop else {
            let hint = if self.current_gradient().is_some() {
                "Sem imagem, aparece o gradiente abaixo."
            } else {
                "Sem imagem nem gradiente, aparece a área de trabalho."
            };
            return div()
                .flex()
                .items_center()
                .gap_3()
                .child(choose("photo-choose", "Escolher imagem"))
                .child(div().text_size(ts(FONT_SM)).text_color(rgb(p.muted)).child(hint));
        };
        let loaded = self.photo.as_ref().filter(|photo| photo.file == backdrop.file);
        let thumbnail = div()
            .w(px(168.))
            .h(px(100.))
            .flex_shrink_0()
            .rounded(rad(10.))
            .overflow_hidden()
            .bg(gpui::rgba(p.glass_elevated))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .flex()
            .items_center()
            .justify_center()
            .map(|d| match loaded {
                Some(photo) => d.child(
                    photo.image.view(gpui::ObjectFit::Cover, gpui::Corners::default()),
                ),
                None => d.child(crate::ui::widgets::loading_dots(
                    self.start_time.elapsed().as_secs_f32(),
                    p.accent,
                )),
            });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(thumbnail)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(choose("photo-replace", "Trocar imagem"))
                            .child(
                                btn("photo-remove", Some(icons::DELETE), "Remover", p, Tone::Ghost)
                                    .h(px(32.))
                                    .on_click(cx.listener(|this, _, _, _| this.remove_photo())),
                            ),
                    ),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_x_4()
                    .gap_y_3()
                    .child(self.slider_row("Intensidade", SliderKind::PhotoStrength, p, cx))
                    .child(self.slider_row("Desfoque", SliderKind::PhotoBlur, p, cx))
                    .child(self.slider_row("Zoom", SliderKind::PhotoZoom, p, cx))
                    .child(div())
                    .child(self.slider_row("Posição horizontal", SliderKind::PhotoX, p, cx))
                    .child(self.slider_row("Posição vertical", SliderKind::PhotoY, p, cx)),
            )
            .child(self.photo_effects(backdrop, p, cx))
    }

    /// The photo's look: ready-made styles, its pixels, the fade into a color from one
    /// edge, the vignette and the drift with the mouse.
    fn photo_effects(&self, backdrop: &PhotoBackdrop, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let chip = |id: SharedString, on: bool| {
            div()
                .id(id)
                .h(px(30.))
                .px_3()
                .rounded_full()
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .text_size(ts(FONT_SM))
                .font_weight(FontWeight::MEDIUM)
                .bg(if on { with_alpha(p.accent, 0.18) } else { gpui::rgba(p.glass_elevated) })
                .border_1()
                .border_color(if on { with_alpha(p.accent, 0.7) } else { gpui::rgba(p.glass_border) })
                .text_color(rgb(if on { p.text } else { p.muted }))
                .hover(move |s| s.text_color(rgb(p.text)).border_color(with_alpha(p.accent, 0.5)))
        };
        // "Original" and the looks saved on this computer; the current look can be saved.
        let current = self.photo_style();
        let mut styles = div().flex().flex_wrap().gap_2().child(
            chip("photo-style-original".into(), current == Ok(None))
                .child("Original")
                .tooltip(tip("A imagem como ela é, sem nenhum efeito", p))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.apply_original_style();
                    cx.notify();
                })),
        );
        for (i, style) in self.settings.photo_styles.iter().enumerate() {
            let tweaked = current == Ok(Some((i, true)));
            let group = SharedString::from(format!("photo-style-g-{i}"));
            styles = styles.child(
                chip(SharedString::from(format!("photo-style-{i}")), matches!(current, Ok(Some((on, _))) if on == i))
                    .group(group.clone())
                    .child(style.name.clone())
                    .when(tweaked, |d| {
                        d.child(div().text_size(ts(10.5)).text_color(rgb(p.muted)).child("· ajustado"))
                    })
                    .when(tweaked, |d| d.tooltip(tip("Você mudou alguns ajustes deste estilo. Clique para voltar a ele, ou salve com o mesmo nome para atualizar.", p)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.apply_saved_style(i);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .id(SharedString::from(format!("photo-style-delete-{i}")))
                            .size(px(16.))
                            .ml(px(-2.))
                            .mr(px(-6.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .opacity(0.)
                            .group_hover(group, |s| s.opacity(1.))
                            .hover(move |s| s.bg(with_alpha(p.danger, 0.25)))
                            .child(icon(icons::CLOSE, 7.))
                            .tooltip(tip("Apagar este estilo", p))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.delete_photo_style(i);
                                cx.notify();
                            })),
                    ),
            );
        }
        styles = styles.when(!self.style_naming, |d| {
            d.child(
                chip("photo-style-save".into(), false)
                    .child(icon(icons::ADD, 9.))
                    .child("Salvar como estilo")
                    .tooltip(tip("Guarda todos os ajustes de agora como um estilo seu, neste computador", p))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.style_naming = true;
                        this.style_name = this
                            .settings
                            .backdrop
                            .as_ref()
                            .and_then(|b| b.saved_style.clone())
                            .unwrap_or_default();
                        this.set_field(Field::StyleName);
                        this.select_all();
                        this.focus.focus(window);
                        cx.notify();
                    })),
            )
        });
        let naming = self.style_naming.then(|| {
            div()
                .flex()
                .items_end()
                .gap_2()
                .child(div().flex_1().child(self.field_input("style-name", Field::StyleName, "", false, p, cx)))
                .child(
                    btn("style-save", Some(icons::CHECK), "Salvar", p, Tone::Primary)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_photo_style();
                            cx.notify();
                        })),
                )
                .child(
                    btn("style-cancel", None, "Cancelar", p, Tone::Ghost).on_click(cx.listener(|this, _, _, cx| {
                        this.style_naming = false;
                        this.set_field(this.idle_field());
                        cx.notify();
                    })),
                )
        });
        let fading = backdrop.fade != Fade::None;
        let auto = backdrop.fade_color.is_none();
        let edge = self.photo_edge_color().unwrap_or(p.base);
        let swatch = |color: u32| {
            div()
                .size(px(16.))
                .rounded_full()
                .bg(rgb(color))
                .border_1()
                .border_color(with_alpha(0xFFFFFF, 0.25))
        };
        let fade_colors = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                chip("photo-fade-auto".into(), auto)
                    .child(swatch(edge))
                    .child("Da imagem")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(backdrop) = &mut this.settings.backdrop {
                            backdrop.fade_color = None;
                            this.settings.save();
                        }
                        cx.notify();
                    })),
            )
            .child(
                chip("photo-fade-theme".into(), backdrop.fade_color == Some(p.base))
                    .child(swatch(p.base))
                    .child("Do tema")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(backdrop) = &mut this.settings.backdrop {
                            backdrop.fade_color = Some(p.base);
                            this.settings.save();
                        }
                        cx.notify();
                    })),
            )
            .child(
                chip("photo-fade-pick".into(), !auto && backdrop.fade_color != Some(p.base))
                    .child(swatch(backdrop.fade_color.unwrap_or(edge)))
                    .child("Escolher cor")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_picker(crate::ui::picker::PickerTarget::FadeColor);
                        cx.notify();
                    })),
            );
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section("ESTILO", p))
                    .child(styles)
                    .children(naming),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section("EFEITOS", p))
                    .child(
                        div()
                            .grid()
                            .grid_cols(2)
                            .gap_x_4()
                            .gap_y_3()
                            .child(self.slider_row("Pixel", SliderKind::PhotoPixel, p, cx))
                            .child(self.slider_row("Pontilhado", SliderKind::PhotoDither, p, cx))
                            .child(self.slider_row("Granulado", SliderKind::PhotoGrain, p, cx))
                            .child(self.slider_row("Vinheta", SliderKind::PhotoVignette, p, cx))
                            .child(self.slider_row("Saturação", SliderKind::PhotoSaturation, p, cx))
                            .child(self.slider_row("Brilho", SliderKind::PhotoBrightness, p, cx))
                            .child(self.slider_row("Duotone (cores do tema)", SliderKind::PhotoDuotone, p, cx))
                            .child(self.slider_row("Retícula (quadrinhos)", SliderKind::PhotoHalftone, p, cx))
                            .child(self.slider_row("Contorno", SliderKind::PhotoEdges, p, cx))
                            .child(self.slider_row("Posterizar", SliderKind::PhotoPosterize, p, cx))
                            .child(self.slider_row("Brilho estourado", SliderKind::PhotoBloom, p, cx))
                            .child(self.slider_row("Linhas de TV", SliderKind::PhotoScanlines, p, cx))
                            .child(self.slider_row("Cores separadas", SliderKind::PhotoChroma, p, cx))
                            .child(self.slider_row("Glitch", SliderKind::PhotoGlitch, p, cx))
                            .child(self.slider_row("Matiz", SliderKind::PhotoHue, p, cx))
                            .child(self.slider_row("Negativo", SliderKind::PhotoInvert, p, cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section("ESMAECER", p))
                    .child(card(p).gap_0().child(self.toggle_row(
                        "toggle-fade",
                        "Dissolver numa cor",
                        "A imagem se dissolve numa cor rumo a um lado da janela, em qualquer ângulo.",
                        fading,
                        p,
                        cx,
                        |this| {
                            if let Some(backdrop) = &mut this.settings.backdrop {
                                if backdrop.fade == Fade::None {
                                    backdrop.fade = Fade::Bottom;
                                    backdrop.fade_angle.get_or_insert(180);
                                } else {
                                    backdrop.fade = Fade::None;
                                }
                            }
                        },
                    )))
                    .when(fading, |d| {
                        d.child(
                            div()
                                .grid()
                                .grid_cols(2)
                                .gap_x_4()
                                .gap_y_3()
                                .child(self.slider_row("Ângulo (0° em cima, 180° embaixo)", SliderKind::PhotoFadeAngle, p, cx))
                                .child(self.slider_row("Alcance", SliderKind::PhotoFadeSize, p, cx)),
                        )
                        .child(fade_colors)
                    }),
            )
            .child(
                card(p)
                    .gap_0()
                    .child(self.toggle_row(
                        "toggle-parallax",
                        "Mover com o mouse",
                        "A imagem desliza no sentido contrário ao mouse, como se estivesse lá no fundo.",
                        backdrop.parallax,
                        p,
                        cx,
                        |this| {
                            if let Some(backdrop) = &mut this.settings.backdrop {
                                backdrop.parallax = !backdrop.parallax;
                            }
                        },
                    ))
                    .when(backdrop.parallax, |d| {
                        d.child(div().pt_2().child(self.slider_row("Quanto ela mexe", SliderKind::PhotoParallax, p, cx)))
                    }),
            )
    }

    fn theme_editor(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        // Each role is a big tile: click it to open the color wheel (no hex typing).
        let mut colors = div().grid().grid_cols(4).gap_3();
        for (i, (id, label)) in [
            ("color-base", "Fundo"),
            ("color-panel", "Painéis"),
            ("color-elevated", "Controles"),
            ("color-accent", "Destaque"),
            ("color-text", "Texto"),
            ("color-muted", "Texto secundário"),
            ("color-border", "Bordas"),
        ]
        .into_iter()
        .enumerate()
        {
            let color = parse_color(&self.appearance_editor.colors[i]).unwrap_or(p.elevated);
            colors = colors.child(
                div()
                    .id(SharedString::from(format!("pick-{id}")))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p(px(8.))
                    .rounded(rad(12.))
                    .cursor_pointer()
                    .bg(gpui::rgba(p.glass_elevated))
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .hover(move |s| s.border_color(p.hover_border()).bg(p.hover()))
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.open_picker(crate::ui::picker::PickerTarget::ThemeColor(i))
                    }))
                    .child(
                        div()
                            .relative()
                            .h(px(44.))
                            .rounded(rad(8.))
                            .bg(rgb(color))
                            .border_1()
                            .border_color(with_alpha(0xFFFFFF, 0.15))
                            .shadow(elevation(0.3))
                            .child(
                                div()
                                    .absolute()
                                    .right(px(4.))
                                    .bottom(px(4.))
                                    .child(crate::ui::widgets::color_wheel(
                                        ["w0", "w1", "w2", "w3", "w4", "w5", "w6"][i],
                                        16.,
                                        None,
                                        p,
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .text_size(ts(FONT_SM - 0.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(p.text))
                            .truncate()
                            .child(label),
                    ),
            );
        }
        let draft = self
            .draft_theme()
            .map(|d| d.colors(self.appearance_editor.mode))
            .unwrap_or_else(|_| p.colors());
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                card(p)
                    .child(row_text(
                        "Prévia ao vivo",
                        "O app inteiro já usa o rascunho enquanto você edita.",
                        p,
                    ))
                    .child(preview(
                        draft,
                        self.draft_gradient().map(|g| GradientPaint::of(&g, self.appearance_editor.mode)),
                        150.,
                    )),
            )
            .child(card(p).child(row_text("Variante", "", p)).child(self.mode_picker(p, cx)))
            .child(
                card(p)
                    .child(self.field_input(
                        "theme-name",
                        Field::ThemeName,
                        "NOME DO TEMA",
                        false,
                        p,
                        cx,
                    ))
                    .child(colors),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        btn("save-custom", Some(icons::CHECK), "Salvar tema", p, Tone::Primary)
                            .on_click(cx.listener(|this, _, _, _| this.save_custom_theme())),
                    )
                    .child(
                        btn("export-theme", Some(icons::COPY), "Copiar JSON", p, Tone::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| match this.draft_theme() {
                                Ok(design) => {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        serde_json::to_string_pretty(&design).unwrap(),
                                    ));
                                    this.toast(ToastKind::Success, "JSON do tema copiado.");
                                }
                                Err(e) => this.toast(ToastKind::Error, e.to_string()),
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        btn("cancel-theme", None, "Descartar", p, Tone::Ghost)
                            .on_click(cx.listener(|this, _, _, _| this.close_appearance())),
                    ),
            )
    }

    fn interface_page(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let s = &self.settings;
        let sample = div()
            .p_4()
            .rounded(rad(14.))
            .bg(with_alpha(p.base, 0.5))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .flex()
            .items_center()
            .gap_3()
            .child(crate::ui::widgets::group_glyph("Prévia", 40.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .text_size(ts(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Noite de filmes"),
                    )
                    .child(
                        div()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.muted))
                            .child("4 online · 1 ao vivo"),
                    ),
            )
            .child(btn("sample-btn", Some(icons::SCREEN), "Compartilhar", p, Tone::Primary));
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(sample)
            .child(
                card(p)
                    .child(row_text("Tamanho do texto", "Ajusta todos os textos do app.", p))
                    .child(self.slider(
                        SliderKind::TextScale,
                        format!("{}%", s.text_scale),
                        p,
                        cx,
                    )),
            )
            .child(
                card(p)
                    .child(self.choice_row(
                        "Fonte do app",
                        "Os textos do Telinha. As fontes vêm com o Windows.",
                        self.dropdown(
                            "app-font",
                            &crate::ui::fonts::APP_FONTS.map(|(label, _)| label),
                            usize::from(s.app_font),
                            p,
                            cx,
                            |this, i| {
                                this.settings.app_font = i as u8;
                                this.settings.save();
                            },
                        ),
                        p,
                    ))
                    .child(div().h(px(1.)).bg(gpui::rgba(p.glass_border)))
                    .child(self.choice_row(
                        "Estilo do chat",
                        "Mensagens agrupadas com foto e nome, linhas compactas, ou balões como num celular.",
                        self.dropdown("chat-style", &["Agrupado", "Compacto", "Balões"], usize::from(s.chat_style.min(2)), p, cx, |this, i| {
                            this.settings.chat_style = i as u8;
                            this.settings.save();
                        }),
                        p,
                    )),
            )
            .child(
                card(p)
                    .child(self.choice_row(
                        "Cantos",
                        "O quanto botões, cartões e janelas são arredondados.",
                        self.dropdown("corners", &["Retos", "Suaves", "Arredondados"], usize::from(s.corners), p, cx, |this, i| {
                            this.settings.corners = i as u8;
                            this.settings.save();
                        }),
                        p,
                    )),
            )
            .child(
                card(p)
                    .child(self.choice_row(
                        "Densidade",
                        "Altura das linhas nas listas de grupos e pessoas.",
                        self.dropdown("density", &["Compacta", "Confortável", "Espaçosa"], usize::from(s.density), p, cx, |this, i| {
                            this.settings.density = i as u8;
                            this.settings.save();
                        }),
                        p,
                    )),
            )
            .child(
                card(p)
                    .gap_0()
                    .child(div().pb_3().child(self.choice_row(
                        "Animações",
                        "Velocidade das transições. Desligue para reduzir movimento.",
                        self.dropdown("motion", &["Desligadas", "Rápidas", "Normais", "Lentas"], usize::from(s.motion), p, cx, |this, i| {
                            this.settings.motion = i as u8;
                            this.settings.save();
                        }),
                        p,
                    )))
                    .when(s.motion != 0, |d| {
                        d.child(self.toggle_row(
                            "toggle-calm",
                            "Animações discretas",
                            "Sem pulos, piscadas ou brilhos chamativos: tudo só desliza e aparece com calma, e as artes de perfil se movem mais devagar.",
                            s.calm_motion,
                            p,
                            cx,
                            |this| this.settings.calm_motion = !this.settings.calm_motion,
                        ))
                    }),
            )
            .child(
                card(p)
                    .gap_0()
                    .child(div().pb_3().child(self.choice_row(
                        "Luz ambiente",
                        "Luzes suaves na cor de destaque e em tons vizinhos, que passeiam devagar atrás do vidro e ficam mais fortes quando tem alguém ao vivo.",
                        self.dropdown(
                            "ambient-light",
                            &["Desligada", "Suave", "Média", "Forte"],
                            if s.ambient { usize::from(s.ambient_level.clamp(1, 3)) } else { 0 },
                            p,
                            cx,
                            |this, i| {
                                this.settings.ambient = i > 0;
                                if i > 0 {
                                    this.settings.ambient_level = i as u8;
                                }
                                this.settings.save();
                            },
                        ),
                        p,
                    )))
                    .child(self.toggle_row(
                        "toggle-status",
                        "Barra de status",
                        "Mostra qualidade da transmissão e uso de dados no rodapé.",
                        s.status_bar,
                        p,
                        cx,
                        |this| this.settings.status_bar = !this.settings.status_bar,
                    ))
                    .child(self.toggle_row(
                        "toggle-still-art",
                        "Bordas e placas só no hover",
                        "Nas listas e no chat, bordas de avatar e placas de nome ficam paradas e só animam com o mouse em cima. Deixa o Telinha mais leve. Cartões de perfil sempre animam.",
                        s.still_art,
                        p,
                        cx,
                        |this| this.settings.still_art = !this.settings.still_art,
                    ))
                    .child(self.toggle_row(
                        "toggle-members",
                        "Painel de pessoas expandido",
                        "Também pelo atalho de teclado (veja em Atalhos) ou arrastando a borda.",
                        self.members_open,
                        p,
                        cx,
                        |this| this.toggle_members(),
                    )),
            )
            .child(
                div().flex().justify_end().child(
                    btn("reset-interface", Some(icons::REFRESH), "Restaurar padrões", p, Tone::Ghost)
                        .on_click(cx.listener(|this, _, _, _| {
                            let defaults = Settings::default();
                            let s = &mut this.settings;
                            s.text_scale = defaults.text_scale;
                            s.corners = defaults.corners;
                            s.density = defaults.density;
                            s.motion = defaults.motion;
                            s.calm_motion = defaults.calm_motion;
                            s.app_font = defaults.app_font;
                            s.chat_style = defaults.chat_style;
                            s.ambient = defaults.ambient;
                            s.ambient_level = defaults.ambient_level;
                            s.status_bar = defaults.status_bar;
                            s.still_art = defaults.still_art;
                            s.sidebar_width = defaults.sidebar_width;
                            this.sidebar_width = defaults.sidebar_width;
                            this.members_width = defaults.members_width;
                            if this.members_open {
                                this.settings.members_width = defaults.members_width;
                            }
                            this.settings.save();
                            this.toast(ToastKind::Success, "Interface restaurada.");
                        })),
                ),
            )
    }

    fn streaming_page(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let (width, height) = [(640, 360), (854, 480), (1280, 720), (1920, 1080), (2560, 1440)]
            [self.resolution];
        let kbps = crate::bitrate(width, height, [15, 30, 60][self.fps]);
        let gb_hour = kbps as f32 * 3600. / 8. / 1_000_000.;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                card(p)
                    .child(self.choice_row(
                        "Nitidez",
                        "Resolução enviada para o grupo.",
                        self.dropdown("default-res", &["360p", "480p", "720p", "1080p", "1440p"], self.resolution, p, cx, |this, i| {
                            this.resolution = i;
                            this.settings.share_resolution = i;
                            this.settings.save();
                        }),
                        p,
                    )),
            )
            .child(
                card(p)
                    .child(self.choice_row(
                        "Movimento",
                        "Quadros por segundo.",
                        self.dropdown("default-fps", &["15 FPS", "30 FPS", "60 FPS"], self.fps, p, cx, |this, i| {
                            this.fps = i;
                            this.settings.share_fps = i;
                            this.settings.save();
                        }),
                        p,
                    )),
            )
            .child(
                card(p)
                    .child(self.choice_row(
                        "Áudio",
                        "O que o grupo escuta junto com sua tela.",
                        self.dropdown(
                            "default-audio",
                            &["Sem áudio", "Todos os apps", "Escolher apps", "Tocando agora"],
                            self.share_audio_mode as usize,
                            p,
                            cx,
                            |this, i| {
                                this.share_audio_mode = AudioShareMode::from_u8(i as u8);
                                this.settings.share_audio = i as u8;
                                this.settings.save();
                            },
                        ),
                        p,
                    )),
            )
            .child(
                div()
                    .p_4()
                    .rounded(rad(14.))
                    .bg(with_alpha(p.accent, 0.08))
                    .border_1()
                    .border_color(with_alpha(p.accent, 0.3))
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().text_color(rgb(p.accent)).child(icon(icons::INFO, 16.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.text))
                            .child(format!(
                                "Cerca de {:.1} Mbps · aproximadamente {gb_hour:.1} GB por hora. \
                                 Estes padrões abrem pré-selecionados e o app lembra sua última escolha.",
                                kbps as f32 / 1000.
                            )),
                    ),
            )
    }

    fn notifications_page(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let s = &self.settings;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                card(p)
                    .gap_0()
                    .child(self.toggle_row(
                        "toggle-desktop-alerts",
                        "Notificações do Windows",
                        "Um aviso no canto da tela quando chega mensagem com o Telinha em segundo plano. Clique nele para abrir a conversa.",
                        s.desktop_alerts,
                        p,
                        cx,
                        |this| this.settings.desktop_alerts = !this.settings.desktop_alerts,
                    ))
                    .child(self.toggle_row(
                        "toggle-taskbar-flash",
                        "Piscar na barra de tarefas",
                        "O botão do Telinha fica piscando em laranja até você voltar para o app.",
                        s.taskbar_flash,
                        p,
                        cx,
                        |this| this.settings.taskbar_flash = !this.settings.taskbar_flash,
                    ))
                    .child(self.toggle_row(
                        "toggle-taskbar-badge",
                        "Contador na barra de tarefas",
                        "Um selo vermelho com as mensagens não lidas sobre o ícone, como no Discord.",
                        s.taskbar_badge,
                        p,
                        cx,
                        |this| this.settings.taskbar_badge = !this.settings.taskbar_badge,
                    )),
            )
            .child(
                card(p)
                    .child(row_text(
                        "Mensagens de grupos",
                        "Conversas privadas, menções (@você) e respostas a você sempre avisam.",
                        p,
                    ))
                    .child(segmented(
                        "group-alerts",
                        &["Todas as mensagens", "Só menções e respostas"],
                        usize::from(s.group_alerts.min(1)),
                        p,
                        cx,
                        |this, i| {
                            this.settings.group_alerts = i as u8;
                            this.settings.save();
                        },
                    )),
            )
            .child(
                card(p).child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().flex_1().min_w(px(0.)).child(row_text(
                            "Testar",
                            "Mostra um aviso de exemplo do Windows, do jeito que as mensagens chegam.",
                            p,
                        )))
                        .child(
                            btn("test-alert", Some(icons::BELL), "Mostrar exemplo", p, Tone::Secondary).on_click(
                                cx.listener(|this, _, _, cx| {
                                    let avatar = this
                                        .user
                                        .as_ref()
                                        .filter(|u| u.avatar_version > 0)
                                        .map(|u| (u.id.clone(), u.avatar_version));
                                    let alert = crate::notify::Alert {
                                        room: String::new(),
                                        title: "Telinha".into(),
                                        body: "É assim que as mensagens avisam quando o app está em segundo plano.".into(),
                                        avatar,
                                    };
                                    this.notifier.show(alert, this.api.clone());
                                    cx.notify();
                                }),
                            ),
                        ),
                ),
            )
    }

    fn sounds_page(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let s = &self.settings;
        let mut events = card(p).gap_0().opacity(if s.sounds { 1. } else { 0.5 });
        for (bit, (file, title, description)) in sfx::EVENTS.into_iter().enumerate() {
            let on = s.sound_events & (1 << bit) != 0;
            let volume = if file == sfx::MESSAGE { self.message_volume() } else { s.sound_volume };
            events = events.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w(px(0.)).child(self.toggle_row(
                        ["sound-0", "sound-1", "sound-2", "sound-3", "sound-4"][bit],
                        title,
                        description,
                        on,
                        p,
                        cx,
                        move |this| this.settings.sound_events ^= 1 << bit,
                    )))
                    .child(
                        div()
                            .id(SharedString::from(format!("preview-sound-{bit}")))
                            .ml_3()
                            .size(px(30.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .text_color(rgb(p.muted))
                            .bg(gpui::rgba(p.glass_elevated))
                            .hover(move |s| s.text_color(rgb(p.accent)).bg(p.hover()))
                            .tooltip(tip("Ouvir", p))
                            .child(icon("\u{E768}", 11.))
                            .on_click(move |_, _, _| sfx::preview(file, volume)),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                card(p).gap_0().child(self.toggle_row(
                    "toggle-sounds",
                    "Efeitos sonoros",
                    "Avisos curtos quando algo acontece no grupo.",
                    s.sounds,
                    p,
                    cx,
                    |this| {
                        this.settings.sounds = !this.settings.sounds;
                        this.apply_sound_settings();
                    },
                )),
            )
            .child(
                card(p)
                    .opacity(if s.sounds { 1. } else { 0.5 })
                    .child(row_text("Volume dos efeitos", "Não altera o áudio das transmissões.", p))
                    .child(self.slider(
                        SliderKind::SoundVolume,
                        format!("{}%", s.sound_volume),
                        p,
                        cx,
                    )),
            )
            .child(
                card(p)
                    .opacity(if s.sounds { 1. } else { 0.5 })
                    .child(row_text(
                        "Volume das mensagens",
                        "Só o som de mensagem recebida, em grupos e conversas privadas.",
                        p,
                    ))
                    .child(self.slider(
                        SliderKind::MessageVolume,
                        format!("{}%", self.message_volume()),
                        p,
                        cx,
                    )),
            )
            .child(section("EVENTOS", p).mt_2())
            .child(events)
    }

    fn shortcuts_page(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        /// A row: one the user can change, or one that stays as it is.
        enum Row {
            Edit(&'static str),
            Fixed(&'static [&'static str], &'static str),
        }
        let groups: [(&str, &[Row]); 4] = [
            (
                "NAVEGAÇÃO",
                &[
                    Row::Edit("buscar"),
                    Row::Fixed(&["Ctrl", "1–9"], "Ir para o grupo"),
                    Row::Edit("pessoas"),
                    Row::Fixed(&["Esc"], "Fechar janela ou menu"),
                ],
            ),
            (
                "CHAT",
                &[
                    Row::Fixed(&["@", "Tab"], "Mencionar alguém"),
                    Row::Fixed(&["Ctrl", "V"], "Colar uma imagem (ou arraste para o chat)"),
                    Row::Fixed(&["Shift", "Enter"], "Quebrar a linha"),
                    Row::Fixed(&["↑"], "Editar sua última mensagem"),
                    Row::Fixed(&["Esc"], "Cancelar a resposta ou a edição"),
                    Row::Fixed(&["Clique direito"], "Responder, copiar e mais"),
                ],
            ),
            (
                "TRANSMISSÕES",
                &[
                    Row::Edit("compartilhar"),
                    Row::Edit("tela-cheia"),
                    Row::Fixed(&["Clique duplo"], "Tela cheia na transmissão"),
                    Row::Fixed(&["Clique direito"], "Volume da transmissão"),
                ],
            ),
            (
                "APP",
                &[
                    Row::Edit("configuracoes"),
                    Row::Edit("perfil"),
                    Row::Fixed(&["Clique duplo na borda"], "Largura padrão do painel"),
                ],
            ),
        ];
        let caps = |keys: Vec<String>| {
            div().flex().items_center().gap_1().children(keys.into_iter().enumerate().flat_map(|(i, key)| {
                let plus = (i > 0).then(|| div().text_size(ts(FONT_SM)).text_color(rgb(p.muted)).child("+"));
                plus.into_iter().chain([kbd(key, p)])
            }))
        };
        let t = self.start_time.elapsed().as_secs_f32();
        let mut page = div().flex().flex_col().gap_4().child(
            div()
                .text_size(ts(FONT_SM))
                .text_color(rgb(p.muted))
                .child("Clique num atalho com lápis e aperte as teclas novas (Esc cancela). Use Ctrl ou Alt com outra tecla, ou uma tecla F."),
        );
        for (title, items) in groups {
            let mut list = card(p).gap_0().py_1();
            for (index, row) in items.iter().enumerate() {
                let (action, keys) = match row {
                    Row::Edit(id) => {
                        let id: &'static str = id;
                        let action = crate::ui::shortcuts::ACTIONS.iter().find(|(key, ..)| *key == id).map_or("", |(_, action, _)| *action);
                        let recording = self.recording_shortcut == Some(id);
                        let custom = self.settings.shortcuts.contains_key(id);
                        let current = crate::ui::shortcuts::caps(&crate::ui::shortcuts::keys(id));
                        let shown = if recording {
                            div()
                                .text_size(ts(FONT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.accent))
                                .opacity(0.55 + 0.45 * crate::ui::anim::pulse(t, 1.2))
                                .child("Aperte as teclas…")
                        } else if current.is_empty() {
                            div().text_size(ts(FONT_SM)).text_color(rgb(p.muted)).child("Sem atalho")
                        } else {
                            caps(current)
                        };
                        let keys = div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id(SharedString::from(format!("shortcut-{id}")))
                                    .h(px(30.))
                                    .px_2()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .rounded(rad(8.))
                                    .cursor_pointer()
                                    .border_1()
                                    .border_color(if recording { rgb(p.accent) } else { gpui::rgba(p.glass_border) })
                                    .when(recording, |d| d.bg(p.hover()))
                                    .hover(move |s| s.bg(p.hover()).border_color(p.hover_border()))
                                    .child(shown)
                                    .child(div().text_color(rgb(p.muted)).child(icon(icons::EDIT, 10.)))
                                    .tooltip(tip("Trocar o atalho", p))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.recording_shortcut = if this.recording_shortcut == Some(id) { None } else { Some(id) };
                                        cx.notify();
                                    })),
                            )
                            .when(custom, |d| {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("shortcut-reset-{id}")))
                                        .size(px(26.))
                                        .rounded(rad(7.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .text_color(rgb(p.muted))
                                        .hover(move |s| s.bg(p.hover()).text_color(rgb(p.text)))
                                        .child(icon(icons::REFRESH, 11.))
                                        .tooltip(tip("Voltar ao padrão", p))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let default = crate::ui::shortcuts::ACTIONS
                                                .iter()
                                                .find(|(key, ..)| *key == id)
                                                .map_or(String::new(), |(.., keys)| keys.to_string());
                                            if let Some(other) = crate::ui::shortcuts::assign(&mut this.settings, id, default) {
                                                this.toast(ToastKind::Info, format!("Essas teclas eram de “{other}”, que ficou sem atalho."));
                                            }
                                            this.settings.save();
                                            cx.notify();
                                        })),
                                )
                            });
                        (action, keys)
                    }
                    Row::Fixed(keys, action) => (*action, caps(keys.iter().map(|k| k.to_string()).collect())),
                };
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .py(px(9.))
                        .when(index > 0, |d| d.border_t_1().border_color(gpui::rgba(p.glass_border)))
                        .child(div().flex_1().text_size(ts(FONT)).text_color(rgb(p.text)).child(action))
                        .child(keys),
                );
            }
            page = page.child(section(title, p)).child(list);
        }
        page.child(
            div().flex().justify_end().child(
                btn("reset-shortcuts", Some(icons::REFRESH), "Restaurar atalhos padrão", p, Tone::Ghost).on_click(cx.listener(
                    |this, _, _, _| {
                        this.settings.shortcuts.clear();
                        this.recording_shortcut = None;
                        this.settings.save();
                        this.toast(ToastKind::Success, "Atalhos restaurados.");
                    },
                )),
            ),
        )
    }

    fn account_page(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let user = self.user.as_ref().unwrap();
        let used = self
            .usage
            .as_ref()
            .map(|usage| usage.reserved_bytes as f64 / 1_000_000_000.)
            .unwrap_or(0.);
        let info = ProfileInfo {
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
        };
        let surface = mix(p.content_solid(), p.elevated, 0.45);
        let fact = |label: &'static str, value: String| {
            div()
                .flex_1()
                .min_w(px(0.))
                .child(section(label, p))
                .child(
                    div()
                        .mt(px(3.))
                        .text_size(ts(FONT + 0.5))
                        .truncate()
                        .child(value),
                )
        };
        let action = |title: &'static str, description: &'static str, button: gpui::Stateful<gpui::Div>| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(row_text(title, description, p))
                .child(button)
        };
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                div()
                    .flex_shrink_0()
                    .rounded(rad(14.))
                    .bg(rgb(surface))
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .child(banner_strip(&info, p, 92., 13., crate::ui::anim::clock()))
                    .child(
                        div()
                            .px_4()
                            .flex()
                            .items_end()
                            .gap_3()
                            .child(
                                div()
                                    .mt(px(-38.))
                                    .p(px(5.))
                                    .rounded_full()
                                    .bg(rgb(surface))
                                    .child(avatar(info.avatar.clone(), 76.)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .pb(px(6.))
                                    .child(
                                        crate::ui::fonts::styled_name(
                                            user.display_name.clone(),
                                            user.name_font.as_deref(),
                                            19.,
                                        )
                                        .font_weight(FontWeight::BOLD)
                                        .truncate()
                                        .text_color(rgb(self.name_color_for(&user.id, surface, p.text))),
                                    )
                                    .child(
                                        div()
                                            .text_size(ts(FONT_SM))
                                            .text_color(rgb(p.muted))
                                            .child(format!("@{}", user.username)),
                                    ),
                            )
                            .child(
                                div().pb(px(8.)).child(
                                    btn("account-profile", Some(icons::EDIT), "Editar perfil", p, Tone::Primary)
                                        .h(px(34.))
                                        .on_click(cx.listener(|this, _, _, _| this.open_profile())),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .m_4()
                            .p_4()
                            .rounded(rad(10.))
                            .bg(with_alpha(p.base, 0.4))
                            .flex()
                            .gap_4()
                            .child(fact("NOME DE EXIBIÇÃO", user.display_name.clone()))
                            .child(fact("USUÁRIO DE LOGIN", format!("@{}", user.username)))
                            .child(fact("GRUPOS", self.groups.len().to_string())),
                    ),
            )
            .child(
                shell::block(
                    "Tráfego do Telinha neste mês",
                    "Limite gratuito compartilhado por todas as transmissões do app, de todos os usuários.",
                    p,
                )
                .child(
                    div()
                        .h(px(8.))
                        .rounded_full()
                        .bg(gpui::rgba(p.glass_border))
                        .child(
                            div()
                                .h_full()
                                .w(relative((used / 1000.).clamp(0.005, 1.) as f32))
                                .rounded_full()
                                .bg(rgb(if used >= 800. { p.danger } else { p.accent })),
                        ),
                )
                .child(
                    div()
                        .text_size(ts(FONT_SM))
                        .text_color(rgb(p.muted))
                        .child(format!(
                            "{used:.1} GB de 1000 GB{}",
                            self.usage
                                .as_ref()
                                .map(|u| format!(" · {}", u.month))
                                .unwrap_or_default()
                        )),
                )
                // Pictures live in storage, not in the streams' traffic: shown here so
                // everything the app spends is in one place.
                .when_some(self.usage.as_ref(), |d, usage| {
                    d.child(
                        div()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.muted))
                            .child(format!(
                                "Imagens do chat: {} guardadas · {:.1} MB de {:.0} GB (passando disso, as mais antigas são apagadas; não gastam o tráfego das transmissões)",
                                usage.images_count,
                                usage.images_bytes as f64 / 1_000_000.,
                                if usage.images_cap > 0 { usage.images_cap as f64 / 1e9 } else { 3. },
                            )),
                    )
                }),
            )
            .child(shell::rule(p))
            .child(action(
                "Senha e recuperação",
                "Gere um código para recuperar a conta se esquecer a senha.",
                btn("account-security", Some(icons::KEY), "Abrir", p, Tone::Secondary).on_click(
                    cx.listener(|this, _, _, _| {
                        this.open_profile();
                        this.open_profile_tab(crate::ui::profile::ProfileTab::Security);
                    }),
                ),
            ))
            .child(action(
                "Novidades",
                "Veja o que mudou nas últimas versões do Telinha.",
                btn("account-changelog", Some(icons::STAR), "Ver novidades", p, Tone::Secondary)
                    .on_click(cx.listener(|this, _, _, _| {
                        this.close_appearance();
                        this.open_changelog(crate::changelog::since(None));
                    })),
            ))
            .child(action(
                "Sair da conta",
                "Encerra a sessão neste computador.",
                btn("account-logout", Some(icons::SIGN_OUT), "Sair", p, Tone::Danger)
                    .on_click(cx.listener(|this, _, _, _| this.logout())),
            ))
            .child(shell::rule(p))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(ts(FONT_SM))
                    .text_color(rgb(p.muted))
                    .child(crate::ui::widgets::brand(18.))
                    .child(format!(
                        "Telinha {} · WebRTC via Cloudflare Realtime · H.264 + Opus",
                        crate::updater::VERSION
                    )),
            )
    }

    pub(crate) fn appearance_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.appearance_editor.editing;
        let page = self.settings_page;
        let page_anim = ease_out_cubic(self.settings_page_anim);
        let user = self.user.as_ref().unwrap();
        let (title, description) = if editing {
            ("Editor de tema", "Ajuste cada cor e veja o resultado no app inteiro.")
        } else {
            let (_, title, description) = page.info();
            (title, description)
        };
        let mut nav = shell::nav("settings-nav", &self.settings_nav, p).child(
            shell::nav_header(
                "settings-me",
                avatar(self.avatar_for(&user.id), 40.),
                user.display_name.clone(),
                "Editar perfil",
                p,
            )
            .cursor_pointer()
            .hover(move |s| s.bg(p.hover()))
            .on_click(cx.listener(|this, _, _, _| this.open_profile())),
        );
        for (label, pages) in NAV {
            nav = nav.child(shell::nav_label(label, p));
            for id in pages.iter().copied() {
                let (glyph, name, _) = id.info();
                let on = page == id && !(editing && id != Page::Appearance);
                nav = nav.child(
                    shell::nav_item(format!("nav-{name}"), glyph, name, on, false, p)
                        .when(on, |d| d.child(self.settings_nav.target.cover()))
                        .on_click(cx.listener(move |this, _, _, _| this.open_page(id))),
                );
            }
        }
        nav = nav
            .child(shell::nav_divider(p))
            .child(
                shell::nav_item("nav-changelog", icons::STAR, "Novidades", false, false, p).on_click(
                    cx.listener(|this, _, _, _| {
                        this.appearance_editor.editing = false;
                        this.close_appearance();
                        this.open_changelog(crate::changelog::since(None));
                    }),
                ),
            )
            .child(
                shell::nav_item("nav-logout", icons::SIGN_OUT, "Sair", false, true, p)
                    .on_click(cx.listener(|this, _, _, _| this.logout())),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex_shrink_0()
                    .px_2()
                    .pt_3()
                    .text_size(ts(FONT_SM - 1.))
                    .text_color(rgb(p.muted))
                    .child(format!("Telinha {}", crate::updater::VERSION)),
            );
        let body = if editing {
            self.theme_editor(p, cx)
        } else {
            match page {
                Page::Appearance => self.appearance_page(p, cx),
                Page::Background => self.background_page(p, cx),
                Page::Interface => self.interface_page(p, cx),
                Page::Streaming => self.streaming_page(p, cx),
                Page::Notifications => self.notifications_page(p, cx),
                Page::Sounds => self.sounds_page(p, cx),
                Page::Shortcuts => self.shortcuts_page(p, cx),
                Page::Account => self.account_page(p, cx),
            }
        };
        let back = editing.then(|| {
            div()
                .id("editor-back")
                .mt(px(2.))
                .size(px(30.))
                .rounded(rad(8.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_color(rgb(p.muted))
                .hover(move |s| s.bg(p.hover()).text_color(rgb(p.text)))
                .tooltip(tip("Voltar", p))
                .child(icon(icons::BACK, 12.))
                .on_click(cx.listener(|this, _, _, _| this.close_appearance()))
        });
        let close = shell::close_button("close-appearance", p).on_click(cx.listener(|this, _, _, _| {
            this.appearance_editor.editing = false;
            this.close_appearance();
        }));
        let content = div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .flex()
            .flex_col()
            .child(shell::page_header(title, description, back, close, p))
            // The background stays in sight above its controls.
            .when(page == Page::Background && !editing, |d| {
                d.child(self.background_preview(p, cx).opacity(page_anim))
            })
            .child(
                div()
                    .id(SharedString::from(format!("settings-scroll-{}", page as u8)))
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(px(36.))
                    .pt_2()
                    .pb(px(36.))
                    .child(
                        body.opacity(page_anim)
                            .mt(px((1. - page_anim) * 14.)),
                    ),
            );
        // Held out of the way while "Segure para ver no app" is pressed.
        let peek = ease_out_cubic(self.settings_peek_anim);
        let modal = shell::frame("settings-modal", self.settings_anim * (1. - peek), p)
            .opacity(ease_out_cubic(self.settings_anim) * (1. - peek))
            .child(nav)
            .child(content);
        div()
            .id("appearance-backdrop")
            .absolute()
            .top(px(40.))
            .left_0()
            .right_0()
            .bottom_0()
            .occlude()
            .bg(shell::scrim_color(self.settings_anim * (1. - peek)))
            .child(shell::scrim(self.settings_anim * (1. - peek)))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.appearance_editor.editing = false;
                    this.close_appearance();
                }),
            )
            .child(modal)
    }
}
