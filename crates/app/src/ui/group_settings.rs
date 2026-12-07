//! Group settings: icon, name and (for the owner) deleting the group, plus the
//! group's roles.

use crate::ui::icons;
use crate::ui::shell;
use crate::ui::theme::{FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::channels::SettingsTab;
use crate::ui::widgets::{Tone, btn, group_avatar};
use crate::{Field, SealScreenApp};
use gpui::{Context, FontWeight, div, prelude::*, px, rgb};

impl SealScreenApp {
    /// Role of the signed-in user in the selected group.
    pub(crate) fn my_role(&self) -> Option<&str> {
        let group = self.selected.as_ref()?;
        group
            .members
            .iter()
            .find(|m| Some(m.id.as_str()) == self.me())
            .map(|m| m.role.as_str())
    }

    pub(crate) fn open_group_settings(&mut self) {
        let Some(group) = &self.selected else { return };
        self.group_rename = group.name.clone();
        self.group_delete_confirm = false;
        self.group_settings_open = true;
        self.group_settings_anim = 0.;
        self.group_settings_tab = SettingsTab::Overview;
        self.role_editor = Default::default();
        self.role_name.clear();
        self.profile_card = None;
        self.set_field(Field::GroupRename);
    }

    pub(crate) fn close_group_settings(&mut self) {
        self.group_settings_open = false;
        self.group_delete_confirm = false;
        self.set_field(self.idle_field());
    }

    fn group_overview(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let group = self.selected.as_ref().unwrap();
        let is_owner = Some(group.owner_id.as_str()) == self.me() || self.my_role() == Some("owner");
        let renamed = self.group_rename.split_whitespace().collect::<Vec<_>>().join(" ");
        let can_rename = !renamed.is_empty() && renamed != group.name;
        let confirm = self.group_delete_confirm;
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                shell::block("Ícone", "PNG, JPG ou WebP. A imagem é cortada em quadrado.", p).child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .child(group_avatar(&group.name, self.group_icon_for(&group.id), 88.))
                        .child(
                            btn("group-icon-upload", Some(icons::UPLOAD), "Enviar ícone", p, Tone::Secondary)
                                .on_click(cx.listener(|this, _, _, cx| this.choose_group_icon(cx))),
                        ),
                ),
            )
            .child(shell::rule(p))
            .child(
                shell::block("Nome", "Aparece na barra de grupos e nos convites.", p).child(
                    div()
                        .flex()
                        .items_end()
                        .gap_2()
                        .child(div().flex_1().min_w(px(0.)).child(self.field_input(
                            "group-rename",
                            Field::GroupRename,
                            "",
                            false,
                            p,
                            cx,
                        )))
                        .child(
                            btn("group-rename-save", Some(icons::CHECK), "Salvar", p, Tone::Primary)
                                .h(px(38.))
                                .opacity(if can_rename { 1. } else { 0.4 })
                                .when(can_rename, |d| {
                                    d.on_click(cx.listener(|this, _, _, _| this.rename_selected_group()))
                                }),
                        ),
                ),
            )
            .when(is_owner, |d| {
                d.child(shell::rule(p)).child(
                    div()
                        .flex_shrink_0()
                        .p_4()
                        .rounded(rad(12.))
                        .border_1()
                        .border_color(with_alpha(p.danger, 0.4))
                        .bg(with_alpha(p.danger, 0.06))
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.danger))
                                        .child("Excluir grupo"),
                                )
                                .child(
                                    div()
                                        .text_size(ts(FONT_SM))
                                        .text_color(rgb(p.muted))
                                        .child(if confirm {
                                            "Tem certeza? Todos perdem o acesso e isso não pode ser desfeito."
                                        } else {
                                            "Remove o grupo para todos os integrantes."
                                        }),
                                ),
                        )
                        .child(
                            btn(
                                "group-delete",
                                Some(icons::DELETE),
                                if confirm { "Excluir definitivamente" } else { "Excluir" },
                                p,
                                if confirm { Tone::Danger } else { Tone::Secondary },
                            )
                            .on_click(cx.listener(|this, _, window, _| {
                                if this.group_delete_confirm {
                                    this.delete_selected_group(window);
                                } else {
                                    this.group_delete_confirm = true;
                                }
                            })),
                        ),
                )
            })
    }

    pub(crate) fn group_settings_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let group = self.selected.as_ref().unwrap();
        let anim = self.group_settings_anim;
        let tab = self.group_settings_tab;
        let members = group.members.len();
        let mut nav = shell::nav("group-settings-nav", &self.group_nav, p)
            .child(shell::nav_header(
                "group-settings-head",
                group_avatar(&group.name, self.group_icon_for(&group.id), 40.),
                group.name.clone(),
                if members == 1 { "1 integrante".to_string() } else { format!("{members} integrantes") },
                p,
            ))
            .child(shell::nav_label("GRUPO", p));
        for (id, glyph, name) in [
            (SettingsTab::Overview, icons::SETTINGS, "Visão geral"),
            (SettingsTab::Roles, icons::PEOPLE, "Cargos"),
        ] {
            nav = nav.child(
                shell::nav_item(format!("group-tab-{name}"), glyph, name, tab == id, false, p)
                    .when(tab == id, |d| d.child(self.group_nav.target.cover()))
                    .on_click(cx.listener(move |this, _, _, _| this.set_settings_tab(id))),
            );
        }
        let (title, description) = match tab {
            SettingsTab::Overview => ("Visão geral", "Ícone e nome do grupo."),
            SettingsTab::Roles => ("Cargos", "Crie cargos e escolha quem fala em cada canal."),
        };
        let page = match tab {
            SettingsTab::Overview => self.group_overview(p, cx),
            SettingsTab::Roles => self.roles_tab(group, p, cx),
        };
        let close = shell::close_button("group-settings-close", p)
            .on_click(cx.listener(|this, _, _, _| this.close_group_settings()));
        let content = div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .flex()
            .flex_col()
            .child(shell::page_header(title, description, None, close, p))
            .child(
                div()
                    .id(if tab == SettingsTab::Roles { "group-scroll-roles" } else { "group-scroll-overview" })
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(px(36.))
                    .pt_2()
                    .pb(px(36.))
                    .child(page),
            );
        let modal = shell::frame("group-settings", anim, p).child(nav).child(content);
        div()
            .id("group-settings-backdrop")
            .absolute()
            .top(px(40.))
            .left_0()
            .right_0()
            .bottom_0()
            .occlude()
            .bg(shell::scrim_color(anim))
            .child(shell::scrim(anim))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, _| this.close_group_settings()),
            )
            .child(modal)
    }
}
