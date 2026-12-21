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

//! 右侧操作卡片：Material 3 下拉选择、动态表单与居中“开始执行”按钮。

use gpui_kit::assets::IconName;
use gpui_kit::base::{Popup, Select};
use gpui_kit::component::Icon;
use gpui_kit::component::Sizable;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    App, Div, ElementId, Entity, Hsla, InteractiveElement, IntoElement, ParentElement,
    PathPromptOptions, ScrollHandle, StatefulInteractiveElement, Styled, Window, div,
    linear_color_stop, linear_gradient, px, rgb,
};
use x_gitlab_tool::service::api::WebhookConfig;

use crate::app::{self, UiInputs};
use crate::console::ConsoleLine;
use crate::operations::{OperationKind, OperationRequest, parse_custom_command};
use crate::state::{AppState, ConfirmState, OperationStatus, ViewMode};
use crate::ui::components::{
    self, BG_TRACK, FIELD_HEIGHT, ON_PRIMARY_CONTAINER, OUTLINE, OUTLINE_VARIANT, PRIMARY,
    PRIMARY_CONTAINER, RADIUS_FIELD, RADIUS_PILL, SURFACE, TEXT, TEXT_SECONDARY, TEXT_TERTIARY,
};
use crate::ui::confirm;

pub fn operation_kinds_for_mode(mode: ViewMode) -> Vec<OperationKind> {
    match mode {
        ViewMode::Remote => vec![
            OperationKind::CloneToLocal,
            OperationKind::Fork,
            OperationKind::SetWebhook,
        ],
        ViewMode::Local => vec![
            OperationKind::Update,
            OperationKind::SwitchBranch,
            OperationKind::SetCommitIdentity,
            OperationKind::CustomCommand,
        ],
    }
}

fn kind_label(kind: OperationKind) -> &'static str {
    match kind {
        OperationKind::Fork => crate::i18n::tr("action_fork"),
        OperationKind::CloneToLocal => crate::i18n::tr("action_clone_to_local"),
        OperationKind::SetWebhook => crate::i18n::tr("action_set_webhook"),
        OperationKind::Update => crate::i18n::tr("action_update"),
        OperationKind::SwitchBranch => crate::i18n::tr("action_switch_branch"),
        OperationKind::SetCommitIdentity => crate::i18n::tr("action_set_commit_identity"),
        OperationKind::CustomCommand => crate::i18n::tr("action_custom_command"),
    }
}

/// 当前操作所需的最小 GitLab Token 权限提示。
fn token_permission_hint(kind: OperationKind) -> &'static str {
    match kind {
        OperationKind::Fork => crate::i18n::tr("token_hint_api"),
        OperationKind::CloneToLocal => crate::i18n::tr("token_hint_clone"),
        OperationKind::SetWebhook => crate::i18n::tr("token_hint_api"),
        OperationKind::Update
        | OperationKind::SwitchBranch
        | OperationKind::SetCommitIdentity
        | OperationKind::CustomCommand => crate::i18n::tr("token_hint_local"),
    }
}

pub fn can_start(state: &AppState) -> bool {
    if state.operation.status.is_active() {
        return false;
    }
    let has_selection =
        state.selection.selected_count() > 0 || !state.remote.selected_group_ids.is_empty();
    if !has_selection {
        return false;
    }
    match state.operation.kind {
        OperationKind::Fork => !state.operation.target_group.trim().is_empty(),
        OperationKind::CloneToLocal => !state.operation.target_directory.trim().is_empty(),
        OperationKind::SetWebhook => !state.operation.webhook_url.trim().is_empty(),
        OperationKind::Update | OperationKind::SwitchBranch => {
            !state.operation.branch.trim().is_empty()
        }
        OperationKind::SetCommitIdentity => {
            let name = state.operation.commit_user_name.trim();
            let email = state.operation.commit_user_email.trim();
            !name.is_empty() && (email.is_empty() || email.contains('@'))
        }
        OperationKind::CustomCommand => !state.operation.custom_command.trim().is_empty(),
    }
}

