use crate::assets;
use crate::ui::shell;
use crate::ui::decorations::{DECORATIONS, decorated_avatar};
use crate::ui::fonts::{NAME_FONTS, styled_name};
use crate::ui::icons::{self, icon};
use crate::ui::picker::PickerTarget;
use crate::ui::profile_card::{CARD_W, ProfileInfo, card_body};
use std::sync::Arc;
use crate::ui::theme::{FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::widgets::{
    Tone, avatar, banner, btn, color_wheel, glow, loading_dots, section, tip,
};
use crate::{Field, Message, SealScreenApp};
use gpui::{
    Context, FontWeight, MouseButton, PathPromptOptions, SharedString, div, prelude::*, px,
    rgb,
};
use image::{DynamicImage, ImageFormat, RgbaImage, imageops};
use std::{io::Cursor, thread};

/// Frames kept from a GIF, and the largest side kept while editing.
const MAX_FRAMES: usize = 90;
const MAX_EDIT_SIDE: u32 = 320;
/// Animated avatars are stored at this size to stay under the 4 MB upload limit.
const GIF_SIDE: u32 = 128;
const GIF_LIMIT: usize = 3_900_000;

/// Pages of the profile editor.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum ProfileTab {
    #[default]
    Identity,
    Theme,
    Avatar,
    Banner,
    Nameplate,
    Security,
}

impl ProfileTab {
    /// (icon, name, description)
    fn info(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Identity => (
                icons::PERSON,
                "Identidade",
                "Nome, fonte, cor e a sua descrição.",
            ),
            Self::Theme => (
                icons::PALETTE,
                "Tema do perfil",
                "Cores e animação do seu cartão, com a placa e a borda que combinam.",
            ),
            Self::Avatar => (
                icons::EYE,
                "Foto e borda",
                "A foto do perfil e a borda em volta dela.",
            ),
            Self::Banner => (
                icons::PHOTO,
                "Banner",
                "A faixa no topo do seu cartão de perfil.",
            ),
            Self::Nameplate => (
                icons::STAR,
                "Placa de nome",
                "O fundo animado atrás do seu nome nas listas e no seu cartão.",
            ),
            Self::Security => (
                icons::KEY,
                "Senha e recuperação",
                "O código que recupera a conta se você esquecer a senha.",
            ),
        }
    }

    /// Text field that takes the keyboard when the page opens.
    fn field(self) -> Field {
        match self {
            Self::Identity => Field::ProfileName,
            Self::Avatar => Field::GifLink,
            Self::Banner => Field::BannerLink,
            // No text field here; the name stays the target of stray keys.
            Self::Nameplate | Self::Theme => Field::ProfileName,
            Self::Security => Field::Password,
        }
    }

    /// Text fields of the page, in Tab order.
    pub(crate) fn fields(self) -> &'static [Field] {
        match self {
            Self::Identity => &[Field::ProfileName, Field::ProfileBio],
            Self::Avatar => &[Field::GifLink],
            Self::Banner => &[Field::BannerLink],
            Self::Nameplate | Self::Theme => &[],
            Self::Security => &[Field::Password],
        }
    }
}

/// The picture being framed in the profile editor.
#[derive(Clone)]
pub struct AvatarSource {
    frames: Vec<(RgbaImage, image::Delay)>,
}

impl AvatarSource {
    fn animated(&self) -> bool {
        self.frames.len() > 1
    }

    /// Memory its frames take.
    pub fn bytes(&self) -> usize {
        self.frames.iter().map(|(image, _)| image.len()).sum()
    }

    fn still(image: RgbaImage) -> Self {
        Self {
            frames: vec![(image, image::Delay::from_numer_denom_ms(0, 1))],
        }
    }

    /// Decodes a PNG/JPG/WebP or GIF (or animated WebP, as Klipy serves), shrinking big
    /// animations so editing stays responsive.
    pub fn decode(bytes: &[u8]) -> anyhow::Result<Self> {
        // Keep every n-th frame, folding the dropped frames' time into the kept one.
        let read = |animation: assets::Animation| {
            let step = animation.count.div_ceil(MAX_FRAMES);
            animation.read(step, assets::at_least_20ms, |frame| assets::shrink(frame, MAX_EDIT_SIDE))
        };
        let frames = if bytes.starts_with(b"GIF8") {
            Some(read(assets::Animation::gif(bytes)?)?)
        } else {
            // A WebP that fails to play still shows as a picture.
            assets::Animation::webp(bytes).and_then(|animation| read(animation).ok())
        };
        if let Some(frames) = frames {
            let frames = frames.into_iter().map(|(image, ms)| (image, image::Delay::from_numer_denom_ms(ms, 1)));
            return Ok(Self { frames: frames.collect() });
        }
        Ok(Self::still(image::load_from_memory(bytes)?.into_rgba8()))
    }
}

fn crop(source: &RgbaImage, zoom: f32, cx: f32, cy: f32, side_out: u32, filter: imageops::FilterType) -> RgbaImage {
    let side = ((source.width().min(source.height()) as f32 / zoom).round() as u32).max(1);
    let x = ((source.width() - side) as f32 * (cx + 1.) * 0.5).round() as u32;
    let y = ((source.height() - side) as f32 * (cy + 1.) * 0.5).round() as u32;
    imageops::resize(
        &imageops::crop_imm(source, x, y, side, side).to_image(),
        side_out,
        side_out,
        filter,
    )
}

fn encode_gif(frames: &[(RgbaImage, image::Delay)]) -> anyhow::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(&mut bytes, 10);
        encoder.set_repeat(image::codecs::gif::Repeat::Infinite)?;
        encoder.encode_frames(
            frames
                .iter()
                .map(|(image, delay)| image::Frame::from_parts(image.clone(), 0, 0, *delay)),
        )?;
    }
    Ok(bytes)
}

