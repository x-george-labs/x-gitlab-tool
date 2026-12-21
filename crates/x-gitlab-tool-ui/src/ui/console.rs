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

use std::collections::HashMap;
use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::base::SelectableText;
use gpui_kit::component::Icon;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::{ScrollableElement, ScrollbarAxis};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use crate::app::UiInputs;
use crate::console::{
    ConsoleLine, ConsoleStream, default_export_dir, default_export_filename, ensure_txt_extension,
    exceeds_clipboard_limit, format_byte_size, write_lines_to_file, write_text_to_file,
};
use crate::state::{AppState, OperationStatus, UiEvent};
use crate::ui::components::{
    BG_TRACK, LOG_BORDER, LOG_CYAN, LOG_GREEN, LOG_MATCH_ACTIVE_BG, LOG_MATCH_ACTIVE_ROW_BG,
    LOG_MATCH_BG, LOG_RED, LOG_SURFACE, LOG_TEXT, LOG_YELLOW, ON_PRIMARY_CONTAINER,
    OUTLINE_VARIANT, PRIMARY, PRIMARY_CONTAINER, RADIUS_PILL, SEARCH_BG, TEXT, TEXT_SECONDARY,
    TEXT_TERTIARY,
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
            state.log_warning(crate::tr!("console_text_too_large", size));
            cx.notify();
        });
        prompt_and_export(ExportPayload::Text(text), entity, window, cx);
    } else {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
}

/// 复制全部控制台日志；若总大小超过剪贴板安全上限，则流式导出为 `.txt`。
pub fn copy_or_export_all_console(entity: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let total_bytes = entity.read(cx).console.total_formatted_bytes();
    if total_bytes == 0 {
        return;
    }
    if exceeds_clipboard_limit(total_bytes) {
        let lines = entity.read(cx).console.snapshot_lines();
        let size = format_byte_size(total_bytes);
        entity.update(cx, |state, cx| {
            state.log_warning(crate::tr!("console_log_too_large", size));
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
                        Err(error) => UiEvent::ConsoleExported(Err(crate::tr!(
                            "console_err_export_task_failed",
                            error
                        ))),
                    };
                    let _ = event_tx.send(event);
                });
            }
            Ok(Ok(None)) => {
                cx.update(|_, app| {
                    entity.update(app, |state, cx| {
                        state.log_warning(crate::tr!("log_export_cancelled"));
                        cx.notify();
                    });
                })
                .ok();
            }
            Ok(Err(error)) => {
                cx.update(|_, app| {
                    entity.update(app, |state, cx| {
                        state.log_error(crate::tr!(
                            "console_err_select_export_path",
                            format!("{error:?}")
                        ));
                        cx.notify();
                    });
                })
                .ok();
            }
            Err(_) => {}
        })
        .detach();
}

fn line_color(line: &ConsoleLine) -> u32 {
    match line.stream {
        ConsoleStream::Stderr => LOG_RED,
        ConsoleStream::Success => LOG_GREEN,
        ConsoleStream::Warning => LOG_YELLOW,
        ConsoleStream::Info => LOG_CYAN,
        ConsoleStream::Stdout => LOG_TEXT,
        ConsoleStream::Separator => OUTLINE_VARIANT,
    }
}

fn search_box(inputs: &UiInputs) -> Div {
    let input = Input::new(&inputs.console_search)
        .w_full()
        .cleanable(true)
        .appearance(true)
        .bordered(true)
        .focus_bordered(true)
        .bg(rgb(SEARCH_BG))
        .border_color(rgb(OUTLINE_VARIANT))
        .rounded(px(RADIUS_PILL))
        .text_size(px(11.5))
        .prefix(
            div().pl(px(2.0)).child(
                Icon::new(IconName::Search)
                    .size(px(12.5))
                    .text_color(rgb(TEXT_TERTIARY)),
            ),
        );
    let input = Styled::h(input, px(25.0));
    div().w(px(200.0)).flex_shrink_0().child(input)
}

fn nav_icon_button(
    id: ElementId,
    icon: IconName,
    tooltip: &'static str,
    enabled: bool,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let color = if enabled { PRIMARY } else { TEXT_TERTIARY };
    let base = div()
        .id(id)
        .size(px(22.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_PILL))
        .text_color(rgb(color))
        .child(Icon::new(icon).size(px(12.5)))
        .tooltip(move |window, cx| Tooltip::new(tooltip).build(window, cx));
    if enabled {
        base.hover(|this| this.bg(rgb(BG_TRACK))).on_click(handler)
    } else {
        base
    }
}