/// 圆形信息按钮：悬浮显示当前操作所需的 Token 权限提示。
fn token_tip_button(state: &AppState) -> impl IntoElement {
    let hint = token_permission_hint(state.operation.kind);
    div()
        .id(ElementId::Name("token-tip".into()))
        .size(px(26.0))
        .rounded(px(RADIUS_PILL))
        .border_1()
        .border_color(rgb(OUTLINE))
        .bg(rgb(SURFACE))
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(TEXT_SECONDARY))
        .hover(|this| {
            this.bg(rgb(PRIMARY_CONTAINER))
                .text_color(rgb(PRIMARY))
                .border_color(rgb(PRIMARY_CONTAINER))
        })
        .child(Icon::new(IconName::Info).size(px(13.0)))
        .tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
}

fn event_checkbox<F>(
    label: &'static str,
    id: &'static str,
    checked: bool,
    entity: &Entity<AppState>,
    set: F,
) -> impl IntoElement
where
    F: Fn(&mut crate::state::OperationState, bool) + 'static,
{
    let entity = entity.clone();
    Checkbox::new(ElementId::Name(id.into()))
        .label(label)
        .checked(checked)
        .on_click(move |next, _, cx| {
            let next = *next;
            entity.update(cx, |state, cx| {
                set(&mut state.operation, next);
                cx.notify();
            });
        })
}

fn webhook_events(state: &AppState, entity: &Entity<AppState>) -> Div {
    let events = div()
        .flex()
        .flex_row()
        .gap_3()
        .flex_wrap()
        .child(event_checkbox(
            "Push",
            "wh-push",
            state.operation.webhook_push,
            entity,
            |operation: &mut crate::state::OperationState, next: bool| {
                operation.webhook_push = next;
            },
        ))
        .child(event_checkbox(
            "Tag",
            "wh-tag",
            state.operation.webhook_tag_push,
            entity,
            |operation: &mut crate::state::OperationState, next: bool| {
                operation.webhook_tag_push = next;
            },
        ))
        .child(event_checkbox(
            "Merge Request",
            "wh-mr",
            state.operation.webhook_merge_requests,
            entity,
            |operation: &mut crate::state::OperationState, next: bool| {
                operation.webhook_merge_requests = next;
            },
        ))
        .child(event_checkbox(
            "Issues",
            "wh-issues",
            state.operation.webhook_issues,
            entity,
            |operation: &mut crate::state::OperationState, next: bool| {
                operation.webhook_issues = next;
            },
        ))
        .child(event_checkbox(
            "Note",
            "wh-note",
            state.operation.webhook_note,
            entity,
            |operation: &mut crate::state::OperationState, next: bool| {
                operation.webhook_note = next;
            },
        ))
        .child(event_checkbox(
            "Pipeline",
            "wh-pipeline",
            state.operation.webhook_pipeline,
            entity,
            |operation: &mut crate::state::OperationState, next: bool| {
                operation.webhook_pipeline = next;
            },
        ))
        .child(event_checkbox(
            "Job",
            "wh-job",
            state.operation.webhook_job,
            entity,
            |operation: &mut crate::state::OperationState, next: bool| {
                operation.webhook_job = next;
            },
        ))
        .child(event_checkbox(
            "Wiki",
            "wh-wiki",
            state.operation.webhook_wiki,
            entity,
            |operation: &mut crate::state::OperationState, next: bool| {
                operation.webhook_wiki = next;
            },
        ))
        .child(event_checkbox(
            "Release",
            "wh-release",
            state.operation.webhook_release,
            entity,
            |operation: &mut crate::state::OperationState, next: bool| {
                operation.webhook_release = next;
            },
        ));
    div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(rgb(TEXT))
                .child(crate::tr!("webhook_events")),
        )
        .child(events)
}

