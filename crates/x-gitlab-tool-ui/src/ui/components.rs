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

//! 全局设计令牌与通用组件（Material 3 风格）。

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    App, ClickEvent, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
    rgb,
};

// 页面与容器
pub const BG_PAGE: u32 = 0xF5F5FA;
pub const SURFACE: u32 = 0xFFFFFF;
pub const SURFACE_CONTAINER_LOW: u32 = 0xF7F7FB;
pub const SURFACE_CONTAINER: u32 = 0xEDEDF4;
pub const SEARCH_BG: u32 = 0xF0F0F6;

// 文本
pub const TEXT: u32 = 0x1B1B21;
pub const TEXT_SECONDARY: u32 = 0x5B5D70;
pub const TEXT_TERTIARY: u32 = 0x8A8B9C;
pub const PLACEHOLDER: u32 = 0x9A9BAE;

// 边框
pub const OUTLINE: u32 = 0xC7C5D2;
pub const OUTLINE_VARIANT: u32 = 0xE3E1EC;

// 主色 / 状态色
pub const PRIMARY: u32 = 0x4F5BD5;
pub const PRIMARY_HOVER: u32 = 0x414CC0;
pub const ON_PRIMARY: u32 = 0xFFFFFF;
pub const PRIMARY_CONTAINER: u32 = 0xE2E4FF;
pub const ON_PRIMARY_CONTAINER: u32 = 0x1B1B5E;
pub const SUCCESS: u32 = 0x2F9E6E;
pub const WARNING: u32 = 0xB26A00;
pub const DANGER: u32 = 0xBA1A1A;
pub const DANGER_HOVER: u32 = 0x93000A;
pub const DANGER_SOFT: u32 = 0xFFEDEA;
pub const DANGER_BORDER: u32 = 0xF5C6C0;

// 兼容旧令牌名
pub const BG: u32 = SURFACE;
pub const BG_LIGHT: u32 = SURFACE_CONTAINER_LOW;
pub const BG_TRACK: u32 = SURFACE_CONTAINER;
pub const BORDER: u32 = OUTLINE_VARIANT;
pub const BORDER_STRONG: u32 = OUTLINE;
pub const PRIMARY_SOFT: u32 = PRIMARY_CONTAINER;

// 圆角与尺寸
pub const RADIUS_FIELD: f32 = 12.0;
pub const RADIUS_CARD: f32 = 28.0;
pub const RADIUS_CONTROL: f32 = 12.0;
pub const RADIUS_TAG: f32 = 8.0;
pub const RADIUS_PILL: f32 = 999.0;
pub const FIELD_HEIGHT: f32 = 42.0;
pub const BUTTON_HEIGHT: f32 = 36.0;
pub const ICON_BUTTON_SIZE: f32 = 32.0;
pub const BADGE_HEIGHT: f32 = 20.0;
pub const SMALL_BADGE_HEIGHT: f32 = 18.0;
pub const ROW_HEIGHT: f32 = 38.0;

// 日志区
pub const LOG_SURFACE: u32 = 0xFBFBFE;
pub const LOG_BORDER: u32 = 0xE7E7F0;
pub const LOG_TEXT: u32 = 0x3A3B47;
pub const LOG_TIME: u32 = 0x8B8B9E;
pub const LOG_CYAN: u32 = 0x3B5BDB;
pub const LOG_YELLOW: u32 = WARNING;
pub const LOG_GREEN: u32 = 0x2F9E6E;
pub const LOG_RED: u32 = 0xC0392B;
pub const LOG_LINK: u32 = 0x4F5BD5;
pub const LOG_BG: u32 = LOG_SURFACE;
pub const LOG_MATCH_BG: u32 = 0xFEF08A;
pub const LOG_MATCH_ACTIVE_BG: u32 = 0xF59E0B;
pub const LOG_MATCH_ACTIVE_ROW_BG: u32 = 0xFFFBEB;

#[derive(Clone, Copy)]
pub enum EpButtonKind {
    Primary,
    Default,
    Danger,
    DangerSoft,
    Success,
}

