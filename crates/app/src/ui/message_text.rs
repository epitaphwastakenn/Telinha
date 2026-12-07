//! The text of chat messages, like Discord's: links that open in the browser, mentions
//! that open the person's card, text that can be selected and copied (Ctrl+C), and the
//! menu of a right click.

use crate::SealScreenApp;
use crate::ui::anim::ease_out_back;
use crate::ui::chat::MessageLook;
use crate::ui::icons::{line, line_icon};
use crate::ui::links::{Link, find_links, highlights};
use crate::ui::mentions::{self, Mention};
use crate::ui::theme::{FONT, Palette, rad, readable_name, ts, with_alpha};
use crate::ui::toast::ToastKind;
use crate::ui::widgets::elevation;
use gpui::{
    ClipboardItem, Context, FontWeight, HighlightStyle, InteractiveText, MouseButton, MouseDownEvent, Pixels,
    Point, StyledText, div, point, prelude::*, px, rgb,
};
use sealscreen_cloud::ChatMessage;
use std::ops::Range;

/// A message's text as shown: mentions spelled out as "@Name", its links, and its
/// mentions.
pub struct ShownText {
    pub text: String,
    pub links: Vec<Link>,
    pub mentions: Vec<Mention>,
}

/// Text selected in a message: byte offsets into its content where the selection
/// started and where it reaches now.
#[derive(Clone, Debug, PartialEq)]
pub struct TextSelection {
    pub message: String,
    pub anchor: usize,
    pub head: usize,
}

impl TextSelection {
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
}

/// The menu opened by a right click on a message.
pub struct MessageMenu {
    pub room: String,
    pub message: String,
    /// The link under the click, if any.
    pub link: Option<String>,
    /// The text selected in the message when it was opened, or all of it.
    pub text: String,
    pub selected: bool,
    pub can_reply: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub delete_armed: bool,
    pub x: f32,
    pub y: f32,
}

const MENU_W: f32 = 220.;

/// The word (anything between spaces) around byte `index` of `text`.
fn word_at(text: &str, index: usize) -> Range<usize> {
    let index = index.min(text.len());
    let start = text[..index]
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(i, c)| i + c.len_utf8());
    let end = text[index..].find(char::is_whitespace).map_or(text.len(), |i| index + i);
    start..end
}

impl SealScreenApp {
    pub(crate) fn chat_message(&self, room: &str, id: &str) -> Option<&ChatMessage> {
        self.chat.rooms.get(room)?.messages.iter().find(|m| m.id == id)
    }

    /// The name a mention of `user` shows: theirs in the open group, among friends or
    /// in any group seen this session.
    pub(crate) fn mention_name(&self, user: &str) -> Option<String> {
        if self.me() == Some(user) {
            return self.user.as_ref().map(|u| u.display_name.clone());
        }
        self.selected
            .iter()
            .chain(self.group_cache.values())
            .find_map(|g| g.members.iter().find(|m| m.id == user))
            .map(|m| m.display_name.clone())
            .or_else(|| self.known_user(user).map(|u| u.display_name.clone()))
    }

    /// `content` as shown: mentions as "@Name", and the links outside them.
    pub(crate) fn shown_text(&self, content: &str) -> ShownText {
        let (text, mentions) = mentions::render(content, |id| self.mention_name(id));
        let links = find_links(&text)
            .into_iter()
            .filter(|link| !mentions.iter().any(|m| m.range.start < link.range.end && link.range.start < m.range.end))
            .collect();
        ShownText { text, links, mentions }
    }

