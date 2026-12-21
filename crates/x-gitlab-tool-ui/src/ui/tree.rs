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

//! 左侧列表卡片：远端 group/project 与本地 git 项目，支持搜索与滚动。

use gpui_kit::assets::IconName;
use gpui_kit::base::{Popup, Select};
use gpui_kit::component::Icon;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use crate::app::{self, UiInputs};
use crate::gitlab::{RemoteNode, RemoteNodeKind};
use crate::local::{LocalNode, RepoStatus};
use crate::operations::OperationKind;
use crate::selection::GroupCheckState;
use crate::state::{
    AppState, ViewMode, local_descendant_ids, remote_descendant_group_ids, remote_descendant_ids,
};
use crate::ui::components::{
    self, BG_TRACK, DANGER, DANGER_SOFT, ON_PRIMARY_CONTAINER, OUTLINE_VARIANT, PRIMARY,
    PRIMARY_CONTAINER, RADIUS_PILL, RADIUS_TAG, SEARCH_BG, SUCCESS, SURFACE, SURFACE_CONTAINER_LOW,
    TEXT, TEXT_SECONDARY, TEXT_TERTIARY, WARNING,
};

pub fn render(state: &AppState, inputs: &UiInputs, entity: &Entity<AppState>) -> Div {
    match state.mode {
        ViewMode::Remote => render_remote(state, inputs, entity),
        ViewMode::Local => render_local(state, inputs, entity),
    }
}

fn search_field(inputs: &UiInputs) -> Div {
    let input = Input::new(&inputs.search)
        .w_full()
        .cleanable(true)
        .appearance(true)
        .bordered(true)
        .focus_bordered(true)
        .bg(rgb(SEARCH_BG))
        .border_color(rgb(SEARCH_BG))
        .rounded(px(RADIUS_PILL))
        .text_size(px(13.0))
        .prefix(
            div().pl(px(2.0)).child(
                Icon::new(IconName::Search)
                    .size(px(15.0))
                    .text_color(rgb(TEXT_TERTIARY)),
            ),
        );
    let input = Styled::h(input, px(36.0));
    div().w_full().child(input)
}

fn panel_header(state: &AppState, total: usize, remote: bool, entity: &Entity<AppState>) -> Div {
    let mut header = div().flex().flex_col().gap(px(6.0)).w_full().child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT))
                    .child(crate::tr!("tree_title")),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(components::count_badge(total))
                    .child(refresh_button(state, entity)),
            ),
    );

    if remote {
        let label = {
            let label = state.project_label();
            if label.trim().is_empty() {
                crate::tr!("tree_no_repo_configured")
            } else {
                label
            }
        };
        header = header.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w(px(0.0))
                .child(
                    Icon::new(IconName::GitBranch)
                        .size(px(14.0))
                        .text_color(rgb(TEXT_TERTIARY)),
                )
                .child(
                    div()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.0))
                        .text_color(rgb(TEXT_SECONDARY))
                        .child(label),
                ),
        );
    }

    header
}

/// 刷新项目列表（不是刷新整个窗口）：远端重新拉根节点，本地重新扫描根目录。
fn refresh_button(state: &AppState, entity: &Entity<AppState>) -> impl IntoElement {
    let refresh_entity = entity.clone();
    let tooltip = if state.mode == ViewMode::Remote {
        crate::i18n::tr("tree_refresh_remote")
    } else {
        crate::i18n::tr("tree_rescan_local")
    };
    div()
        .id(ElementId::Name("project-refresh".into()))
        .size(px(26.0))
        .rounded(px(RADIUS_PILL))
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(TEXT_SECONDARY))
        .hover(|this| this.bg(rgb(BG_TRACK)).text_color(rgb(PRIMARY)))
        .child(Icon::new(IconName::RefreshCw).size(px(13.0)))
        .tooltip(move |window, cx| Tooltip::new(tooltip).build(window, cx))
        .on_click(move |_, _, cx| {
            let mode = refresh_entity.read(cx).mode;
            match mode {
                ViewMode::Remote => {
                    app::reload_remote_current(&refresh_entity, cx);
                }
                ViewMode::Local => {
                    let root = refresh_entity.read(cx).local.root.clone();
                    if let Some(root) = root {
                        app::start_local_scan(&refresh_entity, root, cx);
                    }
                }
            }
        })
}

