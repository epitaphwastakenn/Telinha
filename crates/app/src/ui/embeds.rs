//! Previews of the links in chat messages, like Discord's embeds: a card with the site,
//! author, title, description and picture, the picture alone for image links, and a
//! player for videos (X posts and video links play right there; YouTube opens).

use crate::SealScreenApp;
use crate::ui::icons::{line, line_icon};
use crate::ui::links::find_links;
use crate::ui::theme::{FONT, FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::video::{VideoEvent, VideoPlayer, clock_text};
use crate::ui::widgets::loading_dots;
use crate::Message;
use gpui::{
    Context, FontWeight, MouseButton, MouseDownEvent, RenderImage, SharedString, div, prelude::*, px,
    relative, rgb,
};
use sealscreen_cloud::ChatMessage;
use sealscreen_cloud::embed::{Embed, EmbedKind, EmbedMedia};
use std::{sync::Arc, thread};

/// Previews under one message, at most.
const PER_MESSAGE: usize = 3;
/// Pages fetched at once.
const LOADING_MAX: usize = 4;
/// Messages from the bottom of the chat whose links are previewed.
const RECENT: usize = 60;
/// Largest picture or video in a preview, in points.
const MEDIA_W: f32 = 400.;
const MEDIA_H: f32 = 300.;
/// Widest card.
const CARD_W: f32 = 432.;
/// Longest description shown, in characters.
const DESCRIPTION_MAX: usize = 350;

/// `width`×`height` shrunk to fit `max_w`×`max_h` (16:9 of the width when unknown).
fn fit(width: f32, height: f32, max_w: f32, max_h: f32) -> (f32, f32) {
    if width <= 0. || height <= 0. {
        return (max_w, (max_w * 9. / 16.).min(max_h));
    }
    let scale = (max_w / width).min(max_h / height).min(1.);
    (width * scale, height * scale)
}

fn shorten(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", text[..at].trim_end()),
        None => text.to_string(),
    }
}

impl SealScreenApp {
    /// The links of a message that get previews.
    pub(crate) fn message_links(message: &ChatMessage) -> Vec<String> {
        let mut urls: Vec<String> = Vec::new();
        for link in find_links(&message.content) {
            // `<link>` asks for no preview, as on Discord.
            let suppressed = message.content[..link.range.start].ends_with('<')
                && message.content[link.range.end..].starts_with('>');
            if !suppressed && !urls.contains(&link.url) {
                urls.push(link.url);
            }
        }
        urls.truncate(PER_MESSAGE);
        urls
    }

    /// Fetches the previews of the links on screen not known yet, and returns the
    /// pictures they need.
    pub(crate) fn request_embeds(&mut self) -> Vec<String> {
        let Some(chat) = self.chat_room().and_then(|room| self.chat.rooms.get(room)) else {
            return Vec::new();
        };
        let urls: Vec<String> =
            chat.messages.iter().rev().take(RECENT).flat_map(Self::message_links).collect();
        let mut pictures = Vec::new();
        for url in urls {
            match self.chat.embeds.get(&url) {
                Some(Some(embed)) => pictures.extend(embed.image.as_ref().map(|image| image.url.clone())),
                Some(None) => {}
                None => {
                    if self.chat.embeds_loading.len() >= LOADING_MAX
                        || !self.chat.embeds_loading.insert(url.clone())
                    {
                        continue;
                    }
                    let tx = self.tx.clone();
                    thread::spawn(move || {
                        let result = sealscreen_cloud::embed::fetch_embed(&url).map_err(|e| format!("{e:#}"));
                        let _ = tx.send(Message::Embed(url, result));
                    });
                }
            }
        }
        pictures
    }

    pub(crate) fn embed_loaded(&mut self, url: String, result: Result<Option<Embed>, String>) {
        self.chat.embeds_loading.remove(&url);
        if let Err(error) = &result {
            eprintln!("[Chat] Prévia indisponível para {url}: {error}");
        }
        self.chat.embeds.insert(url, result.ok().flatten());
    }

    /// Starts `video`, stopping any other.
    fn play_video(&mut self, video: &str) {
        self.stop_videos();
        self.chat.videos.insert(video.to_string(), VideoPlayer::start(video.to_string(), self.tx.clone()));
    }

    /// Stops every video, freeing their pictures.
    pub(crate) fn stop_videos(&mut self) {
        for (_, player) in self.chat.videos.drain() {
            self.stale_images.extend(player.frame.clone());
        }
    }

