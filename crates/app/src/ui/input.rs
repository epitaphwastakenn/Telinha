use crate::ui::icons::{self, icon};
use crate::ui::theme::{FONT, FONT_XS, INPUT_H, Palette, rad, ts};
use crate::ui::widgets::glow;
use crate::{AuthMode, Field, SealScreenApp};
use gpui::{Context, FontWeight, MouseButton, MouseDownEvent, Pixels, Point, TextLayout, div, point, prelude::*, px, rgb};

/// A text field's text as laid out last: where the caret's bar was put into it (a byte
/// offset), and whether it showed bullets for a password.
#[derive(Clone)]
pub struct FieldLayout {
    pub layout: TextLayout,
    pub caret_bar: Option<usize>,
    pub secret: bool,
}

/// The word (letters, digits, `_`) around character `index` of `text`, as character
/// indices.
fn word_around(text: &str, index: usize) -> (usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    let index = index.min(chars.len());
    let word = |c: &char| c.is_alphanumeric() || *c == '_';
    let in_word = chars.get(index).is_some_and(word) || (index > 0 && chars.get(index - 1).is_some_and(word));
    if !in_word {
        return (index, (index + 1).min(chars.len()));
    }
    let start = chars[..index].iter().rposition(|c| !word(c)).map_or(0, |i| i + 1);
    let end = chars[index..].iter().position(|c| !word(c)).map_or(chars.len(), |i| index + i);
    (start, end)
}

impl SealScreenApp {
    pub(crate) fn field_value(&self, field: Field) -> &str {
        match field {
            Field::Username => &self.username,
            Field::Password => &self.password,
            Field::PasswordConfirm => &self.password_confirm,
            Field::RecoveryCode => &self.recovery_input,
            Field::DisplayName => &self.display_name,
            Field::Invite => &self.invite,
            Field::GroupName => &self.group_name,
            Field::Search => &self.search_query,
            Field::ProfileName => &self.profile_name,
            Field::ThemeName => &self.appearance_editor.name,
            Field::StyleName => &self.style_name,
            Field::ProfileBio => &self.profile_bio,
            Field::GifLink => &self.profile_gif_link,
            Field::BannerLink => &self.profile_banner_link,
            Field::GroupRename => &self.group_rename,
            Field::AddFriend => &self.add_friend,
            Field::JoinCode => &self.join_code,
            Field::Chat => &self.chat.draft,
            Field::EmojiSearch => &self.chat.emoji_query,
            Field::GifSearch => &self.chat.gif_query,
            Field::ChannelName => &self.channel_name,
            Field::RoleName => &self.role_name,
        }
    }

    pub(crate) fn field_value_mut(&mut self, field: Field) -> &mut String {
        match field {
            Field::Username => &mut self.username,
            Field::Password => &mut self.password,
            Field::PasswordConfirm => &mut self.password_confirm,
            Field::RecoveryCode => &mut self.recovery_input,
            Field::DisplayName => &mut self.display_name,
            Field::Invite => &mut self.invite,
            Field::GroupName => &mut self.group_name,
            Field::Search => &mut self.search_query,
            Field::ProfileName => &mut self.profile_name,
            Field::ThemeName => &mut self.appearance_editor.name,
            Field::StyleName => &mut self.style_name,
            Field::ProfileBio => &mut self.profile_bio,
            Field::GifLink => &mut self.profile_gif_link,
            Field::BannerLink => &mut self.profile_banner_link,
            Field::GroupRename => &mut self.group_rename,
            Field::AddFriend => &mut self.add_friend,
            Field::JoinCode => &mut self.join_code,
            Field::Chat => &mut self.chat.draft,
            Field::EmojiSearch => &mut self.chat.emoji_query,
            Field::GifSearch => &mut self.chat.gif_query,
            Field::ChannelName => &mut self.channel_name,
            Field::RoleName => &mut self.role_name,
        }
    }