/// 统一样式按钮：Material 3 胶囊按钮，44px 高，带 hover/disabled。
pub fn ep_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: EpButtonKind,
    enabled: bool,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (bg, fg, border, hover) = match (kind, enabled) {
        (_, false) => (SURFACE_CONTAINER, TEXT_TERTIARY, SURFACE_CONTAINER, None),
        (EpButtonKind::Primary | EpButtonKind::Success, true) => {
            (PRIMARY, ON_PRIMARY, PRIMARY, Some(PRIMARY_HOVER))
        }
        (EpButtonKind::Default, true) => (SURFACE, PRIMARY, OUTLINE, Some(PRIMARY_CONTAINER)),
        (EpButtonKind::Danger, true) => (DANGER, ON_PRIMARY, DANGER, Some(DANGER_HOVER)),
        (EpButtonKind::DangerSoft, true) => (DANGER_SOFT, DANGER, DANGER_SOFT, Some(0xFFDAD6)),
    };

    let mut base = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .h(px(BUTTON_HEIGHT))
        .px(px(16.0))
        .rounded(px(RADIUS_PILL))
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .border_1()
        .border_color(rgb(border))
        .text_size(px(13.5))
        .font_weight(FontWeight::MEDIUM)
        .child(label.into());

    if let Some(hover) = hover {
        base = base.hover(move |this| this.bg(rgb(hover)));
    }

    if enabled {
        base.on_click(handler)
    } else {
        base
    }
}

/// 白色圆角卡片。
pub fn card() -> Div {
    div()
        .bg(rgb(SURFACE))
        .rounded(px(RADIUS_CARD))
        .border_1()
        .border_color(rgb(OUTLINE_VARIANT))
}

/// 1px 水平分隔线。
pub fn divider() -> Div {
    div().h(px(1.0)).w_full().bg(rgb(OUTLINE_VARIANT))
}

pub fn heading(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .child(text.into())
        .text_color(rgb(TEXT))
        .font_weight(FontWeight::MEDIUM)
}

pub fn muted(text: impl Into<SharedString>) -> impl IntoElement {
    div().child(text.into()).text_color(rgb(TEXT_SECONDARY))
}

pub fn empty(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .p_4()
        .child(text.into())
        .text_color(rgb(TEXT_SECONDARY))
}

pub fn field_label(text: impl Into<SharedString>) -> impl IntoElement {
    div().child(text.into()).text_color(rgb(TEXT_SECONDARY))
}

fn field_label_chip(label: SharedString, required: bool) -> Div {
    let text = if required {
        format!("{label} *")
    } else {
        label.to_string()
    };
    div()
        .absolute()
        .top(px(-7.0))
        .left(px(12.0))
        .h(px(13.0))
        .px(px(4.0))
        .flex()
        .items_center()
        .bg(rgb(SURFACE))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(if required { PRIMARY } else { TEXT_SECONDARY }))
        .child(text)
}

/// 带浮动标签的外框；`control` 自行负责 52px 高度。
pub fn field_shell(
    label: impl Into<SharedString>,
    required: bool,
    control: impl IntoElement,
    helper: Option<&'static str>,
) -> Div {
    let mut wrapper = div().relative().w_full().pt(px(8.0)).child(
        div()
            .relative()
            .w_full()
            .child(control)
            .child(field_label_chip(label.into(), required)),
    );
    if let Some(helper) = helper {
        wrapper = wrapper.child(
            div()
                .px(px(12.0))
                .pt(px(6.0))
                .text_size(px(11.5))
                .text_color(rgb(TEXT_SECONDARY))
                .child(helper),
        );
    }
    wrapper
}

/// 标准 Material 输入框（52px、浮动标签）。
pub fn material_input(
    label: impl Into<SharedString>,
    state: &Entity<InputState>,
    required: bool,
    helper: Option<&'static str>,
) -> Div {
    let input = Input::new(state)
        .w_full()
        .appearance(true)
        .bordered(true)
        .focus_bordered(true)
        .bg(rgb(SURFACE))
        .border_color(rgb(OUTLINE))
        .rounded(px(RADIUS_FIELD))
        .text_size(px(13.5));
    let input = Styled::h(input, px(FIELD_HEIGHT));
    field_shell(label, required, div().w_full().child(input), helper)
}