fn list_panel(
    state: &AppState,
    inputs: &UiInputs,
    entity: &Entity<AppState>,
    id: &'static str,
    rows: Vec<Div>,
    total: usize,
    selected: usize,
    controls: Option<Div>,
    remote: bool,
) -> Div {
    let scroll_handle = if remote {
        &state.remote_scroll
    } else {
        &state.local_scroll
    };
    let scroll_entity = entity.clone();
    let scroll_area = div()
        .id(ElementId::Name(id.into()))
        .size_full()
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .track_scroll(scroll_handle)
        .on_scroll(move |event, window, cx| {
            let delta_y = match event.delta {
                ScrollDelta::Lines(delta) => delta.y,
                ScrollDelta::Pixels(delta) => f32::from(delta.y),
            };
            if delta_y < 0.0 {
                let entity = scroll_entity.clone();
                window.defer(cx, move |_, cx| {
                    if remote {
                        app::maybe_load_more_remote(&entity, cx);
                    } else {
                        app::maybe_load_more_local(&entity, cx);
                    }
                });
            }
        })
        .child(
            div()
                .flex_none()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .p(px(2.0))
                .children(rows),
        );

    let list = div()
        .relative()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0))
        .w_full()
        .overflow_hidden()
        .child(scroll_area)
        .vertical_scrollbar(scroll_handle);

    let mut panel = components::card()
        .flex()
        .flex_col()
        .h_full()
        .w_full()
        .min_w(px(0.0))
        .gap_3()
        .p(px(20.0))
        .child(panel_header(state, total, remote, entity))
        .child(search_field(inputs));

    if let Some(controls) = controls {
        panel = panel.child(controls);
    }

    panel.child(list).child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .pt(px(8.0))
            .border_t_1()
            .border_color(rgb(OUTLINE_VARIANT))
            .text_size(px(12.0))
            .text_color(rgb(TEXT_SECONDARY))
            .child(crate::tr!("tree_selected_count", selected))
            .child(crate::tr!("tree_total_count", total)),
    )
}

fn render_remote(state: &AppState, inputs: &UiInputs, entity: &Entity<AppState>) -> Div {
    let query = state.tree_search.trim().to_lowercase();
    // 服务端搜索结果已按关键词过滤（可能命中路径或描述），不再在前端按名称二次误过滤。
    let client_filter = if state.remote.is_server_search() {
        ""
    } else {
        query.as_str()
    };
    let mut rows: Vec<Div> = Vec::new();
    rows.push(remote_back_row(state, entity));

    if state.remote.loading {
        rows.push(components::empty_state(
            IconName::LoaderCircle,
            crate::tr!("tree_loading"),
            if query.is_empty() {
                crate::tr!("tree_loading_remote_list")
            } else {
                crate::tr!("tree_loading_remote_search")
            },
        ));
    } else {
        let before_items = rows.len();
        for node in &state.remote.roots {
            collect_remote_rows(node, 0, state, entity, client_filter, &mut rows);
        }
        if rows.len() == before_items {
            rows.push(if query.is_empty() {
                components::empty_state(
                    IconName::FolderSearch,
                    crate::tr!("tree_no_visible_repos"),
                    crate::tr!("tree_check_account"),
                )
            } else {
                components::empty_state(
                    IconName::Search,
                    crate::tr!("tree_no_match"),
                    crate::tr!("tree_try_other_keyword"),
                )
            });
        } else if state.remote.loading_more {
            rows.push(load_more_footer(
                ElementId::Name("remote-loading-more".into()),
                crate::i18n::tr("tree_loading_more"),
                true,
                None,
            ));
        } else if state.remote.has_more() {
            let more_entity = entity.clone();
            rows.push(load_more_footer(
                ElementId::Name("remote-load-more".into()),
                crate::i18n::tr("tree_scroll_or_click_more"),
                false,
                Some(Box::new(move |_, _, cx| {
                    app::load_more_remote(&more_entity, cx);
                })),
            ));
        }
    }

    let total = remote_project_count(&state.remote.roots);
    let selected = state.selection.selected_count();
    list_panel(
        state,
        inputs,
        entity,
        "remote-scroll",
        rows,
        total,
        selected,
        None,
        true,
    )
}

/// 远端列表最上方的“返回上层”条目：在分组内可点击回退一层，在根层置灰展示。
fn remote_back_row(state: &AppState, entity: &Entity<AppState>) -> Div {
    let can_go_up = !state.remote.nav_stack.is_empty();
    let hint = if !can_go_up {
        crate::tr!("tree_at_top")
    } else if state.remote.nav_stack.len() >= 2 {
        state.remote.nav_stack[state.remote.nav_stack.len() - 2]
            .name
            .clone()
    } else {
        crate::tr!("tree_top_level")
    };

    let base = div()
        .id(ElementId::Name("remote-nav-up".into()))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .w_full()
        .h(px(34.0))
        .px(px(10.0))
        .mb(px(2.0))
        .rounded(px(12.0))
        .bg(rgb(SURFACE_CONTAINER_LOW))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w(px(0.0))
                .child(
                    Icon::new(IconName::CornerLeftUp)
                        .size(px(13.5))
                        .text_color(rgb(if can_go_up { PRIMARY } else { TEXT_TERTIARY })),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(if can_go_up { TEXT } else { TEXT_TERTIARY }))
                        .child(crate::tr!("tree_back_up")),
                ),
        )
        .child(
            div()
                .max_w(px(140.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(11.0))
                .text_color(rgb(TEXT_TERTIARY))
                .child(hint),
        );

    let item = if can_go_up {
        let back_entity = entity.clone();
        base.hover(|this| this.bg(rgb(BG_TRACK)))
            .on_click(move |_, window, cx| {
                app::navigate_remote_up(&back_entity, window, cx);
            })
            .into_any_element()
    } else {
        base.into_any_element()
    };

    div().w_full().child(item)
}