    /// Whether `field` is drawn right now; the always-open modals own their fields.
    pub(crate) fn field_visible(&self, field: Field) -> bool {
        let friends_page = self.home && self.selected.is_none();
        match field {
            Field::Search => friends_page && self.friends_tab != crate::ui::friends::FriendsTab::Add,
            Field::AddFriend => friends_page && self.friends_tab == crate::ui::friends::FriendsTab::Add,
            Field::GroupName | Field::JoinCode => self.create_group_open,
            Field::GroupRename => {
                self.group_settings_open && self.group_settings_tab == crate::ui::channels::SettingsTab::Overview
            }
            Field::RoleName => {
                self.group_settings_open && self.group_settings_tab == crate::ui::channels::SettingsTab::Roles
            }
            Field::ChannelName => self.channel_editor.is_some(),
            Field::Chat => self.chat_room().is_some() && self.chat.picker.is_none() && self.chat_writable(),
            Field::EmojiSearch => matches!(
                self.chat.picker,
                Some(
                    crate::ui::chat::Picker::Emoji
                        | crate::ui::chat::Picker::Reaction(_)
                        | crate::ui::chat::Picker::Into(_)
                )
            ),
            Field::GifSearch => self.chat.picker == Some(crate::ui::chat::Picker::Gif),
            _ => true,
        }
    }

    pub(crate) fn set_field(&mut self, field: Field) {
        self.active_field = field;
        self.slider_focus = None;
        self.caret = self.field_value(field).chars().count();
        self.sel_anchor = None;
    }

    pub(crate) fn char_len(s: &str) -> usize {
        s.chars().count()
    }

    /// The character of `field`'s value under the window point `at`, from where its
    /// text was laid out last.
    fn field_index_at(&self, field: Field, at: Point<Pixels>) -> Option<usize> {
        let shown = self.field_layouts.borrow().get(&field).cloned()?;
        let mut byte = shown.layout.index_for_position(at).unwrap_or_else(|nearest| nearest);
        // What was drawn had the caret's bar in it; the value does not.
        if let Some(bar) = shown.caret_bar {
            if byte > bar {
                byte = byte.saturating_sub('▏'.len_utf8()).max(bar);
            }
        }
        let value = self.field_value(field);
        let index = if shown.secret {
            byte / '•'.len_utf8()
        } else {
            let byte = byte.min(value.len());
            value.char_indices().take_while(|(i, _)| *i < byte).count()
        };
        Some(index.min(Self::char_len(value)))
    }

    /// A press in `field`'s text: one click puts the caret there (Shift extends the
    /// selection to it) and starts selecting with the mouse, two pick the word, three
    /// the whole value.
    pub(crate) fn field_mouse_down(&mut self, field: Field, event: &MouseDownEvent) {
        if self.active_field != field {
            self.set_field(field);
        }
        let Some(index) = self.field_index_at(field, event.position) else { return };
        match event.click_count {
            0 | 1 => {
                if event.modifiers.shift {
                    if self.sel_anchor.is_none() {
                        self.sel_anchor = Some(self.caret);
                    }
                } else {
                    self.sel_anchor = Some(index);
                }
                self.caret = index;
                self.field_selecting = Some(field);
            }
            2 => {
                let (start, end) = word_around(self.field_value(field), index);
                self.sel_anchor = Some(start);
                self.caret = end;
            }
            _ => self.select_all(),
        }
        if self.sel_anchor == Some(self.caret) && self.field_selecting.is_none() {
            self.sel_anchor = None;
        }
    }

    /// Follows the mouse while it selects in `field`.
    pub(crate) fn drag_field_selection(&mut self, field: Field, x: f32, y: f32) {
        if self.active_field != field {
            return;
        }
        if let Some(index) = self.field_index_at(field, point(px(x), px(y))) {
            self.caret = index;
        }
    }

