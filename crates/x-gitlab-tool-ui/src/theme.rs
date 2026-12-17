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

//! 窗口尺寸与全局 Material 3 主题。

use gpui_kit::component::{Theme, ThemeTokens, TitleBar};
use gpui_kit::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, rgb, size};

use crate::ui::components::{
    BG_PAGE, DANGER, DANGER_HOVER, ON_PRIMARY, ON_PRIMARY_CONTAINER, OUTLINE_VARIANT, PRIMARY,
    PRIMARY_CONTAINER, SURFACE, SURFACE_CONTAINER, SURFACE_CONTAINER_LOW, TEXT, TEXT_SECONDARY,
};

pub const WINDOW_WIDTH: f32 = 1200.0;
pub const WINDOW_HEIGHT: f32 = 800.0;
pub const MIN_WIDTH: f32 = 980.0;
pub const MIN_HEIGHT: f32 = 680.0;
pub const TITLE_BAR_HEIGHT: f32 = 34.0;

pub const APP_ID: &str = "com.x-george-labs.x-gitlab-tool";

fn titlebar_options() -> TitlebarOptions {
    let mut titlebar = TitleBar::title_bar_options();
    titlebar.title = Some("x-gitlab-tool".into());
    titlebar
}

pub fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)),
            cx,
        ))),
        window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
        titlebar: Some(titlebar_options()),
        app_id: Some(APP_ID.into()),
        ..TitleBar::window_options()
    }
}

/// 把 gpui-kit 的全局主题调成应用的 Material 3 令牌。
pub fn apply_material_theme(cx: &mut App) {
    let theme = Theme::global_mut(cx);
    theme.font_family = "Segoe UI".into();
    theme.font_size = px(14.0);
    theme.mono_font_family = "Consolas".into();
    theme.mono_font_size = px(13.0);
    theme.radius = px(12.0);
    theme.radius_lg = px(20.0);
    theme.window_radius = px(28.0);
    theme.shadow = true;

    theme.colors.background = rgb(BG_PAGE).into();
    theme.colors.foreground = rgb(TEXT).into();
    theme.colors.primary = rgb(PRIMARY).into();
    theme.colors.primary_foreground = rgb(ON_PRIMARY).into();
    theme.colors.secondary = rgb(PRIMARY_CONTAINER).into();
    theme.colors.secondary_foreground = rgb(ON_PRIMARY_CONTAINER).into();
    theme.colors.secondary_hover = rgb(SURFACE_CONTAINER).into();
    theme.colors.secondary_active = rgb(OUTLINE_VARIANT).into();
    theme.colors.muted = rgb(SURFACE_CONTAINER_LOW).into();
    theme.colors.muted_foreground = rgb(TEXT_SECONDARY).into();
    theme.colors.accent = rgb(PRIMARY_CONTAINER).into();
    theme.colors.accent_foreground = rgb(ON_PRIMARY_CONTAINER).into();
    theme.colors.border = rgb(OUTLINE_VARIANT).into();
    theme.colors.input = rgb(OUTLINE_VARIANT).into();
    theme.colors.ring = rgb(PRIMARY).into();
    theme.colors.danger = rgb(DANGER).into();
    theme.colors.danger_foreground = rgb(ON_PRIMARY).into();
    theme.colors.danger_hover = rgb(DANGER_HOVER).into();
    theme.colors.danger_active = rgb(DANGER_HOVER).into();
    theme.colors.caret = rgb(PRIMARY).into();
    theme.colors.title_bar = rgb(BG_PAGE).into();
    theme.colors.title_bar_border = rgb(BG_PAGE).into();
    theme.colors.popover = rgb(SURFACE).into();
    theme.colors.popover_foreground = rgb(TEXT).into();
    theme.colors.sidebar = rgb(SURFACE).into();
    theme.colors.sidebar_foreground = rgb(TEXT).into();
    theme.colors.group_box = rgb(SURFACE_CONTAINER_LOW).into();
    theme.colors.group_box_foreground = rgb(TEXT).into();
    theme.colors.button = rgb(SURFACE_CONTAINER_LOW).into();
    theme.colors.button_hover = rgb(PRIMARY_CONTAINER).into();
    theme.colors.button_active = rgb(PRIMARY_CONTAINER).into();
    theme.colors.button_foreground = rgb(TEXT).into();
    theme.colors.button_primary = rgb(PRIMARY).into();
    theme.colors.button_primary_hover = rgb(0x414CC0).into();
    theme.colors.button_primary_active = rgb(0x3A44B0).into();
    theme.colors.button_primary_foreground = rgb(ON_PRIMARY).into();

    theme.tokens = ThemeTokens::from(&theme.colors);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_is_1200_by_800() {
        assert_eq!(WINDOW_WIDTH, 1200.0);
        assert_eq!(WINDOW_HEIGHT, 800.0);
    }

    #[test]
    fn minimum_window_is_980_by_680() {
        assert_eq!(MIN_WIDTH, 980.0);
        assert_eq!(MIN_HEIGHT, 680.0);
    }

    #[test]
    fn titlebar_uses_custom_transparent_chrome() {
        let titlebar = titlebar_options();
        assert!(titlebar.appears_transparent);
        assert_eq!(titlebar.title.as_deref(), Some("x-gitlab-tool"));
        assert!(titlebar.traffic_light_position.is_some());
        assert!(TitleBar::window_options().app_owns_titlebar_drag);
    }
}