fn remote_project_count(nodes: &[RemoteNode]) -> usize {
    nodes
        .iter()
        .map(|node| match &node.kind {
            RemoteNodeKind::Project(_) => 1 + remote_project_count(&node.children),
            RemoteNodeKind::Group => remote_project_count(&node.children),
        })
        .sum()
}

fn remote_subtree_matches(node: &RemoteNode, query: &str) -> bool {
    if query.is_empty() || node.name.to_lowercase().contains(query) {
        return true;
    }
    node.children
        .iter()
        .any(|child| remote_subtree_matches(child, query))
}

fn collect_remote_rows(
    node: &RemoteNode,
    depth: usize,
    state: &AppState,
    entity: &Entity<AppState>,
    query: &str,
    out: &mut Vec<Div>,
) {
    if !remote_subtree_matches(node, query) {
        return;
    }
    let expanded = if query.is_empty() {
        node.expanded
    } else {
        true
    };
    out.push(remote_row(node, depth, expanded, state, entity));
    if expanded {
        for child in &node.children {
            collect_remote_rows(child, depth + 1, state, entity, query, out);
        }
        if node.has_more_children()
            && let Some(group) = &node.group
        {
            let group_id = group.id;
            let more_entity = entity.clone();
            let loading = node.loading;
            let row = div()
                .w_full()
                .pl(px(12.0 + (depth + 1) as f32 * 15.0))
                .child(load_more_footer(
                    ElementId::Name(format!("remote-child-more:{group_id}").into()),
                    if loading {
                        crate::i18n::tr("tree_loading_more")
                    } else {
                        crate::i18n::tr("tree_load_more_children")
                    },
                    loading,
                    (!loading).then(|| {
                        Box::new(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                            app::load_more_remote_children(&more_entity, group_id, cx);
                        }) as FooterClickHandler
                    }),
                ));
            out.push(row);
        }
    }
}

type FooterClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

fn load_more_footer(
    id: ElementId,
    label: &'static str,
    loading: bool,
    on_click: Option<FooterClickHandler>,
) -> Div {
    let icon = if loading {
        IconName::LoaderCircle
    } else {
        IconName::ChevronDown
    };
    let base = div()
        .id(id)
        .w_full()
        .h(px(30.0))
        .mt(px(2.0))
        .rounded(px(10.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1()
        .text_size(px(11.5))
        .text_color(rgb(if loading { TEXT_TERTIARY } else { PRIMARY }))
        .child(Icon::new(icon).size(px(12.0)))
        .child(label);
    let inner = match on_click {
        Some(handler) => base
            .hover(|this| this.bg(rgb(BG_TRACK)))
            .on_click(move |event, window, cx| handler(event, window, cx))
            .into_any_element(),
        None => base.into_any_element(),
    };
    div().w_full().child(inner)
}

fn remote_row(
    node: &RemoteNode,
    depth: usize,
    expanded: bool,
    state: &AppState,
    entity: &Entity<AppState>,
) -> Div {
    let is_group = matches!(node.kind, RemoteNodeKind::Group);
    let group_id = node.group.as_ref().map(|group| group.id);
    let descendants = remote_descendant_ids(node);
    let descendant_groups = remote_descendant_group_ids(node);

    let (checked, indeterminate) = if is_group {
        let group_selected =
            group_id.is_some_and(|id| state.remote.selected_group_ids.contains(&id));
        let group_state = state.selection.group_state(&descendants);
        if group_selected {
            (true, false)
        } else {
            (
                group_state == GroupCheckState::Checked,
                group_state == GroupCheckState::Indeterminate,
            )
        }
    } else {
        (state.selection.is_repo_checked(&node.id), false)
    };

    let cb_entity = entity.clone();
    let cb_node_id = node.id.clone();
    let cb_descendants = descendants.clone();
    let cb_descendant_groups = descendant_groups;
    let checkbox = Checkbox::new(ElementId::Name(format!("remote-cb:{}", node.id).into()))
        .checked(checked)
        .indeterminate(indeterminate)
        .on_click(move |next, _, cx| {
            let next = *next;
            let node_id = cb_node_id.clone();
            let descendants = cb_descendants.clone();
            let descendant_groups = cb_descendant_groups.clone();
            cb_entity.update(cx, move |state, cx| {
                if group_id.is_some() {
                    for id in descendant_groups {
                        if next {
                            state.remote.selected_group_ids.insert(id);
                        } else {
                            state.remote.selected_group_ids.remove(&id);
                        }
                    }
                    state.selection.toggle_group(&descendants, next);
                } else {
                    state.selection.toggle_repo(&node_id, next);
                }
                cx.notify();
            });
        });

    let row_icon = if is_group {
        IconName::Folder
    } else {
        IconName::Cloud
    };

    let display_name = if state.remote.is_server_search() {
        match &node.kind {
            RemoteNodeKind::Group => node
                .group
                .as_ref()
                .map(|group| group.full_path.clone())
                .unwrap_or_else(|| node.name.clone()),
            RemoteNodeKind::Project(project) => project.path_with_namespace.clone(),
        }
    } else {
        node.name.clone()
    };
    let enter_entity = entity.clone();
    let click_group = group_id;
    let label_element = div()
        .id(ElementId::Name(format!("remote-name:{}", node.id).into()))
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            div().w(px(15.0)).flex().justify_center().child(
                Icon::new(row_icon)
                    .size(px(13.0))
                    .text_color(rgb(if is_group { TEXT_SECONDARY } else { PRIMARY })),
            ),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(13.0))
                .text_color(rgb(TEXT))
                .child(display_name),
        )
        .on_click(move |event, window, cx| {
            if let Some(group_id) = click_group
                && event.click_count() >= 2
            {
                app::enter_remote_group(&enter_entity, group_id, window, cx);
            }
        });

    let arrow = if is_group {
        let arrow_entity = entity.clone();
        let arrow_group = group_id;
        Some(expand_arrow(
            ElementId::Name(format!("remote-chevron:{}", node.id).into()),
            expanded,
            node.loading,
            move |_, _, cx| {
                if let Some(group_id) = arrow_group {
                    let (expanded, loaded, loading) =
                        arrow_entity.read(cx).remote_group_state(group_id);
                    if loading {
                        return;
                    }
                    if expanded {
                        arrow_entity.update(cx, |state, cx| {
                            state.set_remote_expanded(group_id, false);
                            cx.notify();
                        });
                    } else if loaded {
                        arrow_entity.update(cx, |state, cx| {
                            state.set_remote_expanded(group_id, true);
                            cx.notify();
                        });
                    } else {
                        arrow_entity.update(cx, |state, cx| {
                            state.set_remote_loading(group_id, true);
                            cx.notify();
                        });
                        app::load_remote_children(&arrow_entity, group_id, cx);
                    }
                }
            },
        ))
    } else {
        None
    };

    let badge = match &node.kind {
        RemoteNodeKind::Project(project) => project
            .visibility
            .as_deref()
            .and_then(components::visibility_badge),
        RemoteNodeKind::Group => None,
    };

    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .w_full()
        .h(px(38.0))
        .pl(px(6.0 + depth as f32 * 15.0))
        .pr(px(6.0))
        .rounded(px(14.0))
        .hover(|this| this.bg(rgb(BG_TRACK)))
        .child(checkbox)
        .child(label_element);

    if let Some(badge) = badge {
        row = row.child(badge);
    }
    if let Some(arrow) = arrow {
        row = row.child(arrow);
    }
    if checked {
        row = row.bg(rgb(PRIMARY_CONTAINER));
    }
    row
}