    /// The text of `message` as its `look` has it, with its links (blue, opening in the
    /// browser on a click), its mentions (opening the person's card) and its selection
    /// drawn in. Laid out at the size and line height around it.
    pub(crate) fn message_text(
        &self,
        message: &ChatMessage,
        look: &MessageLook,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let id = message.id.clone();
        let (links, mentions) = (&look.links, &look.mentions);
        let hovered = self
            .chat
            .hovered_link
            .as_ref()
            .filter(|(on, _)| *on == id)
            .map(|(_, index)| *index);
        let selection = self
            .chat
            .selection
            .as_ref()
            .filter(|s| s.message == id)
            .map(TextSelection::range)
            .filter(|range| !range.is_empty());
        let me = self.me().unwrap_or_default();
        let mention_looks: Vec<(Range<usize>, HighlightStyle)> = mentions
            .iter()
            .enumerate()
            .map(|(i, mention)| {
                let lit = hovered == Some(links.len() + i);
                let tint = if mention.user == me { crate::ui::chat::MENTION_GOLD } else { p.accent };
                let style = HighlightStyle {
                    color: Some(rgb(readable_name(tint, p.content_solid())).into()),
                    background_color: Some(with_alpha(tint, if lit { 0.42 } else { 0.22 }).into()),
                    font_weight: Some(FontWeight::MEDIUM),
                    ..Default::default()
                };
                (mention.range.clone(), style)
            })
            .collect();
        let styled = StyledText::new(look.text.clone()).with_highlights(highlights(
            links,
            hovered.filter(|index| *index < links.len()),
            &mention_looks,
            selection,
            rgb(p.blue).into(),
            with_alpha(p.accent, 0.35).into(),
        ));
        // Kept for every message of the chat (`message_list` drops the ones gone).
        self.chat.text_layouts.borrow_mut().insert(id.clone(), styled.layout().clone());
        // Clickable: the links, then the mentions.
        let urls: Vec<String> = links.iter().map(|link| link.url.clone()).collect();
        let people: Vec<String> = mentions.iter().map(|m| m.user.clone()).collect();
        let ranges: Vec<Range<usize>> = links
            .iter()
            .map(|link| link.range.clone())
            .chain(mentions.iter().map(|m| m.range.clone()))
            .collect();
        let entity = cx.entity().downgrade();
        let card = entity.clone();
        let hover_id = id.clone();
        let text = InteractiveText::new(look.text_id.clone(), styled)
            .on_click(ranges.clone(), move |index, window, cx| match urls.get(index) {
                Some(url) => cx.open_url(url),
                None => {
                    let at = window.mouse_position();
                    let user = people[index - urls.len()].clone();
                    let _ = card.update(cx, |this, cx| {
                        this.open_profile_card(user, f32::from(at.x), f32::from(at.y));
                        cx.notify();
                    });
                }
            })
            .on_hover(move |char_index, _, _, cx| {
                let link = char_index
                    .and_then(|c| ranges.iter().position(|range| range.contains(&c)))
                    .map(|index| (hover_id.clone(), index));
                let _ = entity.update(cx, |this, cx| {
                    if this.chat.hovered_link != link {
                        this.chat.hovered_link = link;
                        cx.notify();
                    }
                });
            });
        let select_id = id.clone();
        div()
            .id(look.text_area_id.clone())
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.start_text_selection(&select_id, event.position, event.click_count);
                    cx.notify();
                }),
            )
            .child(text)
    }

    /// Starts selecting in `message` where it was pressed: one click places the start,
    /// two pick the word, three the whole message.
    fn start_text_selection(&mut self, message: &str, at: Point<Pixels>, clicks: usize) {
        let Some(layout) = self.chat.text_layouts.borrow().get(message).cloned() else { return };
        let Some(content) = self
            .drawn_chat_room()
            .and_then(|room| self.chat_message(room, message))
            .map(|m| self.shown_text(&m.content).text)
        else {
            return;
        };
        let index = layout.index_for_position(at).unwrap_or_else(|nearest| nearest).min(content.len());
        let range = match clicks {
            0 | 1 => index..index,
            2 => word_at(&content, index),
            _ => 0..content.len(),
        };
        self.chat.selection = Some(TextSelection {
            message: message.to_string(),
            anchor: range.start,
            head: range.end,
        });
        self.chat.selecting = clicks <= 1;
    }

    /// Follows the mouse while it selects.
    pub(crate) fn drag_text_selection(&mut self, x: f32, y: f32) {
        let Some(selection) = &mut self.chat.selection else { return };
        let Some(layout) = self.chat.text_layouts.borrow().get(&selection.message).cloned() else { return };
        selection.head = layout
            .index_for_position(point(px(x), px(y)))
            .unwrap_or_else(|nearest| nearest)
            .min(layout.len());
    }

    pub(crate) fn end_text_selection(&mut self) {
        self.chat.selecting = false;
        if self.chat.selection.as_ref().is_some_and(|s| s.anchor == s.head) {
            self.chat.selection = None;
        }
    }

    /// Copies the text selected in a message, if any. True when something was copied.
    pub(crate) fn copy_text_selection(&self, cx: &mut Context<Self>) -> bool {
        let Some(selection) = &self.chat.selection else { return false };
        let range = selection.range();
        let Some(text) = self
            .drawn_chat_room()
            .and_then(|room| self.chat_message(room, &selection.message))
            .and_then(|m| self.shown_text(&m.content).text.get(range).map(str::to_string))
            .filter(|text| !text.is_empty())
        else {
            return false;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        true
    }

    /// Opens the menu of `message` at the mouse, offering the link under it if any.
    pub(crate) fn open_message_menu(
        &mut self,
        message: &str,
        at: Point<Pixels>,
        can_edit: bool,
        can_delete: bool,
        viewport: gpui::Size<Pixels>,
    ) {
        let Some(room) = self.drawn_chat_room().map(str::to_string) else { return };
        let Some(ShownText { text: content, links, .. }) =
            self.chat_message(&room, message).map(|m| self.shown_text(&m.content))
        else {
            return;
        };
        // The index also counts the mentions, after the links.
        let link = self
            .chat
            .hovered_link
            .as_ref()
            .filter(|(on, _)| on == message)
            .and_then(|(_, index)| links.into_iter().nth(*index))
            .map(|link| link.url);
        let can_reply = self.chat_room() == Some(room.as_str()) && self.chat_writable();
        let selected = self
            .chat
            .selection
            .as_ref()
            .filter(|s| s.message == message)
            .and_then(|s| content.get(s.range()))
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        let items = usize::from(link.is_some()) * 2
            + usize::from(!content.is_empty())
            + usize::from(can_reply)
            + usize::from(can_edit)
            + usize::from(can_delete);
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        let menu_h = items as f32 * 36. + 24.;
        self.chat.menu = Some(MessageMenu {
            room,
            message: message.to_string(),
            link,
            selected: selected.is_some(),
            text: selected.unwrap_or(content),
            can_reply,
            can_edit,
            can_delete,
            delete_armed: false,
            x: f32::from(at.x).clamp(8., (width - MENU_W - 8.).max(8.)),
            y: f32::from(at.y).clamp(8., (height - menu_h - 8.).max(8.)),
        });
        self.chat.menu_anim = 0.;
    }

    pub(crate) fn message_menu_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(menu) = &self.chat.menu else {
            return div().id("message-menu-backdrop");
        };
        let anim = ease_out_back(self.chat.menu_anim);
        let item = |id: &'static str, glyph: &'static str, text: &'static str, color: u32| {
            div()
                .id(id)
                .h(px(34.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(rad(8.))
                .cursor_pointer()
                .text_size(ts(FONT))
                .text_color(rgb(color))
                .hover(move |s| s.bg(if color == p.danger { with_alpha(p.danger, 0.12) } else { p.hover() }))
                .child(line_icon(glyph, 16., color))
                .child(text)
        };
        let close = |this: &mut Self| this.chat.menu = None;
        let mut list = div()
            .absolute()
            .left(px(menu.x))
            .top(px(menu.y + (1. - anim) * -6.))
            .opacity(self.chat.menu_anim)
            .w(px(MENU_W))
            .p(px(6.))
            .rounded(rad(12.))
            .bg(with_alpha(p.panel, 0.985))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(1.))
            .flex()
            .flex_col()
            .gap_1()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        if menu.can_reply {
            let id = menu.message.clone();
            list = list.child(item("message-menu-reply", line::REPLY, "Responder", p.text).on_click(
                cx.listener(move |this, _, _, _| {
                    close(this);
                    this.start_reply(id.clone());
                }),
            ));
        }
        if let Some(link) = menu.link.clone() {
            let copy = link.clone();
            list = list
                .child(item("message-menu-open-link", line::OPEN, "Abrir link", p.text).on_click(
                    cx.listener(move |this, _, _, cx| {
                        close(this);
                        cx.open_url(&link);
                    }),
                ))
                .child(item("message-menu-copy-link", line::LINK, "Copiar link", p.text).on_click(
                    cx.listener(move |this, _, _, cx| {
                        close(this);
                        cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                        this.toast(ToastKind::Success, "Link copiado.");
                    }),
                ));
        }
        if !menu.text.is_empty() {
            let text = menu.text.clone();
            list = list.child(
                item(
                    "message-menu-copy",
                    line::COPY,
                    if menu.selected { "Copiar seleção" } else { "Copiar texto" },
                    p.text,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    close(this);
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                })),
            );
        }
        if menu.can_edit || menu.can_delete {
            list = list.child(div().my_1().h(px(1.)).bg(gpui::rgba(p.glass_border)));
        }
        if menu.can_edit {
            let id = menu.message.clone();
            list = list.child(item("message-menu-edit", line::PENCIL, "Editar mensagem", p.text).on_click(
                cx.listener(move |this, _, _, _| {
                    close(this);
                    this.start_edit(id.clone());
                }),
            ));
        }
        if menu.can_delete {
            let (room, id) = (menu.room.clone(), menu.message.clone());
            let armed = menu.delete_armed;
            list = list.child(
                item(
                    "message-menu-delete",
                    line::TRASH,
                    if armed { "Confirmar exclusão" } else { "Excluir mensagem" },
                    p.danger,
                )
                .when(armed, |d| d.bg(with_alpha(p.danger, 0.15)).font_weight(FontWeight::SEMIBOLD))
                .on_click(cx.listener(move |this, _, _, _| {
                    // First click arms, second deletes.
                    match &mut this.chat.menu {
                        Some(menu) if !menu.delete_armed => menu.delete_armed = true,
                        _ => {
                            close(this);
                            this.delete_chat_message(room.clone(), id.clone());
                        }
                    }
                })),
            );
        }
        div()
            .id("message-menu-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, _| close(this)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, _, _, _| close(this)))
            .child(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_end_at_spaces() {
        let text = "olha https://x.com/a só";
        assert_eq!(&text[word_at(text, 8)], "https://x.com/a");
        assert_eq!(&text[word_at(text, 0)], "olha");
        assert_eq!(&text[word_at(text, text.len())], "só");
    }
}