impl SealScreenApp {
    pub(crate) fn open_profile(&mut self) {
        self.drop_profile_drafts();
        self.password.clear();
        let user = self.user.as_ref().unwrap();
        self.profile_name = user.display_name.clone();
        self.profile_color = user
            .name_color
            .map(|c| format!("#{c:06X}"))
            .unwrap_or_default();
        self.profile_bio = user.bio.clone();
        self.profile_decoration = user.decoration.clone();
        self.profile_nameplate = user.nameplate.clone();
        self.profile_theme = user.profile_theme.clone();
        self.profile_font = user.name_font.clone();
        self.profile_gif_link.clear();
        self.profile_gif_loading = false;
        self.profile_banner_color = user
            .banner_color
            .map(|c| format!("#{c:06X}"))
            .unwrap_or_default();
        self.profile_banner_source = None;
        self.profile_banner_preview = self.banner_for(&user.id, user.banner_version);
        self.profile_banner_changed = false;
        self.profile_banner_link.clear();
        self.profile_banner_loading = false;
        self.profile_preview = self.avatar_for(&user.id);
        self.profile_preview_owned = false;
        self.profile_source = None;
        self.profile_avatar_changed = false;
        self.profile_crop_zoom = 1.0;
        self.profile_crop_x = 0.0;
        self.profile_crop_y = 0.0;
        self.profile_error = None;
        self.profile_open = true;
        self.profile_card = None;
        self.settings_open = false;
        self.share_open = false;
        self.open_profile_tab(ProfileTab::Identity);
    }

    pub(crate) fn open_profile_tab(&mut self, tab: ProfileTab) {
        self.profile_tab = tab;
        self.profile_dragging = false;
        self.set_field(tab.field());
    }

    pub(crate) fn close_profile(&mut self) {
        self.profile_open = false;
        self.profile_dragging = false;
        if self.profile_preview_owned
            && let Some(preview) = self.profile_preview.take()
        {
            self.stale_images.push(preview);
        }
        self.profile_preview_owned = false;
        self.password.clear();
        self.set_field(self.idle_field());
    }

    /// Frees what the editor built: the pictures being framed and their previews. Called
    /// once it has faded out (after a save too, which closes it without `close_profile`),
    /// and before it opens again.
    pub(crate) fn drop_profile_drafts(&mut self) {
        self.profile_source = None;
        self.profile_banner_source = None;
        // Only previews built here are freed; the saved ones still show elsewhere.
        if let Some(preview) = self.profile_preview.take().filter(|_| self.profile_preview_owned) {
            self.stale_images.push(preview);
        }
        self.profile_preview_owned = false;
        if let Some(preview) = self.profile_banner_preview.take().filter(|_| self.profile_banner_changed) {
            self.stale_images.push(preview);
        }
        self.profile_banner_changed = false;
    }