/// 将本地目录绝对路径缩略为最后两段；目录段不足两段时保留原路径。
fn short_local_dir_label(path: &std::path::Path) -> String {
    let raw = path.to_string_lossy();
    let sep = if raw.contains('\\') && !raw.contains('/') {
        '\\'
    } else if raw.contains('/') {
        '/'
    } else {
        std::path::MAIN_SEPARATOR
    };
    let normal_segments: Vec<&str> = raw
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .skip_while(|part| {
            let bytes = part.as_bytes();
            bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
        })
        .collect();
    if normal_segments.len() >= 2 {
        let len = normal_segments.len();
        format!(
            "{}{sep}{}",
            normal_segments[len - 2],
            normal_segments[len - 1]
        )
    } else {
        raw.into_owned()
    }
}

/// 本地历史目录下拉选择框：展示所有打开过的历史目录（支持逐项删除），底部固定“打开新目录”按钮。
fn local_dir_select(state: &AppState, entity: &Entity<AppState>) -> Div {
    let open = state.local_dir_menu_open;
    let current_path = state
        .local
        .root
        .as_ref()
        .map(|path| path.display().to_string());
    let trigger_label = state
        .local
        .root
        .as_deref()
        .map(short_local_dir_label)
        .unwrap_or_else(|| crate::tr!("tree_select_dir"));
    let has_value = current_path.is_some();

    let toggle_entity = entity.clone();
    let mut trigger = div()
        .id(ElementId::Name("local-dir-trigger".into()))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .w_full()
        .h(px(36.0))
        .px(px(12.0))
        .rounded(px(12.0))
        .bg(rgb(SURFACE_CONTAINER_LOW))
        .border_1()
        .border_color(rgb(if open { PRIMARY } else { OUTLINE_VARIANT }))
        .hover(|this| this.border_color(rgb(PRIMARY)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    Icon::new(IconName::FolderOpen)
                        .size(px(13.5))
                        .text_color(rgb(if has_value { PRIMARY } else { TEXT_TERTIARY })),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.5))
                        .text_color(rgb(if has_value { TEXT } else { TEXT_SECONDARY }))
                        .child(trigger_label.clone()),
                ),
        )
        .child(
            Icon::new(IconName::ChevronDown)
                .size(px(14.0))
                .text_color(rgb(TEXT_SECONDARY)),
        )
        .on_click(move |_, _, cx| {
            toggle_entity.update(cx, |state, cx| {
                state.local_dir_menu_open = !open;
                cx.notify();
            });
        });

    if let Some(full_path) = current_path {
        trigger =
            trigger.tooltip(move |window, cx| Tooltip::new(full_path.clone()).build(window, cx));
    }

    let open_entity = entity.clone();
    let root = Select::new(ElementId::Name("local-dir-select".into()))
        .open(open)
        .on_open_change(move |next, _, cx| {
            open_entity.update(cx, |state, cx| {
                state.local_dir_menu_open = next;
                cx.notify();
            });
        })
        .accessibility_label(crate::tr!("tree_select_local_dir_a11y"))
        .accessibility_value(trigger_label)
        .w_full()
        .child(trigger);

    let mut history_rows: Vec<Div> = Vec::new();
    for (idx, dir_path) in state.local.dir_history.iter().enumerate() {
        let is_active = state.local.root.as_ref() == Some(dir_path);
        let short_label = short_local_dir_label(dir_path);
        let tooltip_path = dir_path.display().to_string();
        let select_path = dir_path.clone();
        let select_entity = entity.clone();
        let delete_path = dir_path.clone();
        let delete_entity = entity.clone();

        let mut select_area = div()
            .id(ElementId::Name(format!("local-dir-opt:{idx}").into()))
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .px(px(6.0))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                Icon::new(IconName::Folder)
                    .size(px(13.0))
                    .text_color(rgb(if is_active {
                        ON_PRIMARY_CONTAINER
                    } else {
                        TEXT_SECONDARY
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.5))
                    .text_color(rgb(if is_active {
                        ON_PRIMARY_CONTAINER
                    } else {
                        TEXT
                    }))
                    .child(short_label),
            )
            .tooltip(move |window, cx| Tooltip::new(tooltip_path.clone()).build(window, cx))
            .on_click(move |_, _, cx| {
                app::open_local_dir(&select_entity, select_path.clone(), cx);
            });

        if is_active {
            select_area = select_area.child(
                Icon::new(IconName::Check)
                    .size(px(13.0))
                    .text_color(rgb(PRIMARY)),
            );
        }

        let delete_btn = div()
            .id(ElementId::Name(format!("local-dir-del:{idx}").into()))
            .size(px(24.0))
            .flex_shrink_0()
            .rounded(px(8.0))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(TEXT_TERTIARY))
            .hover(|this| this.bg(rgb(DANGER_SOFT)).text_color(rgb(DANGER)))
            .child(Icon::new(IconName::Trash).size(px(12.5)))
            .tooltip(move |window, cx| {
                Tooltip::new(crate::tr!("tree_delete_history_dir")).build(window, cx)
            })
            .on_click(move |_, _, cx| {
                delete_entity.update(cx, |state, cx| {
                    state.delete_local_dir(&delete_path);
                    cx.notify();
                });
            });

        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .w_full()
            .h(px(34.0))
            .px(px(4.0))
            .rounded(px(10.0))
            .child(select_area)
            .child(delete_btn);

        row = if is_active {
            row.bg(rgb(PRIMARY_CONTAINER))
        } else {
            row.hover(|this| this.bg(rgb(BG_TRACK)))
        };
        history_rows.push(row);
    }

    let history_section = if history_rows.is_empty() {
        div()
            .w_full()
            .h(px(34.0))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.0))
            .text_color(rgb(TEXT_TERTIARY))
            .child(crate::tr!("tree_no_history_dirs"))
    } else {
        let scroll_list = div()
            .id(ElementId::Name("local-dir-history-scroll".into()))
            .w_full()
            .max_h(px(220.0))
            .overflow_y_scroll()
            .track_scroll(&state.local_dir_scroll)
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .children(history_rows),
            );
        div()
            .relative()
            .w_full()
            .overflow_hidden()
            .child(scroll_list)
            .vertical_scrollbar(&state.local_dir_scroll)
    };

    let picker_entity = entity.clone();
    let open_new_btn = div()
        .id(ElementId::Name("local-dir-open-new".into()))
        .w_full()
        .h(px(34.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(PRIMARY))
        .hover(|this| this.bg(rgb(PRIMARY_CONTAINER)))
        .child(Icon::new(IconName::Plus).size(px(14.0)))
        .child(crate::tr!("tree_open_new_dir"))
        .on_click(move |_, window, cx| {
            picker_entity.update(cx, |state, cx| {
                state.local_dir_menu_open = false;
                cx.notify();
            });
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(crate::tr!("prompt_select_local_repo_dir").into()),
            });
            let entity = picker_entity.clone();
            window
                .spawn(cx, async move |cx| match receiver.await {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            cx.update(|_, app| {
                                let root = if path.is_dir() {
                                    path
                                } else {
                                    path.parent()
                                        .map(std::path::Path::to_path_buf)
                                        .unwrap_or(path)
                                };
                                app::open_local_dir(&entity, root, app);
                            })
                            .ok();
                        }
                    }
                    Ok(Err(error)) => {
                        cx.update(|_, app| {
                            entity.update(app, |state, cx| {
                                state.log_error(crate::tr!(
                                    "err_select_path_failed",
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
        });

    let menu = div()
        .flex()
        .flex_col()
        .w(px(398.0))
        .p(px(4.0))
        .bg(rgb(SURFACE))
        .rounded(px(16.0))
        .border_1()
        .border_color(rgb(OUTLINE_VARIANT))
        .shadow_md()
        .overflow_hidden()
        .child(history_section)
        .child(
            div()
                .h(px(1.0))
                .my(px(4.0))
                .w_full()
                .bg(rgb(OUTLINE_VARIANT)),
        )
        .child(open_new_btn);

    let popup = Popup::new(ElementId::Name("local-dir-popup".into()), root).offset(px(6.0));
    let popup = if open { popup.content(menu) } else { popup };
    div().w_full().child(popup)
}

fn render_local(state: &AppState, inputs: &UiInputs, entity: &Entity<AppState>) -> Div {
    let query = state.tree_search.trim().to_lowercase();
    let controls = local_dir_select(state, entity);

    let mut rows: Vec<Div> = Vec::new();
    if state.local.scanning {
        rows.push(components::empty_state(
            IconName::LoaderCircle,
            crate::tr!("tree_scanning"),
            crate::tr!("tree_scanning_local_repos"),
        ));
    } else {
        match &state.local.tree {
            Some(tree) => {
                let mut collector = LocalRowCollector {
                    remaining: state.local.visible_limit,
                    truncated: false,
                    rows: &mut rows,
                };
                let root_expanded = !state.collapsed_local.contains(&tree.id) || !query.is_empty();
                if tree.is_repo && local_subtree_matches(tree, &query) {
                    if collector.remaining > 0 {
                        collector
                            .rows
                            .push(local_row(tree, 0, root_expanded, state, entity));
                        collector.remaining -= 1;
                    } else {
                        collector.truncated = true;
                    }
                }
                for child in &tree.children {
                    collector.collect(child, 0, state, entity, &query);
                }
                let truncated = collector.truncated;
                if truncated {
                    let more_entity = entity.clone();
                    rows.push(load_more_footer(
                        ElementId::Name("local-load-more".into()),
                        crate::i18n::tr("tree_scroll_or_click_more"),
                        false,
                        Some(Box::new(move |_, _, cx| {
                            more_entity.update(cx, |state, cx| {
                                state.local.visible_limit = state
                                    .local
                                    .visible_limit
                                    .saturating_add(crate::state::LOCAL_PAGE_SIZE);
                                cx.notify();
                            });
                        })),
                    ));
                }
                if rows.is_empty() {
                    rows.push(if query.is_empty() {
                        components::empty_state(
                            IconName::HardDrive,
                            crate::tr!("tree_no_git_projects"),
                            crate::tr!("tree_no_git_dir_found"),
                        )
                    } else {
                        components::empty_state(
                            IconName::Search,
                            crate::tr!("tree_no_match"),
                            crate::tr!("tree_try_other_keyword"),
                        )
                    });
                }
            }
            None => {
                if state.local.root.is_some() {
                    rows.push(components::empty_state(
                        IconName::HardDrive,
                        crate::tr!("tree_no_git_projects"),
                        crate::tr!("tree_no_git_dir_found"),
                    ));
                } else {
                    rows.push(components::empty_state(
                        IconName::FolderOpen,
                        crate::tr!("tree_select_local_dir_title"),
                        crate::tr!("tree_select_local_dir_subtitle"),
                    ));
                }
            }
        }
    }

    let total = state
        .local
        .tree
        .as_ref()
        .map(local_project_count)
        .unwrap_or(0);
    let selected = state.selection.selected_count();
    list_panel(
        state,
        inputs,
        entity,
        "local-scroll",
        rows,
        total,
        selected,
        Some(controls),
        false,
    )
}

fn local_project_count(node: &LocalNode) -> usize {
    let mut count = if node.is_repo { 1 } else { 0 };
    for child in &node.children {
        count += local_project_count(child);
    }
    count
}

fn local_subtree_matches(node: &LocalNode, query: &str) -> bool {
    if query.is_empty() || node.name.to_lowercase().contains(query) {
        return true;
    }
    node.children
        .iter()
        .any(|child| local_subtree_matches(child, query))
}

struct LocalRowCollector<'a> {
    remaining: usize,
    truncated: bool,
    rows: &'a mut Vec<Div>,
}

impl LocalRowCollector<'_> {
    fn collect(
        &mut self,
        node: &LocalNode,
        depth: usize,
        state: &AppState,
        entity: &Entity<AppState>,
        query: &str,
    ) {
        if !local_subtree_matches(node, query) {
            return;
        }
        if self.remaining == 0 {
            self.truncated = true;
            return;
        }
        let expanded = if query.is_empty() {
            !state.collapsed_local.contains(&node.id)
        } else {
            true
        };
        self.rows
            .push(local_row(node, depth, expanded, state, entity));
        self.remaining -= 1;
        if expanded {
            for child in &node.children {
                self.collect(child, depth + 1, state, entity, query);
            }
        }
    }
}

fn toggle_local(
    state: &mut AppState,
    node_id: &str,
    descendants: &[String],
    is_leaf_repo: bool,
    next: bool,
) {
    if is_leaf_repo {
        state.selection.toggle_repo(node_id, next);
    } else {
        state.selection.toggle_group(descendants, next);
    }
}

fn local_row(
    node: &LocalNode,
    depth: usize,
    expanded: bool,
    state: &AppState,
    entity: &Entity<AppState>,
) -> Div {
    let descendants = local_descendant_ids(node);
    let group_state = state.selection.group_state(&descendants);
    let checked = group_state == GroupCheckState::Checked;
    let indeterminate = group_state == GroupCheckState::Indeterminate;
    let is_leaf_repo = node.is_repo && node.children.is_empty();

    let cb_entity = entity.clone();
    let cb_node_id = node.id.clone();
    let cb_descendants = descendants.clone();
    let checkbox = Checkbox::new(ElementId::Name(format!("local-cb:{}", node.id).into()))
        .checked(checked)
        .indeterminate(indeterminate)
        .on_click(move |next, _, cx| {
            let next = *next;
            let node_id = cb_node_id.clone();
            let descendants = cb_descendants.clone();
            cb_entity.update(cx, move |state, cx| {
                toggle_local(&mut *state, &node_id, &descendants, is_leaf_repo, next);
                cx.notify();
            });
        });

    let name_entity = entity.clone();
    let name_node_id = node.id.clone();
    let name_descendants = descendants.clone();
    let name = div()
        .id(ElementId::Name(format!("local-name:{}", node.id).into()))
        .flex_1()
        .min_w(px(0.0))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .text_size(px(13.0))
        .text_color(rgb(TEXT))
        .child(node.name.clone())
        .on_click(move |_, _, cx| {
            let node_id = name_node_id.clone();
            let descendants = name_descendants.clone();
            name_entity.update(cx, move |state, cx| {
                let next = group_state != GroupCheckState::Checked;
                toggle_local(&mut *state, &node_id, &descendants, is_leaf_repo, next);
                cx.notify();
            });
        });

    let row_icon = if node.is_repo {
        IconName::HardDrive
    } else {
        IconName::Folder
    };

    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .w_full()
        .h(px(38.0))
        .pl(px(6.0 + depth as f32 * 15.0))
        .pr(px(6.0))
        .rounded(px(14.0))
        .hover(|this| this.bg(rgb(BG_TRACK)))
        .child(checkbox)
        .child(
            div().w(px(15.0)).flex().justify_center().child(
                Icon::new(row_icon)
                    .size(px(13.0))
                    .text_color(rgb(if node.is_repo {
                        PRIMARY
                    } else {
                        TEXT_SECONDARY
                    })),
            ),
        )
        .child(name);

    if checked {
        row = row.bg(rgb(PRIMARY_CONTAINER));
    }

    if node.is_repo {
        if state.operation.kind == OperationKind::SetCommitIdentity {
            if let Some(user) = state.local.commit_users.get(&node.id) {
                let (text, color) = match user {
                    Some(name) => (name.clone(), TEXT_SECONDARY),
                    None => (crate::tr!("tree_commit_user_unset"), TEXT_TERTIARY),
                };
                row = row.child(
                    components::small_badge(text, SURFACE_CONTAINER_LOW, color)
                        .flex_shrink_0()
                        .max_w(px(140.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis(),
                );
            } else if state.local.commit_users_loading {
                row = row.child(components::small_badge(
                    "…",
                    SURFACE_CONTAINER_LOW,
                    TEXT_TERTIARY,
                ));
            }
        } else if let Some(status) = state.local.repo_statuses.get(&node.id) {
            if let Some(status) = status {
                row = row.child(local_status_badges(&node.id, status));
            } else {
                row = row.child(status_icon_pill(
                    IconName::CircleQuestionMark,
                    None,
                    rgb(SURFACE_CONTAINER_LOW).into(),
                    TEXT_TERTIARY,
                ));
            }
        } else if state.local.repo_statuses_loading {
            row = row.child(
                components::small_badge("…", SURFACE_CONTAINER_LOW, TEXT_TERTIARY).flex_shrink_0(),
            );
        }
    }

    if let Some(branch) = &node.branch {
        let color = branch_color(branch);
        row = row.child(
            div()
                .flex_shrink_0()
                .h(px(18.0))
                .px(px(6.0))
                .flex()
                .items_center()
                .rounded(px(RADIUS_TAG))
                .bg(rgba((color << 8) | 0x22))
                .text_color(rgb(color))
                .text_size(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .child(branch.clone()),
        );
    }

    if !node.children.is_empty() {
        let toggle_entity = entity.clone();
        let toggle_id = node.id.clone();
        row = row.child(expand_arrow(
            ElementId::Name(format!("local-chevron:{}", node.id).into()),
            expanded,
            false,
            move |_, _, cx| {
                let id = toggle_id.clone();
                toggle_entity.update(cx, move |state, cx| {
                    if !state.collapsed_local.remove(&id) {
                        state.collapsed_local.insert(id);
                    }
                    cx.notify();
                });
            },
        ));
    }

    row
}

/// Material 展开/收起箭头：28×28 点击区域 + 方向图标（加载中显示加载图标）。
fn expand_arrow(
    id: ElementId,
    expanded: bool,
    loading: bool,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let icon = if loading {
        IconName::LoaderCircle
    } else if expanded {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    div()
        .id(id)
        .size(px(22.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_PILL))
        .text_color(rgb(TEXT_SECONDARY))
        .hover(|this| this.bg(rgb(BG_TRACK)).text_color(rgb(PRIMARY)))
        .child(Icon::new(icon).size(px(13.0)))
        .on_click(handler)
}

fn status_icon_pill(icon: IconName, count: Option<usize>, bg: Hsla, fg: u32) -> Div {
    let mut pill = div()
        .flex_shrink_0()
        .h(px(18.0))
        .px(px(5.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .rounded(px(RADIUS_TAG))
        .bg(bg)
        .text_color(rgb(fg))
        .text_size(px(10.0))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(Icon::new(icon).size(px(10.5)));
    if let Some(count) = count {
        pill = pill.child(count.to_string());
    }
    pill
}

/// 本地仓库工作区状态图标标记（参考 SourceTree：⚠ 冲突 / ↑ 领先 / ↓ 落后 / + 暂存 / ✎ 修改 / ? 未跟踪 / ✓ 干净）。
fn local_status_badges(node_id: &str, status: &RepoStatus) -> impl IntoElement {
    let tooltip = status.tooltip_summary();
    let mut group = div()
        .id(ElementId::Name(format!("local-status:{node_id}").into()))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(3.0))
        .flex_shrink_0();

    if status.is_clean() {
        group = group.child(status_icon_pill(
            IconName::Check,
            None,
            rgba((SUCCESS << 8) | 0x1A).into(),
            SUCCESS,
        ));
    } else {
        if status.conflicts > 0 {
            group = group.child(status_icon_pill(
                IconName::TriangleAlert,
                Some(status.conflicts),
                rgb(DANGER_SOFT).into(),
                DANGER,
            ));
        }
        if status.ahead > 0 {
            group = group.child(status_icon_pill(
                IconName::ArrowUp,
                Some(status.ahead),
                rgba((PRIMARY << 8) | 0x1E).into(),
                PRIMARY,
            ));
        }
        if status.behind > 0 {
            group = group.child(status_icon_pill(
                IconName::ArrowDown,
                Some(status.behind),
                rgba((WARNING << 8) | 0x1E).into(),
                WARNING,
            ));
        }
        if status.staged > 0 {
            group = group.child(status_icon_pill(
                IconName::Plus,
                Some(status.staged),
                rgba((SUCCESS << 8) | 0x1E).into(),
                SUCCESS,
            ));
        }
        if status.modified > 0 {
            group = group.child(status_icon_pill(
                IconName::Pencil,
                Some(status.modified),
                rgba((WARNING << 8) | 0x1E).into(),
                WARNING,
            ));
        }
        if status.untracked > 0 {
            group = group.child(status_icon_pill(
                IconName::CircleQuestionMark,
                Some(status.untracked),
                rgb(SURFACE_CONTAINER_LOW).into(),
                TEXT_SECONDARY,
            ));
        }
    }

    group.tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
}

fn branch_color(branch: &str) -> u32 {
    const PALETTE: [u32; 8] = [
        0x4F5BD5, 0x2F9E6E, 0xB26A00, 0xBA1A1A, 0x8E44AD, 0x00838F, 0x6D4C41, 0x546E7A,
    ];
    let hash = branch.bytes().fold(0u32, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as u32)
    });
    PALETTE[(hash as usize) % PALETTE.len()]
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::short_local_dir_label;

    #[test]
    fn short_local_dir_label_keeps_last_two_segments() {
        assert_eq!(
            short_local_dir_label(Path::new(r"C:\Users\george\Projects\demo")),
            r"Projects\demo"
        );
        assert_eq!(
            short_local_dir_label(Path::new(r"G:\XGeorgeProjects\x-gitlab-tool\")),
            r"XGeorgeProjects\x-gitlab-tool"
        );
        assert_eq!(
            short_local_dir_label(Path::new("/Users/alice/work/my-repo")),
            "work/my-repo"
        );
        assert_eq!(
            short_local_dir_label(Path::new("/work/my-repo/")),
            "work/my-repo"
        );
        assert_eq!(short_local_dir_label(Path::new(r"C:\demo")), r"C:\demo");
        assert_eq!(short_local_dir_label(Path::new("/demo")), "/demo");
        assert_eq!(short_local_dir_label(Path::new("/")), "/");
    }
}