pub fn render(state: &AppState, inputs: &UiInputs, entity: &Entity<AppState>) -> Div {
    let wrap = state.console_wrap;
    let search_active = !state.console_search_query.is_empty();
    let total_matches = state.console_search_matches.len();
    let active_match_index = state.console_search_current;

    // 按行归类所有搜索命中，同时标记当前激活的命中项以区分高亮样式。
    let mut highlights_by_line: HashMap<usize, Vec<(Range<usize>, bool)>> = HashMap::new();
    for (match_idx, matched) in state.console_search_matches.iter().enumerate() {
        let is_active = active_match_index == Some(match_idx);
        highlights_by_line
            .entry(matched.line_index)
            .or_default()
            .push((matched.byte_range.clone(), is_active));
    }

    let match_style = HighlightStyle {
        color: Some(rgb(TEXT).into()),
        background_color: Some(rgb(LOG_MATCH_BG).into()),
        ..Default::default()
    };
    let active_match_style = HighlightStyle {
        color: Some(rgb(TEXT).into()),
        font_weight: Some(FontWeight::BOLD),
        background_color: Some(rgb(LOG_MATCH_ACTIVE_BG).into()),
        ..Default::default()
    };

    let white_space = if wrap {
        WhiteSpace::Normal
    } else {
        WhiteSpace::Nowrap
    };

    let mut lines: Vec<AnyElement> = Vec::with_capacity(state.console.lines().len());
    for (index, line) in state.console.lines().iter().enumerate() {
        if line.stream == ConsoleStream::Separator {
            let sep = if wrap {
                div()
                    .w_full()
                    .py(px(5.0))
                    .child(div().h(px(1.0)).w_full().bg(rgb(OUTLINE_VARIANT)))
            } else {
                div()
                    .min_w_full()
                    .py(px(5.0))
                    .child(div().h(px(1.0)).w_full().bg(rgb(OUTLINE_VARIANT)))
            };
            lines.push(sep.into_any_element());
            continue;
        }
        let color = line_color(line);
        let style = TextStyleRefinement {
            color: Some(rgb(color).into()),
            white_space: Some(white_space),
            font_family: Some("Consolas".into()),
            ..Default::default()
        };
        let mut text = SelectableText::new(
            ElementId::Name(format!("console-line:{index}").into()),
            line.formatted(),
        )
        .text_style(style)
        .document_order(index as u64);

        let mut is_active_row = false;
        if let Some(line_hits) = highlights_by_line.get(&index) {
            let styled_ranges: Vec<(Range<usize>, HighlightStyle)> = line_hits
                .iter()
                .map(|(range, is_active)| {
                    if *is_active {
                        is_active_row = true;
                        (range.clone(), active_match_style)
                    } else {
                        (range.clone(), match_style)
                    }
                })
                .collect();
            text = text.highlights(styled_ranges);
            // 折行模式下借助 on_reveal 将超长折行日志中的精确命中子行居中到视口；
            // 非折行模式下由 scroll_to_active_console_match 直接同步控制 X/Y 居中偏移。
            if wrap
                && let Some((active_range, _)) = line_hits.iter().find(|(_, is_active)| *is_active)
            {
                let reveal_handle = state.console_scroll.clone();
                text =
                    text.reveal_range(active_range.clone())
                        .on_reveal(move |line_bounds, _, _| {
                            let viewport = reveal_handle.bounds();
                            if viewport.size.height <= px(0.0) {
                                return;
                            }
                            if line_bounds.top() < viewport.top() + px(8.0)
                                || line_bounds.bottom() > viewport.bottom() - px(8.0)
                            {
                                let desired_top = viewport.top()
                                    + (viewport.size.height - line_bounds.size.height) * 0.5;
                                let current = reveal_handle.offset();
                                reveal_handle.set_offset(point(
                                    px(0.0),
                                    current.y + (desired_top - line_bounds.top()),
                                ));
                            }
                        });
            }
        }

        if wrap {
            let mut row = div().w_full().min_w(px(0.0)).child(text);
            if is_active_row {
                row = row
                    .px(px(4.0))
                    .rounded(px(4.0))
                    .bg(rgb(LOG_MATCH_ACTIVE_ROW_BG));
            }
            lines.push(row.into_any_element());
        } else if is_active_row {
            lines.push(
                div()
                    .flex_none()
                    .min_w_full()
                    .px(px(4.0))
                    .rounded(px(4.0))
                    .bg(rgb(LOG_MATCH_ACTIVE_ROW_BG))
                    .child(text)
                    .into_any_element(),
            );
        } else {
            lines.push(div().flex_none().child(text).into_any_element());
        }
    }

    let empty = lines.is_empty();
    let key_entity = entity.clone();
    let key_search_input = inputs.console_search.clone();
    let scroll_entity = entity.clone();
    let mut scroll_area = div()
        .id(ElementId::Name("console-scroll".into()))
        .size_full()
        .flex()
        .flex_col()
        .gap_1()
        .px(px(20.0))
        .py(px(12.0));
    scroll_area = if wrap {
        scroll_area.overflow_y_scroll()
    } else {
        // 非折行模式下使用 items_start 避免 Taffy 将子项宽度拉伸/限制在视口宽度内，
        // 从而正确计算超长行的 content_size.width 并启用横向滚动条。
        scroll_area.items_start().overflow_scroll()
    };
    scroll_area = scroll_area
        .track_scroll(&state.console_scroll)
        .children(lines)
        .on_scroll(move |event, _, cx| {
            let delta_y = match event.delta {
                ScrollDelta::Lines(delta) => delta.y,
                ScrollDelta::Pixels(delta) => f32::from(delta.y),
            };
            if delta_y > 0.0 {
                scroll_entity.update(cx, |state, _| {
                    state.console_auto_scroll = false;
                });
            }
        })
        // 类 Vim 快捷键：控制台聚焦时支持 n（下一个）、N（上一个）、/（聚焦搜索框）、Esc（清除高亮）。
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let mods = event.keystroke.modifiers;
            if mods.control || mods.alt || mods.platform {
                return;
            }
            let key = event.keystroke.key.as_str();
            if key.eq_ignore_ascii_case("n") {
                let has_matches = !key_entity.read(cx).console_search_matches.is_empty();
                if has_matches {
                    key_entity.update(cx, |state, cx| {
                        if mods.shift || key == "N" {
                            state.console_search_prev();
                        } else {
                            state.console_search_next();
                        }
                        cx.notify();
                    });
                }
            } else if key == "/" && !mods.shift {
                let fh = key_search_input.read(cx).focus_handle(cx);
                window.focus(&fh, cx);
            } else if key == "escape" && !key_entity.read(cx).console_search_query.is_empty() {
                key_search_input.update(cx, |input, cx| {
                    if !input.value().is_empty() {
                        input.set_value(String::new(), window, cx);
                    }
                });
                key_entity.update(cx, |state, cx| {
                    state.clear_console_search();
                    cx.notify();
                });
            }
        });
    if let Some(focus) = state.console_focus.clone() {
        scroll_area = scroll_area.track_focus(&focus).on_mouse_down(
            MouseButton::Left,
            move |_, window, cx| {
                window.focus(&focus, cx);
            },
        );
    }

    let scrollbar_axis = if wrap {
        ScrollbarAxis::Vertical
    } else {
        ScrollbarAxis::Both
    };
    let scroll = div()
        .relative()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0))
        .w_full()
        .overflow_hidden()
        .child(scroll_area)
        .scrollbar(&state.console_scroll, scrollbar_axis);

    let copy_enabled = !state.last_selection.is_empty() || !empty;
    let total_too_large = !empty
        && state.last_selection.is_empty()
        && exceeds_clipboard_limit(state.console.total_formatted_bytes());
    let copy_tooltip = if total_too_large {
        crate::tr!("console_copy_tooltip_large")
    } else {
        crate::tr!("console_copy_tooltip")
    };
    let copy_down_entity = entity.clone();
    let copy_entity = entity.clone();
    let copy = action_button(
        ElementId::Name("console-copy".into()),
        IconName::Copy,
        crate::i18n::tr("console_copy"),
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
    .tooltip(move |window, cx| Tooltip::new(copy_tooltip.clone()).build(window, cx))
    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
        copy_down_entity.update(cx, |state, _| {
            state.copy_button_pressed = true;
        });
    });

    let clear_entity = entity.clone();
    let clear_search = inputs.console_search.clone();
    let clear = action_button(
        ElementId::Name("console-clear".into()),
        IconName::Eraser,
        crate::i18n::tr("console_clear"),
        true,
        move |_, window, cx| {
            clear_search.update(cx, |input, cx| {
                if !input.value().is_empty() {
                    input.set_value(String::new(), window, cx);
                }
            });
            clear_entity.update(cx, |state, cx| {
                state.console.clear();
                state.clear_console_search();
                state.last_selection.clear();
                cx.notify();
            });
        },
    );

    let prev_entity = entity.clone();
    let prev_btn = nav_icon_button(
        ElementId::Name("console-search-prev".into()),
        IconName::ArrowUp,
        crate::i18n::tr("console_prev_tooltip"),
        total_matches > 0,
        move |_, _, cx| {
            prev_entity.update(cx, |state, cx| {
                state.console_search_prev();
                cx.notify();
            });
        },
    );

    let next_entity = entity.clone();
    let next_btn = nav_icon_button(
        ElementId::Name("console-search-next".into()),
        IconName::ArrowDown,
        crate::i18n::tr("console_next_tooltip"),
        total_matches > 0,
        move |_, _, cx| {
            next_entity.update(cx, |state, cx| {
                state.console_search_next();
                cx.notify();
            });
        },
    );

    let wrap_entity = entity.clone();
    let wrap_tooltip = if wrap {
        crate::tr!("console_wrap_on_tooltip")
    } else {
        crate::tr!("console_wrap_off_tooltip")
    };
    let wrap_btn = toggle_button(
        ElementId::Name("console-wrap".into()),
        IconName::TextWrap,
        crate::i18n::tr("console_wrap"),
        wrap,
        move |_, window, cx| {
            wrap_entity.update(cx, |state, cx| {
                state.toggle_console_wrap();
                cx.notify();
            });
            let defer_entity = wrap_entity.clone();
            window.defer(cx, move |_, cx| {
                defer_entity.update(cx, |state, cx| {
                    if state.active_console_match().is_some() {
                        state.scroll_to_active_console_match();
                        cx.notify();
                    }
                });
            });
        },
    )
    .tooltip(move |window, cx| Tooltip::new(wrap_tooltip.clone()).build(window, cx));

    let (dot, status) = match state.operation.status {
        OperationStatus::Running => (LOG_GREEN, crate::tr!("console_status_live")),
        OperationStatus::Stopping => (LOG_YELLOW, crate::tr!("console_status_stopping")),
        OperationStatus::Idle => (TEXT_TERTIARY, crate::tr!("console_status_ready")),
    };

    let mut controls = div().flex().flex_row().items_center().gap_1();
    controls = controls.child(search_box(inputs));
    if search_active {
        let counter_text = if total_matches == 0 {
            "0/0".to_string()
        } else {
            format!(
                "{}/{}",
                active_match_index.map_or(1, |idx| idx + 1),
                total_matches
            )
        };
        let counter_color = if total_matches == 0 {
            LOG_RED
        } else {
            TEXT_SECONDARY
        };
        controls = controls.child(
            div()
                .px(px(4.0))
                .text_size(px(11.0))
                .text_color(rgb(counter_color))
                .child(counter_text),
        );
    }
    controls = controls
        .child(prev_btn)
        .child(next_btn)
        .child(div().w(px(1.0)).h(px(14.0)).mx(px(4.0)).bg(rgb(LOG_BORDER)))
        .child(wrap_btn)
        .child(copy)
        .child(clear);

    let card = div()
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
                            .child(crate::tr!("console_title")),
                    )
                    .child(div().size(px(6.0)).rounded(px(3.0)).bg(rgb(dot)))
                    .child(
                        div()
                            .text_color(rgb(TEXT_TERTIARY))
                            .text_size(px(12.0))
                            .child(status),
                    ),
            )
            .child(controls),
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
                .child(crate::tr!("console_empty_title")),
        )
        .child(
            div()
                .text_size(px(11.5))
                .text_color(rgb(TEXT_TERTIARY))
                .child(crate::tr!("console_empty_subtitle")),
        )
}

fn toggle_button(
    id: ElementId,
    icon: IconName,
    label: &'static str,
    active: bool,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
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
        .child(Icon::new(icon).size(px(12.0)))
        .child(label);
    if active {
        base.bg(rgb(PRIMARY_CONTAINER))
            .text_color(rgb(ON_PRIMARY_CONTAINER))
            .on_click(handler)
    } else {
        base.text_color(rgb(TEXT_SECONDARY))
            .hover(|this| this.bg(rgb(BG_TRACK)).text_color(rgb(PRIMARY)))
            .on_click(handler)
    }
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