    pub(crate) fn choose_profile_avatar(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Escolher foto ou GIF".into()),
        });
        let tx = self.tx.clone();
        cx.spawn(async move |_, _| {
            if let Ok(Ok(Some(paths))) = picker.await {
                let path = paths[0].clone();
                // Decoding a large GIF takes a moment; keep it off the UI thread.
                thread::spawn(move || {
                    let result = std::fs::read(&path)
                        .map_err(anyhow::Error::from)
                        .and_then(|bytes| AvatarSource::decode(&bytes))
                        .map_err(|error| format!("Não foi possível abrir a imagem: {error}"));
                    let _ = tx.send(Message::AvatarLoaded(result));
                });
            }
        })
        .detach();
    }

    /// Resolves the Tenor/GIF link typed in the editor in the background.
    pub(crate) fn fetch_profile_gif(&mut self) {
        let link = self.profile_gif_link.trim().to_string();
        if link.is_empty() || self.profile_gif_loading {
            return;
        }
        self.profile_gif_loading = true;
        self.profile_error = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = sealscreen_cloud::media::fetch_gif(&link)
                .and_then(|bytes| AvatarSource::decode(&bytes))
                .map_err(|error| format!("{error:#}"));
            let _ = tx.send(Message::AvatarLoaded(result));
        });
    }

    pub(crate) fn set_profile_source(&mut self, source: AvatarSource) {
        self.profile_source = Some(source);
        self.profile_avatar_changed = true;
        self.profile_crop_zoom = 1.0;
        self.profile_crop_x = 0.0;
        self.profile_crop_y = 0.0;
        self.profile_error = None;
        self.refresh_profile_preview(true);
    }

    pub(crate) fn renew_recovery_code(&mut self) {
        if self.loading || self.recovery_pending {
            return;
        }
        self.recovery_pending = true;
        self.profile_error = None;
        let (api, tx, password) = (self.api.clone(), self.tx.clone(), self.password.clone());
        thread::spawn(move || {
            let result = api
                .renew_recovery_code(&password)
                .map_err(|e| e.to_string());
            let _ = tx.send(Message::Recovery(result));
        });
    }

    /// Rebuilds the framed preview. While dragging a GIF only its first frame is
    /// cropped; `full` crops every frame so the preview animates.
    pub(crate) fn refresh_profile_preview(&mut self, full: bool) {
        let Some(source) = &self.profile_source else {
            return;
        };
        let (zoom, x, y) = (self.profile_crop_zoom, self.profile_crop_x, self.profile_crop_y);
        let image = if source.animated() && full {
            assets::render_frames(
                source
                    .frames
                    .iter()
                    .map(|(frame, delay)| {
                        image::Frame::from_parts(
                            crop(frame, zoom, x, y, GIF_SIDE, imageops::FilterType::Triangle),
                            0,
                            0,
                            *delay,
                        )
                    })
                    .collect(),
            )
        } else {
            assets::render_image(crop(
                &source.frames[0].0,
                zoom,
                x,
                y,
                256,
                imageops::FilterType::Triangle,
            ))
        };
        // Only free previews built here; the saved avatar is still shown elsewhere.
        if let Some(old) = self.profile_preview.replace(image)
            && self.profile_preview_owned
        {
            self.stale_images.push(old);
        }
        self.profile_preview_owned = true;
    }

    pub(crate) fn zoom_profile_avatar(&mut self, amount: f32) {
        self.profile_crop_zoom = (self.profile_crop_zoom + amount).clamp(1.0, 3.0);
        self.refresh_profile_preview(true);
    }

    pub(crate) fn pan_profile_avatar(&mut self, dx: f32, dy: f32) {
        self.profile_crop_x = (self.profile_crop_x - dx / 64.0).clamp(-1.0, 1.0);
        self.profile_crop_y = (self.profile_crop_y - dy / 64.0).clamp(-1.0, 1.0);
        self.refresh_profile_preview(false);
    }

    pub(crate) fn save_profile(&mut self) {
        let name = self.profile_name.trim().to_string();
        if !(2..=32).contains(&name.chars().count()) {
            self.profile_error = Some("Use entre 2 e 32 caracteres no nome.".into());
            return;
        }
        if self.loading {
            return;
        }
        let update = sealscreen_cloud::ProfileUpdate {
            display_name: name,
            name_color: crate::ui::settings::parse_color(&self.profile_color).ok(),
            bio: self.profile_bio.split_whitespace().collect::<Vec<_>>().join(" "),
            decoration: self.profile_decoration.clone(),
            profile_theme: self.profile_theme.clone(),
            nameplate: self.profile_nameplate.clone(),
            name_font: self.profile_font.clone().filter(|f| f != "padrao"),
            banner_color: crate::ui::settings::parse_color(&self.profile_banner_color).ok(),
        };
        // None keeps the banner, Some(None) removes it, Some(Some(_)) uploads a new one.
        let banner = self
            .profile_banner_changed
            .then(|| self.profile_banner_source.clone());
        let avatar = self
            .profile_avatar_changed
            .then(|| self.profile_source.clone())
            .flatten()
            .map(|source| (source, self.profile_crop_zoom, self.profile_crop_x, self.profile_crop_y));
        self.loading = true;
        self.profile_error = None;
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = (|| {
                if let Some((source, zoom, x, y)) = avatar {
                    let bytes = if source.animated() {
                        let mut side = GIF_SIDE;
                        loop {
                            let frames: Vec<_> = source
                                .frames
                                .iter()
                                .map(|(frame, delay)| {
                                    (crop(frame, zoom, x, y, side, imageops::FilterType::Triangle), *delay)
                                })
                                .collect();
                            let bytes = encode_gif(&frames)?;
                            if bytes.len() <= GIF_LIMIT {
                                break bytes;
                            }
                            anyhow::ensure!(side > 64, "o GIF continua grande demais mesmo reduzido");
                            side -= 32;
                        }
                    } else {
                        let mut bytes = Vec::new();
                        DynamicImage::ImageRgba8(crop(
                            &source.frames[0].0,
                            zoom,
                            x,
                            y,
                            256,
                            imageops::FilterType::Lanczos3,
                        ))
                        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
                        bytes
                    };
                    api.update_avatar(&bytes)?;
                }
                match banner {
                    Some(Some(source)) => {
                        api.update_banner(&encode_banner(&source)?)?;
                    }
                    Some(None) => api.remove_banner()?,
                    None => {}
                }
                api.update_profile(&update)
            })()
            .map_err(|error| error.to_string());
            let _ = tx.send(Message::Profile(result));
        });
    }

    fn draft_profile(&self) -> ProfileInfo {
        let user = self.user.as_ref().unwrap();
        ProfileInfo {
            banner: self.profile_banner_preview.clone(),
            banner_color: crate::ui::settings::parse_color(&self.profile_banner_color).ok(),
            display_name: if self.profile_name.trim().is_empty() {
                user.display_name.clone()
            } else {
                self.profile_name.trim().to_string()
            },
            username: user.username.clone(),
            name_color: crate::ui::settings::parse_color(&self.profile_color).ok(),
            font: self.profile_font.clone(),
            decoration: self.profile_decoration.clone(),
            theme: self.profile_theme.clone(),
            bio: self.profile_bio.trim().to_string(),
            avatar: self.profile_preview.clone(),
            role: None,
            roles: Vec::new(),
            status: Some(("Online".into(), self.palette().green)),
        }
    }

    fn photo_editor(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let can_frame = self.profile_source.is_some();
        let animated = self.profile_source.as_ref().is_some_and(AvatarSource::animated);
        let t = self.start_time.elapsed().as_secs_f32();
        let crop_box = div()
            .id("profile-crop")
            .flex_shrink_0()
            // The ring sits outside the photo so it never overlaps (or leaks past) it.
            .p(px(3.))
            .rounded_full()
            .border_2()
            .border_color(with_alpha(p.accent, 0.8))
            .shadow(glow(p.accent, 0.3, 20.))
            .when(can_frame, |d| d.cursor_grab())
            .child(avatar(self.profile_preview.clone(), 112.))
            .when(can_frame, |d| {
                d.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &gpui::MouseDownEvent, _, _| {
                        this.profile_dragging = true;
                        this.profile_drag_x = f32::from(event.position.x);
                        this.profile_drag_y = f32::from(event.position.y);
                    }),
                )
            });
        let zoom_button = |id: &'static str, glyph: &'static str, amount: f32| {
            div()
                .id(id)
                .size(px(30.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .bg(gpui::rgba(p.glass_elevated))
                .border_1()
                .border_color(gpui::rgba(p.glass_border))
                .hover(move |s| s.bg(p.hover()))
                .child(icon(glyph, 11.))
                .on_click(cx.listener(move |this, _, _, _| this.zoom_profile_avatar(amount)))
        };
        div()
            .flex()
            .gap_4()
            .items_center()
            .child(crop_box)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.muted))
                            .child(if can_frame {
                                if animated {
                                    "GIF animado. Arraste para enquadrar; a animação volta ao soltar."
                                } else {
                                    "Arraste a foto para escolher o enquadramento."
                                }
                            } else {
                                "JPG, PNG, WebP ou GIF animado. A foto final é circular."
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                btn("choose-profile-photo", Some(icons::UPLOAD), "Escolher arquivo", p, Tone::Secondary)
                                    .h(px(32.))
                                    .on_click(cx.listener(|this, _, _, cx| this.choose_profile_avatar(cx))),
                            )
                            .when(can_frame, |d| {
                                d.child(zoom_button("profile-zoom-out", "\u{E738}", -0.25))
                                    .child(
                                        div()
                                            .w(px(44.))
                                            .text_center()
                                            .text_size(ts(FONT_SM))
                                            .text_color(rgb(p.muted))
                                            .child(format!("{:.0}%", self.profile_crop_zoom * 100.)),
                                    )
                                    .child(zoom_button("profile-zoom-in", icons::ADD, 0.25))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap_2()
                            .child(div().flex_1().min_w(px(0.)).child(self.field_input(
                                "profile-gif-link",
                                Field::GifLink,
                                "",
                                false,
                                p,
                                cx,
                            )))
                            .child(if self.profile_gif_loading {
                                btn("use-gif", None, "", p, Tone::Secondary)
                                    .w(px(90.))
                                    .h(px(38.))
                                    .child(loading_dots(t, p.accent))
                            } else {
                                btn("use-gif", Some(icons::DOWNLOAD), "Usar GIF", p, Tone::Secondary)
                                    .h(px(38.))
                                    .tooltip(tip("Links do Tenor, do Klipy (endereço da imagem) ou de qualquer .gif", p))
                                    .on_click(cx.listener(|this, _, _, _| this.fetch_profile_gif()))
                            })
                            .child(
                                btn("klipy-gif", Some(icons::SEARCH), "Buscar no Klipy", p, Tone::Secondary)
                                    .h(px(38.))
                                    .on_click(cx.listener(|this, _, _, _| {
                                        this.open_profile_gif_picker(crate::ui::chat::GifFor::Avatar)
                                    })),
                            ),
                    ),
            )
    }

    fn font_picker(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let sample = if self.profile_name.trim().is_empty() {
            "Seu nome".to_string()
        } else {
            self.profile_name.trim().to_string()
        };
        let current = self.profile_font.as_deref().unwrap_or("padrao");
        div().flex_shrink_0().grid().grid_cols(3).gap_2().children(NAME_FONTS.iter().map(|(id, label, _, _)| {
            let on = *id == current;
            let id = *id;
            div()
                .id(SharedString::from(format!("font-{id}")))
                .h(px(58.))
                .px_2()
                .flex()
                .flex_col()
                .justify_center()
                .rounded(rad(10.))
                .cursor_pointer()
                .overflow_hidden()
                .bg(if on { p.active() } else { gpui::rgba(p.glass_elevated) })
                .border_1()
                .border_color(if on {
                    with_alpha(p.accent, 0.8)
                } else {
                    gpui::rgba(p.glass_border)
                })
                .hover(move |s| s.border_color(p.hover_border()))
                .child(
                    styled_name(sample.clone(), Some(id), 15.)
                        .truncate()
                        .text_color(rgb(p.text)),
                )
                .child(
                    div()
                        .text_size(ts(10.))
                        .text_color(rgb(if on { p.accent } else { p.muted }))
                        .child(*label),
                )
                .on_click(cx.listener(move |this, _, _, _| {
                    this.profile_font = (id != "padrao").then(|| id.to_string());
                }))
        }))
    }

    fn color_row(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let current = crate::ui::settings::parse_color(&self.profile_color).ok();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(7.))
            .children(crate::ui::theme::ACCENT_SWATCHES.into_iter().enumerate().map(|(i, color)| {
                let on = current == Some(color);
                div()
                    .id(SharedString::from(format!("name-color-{i}")))
                    .size(px(26.))
                    .rounded_full()
                    .bg(rgb(color))
                    .border_2()
                    .border_color(if on { rgb(p.text) } else { gpui::rgba(0) })
                    .when(on, |d| d.shadow(glow(color, 0.6, 10.)))
                    .hover(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.profile_color = format!("#{color:06X}");
                    }))
            }))
            .child(
                color_wheel("name-color-wheel", 26., current.filter(|c| {
                    !crate::ui::theme::ACCENT_SWATCHES.contains(c)
                }), p)
                .tooltip(tip("Escolher qualquer cor", p))
                .on_click(cx.listener(|this, _, _, _| this.open_picker(PickerTarget::ProfileName))),
            )
            .child(
                btn("reset-name-color", Some(icons::REFRESH), "Padrão", p, Tone::Ghost)
                    .h(px(28.))
                    .on_click(cx.listener(|this, _, _, _| this.profile_color.clear())),
            )
    }

    fn decoration_picker(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.start_time.elapsed().as_secs_f32();
        let current = self.profile_decoration.as_deref();
        let tile = |id: Option<&'static str>, label: &'static str| {
            let on = current == id;
            div()
                .id(SharedString::from(format!("decoration-{}", id.unwrap_or("none"))))
                .py_3()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .rounded(rad(12.))
                .cursor_pointer()
                .bg(if on { p.active() } else { gpui::rgba(p.glass_elevated) })
                .border_1()
                .border_color(if on {
                    with_alpha(p.accent, 0.8)
                } else {
                    gpui::rgba(p.glass_border)
                })
                .hover(move |s| s.border_color(p.hover_border()))
                .child(
                    div()
                        .size(px(60.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(decorated_avatar(self.profile_preview.clone(), 42., id, t)),
                )
                .child(
                    div()
                        .text_size(ts(10.5))
                        .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                        .text_color(rgb(if on { p.text } else { p.muted }))
                        .child(label),
                )
                .on_click(cx.listener(move |this, _, _, _| {
                    this.profile_decoration = id.map(str::to_string);
                }))
        };
        div()
            .grid()
            .grid_cols(4)
            .gap_2()
            .child(tile(None, "Nenhuma"))
            .children(DECORATIONS.iter().map(|(id, label)| tile(Some(id), label)))
    }

    /// A list row as others see it: avatar, name and the nameplate behind them.
    fn nameplate_row(&self, id: Option<&str>, draft: &ProfileInfo, p: Palette, t: f32) -> gpui::Div {
        let name_color = draft
            .name_color
            .map(|c| crate::ui::theme::readable_name(c, p.panel))
            .unwrap_or(p.text);
        div()
            .relative()
            .h(px(50.))
            .flex_shrink_0()
            .px(px(10.))
            .rounded(rad(10.))
            .bg(gpui::rgba(p.glass_elevated))
            .flex()
            .items_center()
            .gap(px(10.))
            .children(crate::ui::nameplates::nameplate(id, 10., t))
            .child(decorated_avatar(draft.avatar.clone(), 32., draft.decoration.as_deref(), t))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        styled_name(draft.display_name.clone(), draft.font.as_deref(), 14.)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(name_color))
                            .truncate(),
                    )
                    .child(
                        div()
                            .text_size(ts(11.))
                            .text_color(rgb(p.muted))
                            .child("Online"),
                    ),
            )
    }

    /// Profile themes as small cards wearing your photo and name. Picking one also puts
    /// on its nameplate and border, and drops a plain banner color so its scene shows.
    fn theme_picker(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        use crate::ui::profile_themes::{ProfileTheme, THEMES};
        let t = self.start_time.elapsed().as_secs_f32();
        let draft = self.draft_profile();
        let current = self.profile_theme.as_deref();
        let tile = |theme: Option<&'static ProfileTheme>| {
            let id = theme.map(|theme| theme.id);
            let on = current == id;
            let tp = theme.map_or(p, |theme| theme.palette(p));
            let (banner_h, avatar_size) = (54., 40.);
            let name_color = draft
                .name_color
                .map(|c| crate::ui::theme::readable_name(c, tp.panel))
                .unwrap_or(tp.text);
            let banner = match theme {
                Some(theme) => theme.banner(banner_h, f32::from(rad(11.)), t),
                None => crate::ui::profile_card::plain_banner(draft.banner.as_ref(), draft.banner_color, p, banner_h, 11.),
            };
            let card = div()
                .relative()
                .h(px(132.))
                .rounded(rad(12.))
                .border_1()
                .map(|d| match theme {
                    Some(theme) => d
                        .bg(gpui::linear_gradient(
                            180.,
                            gpui::linear_color_stop(rgb(theme.top), 0.),
                            gpui::linear_color_stop(rgb(theme.bottom), 1.),
                        ))
                        .border_color(with_alpha(theme.accent, 0.4))
                        .child(theme.ambience(f32::from(rad(12.)), t)),
                    None => d.bg(rgb(p.panel)).border_color(gpui::rgba(p.glass_border)),
                })
                // Pinned by its edges: a percentage width inside the grid resolved too narrow
                // (even zero) in wide windows.
                .child(div().absolute().top_0().left_0().right_0().child(banner))
                .child(
                    div()
                        .absolute()
                        .top(px(banner_h - avatar_size / 2. - 4.))
                        .left(px(10.))
                        .p(px(4.))
                        .rounded_full()
                        .bg(rgb(theme.map_or(p.panel, |theme| theme.at(0.4))))
                        .child(decorated_avatar(
                            draft.avatar.clone(),
                            avatar_size,
                            theme.map(|theme| theme.decoration).or(if id.is_none() { draft.decoration.as_deref() } else { None }),
                            t,
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(12.))
                        .right(px(10.))
                        .bottom(px(10.))
                        .child(
                            styled_name(draft.display_name.clone(), draft.font.as_deref(), 14.)
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(name_color))
                                .truncate(),
                        )
                        .child(
                            div()
                                .text_size(ts(10.5))
                                .text_color(rgb(tp.muted))
                                .truncate()
                                .child(format!("@{}", draft.username)),
                        ),
                );
            div()
                .id(SharedString::from(format!("theme-{}", id.unwrap_or("none"))))
                .flex_shrink_0()
                .p(px(5.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .rounded(rad(15.))
                .cursor_pointer()
                .bg(if on { p.active() } else { gpui::rgba(0) })
                .border_1()
                .border_color(if on { with_alpha(p.accent, 0.8) } else { gpui::rgba(0) })
                .hover(move |s| s.border_color(p.hover_border()))
                .child(card)
                .child(
                    div()
                        .px(px(4.))
                        .pb(px(2.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .when_some(theme, |d, theme| {
                            d.child(div().size(px(8.)).rounded_full().bg(rgb(theme.accent)))
                        })
                        .child(
                            div()
                                .text_size(ts(FONT_SM))
                                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                .text_color(rgb(if on { p.text } else { p.muted }))
                                .child(theme.map_or("Nenhum", |theme| theme.name)),
                        ),
                )
                .on_click(cx.listener(move |this, _, _, _| {
                    this.profile_theme = id.map(str::to_string);
                    if let Some(theme) = theme {
                        this.profile_nameplate = Some(theme.nameplate.to_string());
                        this.profile_decoration = Some(theme.decoration.to_string());
                        if this.profile_banner_preview.is_none() {
                            this.profile_banner_color.clear();
                        }
                    }
                }))
        };
        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_size(ts(FONT_SM + 0.5))
                    .text_color(rgb(p.muted))
                    .child("O tema pinta o seu cartão e já coloca a placa de nome e a borda que combinam. Dá para trocar cada uma depois nas outras páginas."),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .grid()
                    .grid_cols(2)
                    .gap_2()
                    .child(tile(None))
                    .children(THEMES.iter().map(|theme| tile(Some(theme)))),
            )
    }

    fn nameplate_picker(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.start_time.elapsed().as_secs_f32();
        let draft = self.draft_profile();
        let current = self.profile_nameplate.as_deref();
        let tile = |id: Option<&'static str>, label: &'static str| {
            let on = current == id;
            div()
                .id(SharedString::from(format!("nameplate-{}", id.unwrap_or("none"))))
                .flex_shrink_0()
                .p(px(6.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .rounded(rad(12.))
                .cursor_pointer()
                .bg(if on { p.active() } else { gpui::rgba(0) })
                .border_1()
                .border_color(if on {
                    with_alpha(p.accent, 0.8)
                } else {
                    gpui::rgba(p.glass_border)
                })
                .hover(move |s| s.border_color(p.hover_border()))
                .child(self.nameplate_row(id, &draft, p, t))
                .child(
                    div()
                        .px(px(4.))
                        .text_size(ts(FONT_SM))
                        .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                        .text_color(rgb(if on { p.text } else { p.muted }))
                        .child(label),
                )
                .on_click(cx.listener(move |this, _, _, _| {
                    this.profile_nameplate = id.map(str::to_string);
                }))
        };
        div()
            .flex_shrink_0()
            .grid()
            .grid_cols(2)
            .gap_3()
            .child(tile(None, "Nenhuma"))
            .children(crate::ui::nameplates::NAMEPLATES.iter().map(|(id, label)| tile(Some(id), label)))
    }

    fn security_editor(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_size(ts(FONT_SM + 0.5)).text_color(rgb(p.muted)).child(format!(
                "Seu usuário de login é @{}. Gere e guarde um código para recuperar sua conta. Gerar outro invalida o anterior.",
                self.user.as_ref().unwrap().username
            )))
            .child(self.field_input("recovery-password", Field::Password, "SENHA ATUAL", true, p, cx))
            .child(
                div().flex().child(
                    btn(
                        "renew-recovery",
                        Some(icons::KEY),
                        if self.recovery_pending { "Gerando…" } else { "Gerar novo código" },
                        p,
                        Tone::Secondary,
                    )
                    .on_click(cx.listener(|this, _, _, _| this.renew_recovery_code())),
                ),
            )
    }

    pub(crate) fn profile_modal(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        if self.profile_anim <= 0.01 {
            return None;
        }
        let anim = self.profile_anim;
        let t = self.start_time.elapsed().as_secs_f32();
        let tab = self.profile_tab;
        let draft = self.draft_profile();
        // The card preview only fits beside the editor in a wide window.
        let wide = self.viewport_w >= 1080.;
        let mut nav = shell::nav("profile-nav", &self.profile_nav, p)
            .child(shell::nav_header(
                "profile-me",
                avatar(self.profile_preview.clone(), 40.),
                draft.display_name.clone(),
                format!("@{}", draft.username),
                p,
            ))
            .child(shell::nav_label("PERFIL", p));
        for id in [
            ProfileTab::Identity,
            ProfileTab::Theme,
            ProfileTab::Avatar,
            ProfileTab::Banner,
            ProfileTab::Nameplate,
            ProfileTab::Security,
        ] {
            let (glyph, name, _) = id.info();
            if id == ProfileTab::Security {
                nav = nav.child(shell::nav_label("CONTA", p));
            }
            nav = nav.child(
                shell::nav_item(format!("profile-tab-{name}"), glyph, name, tab == id, false, p)
                    .when(tab == id, |d| d.child(self.profile_nav.target.cover()))
                    .on_click(cx.listener(move |this, _, _, _| this.open_profile_tab(id))),
            );
        }
        let mut page = div().flex().flex_col().gap_6();
        page = match tab {
            ProfileTab::Identity => page
                .child(
                    self.field_input("profile-name", Field::ProfileName, "NOME DE EXIBIÇÃO", false, p, cx)
                        .flex_shrink_0(),
                )
                .child(
                    shell::block("Fonte do nome", "Como seu nome aparece nos chats e no cartão.", p)
                        .child(self.font_picker(p, cx)),
                )
                .child(shell::rule(p))
                .child(
                    shell::block("Cor do nome", "Ela se ajusta para continuar legível no tema de quem vê.", p)
                        .child(self.color_row(p, cx)),
                )
                .child(shell::rule(p))
                .child(
                    self.field_area("profile-bio", Field::ProfileBio, "SOBRE MIM", 190, p, cx)
                        .flex_shrink_0(),
                ),
            ProfileTab::Avatar => page
                .child(shell::block("Foto do perfil", "", p).child(self.photo_editor(p, cx)))
                .child(shell::rule(p))
                .child(
                    shell::block("Borda do avatar", "Um enfeite animado em volta da sua foto.", p)
                        .child(self.decoration_picker(p, cx)),
                ),
            ProfileTab::Banner => page.child(self.banner_editor(p, cx)),
            ProfileTab::Theme => page.child(self.theme_picker(p, cx)),
            ProfileTab::Nameplate => page.child(self.nameplate_picker(p, cx)),
            ProfileTab::Security => page.child(self.security_editor(p, cx)),
        };
        if let Some(error) = &self.profile_error {
            page = page.child(banner(error.clone(), p));
        }
        let (_, title, description) = tab.info();
        let close = shell::close_button("profile-close", p)
            .on_click(cx.listener(|this, _, _, _| this.close_profile()));
        // Scrolls on its own when the window is too short for the whole card.
        let preview = div()
            .id("profile-preview")
            .w(px(CARD_W))
            .h_full()
            .flex_shrink_0()
            .overflow_y_scroll()
            .pt_2()
            .pb_6()
            .flex()
            .flex_col()
            .gap_2()
            .child(section("PRÉVIA", p).flex_shrink_0())
            .child(card_body(&draft, p, t).flex_shrink_0())
            .child(section("NAS LISTAS", p).mt_2().flex_shrink_0())
            .child(self.nameplate_row(self.profile_nameplate.as_deref(), &draft, p, t))
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(ts(FONT_SM - 0.5))
                    .text_color(rgb(p.muted))
                    .child("É assim que as pessoas veem seu perfil ao clicar em você."),
            );
        let content = div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .flex()
            .flex_col()
            .child(shell::page_header(title, description, None, close, p))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .px(px(36.))
                    .flex()
                    .gap(px(28.))
                    .child(
                        div()
                            .id(SharedString::from(format!("profile-scroll-{}", tab as u8)))
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .overflow_y_scroll()
                            .pt_2()
                            .pb_6()
                            .pr_2()
                            .child(page),
                    )
                    .when(wide, |d| d.child(preview)),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(36.))
                    .py_3()
                    .flex()
                    .items_center()
                    .gap_2()
                    .bg(with_alpha(p.base, 0.35))
                    .border_t_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.muted))
                            .child("As mudanças aparecem para todos depois de salvar."),
                    )
                    .child(
                        btn("cancel-profile", None, "Cancelar", p, Tone::Ghost)
                            .w(px(110.))
                            .on_click(cx.listener(|this, _, _, _| this.close_profile())),
                    )
                    .child(if self.loading {
                        btn("save-profile", None, "", p, Tone::Primary)
                            .w(px(130.))
                            .child(loading_dots(t, 0xFFFFFF))
                    } else {
                        btn("save-profile", Some(icons::CHECK), "Salvar perfil", p, Tone::Primary)
                            .w(px(130.))
                            .on_click(cx.listener(|this, _, _, _| this.save_profile()))
                    }),
            );
        let modal = shell::frame("profile-modal", anim, p).child(nav).child(content);
        Some(
            div()
                .id("profile-modal-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, _| this.close_profile()),
                )
                .bg(shell::scrim_color(anim))
                .child(shell::scrim(anim))
                .flex()
                .items_center()
                .justify_center()
                .child(modal),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gif_round_trip_keeps_frames_and_delays() {
        let frames: Vec<_> = (0..4u8)
            .map(|i| {
                (
                    RgbaImage::from_pixel(40, 30, image::Rgba([i * 60, 0, 255 - i * 60, 255])),
                    image::Delay::from_numer_denom_ms(80, 1),
                )
            })
            .collect();
        let bytes = encode_gif(&frames).unwrap();
        let source = AvatarSource::decode(&bytes).unwrap();
        assert!(source.animated());
        assert_eq!(source.frames.len(), 4);
        let cropped = crop(&source.frames[0].0, 1., 0., 0., 32, imageops::FilterType::Triangle);
        assert_eq!(cropped.dimensions(), (32, 32));
    }

    #[test]
    fn banners_are_cropped_to_the_card_shape() {
        for (w, h) in [(100, 400), (1000, 100), (640, 192), (3, 3)] {
            let banner = banner_crop(&RgbaImage::new(w, h), BANNER_W, imageops::FilterType::Triangle);
            assert_eq!(banner.dimensions(), (BANNER_W, BANNER_H), "{w}x{h}");
        }
        let frames: Vec<_> = (0..6)
            .map(|_| (RgbaImage::new(500, 300), image::Delay::from_numer_denom_ms(50, 1)))
            .collect();
        let gif = encode_banner(&AvatarSource { frames }).unwrap();
        assert!(gif.starts_with(b"GIF89a"));
    }

    #[test]
    fn long_gifs_are_decimated_without_losing_time() {
        let frames: Vec<_> = (0..200)
            .map(|_| (RgbaImage::new(8, 8), image::Delay::from_numer_denom_ms(40, 1)))
            .collect();
        let source = AvatarSource::decode(&encode_gif(&frames).unwrap()).unwrap();
        assert!(source.frames.len() <= MAX_FRAMES);
        let total: u32 = source
            .frames
            .iter()
            .map(|(_, d)| d.numer_denom_ms().0)
            .sum();
        assert!((7_900..=8_100).contains(&total), "duração total {total} ms");
    }
}

