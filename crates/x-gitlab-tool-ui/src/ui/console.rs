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

//! 底部执行日志卡片：浅色、可滚动、可选中复制。

use gpui_kit::assets::IconName;
use gpui_kit::base::SelectableText;
use gpui_kit::component::Icon;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::*;

use crate::console::ConsoleStream;
use crate::state::{AppState, OperationStatus};
use crate::ui::components::{
    BG_TRACK, LOG_BORDER, LOG_CYAN, LOG_GREEN, LOG_RED, LOG_SURFACE, LOG_TEXT, PRIMARY,
    RADIUS_PILL, TEXT, TEXT_SECONDARY, TEXT_TERTIARY,
};

pub fn render(state: &AppState, entity: &Entity<AppState>) -> Div {
    let mut lines: Vec<AnyElement> = Vec::new();
    for (index, line) in state.console.lines().iter().enumerate() {
        let color = if line.stream == ConsoleStream::Stderr {
            LOG_RED
        } else if line.text.contains("→ 请求") {
            LOG_CYAN
        } else if line.text.starts_with("HTTP ") {
            LOG_GREEN
        } else {
            LOG_TEXT
        };
        let style = TextStyleRefinement {
            color: Some(rgb(color).into()),
            white_space: Some(WhiteSpace::Nowrap),
            font_family: Some("Consolas".into()),
            ..Default::default()
        };
        let text = format!("[{}] {}", line.timestamp, line.text);
        lines.push(
            SelectableText::new(
                ElementId::Name(format!("console-line:{index}").into()),
                text,
            )
            .text_style(style)
            .document_order(index as u64)
            .into_any_element(),
        );
    }

    let empty = lines.is_empty();
    let scroll = div()
        .id(ElementId::Name("console-scroll".into()))
        .track_scroll(&state.console_scroll)
        .flex()
        .flex_col()
        .gap_1()
        .px(px(20.0))
        .py(px(12.0))
        .children(lines)
        .overflow_scrollbar()
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0));

    let copy_enabled = !state.last_selection.is_empty();
    let copy_entity = entity.clone();
    let copy = action_button(
        ElementId::Name("console-copy".into()),
        IconName::Copy,
        "复制",
        copy_enabled,
        move |_, window, cx| {
            let current = gpui_kit::base::TextSelection::selected_text(window, cx);
            let text = if current.is_empty() {
                copy_entity.read(cx).last_selection.clone()
            } else {
                current
            };
            if text.is_empty() {
                return;
            }
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            gpui_kit::base::TextSelection::clear(window, cx);
            copy_entity.update(cx, |state, cx| {
                state.last_selection.clear();
                cx.notify();
            });
        },
    );

    let clear_entity = entity.clone();
    let clear = action_button(
        ElementId::Name("console-clear".into()),
        IconName::Eraser,
        "清空",
        true,
        move |_, _, cx| {
            clear_entity.update(cx, |state, cx| {
                state.console.clear();
                state.console_auto_scroll = true;
                state.console_scroll.scroll_to_bottom();
                cx.notify();
            });
        },
    );

    let (dot, status) = match state.operation.status {
        OperationStatus::Running => (LOG_GREEN, "实时"),
        OperationStatus::Stopping => (LOG_GREEN, "停止中"),
        OperationStatus::Idle => (TEXT_TERTIARY, "就绪"),
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .w_full()
        .min_w(px(0.0))
        .bg(rgb(LOG_SURFACE))
        .rounded(px(20.0))
        .border_1()
        .border_color(rgb(LOG_BORDER))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .h(px(38.0))
                .px(px(16.0))
                .flex_shrink_0()
                .border_b_1()
                .border_color(rgb(LOG_BORDER))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_color(rgb(TEXT))
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("执行日志"),
                        )
                        .child(div().size(px(6.0)).rounded(px(3.0)).bg(rgb(dot)))
                        .child(
                            div()
                                .text_color(rgb(TEXT_TERTIARY))
                                .text_size(px(12.0))
                                .child(status),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(copy)
                        .child(clear),
                ),
        )
        .child(if empty {
            empty_state().into_any_element()
        } else {
            scroll.into_any_element()
        })
}

fn empty_state() -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            div()
                .size(px(30.0))
                .rounded(px(RADIUS_PILL))
                .bg(rgb(LOG_BORDER))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(IconName::Terminal)
                        .size(px(15.0))
                        .text_color(rgb(TEXT_SECONDARY)),
                ),
        )
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(TEXT))
                .child("暂无日志"),
        )
        .child(
            div()
                .text_size(px(11.5))
                .text_color(rgb(TEXT_TERTIARY))
                .child("执行操作后将在此显示实时输出"),
        )
}

fn action_button(
    id: ElementId,
    icon: IconName,
    label: &'static str,
    enabled: bool,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let color = if enabled { PRIMARY } else { TEXT_TERTIARY };
    let base = div()
        .id(id)
        .h(px(22.0))
        .px(px(8.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .rounded(px(RADIUS_PILL))
        .text_size(px(11.0))
        .text_color(rgb(color))
        .child(Icon::new(icon).size(px(12.0)))
        .child(label);
    if enabled {
        base.hover(|this| this.bg(rgb(BG_TRACK))).on_click(handler)
    } else {
        base
    }
}