    /// The selection ends with the press: an empty one is just the caret.
    pub(crate) fn end_field_selection(&mut self) {
        if self.sel_anchor == Some(self.caret) {
            self.sel_anchor = None;
        }
    }

    fn byte_at(s: &str, n: usize) -> usize {
        s.char_indices().nth(n).map(|(i, _)| i).unwrap_or(s.len())
    }

    fn sel_range(&self) -> (usize, usize) {
        let len = Self::char_len(self.field_value(self.active_field));
        let caret = self.caret.min(len);
        match self.sel_anchor {
            Some(a) => {
                let a = a.min(len);
                (a.min(caret), a.max(caret))
            }
            None => (caret, caret),
        }
    }

    fn delete_sel(&mut self) -> bool {
        let field = self.active_field;
        let (a, b) = self.sel_range();
        if a == b {
            return false;
        }
        let v = self.field_value_mut(field);
        let (ia, ib) = (Self::byte_at(v, a), Self::byte_at(v, b));
        v.replace_range(ia..ib, "");
        self.caret = a;
        self.sel_anchor = None;
        true
    }

    pub(crate) fn insert_text(&mut self, text: &str) {
        self.delete_sel();
        let field = self.active_field;
        let caret = self.caret;
        // Enforce the server limits while typing instead of failing on save.
        let limit = match field {
            Field::ProfileBio => Some(190),
            Field::GroupRename | Field::GroupName => Some(50),
            Field::ChannelName => Some(crate::ui::channels::CHANNEL_NAME_MAX),
            Field::RoleName => Some(crate::ui::channels::ROLE_NAME_MAX),
            Field::StyleName => Some(32),
            Field::ProfileName => Some(32),
            Field::AddFriend => Some(25),
            Field::Chat => Some(crate::ui::chat::MAX_MESSAGE + 200),
            Field::EmojiSearch => Some(40),
            Field::GifSearch => Some(100),
            _ => None,
        };
        let text: String = match limit {
            Some(max) => {
                // Counted in UTF-16 units, as the server does (an emoji is often two).
                let mut room = (max as usize).saturating_sub(self.field_value(field).encode_utf16().count());
                // The composer keeps line breaks (Shift+Enter, pasted text).
                let keep_lines = field == Field::Chat;
                text.replace("\r\n", "\n")
                    .chars()
                    .filter(|c| !c.is_control() || (keep_lines && *c == '\n'))
                    .take_while(|c| {
                        let fits = c.len_utf16() <= room;
                        room = room.saturating_sub(c.len_utf16());
                        fits
                    })
                    .collect()
            }
            None => text.to_string(),
        };
        let text = text.as_str();
        let v = self.field_value_mut(field);
        let i = Self::byte_at(v, caret);
        v.insert_str(i, text);
        self.caret = caret + text.chars().count();
        self.sel_anchor = None;
        if text == ":" && field != Field::Chat && Self::takes_emojis(field) {
            self.replace_typed_shortcode();
        }
    }

    /// Text fields with an emoji button (and `:shortcode:`s turned into emojis).
    pub(crate) fn takes_emojis(field: Field) -> bool {
        matches!(
            field,
            Field::Chat
                | Field::ProfileName
                | Field::ProfileBio
                | Field::GroupName
                | Field::GroupRename
                | Field::ThemeName
                | Field::StyleName
                | Field::RoleName
        )
    }

    /// A `:shortcode:` just closed before the caret becomes its emoji.
    fn replace_typed_shortcode(&mut self) {
        let field = self.active_field;
        let before: String = self.field_value(field).chars().take(self.caret).collect();
        let Some(open) = before[..before.len() - 1].rfind(':') else { return };
        let code = &before[open + 1..before.len() - 1];
        if code.is_empty() || !code.chars().all(|c| c.is_ascii_alphanumeric() || "_+-".contains(c)) {
            return;
        }
        let Some(emoji) = crate::ui::emoji::by_code(code) else { return };
        let start = before[..open].chars().count();
        self.sel_anchor = Some(start);
        self.insert_text(emoji.glyph);
    }

