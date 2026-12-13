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
use gpui_kit::component::Icon;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use crate::app::{self, UiInputs};
use crate::gitlab::{RemoteNode, RemoteNodeKind};
use crate::local::LocalNode;
use crate::operations::OperationKind;
use crate::selection::GroupCheckState;
use crate::state::{AppState, ViewMode, local_descendant_ids, remote_descendant_ids};
use crate::ui::components::{
    self, BG_TRACK, OUTLINE_VARIANT, PRIMARY, PRIMARY_CONTAINER, RADIUS_PILL, RADIUS_TAG,
    SEARCH_BG, SURFACE_CONTAINER_LOW, TEXT, TEXT_SECONDARY, TEXT_TERTIARY,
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
    let label = {
        let label = state.project_label();
        if label.trim().is_empty() {
            "未配置仓库".to_string()
        } else {
            label
        }
    };
    let icon = if remote {
        IconName::GitBranch
    } else {
        IconName::FolderOpen
    };
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .w_full()
        .child(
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
                        .child("项目列表"),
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
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w(px(0.0))
                .child(
                    Icon::new(icon)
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
        )
}

/// 刷新项目列表（不是刷新整个窗口）：远端重新拉根节点，本地重新扫描根目录。
fn refresh_button(state: &AppState, entity: &Entity<AppState>) -> impl IntoElement {
    let refresh_entity = entity.clone();
    let tooltip = if state.mode == ViewMode::Remote {
        "刷新远端仓库列表"
    } else {
        "重新扫描本地目录"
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
                    refresh_entity.update(cx, |state, _| {
                        state.remote.current_group = None;
                    });
                    app::load_remote_roots(&refresh_entity, cx);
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
    let list = div()
        .id(ElementId::Name(id.into()))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .p(px(2.0))
        .children(rows)
        .overflow_y_scrollbar()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0));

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
            .child(format!("已选择 {selected} 个项目"))
            .child(format!("共 {total} 项")),
    )
}

