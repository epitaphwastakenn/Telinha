//! Development-only gallery of the profile art, for screenshots. Run with
//! `TELINHA_VITRINE=placas` (or `bordas`, `temas`, `emojis` to check color glyphs, or
//! `gifs` to check that looping GIFs redraw the window only for their own frames).

use crate::assets;
use crate::ui::decorations::{DECORATIONS, decorated_avatar};
use crate::ui::nameplates::{NAMEPLATES, nameplate};
use crate::ui::profile_card::{CARD_W, ProfileInfo, card_body};
use crate::ui::profile_themes::THEMES;
use crate::ui::theme::{Palette, Theme, rad, with_alpha};
use crate::ui::widgets::{avatar, picture};
use gpui::{
    App, Application, Bounds, Context, FontWeight, IntoElement, Render, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use std::{
    sync::{Arc, OnceLock},
    time::Instant,
};

struct Showcase {
    page: String,
    start: Instant,
}

pub fn run(page: String) {
    Application::new().with_assets(assets::Assets).run(move |cx: &mut App| {
        let (w, h) = match page.as_str() {
            "bordas" => (1180., 560.),
            "temas" => (2090., 1110.),
            "foco" => (1560., 1180.),
            "gifs" => (700., 300.),
            "emojis" => (1240., 820.),
            _ => (1150., 560.),
        };
        let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(format!("Telinha Vitrine {page}").into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Showcase { page, start: Instant::now() }),
        )
        .unwrap();
    });
}

