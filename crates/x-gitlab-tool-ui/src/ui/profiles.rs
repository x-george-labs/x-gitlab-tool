// SPDX-License-Identifier: BUSL-1.1
// Copyright (C) 2026 x-george <work.george@outlook.com>
//
// This file is part of x-gitlab-tool.
//
// Use of this software is governed by the Business Source License 1.1
// included in the LICENSE file and at https://mariadb.com/bsl11.
//
// Change Date: 2030-12-13
//
// On the date above, in accordance with the Business Source License,
// use of this software will be governed by the GNU Affero General Public License
// version 3.0 or later.
//
// See LICENSE, LICENSING.md, and LICENSE-COMMERCIAL.md for details.

//! Profile 管理页：Material 3 卡片列表 + 表单 + 新增/编辑/删除。

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    App, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, Window, div, px, rgb,
};

use x_gitlab_tool::config::CloneProtocol;

use crate::app::UiInputs;
use crate::db::{DbError, ProfileDraft};
use crate::state::{AppState, Page};
use crate::ui::components::{
    self, BG_TRACK, DANGER, DANGER_SOFT, ON_PRIMARY_CONTAINER, OUTLINE_VARIANT, PRIMARY,
    PRIMARY_CONTAINER, RADIUS_PILL, SURFACE, SURFACE_CONTAINER, SURFACE_CONTAINER_LOW, TEXT,
    TEXT_SECONDARY,
};

/// Profile 表单数据。
#[derive(Debug, Clone)]
pub struct ProfileForm {
    pub id: Option<i64>,
    pub name: String,
    pub repo_url: String,
    pub auth_key: String,
    pub commit_name: String,
    pub commit_email: String,
    pub clone_protocol: CloneProtocol,
}

pub fn validate_profile_form(form: &ProfileForm) -> Result<ProfileDraft, DbError> {
    let name = form.name.trim();
    if name.is_empty() {
        return Err(DbError::Invalid(crate::tr!("err_profile_name_empty")));
    }
    let repo_url = form.repo_url.trim().trim_end_matches('/');
    if !(repo_url.starts_with("http://") || repo_url.starts_with("https://")) {
        return Err(DbError::Invalid(crate::tr!("err_profile_repo_url_invalid")));
    }
    if form.auth_key.trim().is_empty() {
        return Err(DbError::Invalid(crate::tr!("err_profile_auth_key_empty")));
    }
    let commit_name = form.commit_name.trim();
    if commit_name.is_empty() {
        return Err(DbError::Invalid(crate::tr!(
            "err_profile_commit_name_empty"
        )));
    }
    let commit_email = form.commit_email.trim();
    if commit_email.is_empty() || !commit_email.contains('@') {
        return Err(DbError::Invalid(crate::tr!(
            "err_profile_commit_email_invalid"
        )));
    }
    Ok(ProfileDraft {
        name: name.to_string(),
        repo_url: repo_url.to_string(),
        auth_key: form.auth_key.clone(),
        commit_name: commit_name.to_string(),
        commit_email: commit_email.to_string(),
        clone_protocol: form.clone_protocol,
    })
}

pub fn render(state: &AppState, inputs: &UiInputs, entity: &Entity<AppState>) -> impl IntoElement {
    let mut content = div()
        .flex()
        .flex_col()
        .items_center()
        .gap_3()
        .w_full()
        .pt(px(2.0));

    let add_entity = entity.clone();
    let add_inputs = inputs.clone();
    let add = components::ep_button(
        ElementId::Name("profile-add".into()),
        crate::tr!("btn_new_profile"),
        components::EpButtonKind::Primary,
        true,
        move |_, window, cx| {
            clear_form_inputs(&add_inputs, window, cx);
            add_entity.update(cx, |state, cx| {
                state.form_editing_id = None;
                state.form_protocol = CloneProtocol::Ssh;
                state.profile_error = None;
                state.profile_form_visible = true;
                cx.notify();
            });
        },
    );

    content = content.child(
        div()
            .flex()
            .flex_row()
            .items_end()
            .justify_between()
            .w_full()
            .max_w(px(880.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(back_button(entity))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(20.0))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT))
                                    .child(crate::tr!("profiles_title")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child(crate::tr!("profiles_subtitle")),
                            ),
                    ),
            )
            .child(add),
    );

    content = content.child(list_card(state, inputs, entity));

    if state.profile_form_visible {
        content = content.child(form_card(state, inputs, entity));
    }

    div()
        .flex()
        .flex_col()
        .items_center()
        .size_full()
        .w_full()
        .overflow_y_scrollbar()
        .child(content)
}