/// 下拉选择：使用 gpui-base 的 Select + 锚定 Popup，展开不影响其他组件排布。
fn operation_select(
    state: &AppState,
    inputs: &UiInputs,
    entity: &Entity<AppState>,
) -> impl IntoElement {
    let open = state.operation_menu_open;
    let current = kind_label(state.operation.kind);

    let toggle_entity = entity.clone();
    let trigger = div()
        .id(ElementId::Name("op-select-trigger".into()))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .h(px(FIELD_HEIGHT))
        .px(px(16.0))
        .rounded(px(RADIUS_FIELD))
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(if open { PRIMARY } else { OUTLINE }))
        .text_size(px(13.5))
        .text_color(rgb(TEXT))
        .hover(|this| this.border_color(rgb(PRIMARY)))
        .child(current)
        .child(
            Icon::new(IconName::ChevronDown)
                .size(px(15.0))
                .text_color(rgb(TEXT_SECONDARY)),
        )
        .on_click(move |_, _, cx| {
            toggle_entity.update(cx, |state, cx| {
                state.operation_menu_open = !open;
                cx.notify();
            });
        });

    let open_entity = entity.clone();
    let root = Select::new(ElementId::Name("op-select".into()))
        .open(open)
        .on_open_change(move |next, _, cx| {
            open_entity.update(cx, |state, cx| {
                state.operation_menu_open = next;
                cx.notify();
            });
        })
        .accessibility_label(crate::tr!("select_operation_a11y"))
        .accessibility_value(current)
        .w_full()
        .child(trigger);

    let mut options = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .w(px(280.0))
        .p(px(4.0))
        .bg(rgb(SURFACE))
        .rounded(px(16.0))
        .border_1()
        .border_color(rgb(OUTLINE_VARIANT))
        .shadow_md()
        .overflow_hidden();
    let op_commit_name = inputs.op_commit_name.clone();
    let op_commit_email = inputs.op_commit_email.clone();
    for kind in operation_kinds_for_mode(state.mode) {
        let item_entity = entity.clone();
        let item_commit_name = op_commit_name.clone();
        let item_commit_email = op_commit_email.clone();
        let active = kind == state.operation.kind;
        let item = div()
            .id(ElementId::Name(format!("op-opt:{kind:?}").into()))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(32.0))
            .px(px(10.0))
            .rounded(px(10.0))
            .text_size(px(12.5))
            .text_color(rgb(TEXT))
            .child(kind_label(kind));
        let item = if active {
            item.bg(rgb(PRIMARY_CONTAINER))
                .text_color(rgb(ON_PRIMARY_CONTAINER))
                .child(
                    Icon::new(IconName::Check)
                        .size(px(13.0))
                        .text_color(rgb(PRIMARY)),
                )
        } else {
            item.hover(|this| this.bg(rgb(BG_TRACK)))
        };
        options = options.child(item.on_click(move |_, window, cx| {
            let fill = kind == OperationKind::SetCommitIdentity
                && item_entity
                    .read(cx)
                    .operation
                    .commit_user_name
                    .trim()
                    .is_empty();
            let (name, email) = if fill {
                item_entity
                    .read(cx)
                    .active_profile()
                    .map(|profile| (profile.commit_name.clone(), profile.commit_email.clone()))
                    .unwrap_or_default()
            } else {
                (String::new(), String::new())
            };

            if !name.is_empty() {
                item_commit_name.update(cx, |state, cx| {
                    state.set_value(name.clone(), window, cx);
                });
            }
            if !email.is_empty() {
                item_commit_email.update(cx, |state, cx| {
                    state.set_value(email.clone(), window, cx);
                });
            }

            item_entity.update(cx, |state, cx| {
                if fill {
                    state.operation.commit_user_name = name;
                    state.operation.commit_user_email = email;
                }
                state.set_operation_kind(kind);
                cx.notify();
            });

            if kind == OperationKind::SetCommitIdentity {
                app::load_local_commit_users(&item_entity, cx);
            } else if item_entity.read(cx).mode == ViewMode::Local {
                app::load_local_repo_statuses(&item_entity, cx);
            }
        }));
    }

    let popup = Popup::new(ElementId::Name("op-select-popup".into()), root).offset(px(6.0));
    let popup = if open { popup.content(options) } else { popup };
    popup.into_any_element()
}