/// Banner size on the card is 320×96; stills are stored at 2×.
const BANNER_W: u32 = 640;
const BANNER_H: u32 = 192;

/// Center-crops to the banner's 10:3 shape and scales to `width`.
fn banner_crop(source: &RgbaImage, width: u32, filter: imageops::FilterType) -> RgbaImage {
    let (w, h) = source.dimensions();
    let ratio = BANNER_W as f32 / BANNER_H as f32;
    let (cw, ch) = if w as f32 / h as f32 > ratio {
        (((h as f32 * ratio) as u32).clamp(1, w), h)
    } else {
        (w, ((w as f32 / ratio) as u32).clamp(1, h))
    };
    let cropped = imageops::crop_imm(source, (w - cw) / 2, (h - ch) / 2, cw, ch).to_image();
    let height = ((width as f32 / ratio) as u32).max(1);
    imageops::resize(&cropped, width, height, filter)
}

/// Banner file to upload: PNG for stills, GIF (at card size) when animated.
fn encode_banner(source: &AvatarSource) -> anyhow::Result<Vec<u8>> {
    if !source.animated() {
        let mut bytes = Vec::new();
        DynamicImage::ImageRgba8(banner_crop(
            &source.frames[0].0,
            BANNER_W,
            imageops::FilterType::Lanczos3,
        ))
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
        return Ok(bytes);
    }
    let mut step = 1;
    loop {
        let frames: Vec<_> = source
            .frames
            .chunks(step)
            .map(|chunk| {
                let delay: u32 = chunk.iter().map(|(_, d)| d.numer_denom_ms().0).sum();
                (
                    banner_crop(&chunk[0].0, BANNER_W / 2, imageops::FilterType::Triangle),
                    image::Delay::from_numer_denom_ms(delay, 1),
                )
            })
            .collect();
        let bytes = encode_gif(&frames)?;
        if bytes.len() <= GIF_LIMIT {
            return Ok(bytes);
        }
        anyhow::ensure!(frames.len() > 8, "o GIF do banner continua grande demais");
        step += 1;
    }
}

