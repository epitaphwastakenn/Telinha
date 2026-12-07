use crate::ui::theme::{Palette, rad, ts, with_alpha};
use crate::ui::anim::ease_out_cubic;
use crate::ui::icons::{self, icon};
use crate::ui::widgets::{Tone, banner, btn, elevation, glow, loading_dots, section};
use crate::{AudioShareMode, SealScreenApp};
use crossbeam_channel::bounded;
use gpui::{
    Context, FontWeight, RenderImage, SharedString, div, img, prelude::*, px, relative, rgb,
};
use sealscreen_engine::{
    audio::AudioApplication,
    capture::{self, MonitorInfo},
};
use std::{sync::Arc, thread, time::Duration};

const RES: [&str; 5] = ["360p", "480p", "720p", "1080p", "1440p"];
const RATES: [&str; 3] = ["15 FPS", "30 FPS", "60 FPS"];

pub(crate) enum ShareSourceEvent {
    /// The screens come first (they are quick), the apps playing sound next.
    Monitors(Result<Vec<MonitorInfo>, String>),
    Apps(Vec<AudioApplication>),
    Preview(isize, Result<Arc<RenderImage>, String>),
}

fn screen_preview(handle: isize) -> anyhow::Result<Arc<RenderImage>> {
    let (tx, rx) = bounded(1);
    let session = capture::start(handle, 1, tx, None)?;
    let frame = rx.recv_timeout(Duration::from_secs(3));
    session.stop()?;
    let frame = frame?;
    // Capture and GPUI both use BGRA; thumbnailing preserves the channel order.
    let pixels = image::RgbaImage::from_raw(frame.width, frame.height, frame.data).unwrap();
    let preview = image::imageops::thumbnail(&pixels, 400, 225);
    Ok(Arc::new(RenderImage::new(vec![image::Frame::new(preview)])))
}

