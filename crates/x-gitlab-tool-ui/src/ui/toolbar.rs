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

//! 顶部自绘标题栏、视图切换、协议切换与头像菜单。
use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, TitleBar};
use gpui_kit::{
    Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use x_gitlab_tool::config::CloneProtocol;

use crate::app;
use crate::state::{AppState, Page, ViewMode};
use crate::theme::TITLE_BAR_HEIGHT;
use crate::ui::components::{
    BG_PAGE, BG_TRACK, ON_PRIMARY_CONTAINER, OUTLINE_VARIANT, PRIMARY, PRIMARY_CONTAINER,
    RADIUS_PILL, SURFACE, SURFACE_CONTAINER, TEXT, TEXT_SECONDARY,
};
use crate::ui::profiles;

pub fn render(state: &AppState, entity: &Entity<AppState>) -> Div {
    let mut title = div()
        .flex()
        .flex_row()
        .items_center()
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(TEXT_SECONDARY))
        .child("x-gitlab-tool");
    if !cfg!(target_os = "macos") {
        title = title.pl(px(16.0));
    }

    let title_bar = TitleBar::new()
        .h(px(TITLE_BAR_HEIGHT))
        .bg(rgb(BG_PAGE))
        .border_b_0()
        .child(title);

    let mut actions = div().flex().flex_row().items_center().gap_3();

    if state.page != Page::Profiles {
        if state.mode == ViewMode::Remote {
            actions = actions.child(protocol_switch(state, entity));
        }
        actions = actions.child(mode_switch(state, entity));
    }

    actions = actions
        .child(language_switch(entity))
        .child(avatar(state, entity));

    let action_bar = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .w_full()
        .h(px(52.0))
        .px(px(28.0))
        .flex_shrink_0()
        .child(actions);

    div()
        .flex()
        .flex_col()
        .w_full()
        .flex_shrink_0()
        .child(title_bar)
        .child(action_bar)
}

/// 一体式分段开关：本地仓库 | 远端仓库。
fn mode_switch(state: &AppState, entity: &Entity<AppState>) -> Div {
    div()
        .flex()
        .flex_row()
        .gap_1()
        .p(px(3.0))
        .rounded(px(RADIUS_PILL))
        .bg(rgb(SURFACE_CONTAINER))
        .child(segment(
            crate::i18n::tr("mode_local"),
            state.mode == ViewMode::Local,
            ViewMode::Local,
            entity,
        ))
        .child(segment(
            crate::i18n::tr("mode_remote"),
            state.mode == ViewMode::Remote,
            ViewMode::Remote,
            entity,
        ))
}

/// 顶部中英文切换按钮。
fn language_switch(entity: &Entity<AppState>) -> impl IntoElement {
    let current = crate::i18n::current();
    let label = match current {
        crate::i18n::Lang::Zh => "中文",
        crate::i18n::Lang::En => "EN",
    };
    let tooltip = match current {
        crate::i18n::Lang::Zh => crate::i18n::tr("lang_tooltip_to_en"),
        crate::i18n::Lang::En => crate::i18n::tr("lang_tooltip_to_zh"),
    };
    let entity = entity.clone();
    div()
        .id(ElementId::Name("language-switch".into()))
        .h(px(34.0))
        .px(px(12.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .rounded(px(RADIUS_PILL))
        .bg(rgb(SURFACE_CONTAINER))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(TEXT_SECONDARY))
        .hover(|this| this.bg(rgb(BG_TRACK)).text_color(rgb(PRIMARY)))
        .child(
            Icon::new(IconName::Globe)
                .size(px(14.0))
                .text_color(rgb(TEXT_SECONDARY)),
        )
        .child(label)
        .tooltip(move |window, cx| Tooltip::new(tooltip).build(window, cx))
        .on_click(move |_, window, cx| {
            app::toggle_language(&entity, window, cx);
        })
}

fn segment(
    label: &'static str,
    active: bool,
    mode: ViewMode,
    entity: &Entity<AppState>,
) -> impl IntoElement {
    let entity = entity.clone();
    let base = div()
        .id(ElementId::Name(format!("mode-seg:{label}").into()))
        .h(px(28.0))
        .px(px(14.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_PILL))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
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
            state.set_mode(mode);
            cx.notify();
        });
        match mode {
            ViewMode::Remote => app::reload_remote_current(&entity, cx),
            ViewMode::Local => app::load_local_repo_statuses(&entity, cx),
        }
    })
}