fn render_remote(state: &AppState, inputs: &UiInputs, entity: &Entity<AppState>) -> Div {
    let query = state.tree_search.trim().to_lowercase();
    let mut rows: Vec<Div> = Vec::new();

    if state.remote.loading {
        rows.push(components::empty_state(
            IconName::LoaderCircle,
            "加载中…",
            "正在获取 GitLab 仓库列表",
        ));
    } else {
        for node in &state.remote.roots {
            collect_remote_rows(node, 0, state, entity, &query, &mut rows);
        }
        if rows.is_empty() {
            rows.push(if query.is_empty() {
                components::empty_state(
                    IconName::FolderSearch,
                    "没有可见仓库",
                    "切换视图或检查账号权限",
                )
            } else {
                components::empty_state(IconName::Search, "没有匹配的项目", "试试其他关键词")
            });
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
    }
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
    let checkbox = Checkbox::new(ElementId::Name(format!("remote-cb:{}", node.id).into()))
        .checked(checked)
        .indeterminate(indeterminate)
        .on_click(move |next, _, cx| {
            let next = *next;
            let node_id = cb_node_id.clone();
            let descendants = cb_descendants.clone();
            cb_entity.update(cx, move |state, cx| {
                if let Some(group_id) = group_id {
                    if next {
                        state.remote.selected_group_ids.insert(group_id);
                    } else {
                        state.remote.selected_group_ids.remove(&group_id);
                    }
                    state.selection.toggle_group(&descendants, next);
                } else {
                    state.selection.toggle_repo(&node_id, next);
                }
                cx.notify();
            });
        });

    let name = node.name.clone();
    let name_entity = entity.clone();
    let click_group = group_id;
    let name_element = div()
        .id(ElementId::Name(format!("remote-name:{}", node.id).into()))
        .flex_1()
        .min_w(px(0.0))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .text_size(px(13.0))
        .text_color(rgb(TEXT))
        .child(name)
        .on_click(move |_, _, cx| {
            if let Some(group_id) = click_group {
                name_entity.update(cx, |state, cx| {
                    state.remote.current_group = Some(group_id);
                    cx.notify();
                });
                app::load_remote_children(&name_entity, group_id, cx);
            }
        });

    let arrow = if is_group {
        let arrow_entity = entity.clone();
        let arrow_group = group_id;
        Some(expand_arrow(
            ElementId::Name(format!("remote-chevron:{}", node.id).into()),
            expanded,
            move |_, _, cx| {
                if let Some(group_id) = arrow_group {
                    let (expanded, loaded) = arrow_entity.read(cx).remote_group_state(group_id);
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
                            state.remote.current_group = Some(group_id);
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

    let row_icon = if is_group {
        IconName::Folder
    } else {
        IconName::Cloud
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
                    .text_color(rgb(if is_group { TEXT_SECONDARY } else { PRIMARY })),
            ),
        )
        .child(name_element);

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

fn render_local(state: &AppState, inputs: &UiInputs, entity: &Entity<AppState>) -> Div {
    let query = state.tree_search.trim().to_lowercase();
    let root_input = Input::new(&inputs.local_root)
        .w_full()
        .appearance(true)
        .bordered(true)
        .focus_bordered(true)
        .bg(rgb(SURFACE_CONTAINER_LOW))
        .border_color(rgb(OUTLINE_VARIANT))
        .rounded(px(12.0))
        .text_size(px(12.5))
        .prefix(
            div().pl(px(2.0)).child(
                Icon::new(IconName::FolderOpen)
                    .size(px(13.0))
                    .text_color(rgb(TEXT_TERTIARY)),
            ),
        );
    let root_input = Styled::h(root_input, px(36.0));

    let picker_entity = entity.clone();
    let picker_input = inputs.local_root.clone();
    let pick = components::ep_button(
        ElementId::Name("local-pick".into()),
        "选择目录",
        components::EpButtonKind::Default,
        true,
        move |_, window, cx| {
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some("选择本地仓库目录".into()),
            });
            let entity = picker_entity.clone();
            let input = picker_input.clone();
            window
                .spawn(cx, async move |cx| match receiver.await {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            cx.update(|window, app| {
                                let root = if path.is_dir() {
                                    path
                                } else {
                                    path.parent()
                                        .map(std::path::Path::to_path_buf)
                                        .unwrap_or(path)
                                };
                                input.update(app, |state, cx| {
                                    state.set_value(root.display().to_string(), window, cx);
                                });
                                app::start_local_scan(&entity, root, app);
                            })
                            .ok();
                        }
                    }
                    Ok(Err(error)) => {
                        cx.update(|_, app| {
                            entity.update(app, |state, cx| {
                                state.log_error(format!("选择路径失败: {error:?}"));
                                cx.notify();
                            });
                        })
                        .ok();
                    }
                    _ => {}
                })
                .detach();
        },
    );

    let controls = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .w_full()
        .child(div().flex_1().min_w(px(0.0)).child(root_input))
        .child(pick);

    let mut rows: Vec<Div> = Vec::new();
    if state.local.scanning {
        rows.push(components::empty_state(
            IconName::LoaderCircle,
            "扫描中…",
            "正在查找本地 Git 仓库",
        ));
    } else {
        match &state.local.tree {
            Some(tree) => {
                let root_expanded = !state.collapsed_local.contains(&tree.id) || !query.is_empty();
                if tree.is_repo && local_subtree_matches(tree, &query) {
                    rows.push(local_row(tree, 0, root_expanded, state, entity));
                }
                for child in &tree.children {
                    collect_local_rows(child, 0, state, entity, &query, &mut rows);
                }
                if rows.is_empty() {
                    rows.push(if query.is_empty() {
                        components::empty_state(
                            IconName::HardDrive,
                            "未发现 Git 项目",
                            "该目录下没有扫描到 .git",
                        )
                    } else {
                        components::empty_state(
                            IconName::Search,
                            "没有匹配的项目",
                            "试试其他关键词",
                        )
                    });
                }
            }
            None => {
                if state.local.root.is_some() {
                    rows.push(components::empty_state(
                        IconName::HardDrive,
                        "未发现 Git 项目",
                        "该目录下没有扫描到 .git",
                    ));
                } else {
                    rows.push(components::empty_state(
                        IconName::FolderOpen,
                        "选择本地目录",
                        "选择一个包含 Git 仓库的目录开始",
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

fn collect_local_rows(
    node: &LocalNode,
    depth: usize,
    state: &AppState,
    entity: &Entity<AppState>,
    query: &str,
    out: &mut Vec<Div>,
) {
    if !local_subtree_matches(node, query) {
        return;
    }
    let expanded = if query.is_empty() {
        !state.collapsed_local.contains(&node.id)
    } else {
        true
    };
    out.push(local_row(node, depth, expanded, state, entity));
    if expanded {
        for child in &node.children {
            collect_local_rows(child, depth + 1, state, entity, query, out);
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

    if state.operation.kind == OperationKind::SetCommitIdentity && node.is_repo {
        if let Some(user) = state.local.commit_users.get(&node.id) {
            let (text, color) = match user {
                Some(name) => (name.clone(), TEXT_SECONDARY),
                None => ("未设置".to_string(), TEXT_TERTIARY),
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

/// Material 展开/收起箭头：28×28 点击区域 + 方向图标。
fn expand_arrow(
    id: ElementId,
    expanded: bool,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .size(px(22.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_PILL))
        .text_color(rgb(TEXT_SECONDARY))
        .hover(|this| this.bg(rgb(BG_TRACK)).text_color(rgb(PRIMARY)))
        .child(
            Icon::new(if expanded {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .size(px(13.0)),
        )
        .on_click(handler)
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
