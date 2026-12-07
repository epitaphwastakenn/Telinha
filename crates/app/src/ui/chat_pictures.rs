//! Pictures in the chat: attaching them (button, paste or drop), sending them with the
//! text, and showing them, like Discord's. Only the newest pictures of a group (or
//! private conversation) show by themselves; older ones load when asked for. Either
//! way, nothing downloads until it is on screen.

use crate::ui::attach::{self, Attachment, MAX_ATTACHMENTS, Prepared};
use crate::ui::chat::Pending;
use crate::ui::icons::{line, line_icon};
use crate::ui::theme::{FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::toast::ToastKind;
use crate::ui::widgets::{loading_dots, picture, tip};
use crate::{Field, Message, SealScreenApp};
use gpui::{Context, FontWeight, PathPromptOptions, RenderImage, SharedString, div, prelude::*, px, rgb};
use sealscreen_cloud::{ChatImage, ChatMessage};
use std::{path::PathBuf, sync::Arc, thread};

/// The largest a picture shows in the chat.
const SHOWN: (f32, f32) = (400., 300.);

/// `width`×`height` fitted into `SHOWN`, never under a small minimum.
pub(crate) fn shown_size(width: u32, height: u32) -> (f32, f32) {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let scale = (SHOWN.0 / w).min(SHOWN.1 / h).min(1.);
    ((w * scale).max(80.), (h * scale).max(60.))
}

fn kilobytes(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1_000_000.)
    } else {
        format!("{} KB", (bytes / 1000).max(1))
    }
}