impl SealScreenApp {
    pub(crate) fn set_banner_source(&mut self, source: AvatarSource) {
        let preview = if source.animated() {
            assets::render_frames(
                source
                    .frames
                    .iter()
                    .map(|(frame, delay)| {
                        image::Frame::from_parts(
                            banner_crop(frame, BANNER_W / 2, imageops::FilterType::Triangle),
                            0,
                            0,
                            *delay,
                        )
                    })
                    .collect(),
            )
        } else {
            assets::render_image(banner_crop(
                &source.frames[0].0,
                BANNER_W,
                imageops::FilterType::Triangle,
            ))
        };
        self.replace_banner_preview(Some(preview));
        self.profile_banner_source = Some(source);
    }

    /// Swaps the draft banner, freeing the previous one if the editor built it.
    fn replace_banner_preview(&mut self, preview: Option<Arc<gpui::RenderImage>>) {
        let old = std::mem::replace(&mut self.profile_banner_preview, preview);
        if self.profile_banner_changed
            && let Some(old) = old
        {
            self.stale_images.push(old);
        }
        self.profile_banner_changed = true;
    }

    pub(crate) fn remove_banner_draft(&mut self) {
        self.replace_banner_preview(None);
        self.profile_banner_source = None;
        self.profile_banner_color.clear();
    }