    /// The smiley button of a text field that takes emojis: opens the picker under it.
    fn field_emoji_button(&self, id: &'static str, field: Field, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let open = self.chat.picker == Some(crate::ui::chat::Picker::Into(field));
        div()
            .id(gpui::SharedString::from(format!("{id}-emoji")))
            .flex_shrink_0()
            .size(px(26.))
            .rounded(rad(7.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(open, |d| d.bg(p.active()))
            .hover(move |s| s.bg(p.hover()))
            .child(crate::ui::icons::line_icon(
                crate::ui::icons::line::SMILE,
                17.,
                if open { p.text } else { p.muted },
            ))
            .tooltip(crate::ui::widgets::tip("Emojis", p))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                    this.open_chat_picker(crate::ui::chat::Picker::Into(field), x, y);
                    cx.notify();
                }),
            )
            .on_click(|_, _, cx| cx.stop_propagation())
    }

    pub(crate) fn backspace(&mut self) {
        if self.delete_sel() {
            return;
        }
        if self.caret == 0 {
            return;
        }
        let field = self.active_field;
        let caret = self.caret;
        let v = self.field_value_mut(field);
        let (ia, ib) = (Self::byte_at(v, caret - 1), Self::byte_at(v, caret));
        v.replace_range(ia..ib, "");
        self.caret = caret - 1;
    }

    pub(crate) fn cut_selection(&mut self) {
        let _ = self.delete_sel();
    }

    pub(crate) fn delete_forward(&mut self) {
        if self.delete_sel() {
            return;
        }
        let field = self.active_field;
        let caret = self.caret;
        let v = self.field_value_mut(field);
        if caret >= Self::char_len(v) {
            return;
        }
        let (ia, ib) = (Self::byte_at(v, caret), Self::byte_at(v, caret + 1));
        v.replace_range(ia..ib, "");
    }

    pub(crate) fn move_caret(&mut self, delta: i32, select: bool) {
        let len = Self::char_len(self.field_value(self.active_field));
        if select && self.sel_anchor.is_none() {
            self.sel_anchor = Some(self.caret);
        }
        if !select {
            let (a, b) = self.sel_range();
            if a != b && self.sel_anchor.is_some() {
                self.caret = if delta < 0 { a } else { b };
                self.sel_anchor = None;
                return;
            }
            self.sel_anchor = None;
        }
        self.caret = (self.caret as i32 + delta).clamp(0, len as i32) as usize;
        if self.sel_anchor == Some(self.caret) {
            self.sel_anchor = None;
        }
    }

    pub(crate) fn caret_home_end(&mut self, end: bool, select: bool) {
        let len = Self::char_len(self.field_value(self.active_field));
        if select && self.sel_anchor.is_none() {
            self.sel_anchor = Some(self.caret);
        }
        if !select {
            self.sel_anchor = None;
        }
        self.caret = if end { len } else { 0 };
    }

    pub(crate) fn select_all(&mut self) {
        let len = Self::char_len(self.field_value(self.active_field));
        self.sel_anchor = Some(0);
        self.caret = len;
    }

    pub(crate) fn selected_text(&self) -> String {
        let s = self.field_value(self.active_field);
        let (a, b) = self.sel_range();
        if a == b {
            s.to_string()
        } else {
            s[Self::byte_at(s, a)..Self::byte_at(s, b)].to_string()
        }
    }

    pub(crate) fn cycle_field(&mut self, forward: bool) {
        let fields: &[Field] = if self.user.is_none() {
            match self.auth_mode {
                AuthMode::Login => &[Field::Username, Field::Password],
                AuthMode::Recover => &[
                    Field::Username,
                    Field::RecoveryCode,
                    Field::Password,
                    Field::PasswordConfirm,
                ],
                _ => &[
                    Field::Username,
                    Field::DisplayName,
                    Field::Password,
                    Field::Invite,
                ],
            }
        } else if self.profile_open {
            self.profile_tab.fields()
        } else if self.channel_editor.is_some() {
            &[Field::ChannelName]
        } else if self.group_settings_open {
            match self.group_settings_tab {
                crate::ui::channels::SettingsTab::Overview => &[Field::GroupRename],
                crate::ui::channels::SettingsTab::Roles => &[Field::RoleName],
            }
        } else if self.settings_open && self.style_naming {
            &[Field::StyleName]
        } else if self.settings_open {
            &[Field::ThemeName]
        } else if self.create_group_open {
            &[Field::GroupName, Field::JoinCode]
        } else if self.chat.picker.is_some() {
            &[self.active_field]
        } else if self.home && self.friends_tab == crate::ui::friends::FriendsTab::Add {
            &[Field::AddFriend]
        } else if self.chat_room().is_some() {
            &[Field::Chat]
        } else {
            &[Field::Search]
        };
        let i = fields
            .iter()
            .position(|f| *f == self.active_field)
            .unwrap_or(0);
        let next = if forward {
            (i + 1) % fields.len()
        } else {
            (i + fields.len() - 1) % fields.len()
        };
        self.set_field(fields[next]);
    }

    pub(crate) fn field_input(
        &self,
        id: &'static str,
        field: Field,
        label: &'static str,
        secret: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let raw = self.field_value(field);
        let shown: String = if secret {
            "•".repeat(raw.chars().count())
        } else {
            raw.to_string()
        };
        let active = self.active_field == field;
        let glyph = match field {
            Field::Search | Field::EmojiSearch | Field::GifSearch => Some(icons::SEARCH),
            Field::Username | Field::DisplayName | Field::ProfileName => Some(icons::PERSON),
            Field::Password | Field::PasswordConfirm => Some(icons::LOCK),
            Field::RecoveryCode | Field::Invite | Field::JoinCode => Some(icons::KEY),
            Field::AddFriend => Some(icons::PERSON),
            _ => None,
        };
        let clearable = field == Field::Search && !raw.is_empty();
        let empty = shown.is_empty();
        let placeholder = match field {
            Field::Search => "Buscar",
            Field::GroupName => "Nome do grupo",
            Field::AddFriend => "Digite um nome de usuário, ex.: @ana",
            Field::JoinCode => "Cole o código do convite",
            Field::Chat => "Conversar",
            Field::EmojiSearch => "Encontre o emoji perfeito",
            Field::GifSearch => "Buscar no Klipy",
            Field::ProfileName => "Nome de exibição",
            Field::ThemeName => "Nome do tema",
            Field::StyleName => "Nome do estilo, ex.: Noite chuvosa",
            Field::ProfileBio => "Conte um pouco sobre você",
            Field::GifLink => "Link do Tenor, do Klipy ou .gif",
            Field::BannerLink => "Link do Tenor, do Klipy ou .gif",
            Field::GroupRename => "Nome do grupo",
            Field::ChannelName => "ex.: filmes, avisos, sala 2",
            Field::RoleName => "Nome do cargo, ex.: Moderação",
            Field::Username => "Seu nome de usuário",
            Field::Password => "Sua senha",
            Field::PasswordConfirm => "Repita a nova senha",
            Field::RecoveryCode => "Cole seu código de recuperação",
            Field::DisplayName => "Como você quer aparecer",
            Field::Invite => "Cole seu código aqui",
        };

        div()
            .id(id)
            .cursor_text()
            .flex()
            .flex_col()
            .gap(px(6.))
            .when(!label.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(ts(FONT_XS + 1.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.muted))
                        .child(label),
                )
            })
            .child(
                div()
                    .h(px(INPUT_H))
                    .flex_shrink_0()
                    .relative()
                    .flex()
                    .items_center()
                    .px_3()
                    .gap_2()
                    .rounded(rad(10.))
                    .bg(gpui::rgba(p.glass_elevated))
                    .border_1()
                    .border_color(if active {
                        rgb(p.accent)
                    } else {
                        gpui::rgba(p.glass_border)
                    })
                    .when(active, |d| d.shadow(glow(p.accent, 0.22, 10.)))
                    .when(!active, move |d| d.hover(move |s| s.border_color(p.hover_border())))
                    .when_some(glyph, |d, glyph| {
                        d.child(
                            div()
                                .text_color(rgb(if active { p.accent } else { p.muted }))
                                .child(icon(glyph, 13.)),
                        )
                    })
                    .text_size(ts(FONT + 1.))
                    .text_color(rgb(if empty { p.muted } else { p.text }))
                    .overflow_hidden()
                    .when(empty, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(px(if glyph.is_some() { 35. } else { 12. }))
                                .right(px(10.))
                                .truncate()
                                .text_color(rgb(p.muted))
                                .child(placeholder),
                        )
                    })
                    .child(
                        // One laid-out line (the caret a bar inside it), so a press finds
                        // the letter under the mouse.
                        div()
                            .id(gpui::SharedString::from(format!("{id}-text")))
                            .flex_1()
                            .min_w(px(0.))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_color(rgb(p.text))
                            .when(!empty || active, |d| d.child(self.caret_text_shown(field, secret, p)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                    this.field_mouse_down(field, event);
                                    this.focus.focus(window);
                                    cx.notify();
                                }),
                            ),
                    )
                    .when(Self::takes_emojis(field), |d| d.child(self.field_emoji_button(id, field, p, cx)))
                    .when(clearable, |d| {
                        d.child(div().flex_1()).child(
                            div()
                                .id("clear-search")
                                .size(px(20.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_color(rgb(p.muted))
                                .hover(move |s| s.bg(p.hover()).text_color(rgb(p.text)))
                                .child(icon(icons::CLOSE, 8.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.search_query.clear();
                                    this.set_field(Field::Search);
                                })),
                        )
                    }),
            )
            .on_click(cx.listener(move |this, _, window, _| {
                if this.active_field != field {
                    this.set_field(field);
                }
                this.focus.focus(window);
            }))
    }
}