fn dir_picker(state: &AppState, inputs: &UiInputs, entity: &Entity<AppState>) -> Div {
    let empty = state.operation.target_directory.trim().is_empty();
    let text = if empty {
        crate::tr!("op_choose_dir")
    } else {
        state.operation.target_directory.clone()
    };
    let color = if empty { TEXT_TERTIARY } else { TEXT };

    let dir_input = inputs.target_dir.clone();
    let dir_entity = entity.clone();
    let choose_dir = components::ep_button(
        ElementId::Name("choose-target-dir".into()),
        crate::tr!("btn_browse"),
        components::EpButtonKind::Default,
        true,
        move |_, window, cx| {
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(crate::tr!("prompt_select_target_dir").into()),
            });
            let input = dir_input.clone();
            let entity = dir_entity.clone();
            window
                .spawn(cx, async move |cx| match receiver.await {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            let value = path.display().to_string();
                            cx.update(|window, app| {
                                input.update(app, |state, cx| {
                                    state.set_value(value.clone(), window, cx);
                                });
                                entity.update(app, |state, cx| {
                                    state.operation.target_directory = value.clone();
                                    cx.notify();
                                });
                            })
                            .ok();
                        }
                    }
                    Ok(Err(error)) => {
                        cx.update(|_, app| {
                            entity.update(app, |state, cx| {
                                state.log_error(crate::tr!(
                                    "err_select_dir_failed",
                                    format!("{error:?}")
                                ));
                                cx.notify();
                            });
                        })
                        .ok();
                    }
                    _ => {}
                })
                .detach();
        },
    )
    .h(px(30.0))
    .px(px(12.0))
    .text_size(px(11.5));

    let control = div()
        .h(px(FIELD_HEIGHT))
        .w_full()
        .pl(px(12.0))
        .pr(px(4.0))
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(RADIUS_FIELD))
        .border_1()
        .border_color(rgb(OUTLINE))
        .bg(rgb(SURFACE))
        .child(
            Icon::new(IconName::FolderOpen)
                .size(px(15.0))
                .text_color(rgb(TEXT_TERTIARY)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(13.0))
                .text_color(rgb(color))
                .child(text),
        )
        .child(choose_dir);

    components::field_shell(
        crate::tr!("field_target_directory"),
        true,
        control,
        Some(crate::i18n::tr("helper_target_dir")),
    )
}

#[derive(Default)]
struct OperationScrollState {
    primed: bool,
    signature: u64,
}

fn operation_scroll_signature(state: &AppState) -> u64 {
    let kind = match state.operation.kind {
        OperationKind::Fork => 1,
        OperationKind::CloneToLocal => 2,
        OperationKind::SetWebhook => 3,
        OperationKind::Update => 4,
        OperationKind::SwitchBranch => 5,
        OperationKind::SetCommitIdentity => 6,
        OperationKind::CustomCommand => 7,
    };
    kind | ((state.operation.confirm.is_some() as u64) << 8)
}

/// 滚动区域边缘的渐隐阴影，提示上下方向仍有隐藏内容。
fn scroll_edge_shadow(top: bool) -> Div {
    let shade: Hsla = rgb(TEXT).into();
    let (from, to) = if top {
        (shade.opacity(0.12), shade.opacity(0.0))
    } else {
        (shade.opacity(0.0), shade.opacity(0.12))
    };
    let shadow = div()
        .absolute()
        .left_0()
        .right_0()
        .h(px(18.0))
        .bg(linear_gradient(
            180.0,
            linear_color_stop(from, 0.0),
            linear_color_stop(to, 1.0),
        ));
    if top {
        shadow.top_0()
    } else {
        shadow.bottom_0()
    }
}