    pub(crate) fn choose_banner(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Escolher banner".into()),
        });
        let tx = self.tx.clone();
        cx.spawn(async move |_, _| {
            if let Ok(Ok(Some(paths))) = picker.await {
                let path = paths[0].clone();
                thread::spawn(move || {
                    let result = std::fs::read(&path)
                        .map_err(anyhow::Error::from)
                        .and_then(|bytes| AvatarSource::decode(&bytes))
                        .map_err(|error| format!("Não foi possível abrir a imagem: {error}"));
                    let _ = tx.send(Message::BannerLoaded(result));
                });
            }
        })
        .detach();
    }

    /// Sets the avatar's or the banner's GIF from one picked in the Klipy search.
    pub(crate) fn use_profile_gif(&mut self, url: String, target: crate::ui::chat::GifFor) {
        let banner = target == crate::ui::chat::GifFor::Banner;
        let loading = if banner { &mut self.profile_banner_loading } else { &mut self.profile_gif_loading };
        if *loading {
            return;
        }
        *loading = true;
        self.profile_error = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = sealscreen_cloud::media::fetch_gif(&url)
                .and_then(|bytes| AvatarSource::decode(&bytes))
                .map_err(|error| format!("{error:#}"));
            let _ = tx.send(if banner { Message::BannerLoaded(result) } else { Message::AvatarLoaded(result) });
        });
    }

    pub(crate) fn fetch_banner_gif(&mut self) {
        let link = self.profile_banner_link.trim().to_string();
        if link.is_empty() || self.profile_banner_loading {
            return;
        }
        self.profile_banner_loading = true;
        self.profile_error = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = sealscreen_cloud::media::fetch_gif(&link)
                .and_then(|bytes| AvatarSource::decode(&bytes))
                .map_err(|error| format!("{error:#}"));
            let _ = tx.send(Message::BannerLoaded(result));
        });
    }

    fn banner_editor(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.start_time.elapsed().as_secs_f32();
        let draft = self.draft_profile();
        let current = crate::ui::settings::parse_color(&self.profile_banner_color).ok();
        let has_banner = draft.banner.is_some() || draft.banner_color.is_some();
        let swatches = crate::ui::theme::ACCENT_SWATCHES;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .w(px(CARD_W))
                    .rounded(rad(16.))
                    .child(crate::ui::profile_card::banner(&draft, p)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        btn("choose-banner", Some(icons::UPLOAD), "Imagem ou GIF", p, Tone::Secondary)
                            .h(px(30.))
                            .on_click(cx.listener(|this, _, _, cx| this.choose_banner(cx))),
                    )
                    .children(swatches.into_iter().enumerate().map(|(i, color)| {
                        let on = draft.banner.is_none() && current == Some(color);
                        div()
                            .id(SharedString::from(format!("banner-color-{i}")))
                            .size(px(22.))
                            .rounded_full()
                            .bg(rgb(color))
                            .border_2()
                            .border_color(if on { rgb(p.text) } else { gpui::rgba(0) })
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.85))
                            .on_click(cx.listener(move |this, _, _, _| {
                                if this.profile_banner_preview.is_some() {
                                    this.remove_banner_draft();
                                }
                                this.profile_banner_color = format!("#{color:06X}");
                            }))
                    }))
                    .child(
                        color_wheel(
                            "banner-color-wheel",
                            22.,
                            current.filter(|c| draft.banner.is_none() && !swatches.contains(c)),
                            p,
                        )
                        .tooltip(tip("Qualquer cor", p))
                        .on_click(cx.listener(|this, _, _, _| {
                            if this.profile_banner_preview.is_some() {
                                this.remove_banner_draft();
                            }
                            this.open_picker(PickerTarget::ProfileBanner)
                        })),
                    )
                    .when(has_banner, |d| {
                        d.child(
                            btn("remove-banner", Some(icons::DELETE), "Remover", p, Tone::Ghost)
                                .h(px(30.))
                                .on_click(cx.listener(|this, _, _, _| this.remove_banner_draft())),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap_2()
                    .child(div().flex_1().min_w(px(0.)).child(self.field_input(
                        "banner-link",
                        Field::BannerLink,
                        "",
                        false,
                        p,
                        cx,
                    )))
                    .child(if self.profile_banner_loading {
                        btn("use-banner-gif", None, "", p, Tone::Secondary)
                            .w(px(90.))
                            .h(px(38.))
                            .child(loading_dots(t, p.accent))
                    } else {
                        btn("use-banner-gif", Some(icons::DOWNLOAD), "Usar GIF", p, Tone::Secondary)
                            .h(px(38.))
                            .on_click(cx.listener(|this, _, _, _| this.fetch_banner_gif()))
                    })
                    .child(
                        btn("klipy-banner-gif", Some(icons::SEARCH), "Buscar no Klipy", p, Tone::Secondary)
                            .h(px(38.))
                            .on_click(cx.listener(|this, _, _, _| {
                                this.open_profile_gif_picker(crate::ui::chat::GifFor::Banner)
                            })),
                    ),
            )
    }
}
