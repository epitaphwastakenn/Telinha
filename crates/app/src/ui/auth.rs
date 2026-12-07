use crate::ui::anim::{ease_out_cubic, pulse};
use crate::ui::icons::{self, icon};
use crate::ui::theme::{FONT, FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::widgets::{Tone, brand, btn, elevation, glow, loading_dots, segmented};
use crate::{AuthMode, Field, SealScreenApp};
use gpui::{Context, FontWeight, div, prelude::*, px, rgb};

impl SealScreenApp {
    fn switch_auth(&mut self, mode: AuthMode) {
        if self.loading || self.recovery_pending {
            return;
        }
        self.auth_mode = mode;
        self.error = None;
        self.password.clear();
        self.password_confirm.clear();
        self.recovery_input.clear();
        self.set_field(Field::Username);
    }

    pub(crate) fn recovery_modal(
        &self,
        code: &str,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let code = code.to_owned();
        let username = self
            .user
            .as_ref()
            .map(|u| u.username.clone())
            .unwrap_or_else(|| self.username.trim().to_string());
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(with_alpha(0, 0.7))
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .child(
                div()
                    .w(px(480.))
                    .max_w(gpui::relative(1.))
                    .p_6()
                    .rounded(rad(18.))
                    .bg(rgb(p.panel))
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .shadow(elevation(1.2))
                    .text_color(rgb(p.text))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .size(px(48.))
                            .rounded(rad(14.))
                            .bg(with_alpha(0xF5B942, 0.15))
                            .text_color(rgb(0xF5B942))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon("\u{E8D7}", 22.)),
                    )
                    .child(
                        div()
                            .child(
                                div()
                                    .text_size(ts(20.))
                                    .font_weight(FontWeight::BOLD)
                                    .child("Guarde seu código de recuperação"),
                            )
                            .child(
                                div()
                                    .mt_1()
                                    .text_size(ts(FONT))
                                    .text_color(rgb(p.muted))
                                    .child(format!(
                                        "Ele permite recuperar a conta @{username} sem a senha e só aparece agora. Não compartilhe."
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .p_4()
                            .rounded(rad(12.))
                            .bg(with_alpha(p.base, 0.6))
                            .border_1()
                            .border_color(gpui::rgba(p.glass_border))
                            .font_family("Consolas")
                            .text_size(ts(15.))
                            .text_center()
                            .child(code.clone()),
                    )
                    .child(
                        div()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.muted))
                            .child("Ao usá-lo ou gerar outro, o código anterior deixa de funcionar."),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                btn("copy-recovery", Some(icons::COPY), "Copiar código", p, Tone::Primary)
                                    .flex_1()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            code.clone(),
                                        ));
                                        if this.user.is_some() {
                                            this.toast(
                                                crate::ui::toast::ToastKind::Success,
                                                "Código copiado.",
                                            );
                                        }
                                    })),
                            )
                            .child(
                                btn("saved-recovery", Some(icons::CHECK), "Já guardei", p, Tone::Secondary)
                                    .flex_1()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.recovery_code = None;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }

    pub(crate) fn auth_view(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.start_time.elapsed().as_secs_f32();
        let anim = ease_out_cubic(self.auth_anim);
        let busy = self.loading || self.recovery_pending;
        let (title, subtitle) = match self.auth_mode {
            AuthMode::Login => (
                "Bem-vindo de volta",
                "Entre para ver o que seus amigos estão transmitindo.",
            ),
            AuthMode::Recover => (
                "Recuperar minha conta",
                "Use seu usuário de login (não o nome de exibição) e o código que você guardou.",
            ),
            AuthMode::Register => (
                "Criar conta",
                "Você precisa de um código de convite de um grupo.",
            ),
            AuthMode::Bootstrap => (
                "Criar primeira conta",
                "Configure o administrador do servidor.",
            ),
        };
        let mut form = div()
            .w(px(420.))
            .max_w(gpui::relative(1.))
            .flex_shrink_0()
            .opacity(anim)
            .mt(px((1. - anim) * 24.))
            .flex()
            .flex_col()
            .gap_4()
            .p_6()
            .rounded(rad(20.))
            .bg(gpui::rgba(p.glass_panel))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(1.2))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .pb_1()
                    .child(
                        div()
                            .size(px(64.))
                            .rounded(rad(20.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(with_alpha(p.accent, 0.12))
                            .border_1()
                            .border_color(with_alpha(p.accent, 0.3))
                            .shadow(glow(p.accent, 0.25 + 0.2 * pulse(t, 0.4), 28.))
                            .child(brand(40.)),
                    )
                    .child(
                        div()
                            .mt_1()
                            .text_size(ts(22.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_center()
                            .text_size(ts(FONT))
                            .text_color(rgb(p.muted))
                            .child(subtitle),
                    ),
            );
        if matches!(self.auth_mode, AuthMode::Login | AuthMode::Register) {
            form = form.child(segmented(
                "auth-mode",
                &["Entrar", "Tenho um convite"],
                usize::from(self.auth_mode == AuthMode::Register),
                p,
                cx,
                |this, i| {
                    this.switch_auth(if i == 0 {
                        AuthMode::Login
                    } else {
                        AuthMode::Register
                    })
                },
            ));
        }
        form = form.child(self.field_input("username", Field::Username, "USUÁRIO", false, p, cx));
        if matches!(self.auth_mode, AuthMode::Register | AuthMode::Bootstrap) {
            form = form.child(self.field_input(
                "display",
                Field::DisplayName,
                "NOME DE EXIBIÇÃO",
                false,
                p,
                cx,
            ));
        }
        if self.auth_mode == AuthMode::Recover {
            form = form.child(self.field_input(
                "recovery-code",
                Field::RecoveryCode,
                "CÓDIGO DE RECUPERAÇÃO",
                true,
                p,
                cx,
            ));
        }
        form = form.child(self.field_input(
            "password",
            Field::Password,
            if self.auth_mode == AuthMode::Recover {
                "NOVA SENHA · MÍNIMO 8 CARACTERES"
            } else {
                "SENHA"
            },
            true,
            p,
            cx,
        ));
        if self.auth_mode == AuthMode::Recover {
            form = form.child(self.field_input(
                "password-confirm",
                Field::PasswordConfirm,
                "CONFIRMAR NOVA SENHA",
                true,
                p,
                cx,
            ));
        }
        if matches!(self.auth_mode, AuthMode::Register | AuthMode::Bootstrap) {
            form = form.child(self.field_input(
                "invite",
                Field::Invite,
                if self.auth_mode == AuthMode::Bootstrap {
                    "TOKEN DE BOOTSTRAP"
                } else {
                    "CÓDIGO DE CONVITE"
                },
                true,
                p,
                cx,
            ));
        }
        if let Some(error) = &self.error {
            let positive = error.starts_with("Senha redefinida");
            let color = if positive { p.green } else { p.danger };
            form = form.child(
                div()
                    .px_3()
                    .py(px(10.))
                    .rounded(rad(10.))
                    .flex()
                    .items_start()
                    .gap_2()
                    .bg(with_alpha(color, 0.1))
                    .border_1()
                    .border_color(with_alpha(color, 0.4))
                    .child(
                        div()
                            .mt(px(1.))
                            .text_color(rgb(color))
                            .child(icon(
                                if positive {
                                    icons::SUCCESS
                                } else {
                                    icons::ERROR
                                },
                                13.,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(ts(FONT_SM + 0.5))
                            .text_color(rgb(p.text))
                            .child(error.clone()),
                    ),
            );
        }
        let submit_label = match self.auth_mode {
            AuthMode::Login => "Entrar",
            AuthMode::Recover => "Redefinir senha",
            _ => "Criar conta",
        };
        form = form.child(
            if busy {
                btn("submit", None, "", p, Tone::Primary)
                    .opacity(0.85)
                    .child(loading_dots(t, 0xFFFFFF))
            } else {
                btn("submit", None, submit_label, p, Tone::Primary)
            }
            .h(px(44.))
            .text_size(ts(14.))
            .on_click(cx.listener(|this, _, _, _| this.submit_auth())),
        );
        form = form.child(match self.auth_mode {
            AuthMode::Register => div().into_any_element(),
            AuthMode::Login => btn("forgot-password", None, "Esqueci minha senha", p, Tone::Ghost)
                .h(px(30.))
                .on_click(cx.listener(|this, _, _, _| this.switch_auth(AuthMode::Recover)))
                .into_any_element(),
            _ => btn(
                "back-login",
                Some(icons::BACK),
                "Voltar para o login",
                p,
                Tone::Ghost,
            )
            .h(px(30.))
            .on_click(cx.listener(|this, _, _, _| this.switch_auth(AuthMode::Login)))
            .into_any_element(),
        });
        let drift = pulse(t, 0.05);
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(gpui::linear_gradient(
                        150. + drift * 30.,
                        gpui::linear_color_stop(with_alpha(p.accent, 0.18), 0.),
                        gpui::linear_color_stop(with_alpha(p.accent, 0.), 0.55),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(gpui::linear_gradient(
                        330. - drift * 30.,
                        gpui::linear_color_stop(with_alpha(p.purple, 0.1), 0.),
                        gpui::linear_color_stop(with_alpha(p.purple, 0.), 0.5),
                    )),
            )
            .child(
                div()
                    .id("auth-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .items_center()
                    .p_4()
                    .child(
                        div()
                            .my_auto()
                            .flex_shrink_0()
                            .max_w(gpui::relative(1.))
                            .child(form),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .py_3()
                            .text_size(ts(FONT_SM - 1.))
                            .text_color(rgb(p.muted))
                            .opacity(anim)
                            .child("Sua tela e seus amigos, no mesmo lugar."),
                    ),
            )
    }
}
