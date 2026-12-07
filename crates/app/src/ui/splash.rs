//! Startup screen shown while a saved session is being restored, so the login
//! form never flashes for users who are already signed in. Nothing of the app is
//! built under it: it is glass over the background (photo, GIF or gradient), like the
//! app's panels, and dissolves into the app once it is ready.

use crate::SealScreenApp;
use crate::ui::anim::{ease_out_cubic, pulse_value};
use crate::ui::theme::{FONT, FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::widgets::{brand, glow};
use gpui::{FontWeight, div, prelude::*, px, rgb};

const TIPS: [&str; 9] = [
    "Ctrl+K busca qualquer grupo em um instante.",
    "Clique duplo em uma transmissão abre a tela cheia.",
    "Arraste as bordas laterais para ajustar a largura dos painéis.",
    "Clique direito numa transmissão ajusta só o volume dela.",
    "Ctrl+Shift+S começa ou para de compartilhar sua tela.",
    "Em Configurações → Interface dá para mudar o tamanho do texto.",
    "Assistir à própria transmissão mostra uma prévia local, sem atraso.",
    "Ctrl+1 a Ctrl+9 pulam direto para seus grupos.",
    "Numa conversa privada, o botão de chat da transmissão deixa a tela ocupar o lugar do chat.",
];

impl SealScreenApp {
    pub(crate) fn splash_view(&self, p: Palette) -> impl IntoElement {
        let t = self.start_time.elapsed().as_secs_f32();
        // Orbiting dots, only while starting up.
        crate::ui::anim::animating();
        let fade = ease_out_cubic(self.splash_anim);
        let tip = TIPS[(self.boot_seed as usize) % TIPS.len()];
        let orbit = 46.;
        let dots = (0..3).map(|i| {
            let angle = t * 3.2 + i as f32 * 0.55;
            let size = 8. - i as f32 * 2.;
            div()
                .absolute()
                .left(px(60. + orbit * angle.cos() - size / 2.))
                .top(px(60. + orbit * angle.sin() - size / 2.))
                .size(px(size))
                .rounded_full()
                .bg(with_alpha(p.accent, 1. - i as f32 * 0.3))
        });
        let slow = t > 6.;
        let update = match &self.update_status {
            crate::updater::Status::Downloading { version, fraction } => {
                Some((format!("ATUALIZANDO PARA V{version}"), *fraction))
            }
            crate::updater::Status::Installing(version) => {
                Some((format!("INSTALANDO V{version}"), 1.))
            }
            _ => None,
        };
        div()
            .id("splash")
            .absolute()
            .top(px(40.))
            .left_0()
            .right_0()
            .bottom_0()
            .occlude()
            .opacity(fade)
            .bg(gpui::rgba(p.glass_base))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(gpui::linear_gradient(
                        180.,
                        gpui::linear_color_stop(with_alpha(p.accent, 0.1), 0.),
                        gpui::linear_color_stop(with_alpha(p.accent, 0.), 0.6),
                    )),
            )
            .child(
                div()
                    .relative()
                    .size(px(120.))
                    .mt(px((1. - fade) * -12.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .children(dots)
                    .child(
                        div()
                            .size(px(72.))
                            .rounded(rad(22.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(with_alpha(p.accent, 0.1))
                            .border_1()
                            .border_color(with_alpha(p.accent, 0.3))
                            .shadow(glow(p.accent, 0.2 + 0.25 * pulse_value(t, 0.7), 30.))
                            .child(brand(44.)),
                    ),
            )
            .when_some(update.clone(), |d, (label, fraction)| {
                d.child(
                    div()
                        .mt_5()
                        .text_size(ts(FONT_SM - 1.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.accent))
                        .child(label),
                )
                .child(
                    div()
                        .mt_3()
                        .w(px(260.))
                        .h(px(6.))
                        .rounded_full()
                        .bg(with_alpha(p.muted, 0.2))
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative(fraction.clamp(0.02, 1.)))
                                .rounded_full()
                                .bg(rgb(p.accent))
                                .shadow(glow(p.accent, 0.5, 8.)),
                        ),
                )
                .child(
                    div()
                        .mt_2()
                        .text_size(ts(FONT_SM))
                        .text_color(rgb(p.muted))
                        .child(format!("{:.0}% · o app reinicia sozinho ao terminar", fraction * 100.)),
                )
            })
            .when(update.is_none(), |d| {
                d.child(
                    div()
                        .mt_5()
                        .text_size(ts(FONT_SM - 1.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.muted))
                        .child(if slow {
                            "AINDA CONECTANDO…"
                        } else {
                            "CARREGANDO"
                        }),
                )
                .child(
                    div()
                        .mt_2()
                        .max_w(px(360.))
                        .text_center()
                        .text_size(ts(FONT))
                        .text_color(rgb(p.text))
                        .child(if slow {
                            "O servidor está demorando para responder. Verifique sua conexão."
                        } else {
                            tip
                        }),
                )
            })
    }
}