impl SealScreenApp {
    /// The value of `field` as one wrapped text run, with the caret and selection
    /// drawn as highlights so wrapping (and line breaks) stay natural.
    pub(crate) fn caret_text(&self, field: Field, p: Palette) -> gpui::StyledText {
        self.caret_text_shown(field, false, p)
    }

    /// `caret_text`, with bullets in place of a password's letters. Remembers how it
    /// was laid out, for the mouse.
    pub(crate) fn caret_text_shown(&self, field: Field, secret: bool, p: Palette) -> gpui::StyledText {
        let value = self.field_value(field);
        let bullets: String;
        let raw = if secret {
            bullets = "•".repeat(value.chars().count());
            bullets.as_str()
        } else {
            value
        };
        let active = self.active_field == field;
        let count = raw.chars().count();
        let (sel_a, sel_b) = if active { self.sel_range() } else { (0, 0) };
        let byte = |n: usize| raw.char_indices().nth(n).map_or(raw.len(), |(i, _)| i);
        let mut text = raw.to_string();
        let mut highlights = Vec::new();
        let mut caret_bar = None;
        if active && sel_a != sel_b {
            highlights.push((
                byte(sel_a)..byte(sel_b),
                gpui::HighlightStyle {
                    background_color: Some(p.active().into()),
                    ..Default::default()
                },
            ));
        } else if active {
            // A thin bar glyph stands in for the caret inside the wrapped run.
            let at = byte(self.caret.min(count));
            text.insert(at, '▏');
            caret_bar = Some(at);
            // It blinks only with the window in front: behind other windows it holds
            // still, and asks for no frames.
            let alpha = if self.window_active {
                crate::ui::anim::caret_fade(self.start_time.elapsed().as_secs_f32())
            } else {
                1.
            };
            highlights.push((
                at..at + '▏'.len_utf8(),
                gpui::HighlightStyle {
                    color: Some(gpui::rgba((p.accent << 8) | (alpha * 255.) as u32).into()),
                    ..Default::default()
                },
            ));
        }
        let styled = gpui::StyledText::new(text).with_highlights(highlights);
        self.field_layouts.borrow_mut().insert(
            field,
            FieldLayout { layout: styled.layout().clone(), caret_bar, secret },
        );
        styled
    }

