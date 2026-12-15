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

//! 底部执行日志卡片：浅色、可滚动、可选中复制（大文本自动导出为 `.txt`）。

use gpui_kit::assets::IconName;
use gpui_kit::base::SelectableText;
use gpui_kit::component::Icon;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use crate::console::{
    ConsoleLine, ConsoleStream, default_export_dir, default_export_filename, ensure_txt_extension,
    exceeds_clipboard_limit, format_byte_size, write_lines_to_file, write_text_to_file,
};
use crate::state::{AppState, OperationStatus, UiEvent};
use crate::ui::components::{
    BG_TRACK, LOG_BORDER, LOG_CYAN, LOG_GREEN, LOG_RED, LOG_SURFACE, LOG_TEXT, OUTLINE_VARIANT,
    PRIMARY, RADIUS_PILL, TEXT, TEXT_SECONDARY, TEXT_TERTIARY,
};

enum ExportPayload {
    Text(String),
    Lines(Vec<ConsoleLine>),
}

/// 复制选中的控制台文本；若文本超过剪贴板安全上限，则弹窗让用户选择位置导出为 `.txt`。
pub fn copy_or_export_text(
    text: String,
    entity: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) {
    if text.is_empty() {
        return;
    }
    if exceeds_clipboard_limit(text.len()) {
        let size = format_byte_size(text.len());
        entity.update(cx, |state, cx| {
            state.log_info(format!(
                "文本过大（{size}），将导出为 .txt 文件，请选择存储位置"
            ));
            cx.notify();
        });
        prompt_and_export(ExportPayload::Text(text), entity, window, cx);
    } else {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
}

/// 复制全部控制台日志；若总大小超过剪贴板安全上限，则流式导出为 `.txt`。
pub fn copy_or_export_all_console(
    entity: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) {
    let total_bytes = entity.read(cx).console.total_formatted_bytes();
    if total_bytes == 0 {
        return;
    }
    if exceeds_clipboard_limit(total_bytes) {
        let lines = entity.read(cx).console.snapshot_lines();
        let size = format_byte_size(total_bytes);
        entity.update(cx, |state, cx| {
            state.log_info(format!(
                "控制台日志过大（{size}），将导出为 .txt 文件，请选择存储位置"
            ));
            cx.notify();
        });
        prompt_and_export(ExportPayload::Lines(lines), entity, window, cx);
    } else {
        let text = entity.read(cx).console.format_all();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
}

fn prompt_and_export(
    payload: ExportPayload,
    entity: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) {
    let (runtime, event_tx) = entity.read_with(cx, |state, _| {
        (state.runtime.handle(), state.event_tx.clone())
    });
    let dir = default_export_dir();
    let suggested = default_export_filename();
    let receiver = cx.prompt_for_new_path(&dir, Some(&suggested));
    let entity = entity.clone();
    window
        .spawn(cx, async move |cx| match receiver.await {
            Ok(Ok(Some(path))) => {
                let path = ensure_txt_extension(path);
                let write_path = path.clone();
                runtime.spawn(async move {
                    let result = tokio::task::spawn_blocking(move || match payload {
                        ExportPayload::Text(text) => write_text_to_file(&write_path, &text),
                        ExportPayload::Lines(lines) => write_lines_to_file(&write_path, &lines),
                    })
                    .await;
                    let event = match result {
                        Ok(Ok(())) => UiEvent::ConsoleExported(Ok(path)),
                        Ok(Err(error)) => UiEvent::ConsoleExported(Err(error.to_string())),
                        Err(error) => {
                            UiEvent::ConsoleExported(Err(format!("export task failed: {error}")))
                        }
                    };
                    let _ = event_tx.send(event);
                });
            }
            Ok(Ok(None)) => {
                cx.update(|_, app| {
                    entity.update(app, |state, cx| {
                        state.log_info("已取消导出日志");
                        cx.notify();
                    });
                })
                .ok();
            }
            Ok(Err(error)) => {
                cx.update(|_, app| {
                    entity.update(app, |state, cx| {
                        state.log_error(format!("选择导出路径失败: {error:?}"));
                        cx.notify();
                    });
                })
                .ok();
            }
            Err(_) => {}
        })
        .detach();
}

pub fn render(state: &AppState, entity: &Entity<AppState>) -> Div {
    let mut lines: Vec<AnyElement> = Vec::new();
    for (index, line) in state.console.lines().iter().enumerate() {
        if line.stream == ConsoleStream::Separator {
            lines.push(
                div()
                    .w_full()
                    .py(px(5.0))
                    .child(div().h(px(1.0)).w_full().bg(rgb(OUTLINE_VARIANT)))
                    .into_any_element(),
            );
            continue;
        }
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
        lines.push(
            SelectableText::new(
                ElementId::Name(format!("console-line:{index}").into()),
                line.formatted(),
            )
            .text_style(style)
            .document_order(index as u64)
            .into_any_element(),
        );
    }

    let empty = lines.is_empty();
    let mut scroll = div()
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
    if let Some(focus) = state.console_focus.clone() {
        scroll = scroll.on_mouse_down(MouseButton::Left, move |_, window, cx| {
            window.focus(&focus, cx);
        });
    }

    let copy_enabled = !state.last_selection.is_empty() || !empty;
    let total_too_large =
        !empty && state.last_selection.is_empty() && exceeds_clipboard_limit(state.console.total_formatted_bytes());
    let copy_tooltip = if total_too_large {
        "日志较大，点击将导出为 .txt 文件"
    } else {
        "复制选中内容或全部日志（过大时自动导出 .txt）"
    };
    let copy_down_entity = entity.clone();
    let copy_entity = entity.clone();
    let copy = action_button(
        ElementId::Name("console-copy".into()),
        IconName::Copy,
        "复制",
        copy_enabled,
        move |_, window, cx| {
            let current = gpui_kit::base::TextSelection::selected_text(window, cx);
            let saved = copy_entity.update(cx, |state, _| {
                state.copy_button_pressed = false;
                std::mem::take(&mut state.last_selection)
            });
            let selected = if current.is_empty() { saved } else { current };
            gpui_kit::base::TextSelection::clear(window, cx);
            if !selected.is_empty() {
                copy_or_export_text(selected, &copy_entity, window, cx);
            } else {
                copy_or_export_all_console(&copy_entity, window, cx);
            }
            copy_entity.update(cx, |_, cx| cx.notify());
        },
    )
    .tooltip(move |window, cx| Tooltip::new(copy_tooltip).build(window, cx))
    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
        copy_down_entity.update(cx, |state, _| {
            state.copy_button_pressed = true;
        });
    });

    let clear_entity = entity.clone();
    let clear = action_button(
        ElementId::Name("console-clear".into()),
        IconName::Eraser,
        "清空",
        true,
        move |_, _, cx| {
            clear_entity.update(cx, |state, cx| {
                state.console.clear();
                state.last_selection.clear();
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

    let mut card = div()
        .flex()
        .flex_col()
        .size_full()
        .w_full()
        .min_w(px(0.0))
        .bg(rgb(LOG_SURFACE))
        .rounded(px(20.0))
        .border_1()
        .border_color(rgb(LOG_BORDER))
        .overflow_hidden();
    if let Some(focus) = &state.console_focus {
        card = card.track_focus(focus);
    }

    card.child(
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