/// 圆形头像按钮：主界面点击打开 Profile 菜单，Profile 页点击返回主界面。
pub fn avatar(state: &AppState, entity: &Entity<AppState>) -> impl IntoElement {
    let full_name = state
        .active_profile()
        .map(|profile| profile.name.clone())
        .unwrap_or_else(|| "Avatar".to_string());
    let label: String = full_name.chars().take(2).collect();
    let tooltip_text = full_name.clone();
    let entity = entity.clone();
    div()
        .id(ElementId::Name("avatar".into()))
        .size(px(32.0))
        .rounded(px(RADIUS_PILL))
        .bg(rgb(PRIMARY_CONTAINER))
        .text_color(rgb(ON_PRIMARY_CONTAINER))
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .items_center()
        .justify_center()
        .child(label)
        .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx))
        .on_click(move |_, _, cx| {
            entity.update(cx, |state, cx| {
                if state.page == Page::Profiles {
                    state.set_page(Page::Main);
                } else {
                    state.profile_menu_open = !state.profile_menu_open;
                }
                cx.notify();
            });
        })
}

fn protocol_switch(state: &AppState, entity: &Entity<AppState>) -> Div {
    div()
        .flex()
        .flex_row()
        .gap_1()
        .p(px(3.0))
        .rounded(px(RADIUS_PILL))
        .bg(rgb(SURFACE_CONTAINER))
        .child(protocol_segment(
            "SSH",
            state.clone_protocol == CloneProtocol::Ssh,
            CloneProtocol::Ssh,
            entity,
        ))
        .child(protocol_segment(
            "HTTP",
            state.clone_protocol == CloneProtocol::Http,
            CloneProtocol::Http,
            entity,
        ))
}

fn protocol_segment(
    label: &'static str,
    active: bool,
    protocol: CloneProtocol,
    entity: &Entity<AppState>,
) -> impl IntoElement {
    let entity = entity.clone();
    let base = div()
        .id(ElementId::Name(format!("protocol:{label}").into()))
        .h(px(28.0))
        .px(px(14.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_PILL))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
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
            state.clone_protocol = protocol;
            cx.notify();
        });
    })
}

/// 头像下拉菜单：Profile 列表 + 新增 Profile。
pub fn render_profile_menu(state: &AppState, entity: &Entity<AppState>) -> Div {
    let active_id = state.active.as_ref().map(|profile| profile.id);
    let mut menu = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .w(px(248.0))
        .p(px(6.0))
        .bg(rgb(SURFACE))
        .rounded(px(20.0))
        .border_1()
        .border_color(rgb(OUTLINE_VARIANT))
        .shadow_md()
        .overflow_hidden();

    for profile in &state.profiles {
        let id = profile.id;
        let name = profile.name.clone();
        let is_active = active_id == Some(id);
        let item_entity = entity.clone();
        menu = menu.child(
            div()
                .id(ElementId::Name(format!("menu-profile:{id}").into()))
                .h(px(32.0))
                .px(px(12.0))
                .rounded(px(10.0))
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(13.0))
                .text_color(rgb(if is_active {
                    ON_PRIMARY_CONTAINER
                } else {
                    TEXT
                }))
                .bg(rgb(if is_active {
                    PRIMARY_CONTAINER
                } else {
                    SURFACE
                }))
                .hover(|this| this.bg(rgb(BG_TRACK)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(Icon::new(IconName::User).size(px(15.0)).text_color(rgb(
                            if is_active {
                                ON_PRIMARY_CONTAINER
                            } else {
                                TEXT_SECONDARY
                            },
                        )))
                        .child(name),
                )
                .child(if is_active {
                    Icon::new(IconName::Check)
                        .size(px(14.0))
                        .text_color(rgb(PRIMARY))
                        .into_any_element()
                } else {
                    div().into_any_element()
                })
                .on_click(move |_, _, cx| {
                    item_entity.update(cx, |state, cx| {
                        if let Err(error) = state.set_active_profile(id) {
                            state.log_error(error.to_string());
                        }
                        state.profile_menu_open = false;
                        cx.notify();
                    });
                    if item_entity.read(cx).mode == ViewMode::Remote {
                        app::load_remote_roots(&item_entity, cx);
                    }
                }),
        );
    }

    let new_entity = entity.clone();
    menu.child(div().h(px(1.0)).my(px(4.0)).bg(rgb(OUTLINE_VARIANT)))
        .child(
            div()
                .id(ElementId::Name("menu-new-profile".into()))
                .h(px(32.0))
                .px(px(12.0))
                .rounded(px(10.0))
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(13.0))
                .text_color(rgb(PRIMARY))
                .hover(|this| this.bg(rgb(PRIMARY_CONTAINER)))
                .child(Icon::new(IconName::Plus).size(px(15.0)))
                .child(crate::tr!("btn_new_profile"))
                .on_click(move |_, window, cx| {
                    let inputs = new_entity.read(cx).inputs.clone();
                    if let Some(inputs) = inputs {
                        profiles::clear_form_inputs(&inputs, window, cx);
                    }
                    new_entity.update(cx, |state, cx| {
                        state.profile_menu_open = false;
                        state.form_editing_id = None;
                        state.form_protocol = CloneProtocol::Ssh;
                        state.profile_error = None;
                        state.profile_form_visible = true;
                        state.set_page(Page::Profiles);
                        cx.notify();
                    });
                }),
        )
}