fn back_button(entity: &Entity<AppState>) -> impl IntoElement {
    let entity = entity.clone();
    div()
        .id(ElementId::Name("profile-back".into()))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(36.0))
        .px(px(14.0))
        .rounded(px(RADIUS_PILL))
        .border_1()
        .border_color(rgb(OUTLINE_VARIANT))
        .bg(rgb(SURFACE))
        .text_size(px(12.5))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(rgb(PRIMARY))
        .hover(|this| {
            this.bg(rgb(PRIMARY_CONTAINER))
                .border_color(rgb(PRIMARY_CONTAINER))
        })
        .child(Icon::new(IconName::ArrowLeft).size(px(15.0)))
        .child(crate::tr!("btn_back"))
        .on_click(move |_, _, cx| {
            entity.update(cx, |state, cx| {
                state.set_page(Page::Main);
                cx.notify();
            });
        })
}

fn list_card(state: &AppState, inputs: &UiInputs, entity: &Entity<AppState>) -> Div {
    let mut rows = div().flex().flex_col().gap(px(2.0)).w_full().p(px(6.0));
    if state.profiles.is_empty() {
        rows = rows.child(components::empty_state(
            IconName::UserRound,
            crate::tr!("profiles_empty_title"),
            crate::tr!("profiles_empty_subtitle"),
        ));
    } else {
        for profile in &state.profiles {
            rows = rows.child(profile_row(state, inputs, entity, profile));
        }
    }

    components::card()
        .flex()
        .flex_col()
        .w_full()
        .max_w(px(880.0))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(16.0))
                .py(px(12.0))
                .border_b_1()
                .border_color(rgb(OUTLINE_VARIANT))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT))
                        .child(crate::tr!("profiles_list_title")),
                )
                .child(components::count_badge(state.profiles.len())),
        )
        .child(rows)
}

fn form_card(state: &AppState, inputs: &UiInputs, entity: &Entity<AppState>) -> Div {
    let editing = state.form_editing_id.is_some();
    let title = if editing {
        crate::tr!("profiles_edit_title")
    } else {
        crate::tr!("btn_new_profile")
    };

    let fields = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(components::material_input(
            crate::tr!("field_name"),
            &inputs.form_name,
            true,
            None,
        ))
        .child(components::material_input(
            crate::tr!("field_repo"),
            &inputs.form_repo,
            true,
            Some(crate::i18n::tr("helper_profile_repo")),
        ))
        .child(components::material_input(
            crate::tr!("field_auth_key"),
            &inputs.form_token,
            true,
            Some(crate::i18n::tr("helper_profile_token")),
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .w_full()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(components::material_input(
                            crate::tr!("field_committer"),
                            &inputs.form_commit_name,
                            true,
                            None,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(components::material_input(
                            crate::tr!("field_email"),
                            &inputs.form_commit_email,
                            true,
                            None,
                        )),
                ),
        )
        .child(protocol_row(state, entity));

    let mut actions = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .gap_2()
        .w_full();

    let cancel_entity = entity.clone();
    let cancel = components::ep_button(
        ElementId::Name("form-cancel".into()),
        crate::tr!("btn_cancel"),
        components::EpButtonKind::Default,
        true,
        move |_, _, cx| {
            cancel_entity.update(cx, |state, cx| {
                state.profile_form_visible = false;
                state.form_editing_id = None;
                state.profile_error = None;
                cx.notify();
            });
        },
    );
    actions = actions.child(cancel);

    let save_entity = entity.clone();
    let save_name = inputs.form_name.clone();
    let save_repo = inputs.form_repo.clone();
    let save_token = inputs.form_token.clone();
    let save_commit_name = inputs.form_commit_name.clone();
    let save_commit_email = inputs.form_commit_email.clone();
    let save_label = if editing {
        crate::tr!("btn_save_changes")
    } else {
        crate::tr!("btn_new_profile")
    };
    let save = components::ep_button(
        ElementId::Name("form-save".into()),
        save_label,
        components::EpButtonKind::Primary,
        true,
        move |_, _, cx| {
            let form = ProfileForm {
                id: None,
                name: save_name.read(cx).value().to_string(),
                repo_url: save_repo.read(cx).value().to_string(),
                auth_key: save_token.read(cx).value().to_string(),
                commit_name: save_commit_name.read(cx).value().to_string(),
                commit_email: save_commit_email.read(cx).value().to_string(),
                clone_protocol: save_entity.read(cx).form_protocol,
            };
            let editing = save_entity.read(cx).form_editing_id;
            match validate_profile_form(&form) {
                Ok(draft) => {
                    save_entity.update(cx, |state, cx| {
                        if let Err(error) = state.save_profile(editing, &draft) {
                            state.profile_error = Some(error.to_string());
                            state.log_error(error.to_string());
                        }
                        cx.notify();
                    });
                }
                Err(error) => {
                    save_entity.update(cx, |state, cx| {
                        state.profile_error = Some(error.to_string());
                        state.log_error(error.to_string());
                        cx.notify();
                    });
                }
            }
        },
    );
    actions = actions.child(save);

    let mut card = components::card()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .max_w(px(880.0))
        .p(px(18.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(TEXT_SECONDARY))
                        .child(crate::tr!("profiles_token_note")),
                ),
        )
        .child(fields);

    if let Some(error) = &state.profile_error {
        card = card.child(
            div()
                .w_full()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(10.0))
                .bg(rgb(DANGER_SOFT))
                .text_color(rgb(DANGER))
                .text_size(px(11.5))
                .child(error.clone()),
        );
    }

    card.child(actions)
}