    pub(crate) fn video_event(&mut self, video: String, event: VideoEvent) {
        let Some(player) = self.chat.videos.get_mut(&video) else {
            // A late picture of a stopped video.
            if let VideoEvent::Frame(frame, _) = event {
                self.stale_images.push(frame);
            }
            return;
        };
        if let Some(old) = player.update(event) {
            self.stale_images.push(old);
        }
    }

    fn embed_picture(&self, url: &str) -> Option<Arc<RenderImage>> {
        self.chat_image(url)
    }

    /// The previews under `message`, of its `links` (its `message_links`, found once).
    pub(crate) fn embeds_view(
        &self,
        message: &ChatMessage,
        links: &[String],
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let embeds: Vec<&Embed> = links
            .iter()
            .filter_map(|url| self.chat.embeds.get(url).and_then(Option::as_ref))
            .collect();
        if embeds.is_empty() {
            return None;
        }
        let mut list = div().mt_1().flex().flex_col().gap_2();
        for (index, embed) in embeds.into_iter().enumerate() {
            let id = format!("{}-{index}", message.id);
            list = list.child(self.embed_view(&id, embed, p, cx));
        }
        Some(list)
    }

    fn embed_view(&self, id: &str, embed: &Embed, p: Palette, cx: &mut Context<Self>) -> gpui::AnyElement {
        match embed.kind {
            EmbedKind::Image => self.picture_view(id, embed, p, cx).into_any_element(),
            EmbedKind::Video => match &embed.video {
                Some(video) => self.video_view(id, video, None, &embed.url, p, cx).into_any_element(),
                None => div().into_any_element(),
            },
            EmbedKind::Page | EmbedKind::YouTube => self.card_view(id, embed, p, cx).into_any_element(),
        }
    }

    /// An image link: the picture alone, opening in the viewer on a click.
    fn picture_view(&self, id: &str, embed: &Embed, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let picture = embed.image.as_ref().and_then(|image| self.embed_picture(&image.url));
        let (w, h) = match &picture {
            Some(image) => {
                let size = image.size(0);
                fit(size.width.0 as f32, size.height.0 as f32, MEDIA_W, MEDIA_H)
            }
            None => fit(0., 0., MEDIA_W, MEDIA_H),
        };
        let (image, link) = (embed.image.as_ref().map(|image| image.url.clone()), embed.url.clone());
        div()
            .id(SharedString::from(format!("embed-picture-{id}")))
            .w(px(w))
            .h(px(h))
            .rounded(rad(8.))
            .overflow_hidden()
            .cursor_pointer()
            .bg(with_alpha(p.elevated, 0.5))
            .on_click(cx.listener(move |this, _, _, _| {
                if let Some(image) = image.clone() {
                    this.open_image(image, Some(link.clone()));
                }
            }))
            .map(|d| match picture {
                Some(image) => d.child(crate::ui::widgets::picture(image, gpui::ObjectFit::Cover, gpui::Corners::default())),
                None => d.flex().items_center().justify_center().child(loading_dots(self.start_time.elapsed().as_secs_f32(), p.accent)),
            })
    }