pub fn render(
    state: &AppState,
    inputs: &UiInputs,
    entity: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let select_control = div()
        .flex()
        .flex_row()
        .items_end()
        .gap_2()
        .w_full()
        .child(div().flex_1().min_w(px(0.0)).child(components::field_shell(
            crate::tr!("field_select_operation"),
            false,
            operation_select(state, inputs, entity),
            None,
        )))
        .child(token_tip_button(state));
    let mut form = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(select_control);

    let commit_name = state
        .active_profile()
        .map(|profile| profile.commit_name.clone())
        .unwrap_or_default();
    let commit_email = state
        .active_profile()
        .map(|profile| profile.commit_email.clone())
        .unwrap_or_default();

    match state.operation.kind {
        OperationKind::Fork => {
            form = form.child(components::material_input(
                crate::tr!("field_target_path"),
                &inputs.target_group,
                true,
                Some(crate::i18n::tr("helper_target_group")),
            ));
        }
        OperationKind::CloneToLocal => {
            form =
                form.child(dir_picker(state, inputs, entity))
                    .child(components::material_input(
                        crate::tr!("field_default_branch"),
                        &inputs.branch,
                        false,
                        Some(crate::i18n::tr("helper_default_branch")),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_4()
                            .w_full()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .child(components::readonly_field(
                                        crate::tr!("field_committer"),
                                        commit_name,
                                    )),
                            )
                            .child(div().flex_1().min_w(px(0.0)).child(
                                components::readonly_field(crate::tr!("field_email"), commit_email),
                            )),
                    );
        }
        OperationKind::SetWebhook => {
            form = form
                .child(components::material_input(
                    crate::tr!("field_webhook_url"),
                    &inputs.webhook_url,
                    true,
                    None,
                ))
                .child(components::material_input(
                    crate::tr!("field_secret"),
                    &inputs.webhook_secret,
                    false,
                    Some(crate::i18n::tr("helper_webhook_secret")),
                ))
                .child(webhook_events(state, entity))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(12.5))
                        .text_color(rgb(TEXT))
                        .child(
                            Checkbox::new(ElementId::Name("wh-ssl".into()))
                                .label(crate::tr!("webhook_ssl_verify"))
                                .checked(state.operation.webhook_ssl_verify)
                                .on_click({
                                    let entity = entity.clone();
                                    move |next, _, cx| {
                                        let next = *next;
                                        entity.update(cx, |state, cx| {
                                            state.operation.webhook_ssl_verify = next;
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                );
        }
        OperationKind::Update => {
            form = form.child(components::material_input(
                crate::tr!("field_branch"),
                &inputs.branch,
                true,
                Some(crate::i18n::tr("helper_branches_multi")),
            ));
        }
        OperationKind::SwitchBranch => {
            form = form.child(components::material_input(
                crate::tr!("field_branch"),
                &inputs.branch,
                true,
                None,
            ));
        }
        OperationKind::SetCommitIdentity => {
            form = form
                .child(components::material_input(
                    crate::tr!("field_committer"),
                    &inputs.op_commit_name,
                    true,
                    Some(crate::i18n::tr("helper_git_user_name")),
                ))
                .child(components::material_input(
                    crate::tr!("field_commit_email"),
                    &inputs.op_commit_email,
                    false,
                    Some(crate::i18n::tr("helper_commit_email_optional")),
                ));
        }
        OperationKind::CustomCommand => {
            form = form.child(components::material_input(
                crate::tr!("field_command"),
                &inputs.command,
                true,
                Some(crate::i18n::tr("helper_command")),
            ));
        }
    }

    let running = state.operation.status.is_active();
    let stopping = state.operation.status == OperationStatus::Stopping;
    let start = if running {
        let stop_entity = entity.clone();
        components::ep_button(
            ElementId::Name("stop-operation".into()),
            if stopping {
                crate::tr!("btn_stopping")
            } else {
                crate::tr!("btn_stop")
            },
            components::EpButtonKind::Danger,
            !stopping,
            move |_, _, cx| {
                app::stop_operation(&stop_entity, cx);
            },
        )
        .h(px(38.0))
        .w(px(220.0))
        .text_size(px(13.0))
    } else {
        let start_entity = entity.clone();
        components::ep_button(
            ElementId::Name("start-operation".into()),
            crate::tr!("btn_start"),
            components::EpButtonKind::Primary,
            can_start(state),
            move |_, _, cx| {
                let (kind, target_group, target_directory, branch, command) = {
                    let state = start_entity.read(cx);
                    (
                        state.operation.kind,
                        state.operation.target_group.clone(),
                        state.operation.target_directory.clone(),
                        state.operation.branch.clone(),
                        state.operation.custom_command.clone(),
                    )
                };

                match kind {
                    OperationKind::Fork => {
                        let projects = start_entity.read(cx).selected_projects();
                        app::start_operation(
                            &start_entity,
                            OperationRequest::Fork {
                                projects,
                                target_group,
                            },
                            cx,
                        );
                    }
                    OperationKind::CloneToLocal => {
                        let projects = start_entity.read(cx).selected_projects();
                        let trimmed = branch.trim().to_string();
                        let branch = if trimmed.is_empty() || trimmed == "*" {
                            None
                        } else {
                            Some(branch)
                        };
                        app::start_operation(
                            &start_entity,
                            OperationRequest::CloneToLocal {
                                projects,
                                target_directory: std::path::PathBuf::from(target_directory),
                                branch,
                            },
                            cx,
                        );
                    }
                    OperationKind::SetWebhook => {
                        let projects = start_entity.read(cx).selected_projects();
                        let (
                            url,
                            secret,
                            push,
                            tag_push,
                            merge_requests,
                            issues,
                            note,
                            pipeline,
                            job,
                            wiki,
                            release,
                            ssl_verify,
                        ) = {
                            let state = start_entity.read(cx);
                            (
                                state.operation.webhook_url.clone(),
                                state.operation.webhook_secret.clone(),
                                state.operation.webhook_push,
                                state.operation.webhook_tag_push,
                                state.operation.webhook_merge_requests,
                                state.operation.webhook_issues,
                                state.operation.webhook_note,
                                state.operation.webhook_pipeline,
                                state.operation.webhook_job,
                                state.operation.webhook_wiki,
                                state.operation.webhook_release,
                                state.operation.webhook_ssl_verify,
                            )
                        };
                        let config = WebhookConfig {
                            url,
                            token: if secret.trim().is_empty() {
                                None
                            } else {
                                Some(secret)
                            },
                            push_events: push,
                            tag_push_events: tag_push,
                            merge_requests_events: merge_requests,
                            issues_events: issues,
                            note_events: note,
                            pipeline_events: pipeline,
                            job_events: job,
                            wiki_page_events: wiki,
                            releases_events: release,
                            enable_ssl_verification: ssl_verify,
                        };
                        app::start_operation(
                            &start_entity,
                            OperationRequest::SetWebhook { projects, config },
                            cx,
                        );
                    }
                    OperationKind::Update => {
                        let repos = start_entity.read(cx).selected_repos();
                        app::start_operation(
                            &start_entity,
                            OperationRequest::Update {
                                repos,
                                branches: vec![branch],
                            },
                            cx,
                        );
                    }
                    OperationKind::SwitchBranch => {
                        let repos = start_entity.read(cx).selected_repos();
                        app::start_operation(
                            &start_entity,
                            OperationRequest::SwitchBranch { repos, branch },
                            cx,
                        );
                    }
                    OperationKind::SetCommitIdentity => {
                        let repos = start_entity.read(cx).selected_repos();
                        let (name, email) = {
                            let state = start_entity.read(cx);
                            (
                                state.operation.commit_user_name.clone(),
                                state.operation.commit_user_email.clone(),
                            )
                        };
                        let email = email.trim();
                        let email = if email.is_empty() {
                            None
                        } else {
                            Some(email.to_string())
                        };
                        app::start_operation(
                            &start_entity,
                            OperationRequest::SetCommitIdentity { repos, name, email },
                            cx,
                        );
                    }
                    OperationKind::CustomCommand => match parse_custom_command(&command) {
                        Ok(args) => {
                            let repo_names = start_entity.read(cx).selected_repo_names();
                            start_entity.update(cx, |state, cx| {
                                state.operation.custom_command = command.clone();
                                state.operation.confirm = Some(ConfirmState {
                                    command: command.clone(),
                                    args,
                                    repo_names,
                                });
                                cx.notify();
                            });
                        }
                        Err(error) => {
                            start_entity.update(cx, |state, cx| {
                                state.console.push(ConsoleLine::stderr(error.to_string()));
                                cx.notify();
                            });
                        }
                    },
                }
            },
        )
        .h(px(38.0))
        .w(px(220.0))
        .text_size(px(13.0))
    };

    let mut body = form;
    if state.operation.confirm.is_some() {
        body = body.child(confirm::render(state, entity));
    }

    let hint = match state.operation.status {
        OperationStatus::Running => crate::tr!("hint_running"),
        OperationStatus::Stopping => crate::tr!("hint_stopping"),
        OperationStatus::Idle if can_start(state) => {
            crate::tr!("hint_selected", state.selection.selected_count())
        }
        OperationStatus::Idle => crate::tr!("hint_idle"),
    };

    let scroll_id = ElementId::Name("operation-scroll".into());
    let view_id = window.current_view();

    // 参数表单变化后先多渲染一帧，等布局算出内容高度后再决定边缘阴影。
    let signature = operation_scroll_signature(state);
    let shadow_state = window.use_keyed_state((scroll_id.clone(), "shadow-state"), cx, |_, _| {
        OperationScrollState::default()
    });
    let needs_prime = {
        let current = shadow_state.read(cx);
        !current.primed || current.signature != signature
    };
    if needs_prime {
        shadow_state.update(cx, |current, _| {
            current.primed = true;
            current.signature = signature;
        });
        window.on_next_frame(move |_, cx| cx.notify(view_id));
    }

    // 与 gpui-component 滚动容器共用同一个按 id 键控的滚动句柄。
    let scroll_handle = window
        .use_keyed_state(scroll_id.clone(), cx, |_, _| ScrollHandle::default())
        .read(cx)
        .clone();
    let max_offset = scroll_handle.max_offset().y;
    let offset = scroll_handle.offset().y;
    let scrollable = max_offset > px(1.0);
    let show_top_shadow = scrollable && offset < px(-1.0);
    let show_bottom_shadow = scrollable && offset > px(1.0) - max_offset;

    let scroll_area = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .overflow_y_scrollbar()
        .id(scroll_id)
        .child(body);

    let mut scroll_wrapper = div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .child(scroll_area);
    if show_top_shadow {
        scroll_wrapper = scroll_wrapper.child(scroll_edge_shadow(true));
    }
    if show_bottom_shadow {
        scroll_wrapper = scroll_wrapper.child(scroll_edge_shadow(false));
    }

    let mut action_row = div().flex().flex_row().items_center().gap_2();
    if running {
        action_row = action_row.child(Spinner::new().with_size(px(14.0)));
    }
    action_row = action_row.child(start);

    components::card()
        .flex()
        .flex_col()
        .h_full()
        .w_full()
        .min_w(px(0.0))
        .gap_3()
        .p(px(22.0))
        .child(scroll_wrapper)
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .w_full()
                .flex_shrink_0()
                .child(action_row)
                .child(
                    div()
                        .text_color(rgb(TEXT_SECONDARY))
                        .text_size(px(12.0))
                        .child(hint),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_mode_offers_only_remote_operations() {
        assert_eq!(
            operation_kinds_for_mode(ViewMode::Remote),
            vec![
                OperationKind::CloneToLocal,
                OperationKind::Fork,
                OperationKind::SetWebhook
            ]
        );
    }

    #[test]
    fn local_mode_offers_set_commit_identity() {
        assert_eq!(
            operation_kinds_for_mode(ViewMode::Local),
            vec![
                OperationKind::Update,
                OperationKind::SwitchBranch,
                OperationKind::SetCommitIdentity,
                OperationKind::CustomCommand
            ]
        );
    }

    #[test]
    fn switching_operation_kind_keeps_running_status() {
        let mut state = AppState::test_default();
        state.operation.status = OperationStatus::Running;
        state.set_operation_kind(OperationKind::SetCommitIdentity);
        assert_eq!(state.operation.status, OperationStatus::Running);
        state.set_operation_kind(OperationKind::Update);
        assert_eq!(state.operation.status, OperationStatus::Running);
        state.operation.status = OperationStatus::Stopping;
        state.set_operation_kind(OperationKind::CustomCommand);
        assert_eq!(state.operation.status, OperationStatus::Stopping);
    }

    #[test]
    fn set_commit_identity_requires_name_and_valid_optional_email() {
        let mut state = AppState::test_default();
        state.selection.toggle_repo("r1", true);
        state.operation.kind = OperationKind::SetCommitIdentity;
        assert!(!can_start(&state));
        state.operation.commit_user_name = "alice".into();
        assert!(can_start(&state));
        state.operation.commit_user_email = "invalid".into();
        assert!(!can_start(&state));
        state.operation.commit_user_email = "alice@example.com".into();
        assert!(can_start(&state));
    }

    #[test]
    fn start_is_disabled_without_selection() {
        let state = AppState::test_default();
        assert!(!can_start(&state));
    }

    #[test]
    fn custom_command_requires_confirmation() {
        let mut state = AppState::test_default();
        state.selection.toggle_repo("r1", true);
        state.operation.kind = OperationKind::CustomCommand;
        state.operation.custom_command = "git status".into();
        assert!(can_start(&state));
        assert!(state.operation.confirm.is_none());
    }
}