/// 只读值字段，与输入框保持同一栅格。
pub fn readonly_field(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
    let value = value.into();
    let display: SharedString = if value.is_empty() {
        "—".into()
    } else {
        value
    };
    let control = div()
        .h(px(FIELD_HEIGHT))
        .w_full()
        .px(px(16.0))
        .flex()
        .items_center()
        .rounded(px(RADIUS_FIELD))
        .border_1()
        .border_color(rgb(OUTLINE_VARIANT))
        .bg(rgb(SURFACE_CONTAINER_LOW))
        .text_color(rgb(TEXT_SECONDARY))
        .text_size(px(13.0))
        .child(display);
    field_shell(label, false, control, None)
}

/// 图标按钮（40px 圆形，带可选 Tooltip）。
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: IconName,
    tooltip: Option<&'static str>,
    active: bool,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut button = div()
        .id(id)
        .size(px(ICON_BUTTON_SIZE))
        .rounded(px(RADIUS_PILL))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(if active { PRIMARY_CONTAINER } else { SURFACE }))
        .border_1()
        .border_color(rgb(if active {
            PRIMARY_CONTAINER
        } else {
            OUTLINE_VARIANT
        }))
        .text_color(rgb(if active {
            ON_PRIMARY_CONTAINER
        } else {
            TEXT_SECONDARY
        }))
        .hover(|this| this.bg(rgb(BG_TRACK)).text_color(rgb(PRIMARY)))
        .child(Icon::new(icon).size(px(15.0)))
        .on_click(handler);

    if let Some(text) = tooltip {
        button = button.tooltip(move |window, cx| Tooltip::new(text).build(window, cx));
    }
    button
}

pub fn count_badge(count: usize) -> Div {
    div()
        .h(px(BADGE_HEIGHT))
        .px(px(8.0))
        .rounded(px(RADIUS_PILL))
        .bg(rgb(PRIMARY_CONTAINER))
        .text_color(rgb(ON_PRIMARY_CONTAINER))
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .child(count.to_string())
}

pub fn small_badge(text: impl Into<SharedString>, bg: u32, fg: u32) -> Div {
    div()
        .h(px(SMALL_BADGE_HEIGHT))
        .px(px(6.0))
        .rounded(px(RADIUS_TAG))
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .child(text.into())
}

pub fn icon_badge(icon: IconName, text: impl Into<SharedString>, bg: u32, fg: u32) -> Div {
    div()
        .h(px(SMALL_BADGE_HEIGHT))
        .px(px(6.0))
        .rounded(px(RADIUS_TAG))
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .gap_1()
        .child(Icon::new(icon).size(px(11.0)))
        .child(text.into())
}

pub fn visibility_badge(visibility: &str) -> Option<Div> {
    match visibility {
        "private" => Some(icon_badge(
            IconName::Lock,
            crate::tr!("badge_private"),
            PRIMARY_CONTAINER,
            ON_PRIMARY_CONTAINER,
        )),
        "internal" => Some(icon_badge(
            IconName::Globe,
            crate::tr!("badge_internal"),
            SURFACE_CONTAINER,
            TEXT_SECONDARY,
        )),
        _ => None,
    }
}

pub fn empty_state(
    icon: IconName,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .w_full()
        .px_4()
        .py(px(28.0))
        .child(
            div()
                .size(px(40.0))
                .rounded(px(RADIUS_PILL))
                .bg(rgb(SURFACE_CONTAINER))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(icon)
                        .size(px(18.0))
                        .text_color(rgb(TEXT_TERTIARY)),
                ),
        )
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(TEXT))
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(rgb(TEXT_SECONDARY))
                .text_center()
                .child(subtitle.into()),
        )
}