    /// Multi-line text box with a label and a character counter.
    pub(crate) fn field_area(
        &self,
        id: &'static str,
        field: Field,
        label: &'static str,
        max: usize,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let raw = self.field_value(field);
        let active = self.active_field == field;
        let count = raw.encode_utf16().count();
        let empty = raw.is_empty();
        div()
            .id(id)
            .cursor_text()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(ts(FONT_XS + 1.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.muted))
                    .child(label)
                    .child(format!("{count}/{max}")),
            )
            .child(
                div()
                    .relative()
                    .min_h(px(84.))
                    .p_3()
                    .pr(px(40.))
                    .rounded(rad(10.))
                    .bg(gpui::rgba(p.glass_elevated))
                    .border_1()
                    .border_color(if active {
                        rgb(p.accent)
                    } else {
                        gpui::rgba(p.glass_border)
                    })
                    .when(active, |d| d.shadow(glow(p.accent, 0.22, 10.)))
                    .text_size(ts(FONT + 1.))
                    .text_color(rgb(if empty { p.muted } else { p.text }))
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!("{id}-text")))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                    this.field_mouse_down(field, event);
                                    this.focus.focus(window);
                                    cx.notify();
                                }),
                            )
                            .child(if empty && !active {
                                gpui::StyledText::new(match field {
                                    Field::ProfileBio => "Conte um pouco sobre você",
                                    _ => "",
                                })
                            } else {
                                self.caret_text(field, p)
                            }),
                    )
                    .when(Self::takes_emojis(field), |d| {
                        d.child(div().absolute().top(px(8.)).right(px(8.)).child(self.field_emoji_button(id, field, p, cx)))
                    }),
            )
            .on_click(cx.listener(move |this, _, window, _| {
                if this.active_field != field {
                    this.set_field(field);
                }
                this.focus.focus(window);
            }))
    }
}

