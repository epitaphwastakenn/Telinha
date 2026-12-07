//! A picture from the chat opened over everything, like Discord's: the window darkens,
//! the picture shows as large as fits, and it can be saved, its link copied or opened in
//! the browser, or its post opened.

use crate::ui::anim::ease_out_back;
use crate::ui::icons::{line, line_icon};
use crate::ui::theme::{FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::toast::ToastKind;
use crate::ui::widgets::{loading_dots, tip};
use crate::assets::Picture;
use crate::{Message, SealScreenApp};
use gpui::{
    ClipboardItem, Context, MouseButton, SharedString, div, prelude::*, px, rgb,
};
use std::{path::PathBuf, thread};

/// Largest picture loaded for the viewer, longest side in pixels.
const FULL_SIDE: u32 = 3200;

pub struct ImageViewer {
    /// The picture's address.
    pub image: String,
    /// The page it belongs to, when it is not the picture itself.
    pub link: Option<String>,
    /// The picture at full size, once downloaded.
    pub full: Option<Picture>,
    pub failed: bool,
}

/// A file name for the picture at `url`: the last part of its path.
fn file_name(url: &str) -> String {
    let name = url
        .split(['?', '#'])
        .next()
        .and_then(|path| path.rsplit('/').next())
        .filter(|name| !name.is_empty())
        .unwrap_or("imagem");
    let name: String = name.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
    if name.contains('.') { name } else { format!("{name}.png") }
}

impl SealScreenApp {
    /// Opens `image` over everything, downloading it at full size.
    pub(crate) fn open_image(&mut self, image: String, link: Option<String>) {
        let link = link.filter(|link| *link != image);
        if let Some(old) = self.image_viewer.take().and_then(|viewer| viewer.full) {
            self.stale_images.extend(old.images());
        }
        self.image_viewer = Some(ImageViewer { image: image.clone(), link, full: None, failed: false });
        self.image_viewer_anim = 0.;
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = crate::ui::attach::fetch(&api, &image, 40_000_000)
                .and_then(|bytes| crate::assets::limited(|| crate::assets::decode_picture(&bytes, 120, FULL_SIDE)))
                .map_err(|e| e.to_string());
            let _ = tx.send(Message::ViewerImage(image, result));
        });
    }

    pub(crate) fn viewer_image_loaded(&mut self, image: String, result: Result<Picture, String>) {
        match (self.image_viewer.as_mut().filter(|viewer| viewer.image == image), result) {
            (Some(viewer), Ok(full)) => {
                if let Some(old) = viewer.full.replace(full) {
                    self.stale_images.extend(old.images());
                }
            }
            (Some(viewer), Err(_)) => viewer.failed = true,
            (None, Ok(full)) => self.stale_images.extend(full.images()),
            (None, Err(_)) => {}
        }
    }

    pub(crate) fn close_image_viewer(&mut self) {
        if let Some(full) = self.image_viewer.take().and_then(|viewer| viewer.full) {
            self.stale_images.extend(full.images());
        }
    }

    /// Asks where to save the picture, then downloads it there.
    fn save_viewed_image(&mut self, cx: &mut Context<Self>) {
        let Some(image) = self.image_viewer.as_ref().map(|viewer| viewer.image.clone()) else { return };
        let downloads = std::env::var_os("USERPROFILE")
            .map(|home| PathBuf::from(home).join("Downloads"))
            .unwrap_or_default();
        // A chat picture is named after its id; its kind is only known once downloaded.
        let name = match crate::ui::attach::key_id(&image) {
            Some(id) => crate::ui::attach::file_name(id, &[]),
            None => file_name(&image),
        };
        let picker = cx.prompt_for_new_path(&downloads, Some(&name));
        let (api, tx) = (self.api.clone(), self.tx.clone());
        cx.spawn(async move |_, _| {
            if let Ok(Ok(Some(path))) = picker.await {
                thread::spawn(move || {
                    let result = crate::ui::attach::fetch(&api, &image, 100_000_000)
                        .and_then(|bytes| {
                            // A chat picture keeps the name picked, with the extension of
                            // what it really is.
                            let path = match crate::ui::attach::key_id(&image) {
                                Some(id) => {
                                    let real = crate::ui::attach::file_name(id, &bytes);
                                    path.with_extension(real.rsplit('.').next().unwrap_or("jpg"))
                                }
                                None => path,
                            };
                            std::fs::write(&path, bytes)?;
                            Ok(path)
                        })
                        .map(|path| path.display().to_string())
                        .map_err(|e| format!("Não foi possível baixar a imagem: {e}"));
                    let _ = tx.send(Message::ImageSaved(result));
                });
            }
        })
        .detach();
    }

    pub(crate) fn image_saved(&mut self, result: Result<String, String>) {
        match result {
            Ok(path) => self.toast(ToastKind::Success, format!("Imagem salva em {path}")),
            Err(error) => self.toast(ToastKind::Error, error),
        }
    }

    pub(crate) fn image_viewer_view(&self, viewport: gpui::Size<gpui::Pixels>, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(viewer) = &self.image_viewer else {
            return div().id("image-viewer");
        };
        let anim = self.image_viewer_anim;
        let grow = ease_out_back(anim);
        // While the full picture comes, the preview the chat already shows.
        let chat_picture = crate::ui::attach::is_key(&viewer.image);
        let picture = viewer.full.clone().or_else(|| {
            self.chat_image(&viewer.image)
                .or_else(|| chat_picture.then(|| self.chat_image(&crate::ui::attach::preview_key(&viewer.image))).flatten())
                .map(Picture::Whole)
        });
        let (max_w, max_h) = (f32::from(viewport.width) * 0.9, f32::from(viewport.height) * 0.78);
        let (w, h) = match &picture {
            Some(image) => {
                let (w, h) = image.size();
                let (w, h) = (w as f32, h as f32);
                let scale = (max_w / w).min(max_h / h).min(if viewer.full.is_some() { 1. } else { 2. });
                (w * scale, h * scale)
            }
            None => (max_w.min(480.), max_h.min(320.)),
        };
        let button = |id: &'static str, glyph: &'static str, label: &'static str| {
            div()
                .id(id)
                .size(px(38.))
                .rounded(rad(10.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .bg(with_alpha(0x000000, 0.45))
                .border_1()
                .border_color(with_alpha(0xFFFFFF, 0.12))
                .hover(|s| s.bg(with_alpha(0xFFFFFF, 0.16)))
                .tooltip(tip(label, p))
                .child(line_icon(glyph, 17., 0xFFFFFF))
        };
        let image = viewer.image.clone();
        let (copy, open) = (image.clone(), image.clone());
        // Chat pictures are private to their chat: no link to copy or open.
        let mut tools = div()
            .flex()
            .items_center()
            .gap_2()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(button("viewer-save", line::DOWNLOAD, "Baixar").on_click(cx.listener(|this, _, _, cx| this.save_viewed_image(cx))))
            .when(!chat_picture, |d| {
                d.child(button("viewer-copy", line::LINK, "Copiar link da imagem").on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                    this.toast(ToastKind::Success, "Link da imagem copiado.");
                })))
                .child(button("viewer-open", line::OPEN, "Abrir no navegador").on_click(move |_, _, cx| cx.open_url(&open)))
            });
        if let Some(link) = viewer.link.clone() {
            tools = tools.child(
                button("viewer-post", line::MESSAGE, "Ir para a publicação").on_click(move |_, _, cx| cx.open_url(&link)),
            );
        }
        tools = tools.child(div().w(px(8.))).child(
            button("viewer-close", line::X, "Fechar (Esc)").on_click(cx.listener(|this, _, _, _| this.close_image_viewer())),
        );
        let open_link = image.clone();
        div()
            .id("image-viewer")
            .absolute()
            .inset_0()
            .occlude()
            .bg(with_alpha(0x000000, 0.86 * anim))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, _| this.close_image_viewer()))
            .child(div().absolute().top(px(16.)).right(px(16.)).opacity(anim).child(tools))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(w * (0.92 + 0.08 * grow)))
                            .h(px(h * (0.92 + 0.08 * grow)))
                            .opacity(anim)
                            .rounded(rad(8.))
                            .overflow_hidden()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .map(|d| match picture {
                                Some(image) => d.child(image.view(gpui::ObjectFit::Contain, gpui::Corners::default())),
                                None => d
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(loading_dots(self.start_time.elapsed().as_secs_f32(), 0xFFFFFF)),
                            }),
                    )
                    .when(!chat_picture, |d| d.child(
                        div()
                            .id("viewer-browser")
                            .opacity(anim)
                            .text_size(ts(FONT_SM + 1.))
                            .text_color(rgb(0xFFFFFF))
                            .opacity(0.75 * anim)
                            .cursor_pointer()
                            .hover(|s| s.opacity(1.).underline())
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| cx.open_url(&open_link))
                            .child(match (viewer.failed, chat_picture) {
                                (true, true) => SharedString::from("Não foi possível carregar a imagem em tamanho original."),
                                (true, false) => SharedString::from("Não foi possível carregar em tamanho original. Abrir no navegador"),
                                _ => SharedString::from("Abrir no navegador"),
                            }),
                    )),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_files_after_the_address() {
        assert_eq!(file_name("https://pbs.twimg.com/media/HToPp99WwAAtuzs.jpg?name=orig"), "HToPp99WwAAtuzs.jpg");
        assert_eq!(file_name("https://example.com/a/b"), "b.png");
        assert_eq!(file_name("https://example.com/"), "imagem.png");
    }
}