fn protocol_row(state: &AppState, entity: &Entity<AppState>) -> Div {
    let track = div()
        .flex()
        .flex_row()
        .gap_1()
        .p(px(2.0))
        .rounded(px(RADIUS_PILL))
        .bg(rgb(SURFACE_CONTAINER))
        .child(protocol_segment(
            "SSH",
            state.form_protocol == CloneProtocol::Ssh,
            CloneProtocol::Ssh,
            entity,
        ))
        .child(protocol_segment(
            "HTTP",
            state.form_protocol == CloneProtocol::Http,
            CloneProtocol::Http,
            entity,
        ));

    div()
        .flex()
        .flex_col()
        .gap_1()
        .w_full()
        .child(
            div()
                .text_size(px(11.5))
                .text_color(rgb(TEXT_SECONDARY))
                .child(crate::tr!("field_clone_protocol")),
        )
        .child(track)
}

fn protocol_segment(
    label: &'static str,
    active: bool,
    protocol: CloneProtocol,
    entity: &Entity<AppState>,
) -> impl IntoElement {
    let entity = entity.clone();
    let base = div()
        .id(ElementId::Name(format!("form-protocol:{label}").into()))
        .h(px(28.0))
        .px(px(14.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_PILL))
        .text_size(px(11.5))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(rgb(if active {
            ON_PRIMARY_CONTAINER
        } else {
            TEXT_SECONDARY
        }))
        .child(label);
    let base = if active {
        base.bg(rgb(PRIMARY_CONTAINER))
    } else {
        base.hover(|this| this.bg(rgb(BG_TRACK)).text_color(rgb(TEXT)))
    };
    base.on_click(move |_, _, cx| {
        entity.update(cx, |state, cx| {
            state.form_protocol = protocol;
            cx.notify();
        });
    })
}

