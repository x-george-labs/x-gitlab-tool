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

//! 自定义指令执行的二次确认卡片。

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Div, ElementId, Entity, ParentElement, Styled, div, px, rgb};

use crate::app;
use crate::operations::OperationRequest;
use crate::state::AppState;
use crate::ui::components::{
    self, DANGER, DANGER_BORDER, DANGER_SOFT, OUTLINE_VARIANT, RADIUS_PILL, SURFACE, TEXT,
    TEXT_SECONDARY,
};

pub fn render(state: &AppState, entity: &Entity<AppState>) -> Div {
    let Some(confirm) = state.operation.confirm.clone() else {
        return div();
    };

    let args = confirm.args.clone();
    let command = confirm.command.clone();
    let repo_names = confirm.repo_names.join(", ");
    let repo_count = confirm.repo_names.len();

    let ok_entity = entity.clone();
    let ok_args = args.clone();
    let ok = components::ep_button(
        ElementId::Name("confirm-ok".into()),
        crate::tr!("confirm_execute"),
        components::EpButtonKind::Danger,
        true,
        move |_, _, cx| {
            let repos = ok_entity.read(cx).selected_repos();
            let args = ok_args.clone();
            app::start_operation(
                &ok_entity,
                OperationRequest::CustomCommand {
                    repos,
                    display: args.join(" "),
                    args,
                },
                cx,
            );
        },
    );

    let cancel_entity = entity.clone();
    let cancel = components::ep_button(
        ElementId::Name("confirm-cancel".into()),
        crate::tr!("btn_cancel"),
        components::EpButtonKind::Default,
        true,
        move |_, _, cx| {
            cancel_entity.update(cx, |state, cx| {
                state.operation.confirm = None;
                cx.notify();
            });
        },
    );

    div()
        .flex()
        .flex_col()
        .gap_3()
        .p(px(16.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(rgb(DANGER_BORDER))
        .bg(rgb(DANGER_SOFT))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .size(px(30.0))
                        .flex_shrink_0()
                        .rounded(px(RADIUS_PILL))
                        .bg(rgb(SURFACE))
                        .text_color(rgb(DANGER))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(IconName::TriangleAlert).size(px(14.0))),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT))
                                .child(crate::tr!("confirm_custom_title")),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(rgb(TEXT_SECONDARY))
                                .child(crate::tr!("confirm_custom_desc")),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .p(px(10.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(rgb(OUTLINE_VARIANT))
                .bg(rgb(SURFACE))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(rgb(TEXT_SECONDARY))
                        .child(crate::tr!("field_command")),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_family("Consolas")
                        .text_color(rgb(TEXT))
                        .child(command),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(TEXT_SECONDARY))
                        .child(crate::tr!("confirm_args", args.join(" "))),
                ),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(rgb(TEXT_SECONDARY))
                .child(crate::tr!("confirm_repos", repo_count, repo_names)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_end()
                .gap_2()
                .child(cancel)
                .child(ok),
        )
}