impl Render for Showcase {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.start.elapsed().as_secs_f32() + 3.;
        let p = Palette::from(Theme::Dark, 0);
        let root = div().size_full().bg(rgb(p.base)).text_color(rgb(p.text)).p(px(28.));
        let page = match self.page.as_str() {
            "emojis" => root.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .text_size(px(28.))
                    .children(crate::ui::emoji::all().iter().skip(180).take(400).map(|e| {
                        div().size(px(40.)).flex().items_center().justify_center().child(e.glyph)
                    }))
                    .child(div().w_full().text_size(px(15.)).child("Texto com emojis 🤳 💅 🦾 💪 🫀 🧒 👦 no meio da frase 👍🏽 🇧🇷 👩‍💻")),
            ),
            "gifs" => {
                static GIFS: OnceLock<[Arc<gpui::RenderImage>; 2]> = OnceLock::new();
                let gifs = GIFS.get_or_init(|| [test_gif(0xE11D48, 60), test_gif(0x2563EB, 90)]);
                root.child(div().flex().gap(px(16.)).children(gifs.iter().map(|gif| {
                    div().w(px(300.)).h(px(200.)).rounded(rad(8.)).overflow_hidden().child(picture(
                        gif.clone(),
                        gpui::ObjectFit::Cover,
                        gpui::Corners::all(rad(8.)),
                    ))
                })))
            }
            "bordas" => root.child(
                div().grid().grid_cols(7).gap(px(10.)).children(DECORATIONS.iter().map(|(id, label)| {
                    div()
                        .h(px(150.))
                        .rounded(rad(14.))
                        .bg(rgb(p.panel))
                        .border_1()
                        .border_color(gpui::rgba(p.glass_border))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(14.))
                        .child(decorated_avatar(None, 72., Some(id), t))
                        .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(*label))
                })),
            ),
            // A few themes up close, each piece at three moments: TELINHA_FOCO=oceano,neon.
            "foco" => {
                let ids = std::env::var("TELINHA_FOCO").unwrap_or_else(|_| "oceano,neon,ouro".into());
                root.child(div().flex().flex_col().gap(px(18.)).children(ids.split(',').filter_map(|id| {
                    let theme = THEMES.iter().find(|theme| theme.id == id)?;
                    let info = ProfileInfo {
                        banner: None,
                        banner_color: None,
                        display_name: theme.name.to_string(),
                        username: format!("tema.{}", theme.id),
                        name_color: None,
                        font: None,
                        decoration: Some(theme.decoration.to_string()),
                        theme: Some(theme.id.to_string()),
                        bio: format!("Tema {} com a placa e a borda que combinam.", theme.name),
                        avatar: None,
                        role: None,
                        roles: Vec::new(),
                        status: Some(("Online".into(), p.green)),
                    };
                    let moments = [0., 1.37, 2.71];
                    Some(
                        div()
                            .flex()
                            .gap(px(18.))
                            .child(div().w(px(CARD_W)).child(card_body(&info, p, t)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(10.))
                                    .children(moments.map(|dt| {
                                        div().flex().gap(px(10.)).items_center()
                                            .child(
                                                div().relative().w(px(420.)).h(px(64.)).rounded(rad(12.))
                                                    .children(nameplate(Some(theme.nameplate), 12., t + dt))
                                                    .flex().items_center().px(px(12.)).gap(px(10.))
                                                    .child(avatar(None, 40.))
                                                    .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(theme.name)),
                                            )
                                            .child(
                                                div().relative().w(px(240.)).h(px(44.)).rounded(rad(8.))
                                                    .children(nameplate(Some(theme.nameplate), 8., t + dt))
                                                    .flex().items_center().px(px(8.)).gap(px(8.))
                                                    .child(avatar(None, 30.))
                                                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(theme.name)),
                                            )
                                            .child(div().size(px(130.)).flex().items_center().justify_center().child(decorated_avatar(None, 80., Some(theme.decoration), t + dt)))
                                            .child(div().size(px(70.)).flex().items_center().justify_center().child(decorated_avatar(None, 40., Some(theme.decoration), t + dt)))
                                    })),
                            ),
                    )
                })))
            }
            "temas" => root.child(
                div().flex().flex_wrap().gap(px(16.)).children(THEMES.iter().map(|theme| {
                    let info = ProfileInfo {
                        banner: None,
                        banner_color: None,
                        display_name: theme.name.to_string(),
                        username: format!("tema.{}", theme.id),
                        name_color: None,
                        font: None,
                        decoration: Some(theme.decoration.to_string()),
                        theme: Some(theme.id.to_string()),
                        bio: format!("Tema {} com a placa e a borda que combinam.", theme.name),
                        avatar: None,
                        role: None,
                        roles: Vec::new(),
                        status: Some(("Online".into(), p.green)),
                    };
                    div().w(px(CARD_W)).child(card_body(&info, p, t))
                })),
            ),
            _ => root.child(
                div().grid().grid_cols(3).gap(px(12.)).children(NAMEPLATES.iter().map(|(id, label)| {
                    div()
                        .p(px(8.))
                        .rounded(rad(14.))
                        .bg(rgb(p.panel))
                        .border_1()
                        .border_color(gpui::rgba(p.glass_border))
                        .child(
                            div()
                                .relative()
                                .h(px(50.))
                                .px(px(10.))
                                .rounded(rad(10.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .children(nameplate(Some(id), 10., t))
                                .child(avatar(None, 32.))
                                .child(
                                    div()
                                        .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(*label))
                                        .child(div().text_size(px(11.)).text_color(with_alpha(p.muted, 1.)).child("Online")),
                                ),
                        )
                })),
            ),
        };
        // The art books its own redraws, as in the app.
        crate::ui::anim::flush(window, cx);
        page
    }
}

/// A 24-frame animation of a bar sweeping across, `delay_ms` per frame.
fn test_gif(color: u32, delay_ms: u32) -> Arc<gpui::RenderImage> {
    let [_, r, g, b] = color.to_be_bytes();
    let frames = (0..24u32)
        .map(|i| {
            let image = image::RgbaImage::from_fn(300, 200, |x, _| {
                if x / 12 == i { image::Rgba([255, 255, 255, 255]) } else { image::Rgba([r, g, b, 255]) }
            });
            image::Frame::from_parts(image, 0, 0, image::Delay::from_numer_denom_ms(delay_ms, 1))
        })
        .collect();
    assets::render_frames(frames)
}