fn profile_row(
    state: &AppState,
    inputs: &UiInputs,
    entity: &Entity<AppState>,
    profile: &crate::db::Profile,
) -> Div {
    let id = profile.id;
    let name = profile.name.clone();
    let is_active = state.active.as_ref().map(|active| active.id) == Some(id);
    let initials: String = name.chars().take(2).collect();
    let protocol = match profile.clone_protocol {
        CloneProtocol::Ssh => "SSH",
        CloneProtocol::Http => "HTTP",
    };

    let mut badges = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(components::small_badge(
            protocol,
            SURFACE_CONTAINER,
            TEXT_SECONDARY,
        ));
    if is_active {
        badges = badges.child(components::small_badge(
            crate::tr!("badge_active"),
            PRIMARY_CONTAINER,
            ON_PRIMARY_CONTAINER,
        ));
    }

    let mut actions = div().flex().flex_row().items_center().gap_2();
    if state.pending_delete == Some(id) {
        let confirm_entity = entity.clone();
        let confirm = components::ep_button(
            ElementId::Name(format!("profile-del-ok:{id}").into()),
            crate::tr!("btn_confirm_delete"),
            components::EpButtonKind::DangerSoft,
            true,
            move |_, _, cx| {
                confirm_entity.update(cx, |state, cx| {
                    if let Err(error) = state.delete_profile(id) {
                        state.log_error(error.to_string());
                    }
                    cx.notify();
                });
            },
        )
        .h(px(28.0))
        .px(px(10.0))
        .text_size(px(11.0));

        let cancel_entity = entity.clone();
        let cancel = components::ep_button(
            ElementId::Name(format!("profile-del-cancel:{id}").into()),
            crate::tr!("btn_cancel"),
            components::EpButtonKind::Default,
            true,
            move |_, _, cx| {
                cancel_entity.update(cx, |state, cx| {
                    state.pending_delete = None;
                    cx.notify();
                });
            },
        )
        .h(px(28.0))
        .px(px(10.0))
        .text_size(px(11.0));

        actions = actions.child(confirm).child(cancel);
    } else {
        let edit_entity = entity.clone();
        let edit_name = inputs.form_name.clone();
        let edit_repo = inputs.form_repo.clone();
        let edit_token = inputs.form_token.clone();
        let edit_commit_name = inputs.form_commit_name.clone();
        let edit_commit_email = inputs.form_commit_email.clone();
        let edit_profile = profile.clone();
        let edit = components::icon_button(
            ElementId::Name(format!("profile-edit:{id}").into()),
            IconName::Pencil,
            Some(crate::i18n::tr("tooltip_edit")),
            false,
            move |_, window, cx| {
                edit_name.update(cx, |state, cx| {
                    state.set_value(edit_profile.name.clone(), window, cx);
                });
                edit_repo.update(cx, |state, cx| {
                    state.set_value(edit_profile.repo_url.clone(), window, cx);
                });
                edit_token.update(cx, |state, cx| {
                    state.set_value(edit_profile.auth_key.clone(), window, cx);
                });
                edit_commit_name.update(cx, |state, cx| {
                    state.set_value(edit_profile.commit_name.clone(), window, cx);
                });
                edit_commit_email.update(cx, |state, cx| {
                    state.set_value(edit_profile.commit_email.clone(), window, cx);
                });
                edit_entity.update(cx, |state, cx| {
                    state.form_editing_id = Some(id);
                    state.form_protocol = edit_profile.clone_protocol;
                    state.profile_error = None;
                    state.profile_form_visible = true;
                    cx.notify();
                });
            },
        );

        let delete_entity = entity.clone();
        let delete = danger_icon_button(
            ElementId::Name(format!("profile-del:{id}").into()),
            move |_, _, cx| {
                delete_entity.update(cx, |state, cx| {
                    state.pending_delete = Some(id);
                    cx.notify();
                });
            },
        );

        actions = actions.child(edit).child(delete);
    }

    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .w_full()
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(12.0))
        .hover(|this| this.bg(rgb(SURFACE_CONTAINER_LOW)))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    div()
                        .size(px(32.0))
                        .flex_shrink_0()
                        .rounded(px(RADIUS_PILL))
                        .bg(rgb(PRIMARY_CONTAINER))
                        .text_color(rgb(ON_PRIMARY_CONTAINER))
                        .text_size(px(12.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(initials),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .min_w(px(0.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .text_color(rgb(TEXT))
                                        .child(name),
                                )
                                .child(badges),
                        )
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(11.5))
                                .text_color(rgb(TEXT_SECONDARY))
                                .child(profile.repo_url.clone()),
                        ),
                ),
        )
        .child(actions)
}

fn danger_icon_button(
    id: ElementId,
    handler: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(32.0))
        .rounded(px(RADIUS_PILL))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(OUTLINE_VARIANT))
        .text_color(rgb(DANGER))
        .hover(|this| this.bg(rgb(DANGER_SOFT)).border_color(rgb(DANGER_SOFT)))
        .child(Icon::new(IconName::Trash).size(px(14.0)))
        .tooltip(|window, cx| Tooltip::new(crate::tr!("tooltip_delete")).build(window, cx))
        .on_click(handler)
}

/// 清空 Profile 表单的全部文本输入。
pub(crate) fn clear_form_inputs(inputs: &UiInputs, window: &mut Window, cx: &mut App) {
    for input in [
        &inputs.form_name,
        &inputs.form_repo,
        &inputs.form_token,
        &inputs.form_commit_name,
        &inputs.form_commit_email,
    ] {
        input.update(cx, |state, cx| {
            state.set_value(String::new(), window, cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl ProfileForm {
        fn sample() -> Self {
            Self {
                id: None,
                name: "公司".to_string(),
                repo_url: "https://gitlab.example.com".to_string(),
                auth_key: "token".to_string(),
                commit_name: "Alice".to_string(),
                commit_email: "alice@example.com".to_string(),
                clone_protocol: CloneProtocol::Ssh,
            }
        }
    }

    #[test]
    fn form_rejects_bad_email_and_url() {
        let mut form = ProfileForm::sample();
        form.commit_email = "no-at".into();
        assert!(validate_profile_form(&form).is_err());
        form = ProfileForm::sample();
        form.repo_url = "ftp://example.com".into();
        assert!(validate_profile_form(&form).is_err());
    }

    #[test]
    fn form_accepts_https_clone_protocol() {
        let mut form = ProfileForm::sample();
        form.clone_protocol = CloneProtocol::Http;
        assert_eq!(
            validate_profile_form(&form).unwrap().clone_protocol,
            CloneProtocol::Http
        );
    }
}