/// GPUI on Windows builds a key's text from Shift/Ctrl/Alt only, so Caps Lock is lost.
/// Windows flips the case of letters while it is on (Shift + Caps Lock gives lowercase).
pub(crate) fn with_caps_lock(text: &str) -> String {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};
    if unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 == 0 {
        return text.to_string();
    }
    swap_case(text)
}

fn swap_case(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            let swapped: Vec<char> = if c.is_lowercase() {
                c.to_uppercase().collect()
            } else if c.is_uppercase() {
                c.to_lowercase().collect()
            } else {
                vec![c]
            };
            // Keep characters without a one-to-one case pair (e.g. "ß") as typed.
            if swapped.len() == 1 { swapped } else { vec![c] }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{swap_case, word_around};

    #[test]
    fn double_clicks_pick_words() {
        assert_eq!(word_around("olá mundo_1!", 1), (0, 3));
        assert_eq!(word_around("olá mundo_1!", 6), (4, 11));
        assert_eq!(word_around("olá mundo_1!", 3), (0, 3));
        assert_eq!(word_around("a  b", 2), (2, 3));
    }

    #[test]
    fn caps_lock_flips_letters_only() {
        assert_eq!(swap_case("a"), "A");
        assert_eq!(swap_case("A"), "a");
        assert_eq!(swap_case("ç"), "Ç");
        assert_eq!(swap_case("é"), "É");
        assert_eq!(swap_case("1"), "1");
        assert_eq!(swap_case("!"), "!");
        assert_eq!(swap_case("ß"), "ß");
    }
}