impl SealScreenApp {
    /// Opens the file picker for pictures to send.
    pub(crate) fn choose_pictures(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Mandar imagens".into()),
        });
        let tx = self.tx.clone();
        cx.spawn(async move |_, _| {
            if let Ok(Ok(Some(paths))) = picker.await {
                let _ = tx.send(Message::AttachFiles(paths));
            }
        })
        .detach();
    }

    /// Room left for pictures in the composer, with a heads-up when it is full.
    fn attachment_room(&mut self) -> bool {
        if self.chat.editing.is_some() || !self.chat_writable() || self.chat_room().is_none() {
            return false;
        }
        if self.chat.attachments.len() >= MAX_ATTACHMENTS {
            self.toast(ToastKind::Info, format!("Dá para mandar até {MAX_ATTACHMENTS} imagens de uma vez."));
            return false;
        }
        true
    }

    fn start_attachment(&mut self, name: String, job: impl FnOnce() -> anyhow::Result<Prepared> + Send + 'static) {
        let id = attach::next_id();
        self.chat.attachments.push(Attachment { id, name, ready: None });
        self.set_field(Field::Chat);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = job().map_err(|error| format!("{error:#}"));
            let _ = tx.send(Message::Attached(id, result));
        });
    }

    /// Attaches the pictures among `paths` (from the picker or dropped on the chat).
    pub(crate) fn attach_files(&mut self, paths: Vec<PathBuf>) {
        let (pictures, others): (Vec<_>, Vec<_>) = paths.into_iter().partition(|path| attach::is_picture(path));
        if !others.is_empty() {
            self.toast(ToastKind::Info, "Por enquanto o Telinha manda só imagens.");
        }
        for path in pictures {
            if !self.attachment_room() {
                break;
            }
            let name = path.file_name().map_or_else(|| "imagem".into(), |n| n.to_string_lossy().into_owned());
            self.start_attachment(name, move || attach::prepare_file(&path));
        }
    }

    /// Attaches a pasted picture.
    pub(crate) fn attach_bytes(&mut self, bytes: Vec<u8>) {
        if self.attachment_room() {
            self.start_attachment("imagem colada".into(), move || attach::prepare(&bytes));
        }
    }

    pub(crate) fn attached(&mut self, id: u64, result: Result<Prepared, String>) {
        let Some(index) = self.chat.attachments.iter().position(|a| a.id == id) else { return };
        if let Err(error) = &result {
            let name = self.chat.attachments.remove(index).name;
            self.toast(ToastKind::Error, format!("Não foi possível usar {name}: {error}"));
            return;
        }
        self.chat.attachments[index].ready = Some(result);
    }

    pub(crate) fn remove_attachment(&mut self, id: u64) {
        if let Some(index) = self.chat.attachments.iter().position(|a| a.id == id) {
            let removed = self.chat.attachments.remove(index);
            if let Some(Ok(prepared)) = removed.ready {
                self.stale_images.push(prepared.thumb);
            }
        }
    }

    /// Sends the attached pictures, the first one with `text` (and the reply).
    pub(crate) fn send_pictures(&mut self, room: String, text: String) {
        if self.chat.attachments.iter().any(|a| a.ready.is_none()) {
            self.toast(ToastKind::Info, "Espere a imagem terminar de ser preparada.");
            return;
        }
        let ready: Vec<Prepared> = std::mem::take(&mut self.chat.attachments)
            .into_iter()
            .filter_map(|a| a.ready.and_then(Result::ok))
            .collect();
        let mut reply = self.take_reply(&room);
        let mut text = Some(text);
        for prepared in ready {
            let content = text.take().unwrap_or_default();
            let reply = reply.take();
            let nonce = self.next_nonce();
            self.chat.rooms.entry(room.clone()).or_default().pending.push(Pending {
                nonce: nonce.clone(),
                content: content.clone(),
                gif: None,
                failed: None,
                reply_to: reply.as_ref().map(|(id, _)| id.clone()),
                picture: Some(prepared.thumb.clone()),
            });
            let (api, tx, room, upload) = (self.api.clone(), self.tx.clone(), room.clone(), prepared.upload);
            thread::spawn(move || {
                let reply = reply.as_ref().map(|(id, ping)| (id.as_str(), *ping));
                let result = api
                    .send_image_message(&room, &content, &nonce, reply, &upload)
                    .map_err(|e| e.to_string());
                let _ = tx.send(Message::ChatSent(room, nonce, result));
            });
        }
        self.chat.draft.clear();
        self.chat.stick = true;
        self.set_field(Field::Chat);
    }

    /// A picture of a message: the preview once it is on screen (an animated one in
    /// full), or, for one older than the newest of its chat, a tile to load it.
    pub(crate) fn chat_picture(
        &self,
        message: &ChatMessage,
        image: &ChatImage,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let room = self.chat_room().unwrap_or_default();
        let (w, h) = shown_size(image.width, image.height);
        let key = attach::key(room, &image.id, !image.animated);
        let full = attach::key(room, &image.id, false);
        let frame = div()
            .id(SharedString::from(format!("msg-picture-{}", message.id)))
            .mt(px(4.))
            .w(px(w))
            .h(px(h))
            .rounded(rad(8.))
            .overflow_hidden()
            .bg(gpui::rgba(p.glass_elevated));
        if image.removed {
            // Deleted on the server when the pictures of everyone passed the storage cap.
            return frame
                .border_1()
                .border_color(gpui::rgba(p.glass_border))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .px_3()
                .child(line_icon(line::MESSAGE_OFF, 20., p.muted))
                .child(
                    div()
                        .text_size(ts(FONT_SM))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.muted))
                        .child("Imagem apagada"),
                )
                .child(
                    div()
                        .text_size(ts(11.))
                        .text_color(rgb(p.muted))
                        .text_center()
                        .child("As mais antigas saem quando as imagens passam do espaço do Telinha."),
                );
        }
        if let Some(loaded) = self.chat_image(&key) {
            return frame
                .cursor_pointer()
                .child(picture(loaded, gpui::ObjectFit::Cover, gpui::Corners::all(rad(8.))))
                .on_click(cx.listener(move |this, _, _, _| this.open_image(full.clone(), None)));
        }
        if !image.recent && !self.chat.unlocked.contains(&message.id) {
            // Old pictures are not downloaded until someone asks.
            let id = message.id.clone();
            return frame
                .cursor_pointer()
                .border_1()
                .border_color(gpui::rgba(p.glass_border))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .hover(move |s| s.bg(p.hover()))
                .tooltip(tip("Só as imagens mais recentes do chat carregam sozinhas", p))
                .child(line_icon(line::DOWNLOAD, 22., p.muted))
                .child(
                    div()
                        .text_size(ts(FONT_SM))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child("Imagem antiga"),
                )
                .child(
                    div()
                        .text_size(ts(11.))
                        .text_color(rgb(p.muted))
                        .child(format!("Clique para carregar · {}", kilobytes(image.bytes))),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.chat.unlocked.insert(id.clone());
                }));
        }
        // Asked for only once it is on screen.
        let failed = self.picture_failed(&key);
        frame
            .flex()
            .items_center()
            .justify_center()
            .child(self.watch_image(&key, false))
            .child(if failed {
                div()
                    .text_size(ts(FONT_SM))
                    .text_color(rgb(p.muted))
                    .child("Não foi possível carregar a imagem")
            } else {
                loading_dots(self.start_time.elapsed().as_secs_f32(), p.muted)
            })
    }

    /// The picture of a message on its way, dimmed.
    pub(crate) fn pending_picture(&self, thumb: Arc<RenderImage>, failed: bool, p: Palette) -> gpui::Div {
        let size = thumb.size(0);
        let (w, h) = shown_size(size.width.0 as u32, size.height.0 as u32);
        div()
            .relative()
            .mt(px(4.))
            .w(px(w))
            .h(px(h))
            .rounded(rad(8.))
            .overflow_hidden()
            .bg(gpui::rgba(p.glass_elevated))
            .child(div().absolute().inset_0().opacity(if failed { 0.35 } else { 0.55 }).child(picture(
                thumb,
                gpui::ObjectFit::Cover,
                gpui::Corners::all(rad(8.)),
            )))
            .when(!failed, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(loading_dots(self.start_time.elapsed().as_secs_f32(), 0xFFFFFF)),
                )
            })
    }

    /// The pictures attached in the composer, each with a way to take it out.
    pub(crate) fn attachments_strip(&self, p: Palette, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if self.chat.attachments.is_empty() || self.chat.editing.is_some() {
            return None;
        }
        let t = self.start_time.elapsed().as_secs_f32();
        let mut strip = div()
            .mb(px(-6.))
            .pt(px(10.))
            .pb(px(16.))
            .px_3()
            .rounded_t(rad(10.))
            .bg(gpui::rgba(p.glass_elevated))
            .flex()
            .gap_3();
        for attachment in &self.chat.attachments {
            let id = attachment.id;
            let tile = div()
                .relative()
                .size(px(112.))
                .flex_shrink_0()
                .rounded(rad(10.))
                .overflow_hidden()
                .bg(with_alpha(p.base, 0.6))
                .border_1()
                .border_color(gpui::rgba(p.glass_border))
                .flex()
                .items_center()
                .justify_center()
                .map(|d| match &attachment.ready {
                    Some(Ok(prepared)) => d.child(picture(
                        prepared.thumb.clone(),
                        gpui::ObjectFit::Cover,
                        gpui::Corners::all(rad(10.)),
                    )),
                    _ => d.child(loading_dots(t, p.muted)),
                })
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .px_2()
                        .py_1()
                        .bg(with_alpha(0x000000, 0.55))
                        .text_size(ts(10.5))
                        .text_color(rgb(0xFFFFFF))
                        .truncate()
                        .child(match &attachment.ready {
                            Some(Ok(prepared)) => format!("{} · {}", attachment.name, kilobytes(prepared.upload.image.len() as u64)),
                            _ => "Preparando…".to_string(),
                        }),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("attachment-remove-{id}")))
                        .absolute()
                        .top(px(5.))
                        .right(px(5.))
                        .size(px(24.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(with_alpha(0x000000, 0.6))
                        .hover(move |s| s.bg(rgb(p.danger)))
                        .tooltip(tip("Tirar imagem", p))
                        .child(line_icon(line::X, 13., 0xFFFFFF))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.remove_attachment(id);
                        })),
                );
            strip = strip.child(tile);
        }
        Some(strip)
    }

    /// Over the chat while files are dragged onto it.
    pub(crate) fn drop_hint(&self, p: Palette) -> gpui::Div {
        div()
            .absolute()
            .inset_0()
            .m(px(10.))
            .rounded(rad(16.))
            .border_2()
            .border_color(rgb(p.accent))
            .bg(with_alpha(p.base, 0.82))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .child(crate::ui::icons::icon(crate::ui::icons::UPLOAD, 36.).text_color(rgb(p.accent)))
            .child(
                div()
                    .text_size(ts(18.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.text))
                    .child("Solte para mandar"),
            )
            .child(
                div()
                    .text_size(ts(FONT_SM))
                    .text_color(rgb(p.muted))
                    .child(format!("Até {MAX_ATTACHMENTS} imagens; elas são comprimidas antes de ir.")),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_fit_the_chat() {
        assert_eq!(shown_size(1920, 1080), (400., 225.));
        assert_eq!(shown_size(1080, 1920), (168.75, 300.));
        assert_eq!(shown_size(50, 20), (80., 60.));
        assert_eq!(kilobytes(250_000), "250 KB");
        assert_eq!(kilobytes(2_400_000), "2.4 MB");
    }
}