fn choice(
    id: &'static str,
    title: &'static str,
    selected: bool,
    p: Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .p_2()
        .h(px(38.))
        .rounded(rad(9.))
        .cursor_pointer()
        .border_1()
        .border_color(if selected {
            rgb(p.accent)
        } else {
            gpui::rgba(p.glass_border)
        })
        .bg(if selected {
            p.active()
        } else {
            gpui::rgba(p.glass_elevated)
        })
        .hover(move |s| s.border_color(p.hover_border()))
        .child(
            div()
                .size(px(16.))
                .flex_shrink_0()
                .rounded_full()
                .border_1()
                .border_color(rgb(if selected { p.accent } else { p.muted }))
                .flex()
                .items_center()
                .justify_center()
                .when(selected, |d| {
                    d.child(div().size(px(8.)).rounded_full().bg(rgb(p.text)))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_size(ts(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}

impl SealScreenApp {
    pub(crate) fn refresh_share_sources(&mut self) {
        // The screens found last time show at once while they are looked up again.
        self.share_sources_loading = self.share_monitors.is_empty();
        self.share_error = None;
        let (tx, rx) = bounded(8);
        // A fresh receiver prevents an older request from replacing newer choices.
        self.share_source_rx = Some(rx);
        let wake = self.tx.clone();
        // Each piece wakes the UI to show it (false once the dialog stopped listening).
        let send = move |event| {
            let sent = tx.send(event).is_ok();
            wake.wake();
            sent
        };
        thread::spawn(move || {
            match capture::list_monitors() {
                Ok(monitors) => {
                    let handles: Vec<_> = monitors.iter().map(|m| m.handle).collect();
                    if !send(ShareSourceEvent::Monitors(Ok(monitors))) {
                        return;
                    }
                    let apps = sealscreen_engine::audio::list_audio_applications().unwrap_or_default();
                    if !send(ShareSourceEvent::Apps(apps)) {
                        return;
                    }
                    for handle in handles {
                        let preview = screen_preview(handle).map_err(|e| format!("{e:#}"));
                        if !send(ShareSourceEvent::Preview(handle, preview)) {
                            break;
                        }
                    }
                }
                Err(error) => {
                    send(ShareSourceEvent::Monitors(Err(format!("{error:#}"))));
                }
            }
        });
    }

    /// Takes the screens, apps and previews looked up for the share dialog. Returns
    /// whether any came.
    pub(crate) fn poll_share_sources(&mut self, window: &mut gpui::Window) -> bool {
        if !self.share_open && self.share_modal_anim == 0. {
            self.share_source_rx = None;
        }
        let Some(rx) = &self.share_source_rx else {
            return false;
        };
        let mut news = false;
        while let Ok(event) = rx.try_recv() {
            news = true;
            match event {
                ShareSourceEvent::Monitors(result) => {
                    self.share_sources_loading = false;
                    match result {
                        Ok(monitors) => {
                            // Previews of screens that are gone.
                            let gone: Vec<_> = self
                                .share_previews
                                .keys()
                                .filter(|handle| !monitors.iter().any(|m| m.handle == **handle))
                                .copied()
                                .collect();
                            for handle in gone {
                                if let Some(Ok(image)) = self.share_previews.remove(&handle) {
                                    let _ = window.drop_image(image);
                                }
                            }
                            if !monitors.iter().any(|m| m.handle == self.share_monitor) {
                                self.share_monitor = monitors
                                    .iter()
                                    .find(|m| m.primary)
                                    .or(monitors.first())
                                    .map(|m| m.handle)
                                    .unwrap_or(0);
                            }
                            self.share_monitors = monitors;
                        }
                        Err(error) => self.share_error = Some(error),
                    }
                }
                ShareSourceEvent::Apps(apps) => {
                    self.share_audio_selected.retain(|name| apps.iter().any(|a| &a.name == name));
                    self.share_audio_apps = apps;
                }
                ShareSourceEvent::Preview(handle, result) => {
                    // A failed new picture keeps the one from before.
                    if result.is_err() && matches!(self.share_previews.get(&handle), Some(Ok(_))) {
                        continue;
                    }
                    if let Some(Ok(old)) = self.share_previews.insert(handle, result) {
                        let _ = window.drop_image(old);
                    }
                }
            }
        }
        news
    }

    fn monitors_ui(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let mut grid = div().grid().grid_cols(2).gap_3();
        for (index, monitor) in self.share_monitors.iter().enumerate() {
            let handle = monitor.handle;
            let selected = handle == self.share_monitor;
            let preview = div()
                .w_full()
                .h(px(96.))
                .rounded(rad(9.))
                .overflow_hidden()
                .bg(rgb(0x000000))
                .flex()
                .items_center()
                .justify_center();
            let preview = match self.share_previews.get(&handle) {
                Some(Ok(image)) => preview.child(
                    img(image.clone())
                        .size_full()
                        .object_fit(gpui::ObjectFit::Contain),
                ),
                Some(Err(_)) => preview.child(
                    div()
                        .p_2()
                        .text_size(ts(12.))
                        .text_color(rgb(0xBBC3D0))
                        .child("Prévia indisponível"),
                ),
                None => preview.child(loading_dots(self.start_time.elapsed().as_secs_f32(), 0xBBC3D0)),
            };
            grid = grid.child(
                div()
                    .id(SharedString::from(format!("screen-{handle}")))
                    .min_w(px(0.))
                    .p(px(10.))
                    .rounded(rad(14.))
                    .border_1()
                    .cursor_pointer()
                    .when(selected, |d| d.shadow(glow(p.accent, 0.25, 16.)))
                    .border_color(if selected {
                        rgb(p.accent)
                    } else {
                        gpui::rgba(p.glass_border)
                    })
                    .bg(if selected {
                        p.active()
                    } else {
                        gpui::rgba(p.glass_elevated)
                    })
                    .hover(move |s| s.border_color(p.hover_border()))
                    .on_click(cx.listener(move |this, _, _, _| this.share_monitor = handle))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .pb_2()
                            .child(
                                div()
                                    .text_size(ts(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format!("Tela {}", index + 1)),
                            )
                            .child(
                                div()
                                    .size(px(20.))
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .border_1()
                                    .border_color(if selected { rgb(p.accent) } else { gpui::rgba(p.glass_border) })
                                    .when(selected, |d| {
                                        d.bg(rgb(p.accent))
                                            .text_color(rgb(crate::ui::theme::readable_name(0xFFFFFF, p.accent)))
                                            .child(icon(icons::CHECK, 9.))
                                    }),
                            ),
                    )
                    .child(preview)
                    .child(
                        div()
                            .mt_2()
                            .text_size(ts(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(monitor.name.clone()),
                    )
                    .child(
                        div()
                            .mt_1()
                            .text_size(ts(11.))
                            .text_color(rgb(p.muted))
                            .child(format!(
                                "{} × {}{}",
                                monitor.width,
                                monitor.height,
                                if monitor.primary { " · Principal" } else { "" }
                            )),
                    ),
            );
        }
        div().child(grid)
    }

    fn video_options(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let resolutions = self.dropdown_sized("res", &RES, self.resolution, 300., p, cx, |this, i| this.resolution = i);
        let rates = self.dropdown_sized("fps", &RATES, self.fps, 300., p, cx, |this, i| this.fps = i);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(section("NITIDEZ", p))
            .child(resolutions)
            .child(div().text_size(ts(12.)).text_color(rgb(p.muted)).child(
                [
                    "Uso mínimo de internet; menos detalhes.",
                    "Mais leve para conexões limitadas.",
                    "Bom equilíbrio entre nitidez e uso de internet.",
                    "Mais detalhes para textos e vídeos.",
                    "Máximo de detalhes; exige mais da conexão.",
                ][self.resolution],
            ))
            .child(section("MOVIMENTO", p).mt_2())
            .child(rates)
            .child(div().text_size(ts(12.)).text_color(rgb(p.muted)).child(
                [
                    "Para apresentações e telas com pouco movimento.",
                    "Boa fluidez para o uso diário.",
                    "Movimento mais suave; usa mais recursos.",
                ][self.fps],
            ))
    }

    fn audio_options(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let mut choices = div().grid().grid_cols(2).gap_2();
        let mut description = "";
        for (mode, id, title, hint) in [
            (
                AudioShareMode::None,
                "audio-none",
                "Sem áudio",
                "Compartilha apenas a imagem da tela.",
            ),
            (
                AudioShareMode::Desktop,
                "audio-desktop",
                "Todos os apps",
                "Inclui novos apps com som. Discord e Telinha ficam de fora.",
            ),
            (
                AudioShareMode::Selected,
                "audio-selected",
                "Escolher apps",
                "Você marca exatamente quais apps terão áudio.",
            ),
            (
                AudioShareMode::AllApps,
                "audio-playing",
                "Tocando agora",
                "Usa a lista de apps tocando no momento da atualização.",
            ),
        ] {
            if self.share_audio_mode == mode {
                description = hint;
            }
            choices = choices.child(
                choice(id, title, self.share_audio_mode == mode, p)
                    .on_click(cx.listener(move |this, _, _, _| this.share_audio_mode = mode)),
            );
        }
        let mut options = div().flex().flex_col().gap_2().child(choices).child(
            div()
                .text_size(ts(12.))
                .text_color(rgb(p.muted))
                .child(description),
        );
        let selected = self.share_audio_mode == AudioShareMode::Selected;
        if selected || self.share_audio_mode == AudioShareMode::AllApps {
            let apps: Vec<_> = self
                .share_audio_apps
                .iter()
                .filter(|app| selected || app.playing)
                .collect();
            let mut list = div()
                .id("audio-app-list")
                .max_h(px(144.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1();
            for app in &apps {
                let key = app.name.clone();
                let on = !selected || self.share_audio_selected.contains(&app.name);
                list = list.child(
                    div()
                        .id(SharedString::from(format!("audio-app-{}", app.name)))
                        .flex_shrink_0()
                        .p_2()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(rad(9.))
                        .bg(if on {
                            p.active()
                        } else {
                            gpui::rgba(p.glass_elevated)
                        })
                        .when(selected, |d| {
                            d.cursor_pointer().hover(move |s| s.bg(p.hover())).on_click(
                                cx.listener(move |this, _, _, _| this.toggle_audio_app(&key)),
                            )
                        })
                        .child(
                            div()
                                .size(px(18.))
                                .flex_shrink_0()
                                .rounded(rad(3.))
                                .border_1()
                                .border_color(rgb(p.muted))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(if on { "✓" } else { "" }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_size(ts(13.))
                                .truncate()
                                .child(app.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(ts(11.))
                                .text_color(rgb(p.muted))
                                .child(if app.playing { "Tocando" } else { "Aberto" }),
                        ),
                );
            }
            options = options
                .child(
                    section(
                        if selected {
                            "MARQUE OS APLICATIVOS"
                        } else {
                            "APLICATIVOS INCLUÍDOS"
                        },
                        p,
                    )
                    .mt_2(),
                )
                .child(list)
                .when(apps.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(ts(12.))
                            .text_color(rgb(p.muted))
                            .child("Nenhum app encontrado. Abra um app e use Atualizar."),
                    )
                })
                .when(selected && self.share_audio_selected.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(ts(12.))
                            .text_color(rgb(p.muted))
                            .child("Selecione pelo menos um app ou escolha Sem áudio."),
                    )
                });
        }
        options
    }

    pub(crate) fn share_modal(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        if self.share_modal_anim <= 0.01 {
            return None;
        }
        let anim = self.share_modal_anim;
        let selected = self
            .share_monitors
            .iter()
            .enumerate()
            .find(|(_, m)| m.handle == self.share_monitor);
        let audio_count = match self.share_audio_mode {
            AudioShareMode::Selected => self
                .share_audio_apps
                .iter()
                .filter(|a| self.share_audio_selected.contains(&a.name))
                .count(),
            AudioShareMode::AllApps => self.share_audio_apps.iter().filter(|a| a.playing).count(),
            _ => 0,
        };
        let audio = match self.share_audio_mode {
            AudioShareMode::None => "Sem áudio".to_string(),
            AudioShareMode::Desktop => "Som dos aplicativos".to_string(),
            _ if audio_count == 0 => "Nenhum app com áudio selecionado".to_string(),
            _ => format!("Áudio de {audio_count} app(s)"),
        };
        let ready = selected.is_some()
            && !self.loading
            && !self.share_sources_loading
            && self.share_error.is_none()
            && (matches!(
                self.share_audio_mode,
                AudioShareMode::None | AudioShareMode::Desktop
            ) || audio_count > 0);
        let mut screens = div()
            .id("share-screens")
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .overflow_y_scroll()
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            .child(section("1 · ESCOLHA UMA TELA", p))
            .child(
                div()
                    .text_size(ts(13.))
                    .text_color(rgb(p.muted))
                    .child("Tudo que aparecer nesta tela será compartilhado."),
            );
        screens = if self.share_sources_loading {
            screens.child(
                div()
                    .py_4()
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_size(ts(13.))
                    .text_color(rgb(p.muted))
                    .child(loading_dots(self.start_time.elapsed().as_secs_f32(), p.accent))
                    .child("Buscando telas e aplicativos"),
            )
        } else if let Some(error) = &self.share_error {
            screens.child(banner(error.clone(), p))
        } else if self.share_monitors.is_empty() {
            screens.child(banner(
                "Nenhuma tela disponível. Conecte um monitor e use Atualizar.",
                p,
            ))
        } else {
            screens
                .child(self.monitors_ui(p, cx))
                .child(div().text_size(ts(12.)).text_color(rgb(p.muted)).child(
                "Prévias locais do momento da atualização. Nada é transmitido antes de iniciar.",
            ))
        };
        if let Some((_, monitor)) = selected {
            if let Some(Err(error)) = self.share_previews.get(&monitor.handle) {
                screens = screens.child(banner(
                    format!("Não foi possível gerar a prévia: {error}"),
                    p,
                ));
            }
        }
        let config = div()
            .id("share-config")
            .w(px(340.))
            .flex_shrink_0()
            .min_h(px(0.))
            .overflow_y_scroll()
            .p_5()
            .border_l_1()
            .border_color(gpui::rgba(p.glass_border))
            .child(section("2 · CONFIGURE A TRANSMISSÃO", p))
            .child(section("ÁUDIO", p).mt_4().mb_2())
            .child(self.audio_options(p, cx))
            .child(self.video_options(p, cx).mt_5());
        let modal = div()
            .id("share-dialog")
            .w(px(850.))
            .max_w(relative(0.96))
            .h(relative(0.94))
            .max_h(px(680.))
            .relative()
            .rounded(rad(18.))
            .overflow_hidden()
            .bg(with_alpha(p.panel, 0.6))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(1.2))
            .child(crate::ui::shell::glass(anim, f32::from(rad(18.))))
            .flex()
            .flex_col()
            .text_color(rgb(p.text))
            .opacity(anim)
            .mt(px((1. - ease_out_cubic(anim)) * 28.))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex_shrink_0()
                    .p_5()
                    .flex()
                    .items_center()
                    .gap_3()
                    .border_b_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .child(
                        div()
                            .size(px(42.))
                            .rounded(rad(12.))
                            .bg(p.hover())
                            .border_1()
                            .border_color(with_alpha(p.accent, 0.3))
                            .text_color(rgb(p.accent))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(icons::SCREEN, 19.)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(ts(20.))
                                    .font_weight(FontWeight::BOLD)
                                    .child("Compartilhar tela"),
                            )
                            .child(
                                div()
                                    .mt_1()
                                    .text_size(ts(13.))
                                    .text_color(rgb(p.muted))
                                    .truncate()
                                    .child(match self.dm_partner() {
                                        Some(friend) => format!(
                                            "Só para {} · ninguém mais pode assistir",
                                            friend.user.display_name
                                        ),
                                        None => format!(
                                            "Para o grupo {}",
                                            self.selected.as_ref().unwrap().name
                                        ),
                                    }),
                            ),
                    )
                    .child(
                        btn(
                            "refresh-share",
                            Some(icons::REFRESH),
                            if self.share_sources_loading {
                                "Atualizando"
                            } else {
                                "Atualizar"
                            },
                            p,
                            Tone::Secondary,
                        )
                        .when(!self.share_sources_loading, |d| {
                            d.on_click(cx.listener(|this, _, _, _| this.refresh_share_sources()))
                        }),
                    )
                    .child(
                        btn("close-share", Some(icons::CLOSE), "", p, Tone::Ghost)
                            .w(px(36.))
                            .px_0()
                            .on_click(cx.listener(|this, _, _, _| this.share_open = false)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .child(screens)
                    .child(config),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .p_4()
                    .flex()
                    .items_center()
                    .gap_3()
                    .border_t_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(ts(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(match selected {
                                        Some((index, monitor)) => format!(
                                            "Tela {} · {} · {} · {}",
                                            index + 1,
                                            monitor.name,
                                            RES[self.resolution],
                                            RATES[self.fps]
                                        ),
                                        None => "Selecione uma tela para continuar".into(),
                                    }),
                            )
                            .child(
                                div()
                                    .mt_1()
                                    .text_size(ts(12.))
                                    .text_color(rgb(p.muted))
                                    .child(audio),
                            ),
                    )
                    .child(
                        btn("cancel-share", None, "Cancelar", p, Tone::Ghost)
                            .on_click(cx.listener(|this, _, _, _| this.share_open = false)),
                    )
                    .child(
                        btn("start-share", Some(icons::SCREEN), "Iniciar transmissão", p, Tone::Primary)
                            .h(px(40.))
                            .px_5()
                            .opacity(if ready { 1. } else { 0.4 })
                            .when(ready, |d| {
                                d.on_click(cx.listener(|this, _, _, _| this.start_share()))
                            }),
                    ),
            );
        Some(
            div()
                .id("share-modal-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .bg(crate::ui::shell::scrim_color(anim))
                .child(crate::ui::shell::scrim(anim))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, _| this.share_open = false),
                )
                .child(modal),
        )
    }
}