    /// A page's card: a colored stripe, then the site, author, title, description and
    /// the picture or video.
    fn card_view(&self, id: &str, embed: &Embed, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let stripe = embed.color.unwrap_or(p.border);
        let mut text = div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(6.));
        if let Some(provider) = &embed.provider {
            text = text.child(div().text_size(ts(FONT_SM)).text_color(rgb(p.muted)).child(provider.clone()));
        }
        if let Some(author) = &embed.author {
            text = text.child(
                div()
                    .text_size(ts(FONT))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.text))
                    .child(author.clone()),
            );
        }
        if let Some(title) = &embed.title {
            let link = embed.url.clone();
            text = text.child(
                div()
                    .id(SharedString::from(format!("embed-title-{id}")))
                    .text_size(ts(FONT + 2.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.blue))
                    .cursor_pointer()
                    .hover(|s| s.underline())
                    .on_click(move |_, _, cx| cx.open_url(&link))
                    .child(shorten(title, 200)),
            );
        }
        if let Some(description) = &embed.description {
            text = text.child(
                div()
                    .text_size(ts(FONT + 0.5))
                    .line_height(ts(19.))
                    .text_color(rgb(p.text))
                    .child(shorten(description, DESCRIPTION_MAX)),
            );
        }
        let picture = embed.image.as_ref();
        let small = embed.thumbnail && embed.video.is_none();
        let mut row = div().flex().gap_3().child(text);
        if small && let Some((image, address)) = picture.and_then(|image| self.embed_picture(&image.url).map(|loaded| (loaded, image.url.clone()))) {
            let link = embed.url.clone();
            row = row.child(
                div()
                    .id(SharedString::from(format!("embed-thumbnail-{id}")))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, _| this.open_image(address.clone(), Some(link.clone()))))
                    .size(px(80.))
                    .flex_shrink_0()
                    .rounded(rad(6.))
                    .overflow_hidden()
                    .child(crate::ui::widgets::picture(image, gpui::ObjectFit::Cover, gpui::Corners::default())),
            );
        }
        let media = if small {
            None
        } else if let Some(video) = &embed.video {
            Some(self.video_view(id, video, picture, &embed.url, p, cx).into_any_element())
        } else if embed.kind == EmbedKind::YouTube {
            picture.map(|poster| self.youtube_view(id, poster, &embed.url).into_any_element())
        } else {
            picture.map(|image| {
                let loaded = self.embed_picture(&image.url);
                let (w, h) = match &loaded {
                    Some(loaded) => {
                        let size = loaded.size(0);
                        fit(size.width.0 as f32, size.height.0 as f32, MEDIA_W, MEDIA_H)
                    }
                    None => fit(image.width as f32, image.height as f32, MEDIA_W, MEDIA_H),
                };
                let (address, link) = (image.url.clone(), embed.url.clone());
                div()
                    .id(SharedString::from(format!("embed-image-{id}")))
                    .w(px(w))
                    .h(px(h))
                    .rounded(rad(6.))
                    .overflow_hidden()
                    .cursor_pointer()
                    .bg(with_alpha(p.base, 0.4))
                    .on_click(cx.listener(move |this, _, _, _| this.open_image(address.clone(), Some(link.clone()))))
                    .children(loaded.map(|image| crate::ui::widgets::picture(image, gpui::ObjectFit::Cover, gpui::Corners::default())))
                    .into_any_element()
            })
        };
        div()
            .max_w(px(CARD_W))
            .flex()
            .rounded(rad(6.))
            .overflow_hidden()
            .bg(with_alpha(p.elevated, 0.6))
            .border_l_4()
            .border_color(rgb(stripe))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(row)
                    .children(media),
            )
    }

    /// A round play button in the middle of a picture.
    fn play_badge() -> gpui::Div {
        div()
            .size(px(56.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(with_alpha(0x000000, 0.6))
            .border_1()
            .border_color(with_alpha(0xFFFFFF, 0.25))
            .child(line_icon(line::PLAY, 22., 0xFFFFFF).ml(px(3.)))
    }

    /// A YouTube video: its thumbnail with a play button that opens it on YouTube.
    fn youtube_view(&self, id: &str, poster: &EmbedMedia, link: &str) -> gpui::Stateful<gpui::Div> {
        let (w, h) = fit(poster.width as f32, poster.height as f32, MEDIA_W, MEDIA_H);
        let link = link.to_string();
        div()
            .id(SharedString::from(format!("embed-youtube-{id}")))
            .relative()
            .w(px(w))
            .h(px(h))
            .rounded(rad(6.))
            .overflow_hidden()
            .cursor_pointer()
            .bg(rgb(0x000000))
            .on_click(move |_, _, cx| cx.open_url(&link))
            .children(
                self.embed_picture(&poster.url)
                    .map(|image| crate::ui::widgets::picture(image, gpui::ObjectFit::Cover, gpui::Corners::default())),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Self::play_badge()),
            )
    }

    /// A video that plays in place: its poster with a play button until it starts, then
    /// the picture with its controls. A click on the picture pauses and resumes.
    fn video_view(
        &self,
        id: &str,
        video: &EmbedMedia,
        poster: Option<&EmbedMedia>,
        link: &str,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let player = self.chat.videos.get(&video.url);
        let (w, h) = match player.and_then(|player| player.size) {
            Some((width, height)) => fit(width as f32, height as f32, MEDIA_W, MEDIA_H),
            None => fit(video.width as f32, video.height as f32, MEDIA_W, MEDIA_H),
        };
        let key = video.url.clone();
        let poster = poster.and_then(|poster| self.embed_picture(&poster.url));
        let mut view = div()
            .id(SharedString::from(format!("embed-video-{id}")))
            .relative()
            .w(px(w))
            .h(px(h))
            .rounded(rad(6.))
            .overflow_hidden()
            .bg(rgb(0x000000))
            .cursor_pointer();
        let Some(player) = player else {
            return view
                .on_click(cx.listener(move |this, _, _, _| this.play_video(&key)))
                .children(poster.map(|image| crate::ui::widgets::picture(image, gpui::ObjectFit::Cover, gpui::Corners::default())))
                .child(div().absolute().inset_0().flex().items_center().justify_center().child(Self::play_badge()));
        };
        if let Some(error) = &player.failed {
            let link = link.to_string();
            return view
                .on_click(move |_, _, cx| cx.open_url(&link))
                .children(poster.map(|image| div().size_full().opacity(0.35).child(crate::ui::widgets::picture(image, gpui::ObjectFit::Cover, gpui::Corners::default()))))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .p_4()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .text_center()
                        .text_size(ts(FONT_SM))
                        .text_color(rgb(0xFFFFFF))
                        .child("Não foi possível tocar o vídeo aqui. Clique para abrir o link.")
                        .child(div().text_color(with_alpha(0xFFFFFF, 0.6)).child(shorten(error, 120))),
                );
        }
        view = match &player.frame {
            Some(frame) => view.child(gpui::img(frame.clone()).size_full().object_fit(gpui::ObjectFit::Contain)),
            None => view
                .children(poster.map(|image| crate::ui::widgets::picture(image, gpui::ObjectFit::Cover, gpui::Corners::default())))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(loading_dots(self.start_time.elapsed().as_secs_f32(), 0xFFFFFF)),
                ),
        };
        let paused = player.paused();
        let progress = match player.duration {
            Some(duration) if !duration.is_zero() => (player.position.as_secs_f32() / duration.as_secs_f32()).clamp(0., 1.),
            _ => 0.,
        };
        let time = match player.duration {
            Some(duration) => format!("{} / {}", clock_text(player.position), clock_text(duration)),
            None => clock_text(player.position),
        };
        let toggle_key = key.clone();
        let (pause_key, mute_key, seek_key) = (key.clone(), key.clone(), key.clone());
        let bar = player.bar.clone();
        let controls = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(36.))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(with_alpha(0x000000, 0.), 0.),
                gpui::linear_color_stop(with_alpha(0x000000, 0.75), 1.),
            ))
            // Clicks on the controls stay off the picture under them.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id(SharedString::from(format!("video-toggle-{id}")))
                    .size(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(player) = this.chat.videos.get_mut(&pause_key) {
                            player.toggle();
                        }
                    }))
                    .child(line_icon(if paused { line::PLAY } else { line::PAUSE }, 15., 0xFFFFFF)),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(ts(11.))
                    .text_color(rgb(0xFFFFFF))
                    .child(time),
            )
            .child(
                div()
                    .id(SharedString::from(format!("video-bar-{id}")))
                    .relative()
                    .flex_1()
                    .h(px(16.))
                    .cursor_pointer()
                    .child(bar.cover())
                    .child(
                        div()
                            .absolute()
                            .top(px(6.))
                            .left_0()
                            .right_0()
                            .h(px(4.))
                            .rounded_full()
                            .bg(with_alpha(0xFFFFFF, 0.3)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(6.))
                            .left_0()
                            .w(relative(progress))
                            .h(px(4.))
                            .rounded_full()
                            .bg(rgb(p.accent)),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            let Some(player) = this.chat.videos.get_mut(&seek_key) else { return };
                            let Some(bounds) = player.bar.get() else { return };
                            let x = f32::from(event.position.x - bounds.origin.x);
                            player.seek(x / f32::from(bounds.size.width).max(1.));
                            cx.notify();
                        }),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(format!("video-mute-{id}")))
                    .size(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(player) = this.chat.videos.get(&mute_key) {
                            player.toggle_mute();
                        }
                    }))
                    .child(line_icon(if player.muted() { line::VOLUME_OFF } else { line::VOLUME }, 15., 0xFFFFFF)),
            );
        view.on_click(cx.listener(move |this, _, _, _| {
            if let Some(player) = this.chat.videos.get_mut(&toggle_key) {
                player.toggle();
            }
        }))
        .when(paused, |d| {
            d.child(div().absolute().inset_0().flex().items_center().justify_center().child(Self::play_badge()))
        })
        .child(controls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_fits_the_box() {
        let (w, h) = fit(1059., 494., MEDIA_W, MEDIA_H);
        assert!((w - 400.).abs() < 0.01 && (h - 494. * 400. / 1059.).abs() < 0.01);
        assert_eq!(fit(480., 360., MEDIA_W, MEDIA_H), (400., 300.));
        assert_eq!(fit(100., 50., MEDIA_W, MEDIA_H), (100., 50.));
        assert_eq!(fit(0., 0., MEDIA_W, MEDIA_H), (400., 225.));
        assert_eq!(shorten("abcdef", 3), "abc…");
        assert_eq!(shorten("abc", 3), "abc");
    }
}
