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

//! 组装根：创建运行时、加载 Profile、打开主窗口，并连接各层。

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use x_gitlab_tool::service::progress::CancelToken;

use crate::db::{ProfileStore, default_db_path};
use crate::gitlab::{
    GitLabTree, REMOTE_PAGE_SIZE, RemoteNode, build_child_nodes, build_search_nodes,
    build_top_level_nodes,
};
use crate::i18n::{self, Lang};
use crate::local::scan_root;
use crate::operations::{OperationRequest, OperationRunner};
use crate::progress::ConsoleProgress;
use crate::runtime::AppRuntime;
use crate::state::{
    AppState, LOCAL_PAGE_SIZE, OperationStatus, Page, RemoteListPager, UiEvent, ViewMode,
    is_scroll_near_bottom,
};
use crate::tr;
use crate::ui;
use crate::ui::components::{BG_PAGE, TEXT};

/// 由 `ui` 层持有、按需读取的文本输入控件。
#[derive(Clone)]
pub struct UiInputs {
    pub target_group: Entity<InputState>,
    pub target_dir: Entity<InputState>,
    pub branch: Entity<InputState>,
    pub search: Entity<InputState>,
    pub command: Entity<InputState>,
    pub webhook_url: Entity<InputState>,
    pub webhook_secret: Entity<InputState>,
    pub form_name: Entity<InputState>,
    pub form_repo: Entity<InputState>,
    pub form_token: Entity<InputState>,
    pub form_commit_name: Entity<InputState>,
    pub form_commit_email: Entity<InputState>,
    pub op_commit_name: Entity<InputState>,
    pub op_commit_email: Entity<InputState>,
    pub console_search: Entity<InputState>,
}

impl UiInputs {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            target_group: cx.new(|cx| InputState::new(window, cx).placeholder("vip/tools")),
            target_dir: cx.new(|cx| InputState::new(window, cx).placeholder(tr!("ph_target_dir"))),
            branch: cx.new(|cx| InputState::new(window, cx).default_value("*")),
            search: cx.new(|cx| InputState::new(window, cx).placeholder(tr!("ph_search_projects"))),
            command: cx.new(|cx| InputState::new(window, cx).placeholder("status --short")),
            webhook_url: cx
                .new(|cx| InputState::new(window, cx).placeholder("https://hooks.example.com/...")),
            webhook_secret: cx
                .new(|cx| InputState::new(window, cx).placeholder(tr!("ph_webhook_secret"))),
            form_name: cx.new(|cx| InputState::new(window, cx).placeholder(tr!("ph_profile_name"))),
            form_repo: cx
                .new(|cx| InputState::new(window, cx).placeholder("https://gitlab.example.com")),
            form_token: cx
                .new(|cx| InputState::new(window, cx).placeholder("Personal Access Token")),
            form_commit_name: cx
                .new(|cx| InputState::new(window, cx).placeholder(tr!("ph_committer"))),
            form_commit_email: cx
                .new(|cx| InputState::new(window, cx).placeholder(tr!("ph_email"))),
            op_commit_name: cx
                .new(|cx| InputState::new(window, cx).placeholder(tr!("ph_committer_username"))),
            op_commit_email: cx
                .new(|cx| InputState::new(window, cx).placeholder(tr!("ph_commit_email_optional"))),
            console_search: cx
                .new(|cx| InputState::new(window, cx).placeholder(tr!("ph_console_search"))),
        }
    }

    fn all(&self) -> Vec<Entity<InputState>> {
        vec![
            self.target_group.clone(),
            self.target_dir.clone(),
            self.branch.clone(),
            self.search.clone(),
            self.command.clone(),
            self.webhook_url.clone(),
            self.webhook_secret.clone(),
            self.form_name.clone(),
            self.form_repo.clone(),
            self.form_token.clone(),
            self.form_commit_name.clone(),
            self.form_commit_email.clone(),
            self.op_commit_name.clone(),
            self.op_commit_email.clone(),
            self.console_search.clone(),
        ]
    }

    pub fn apply_placeholders(&self, window: &mut Window, cx: &mut App) {
        let entries = [
            (&self.target_dir, tr!("ph_target_dir")),
            (&self.search, tr!("ph_search_projects")),
            (&self.webhook_secret, tr!("ph_webhook_secret")),
            (&self.form_name, tr!("ph_profile_name")),
            (&self.form_commit_name, tr!("ph_committer")),
            (&self.form_commit_email, tr!("ph_email")),
            (&self.op_commit_name, tr!("ph_committer_username")),
            (&self.op_commit_email, tr!("ph_commit_email_optional")),
            (&self.console_search, tr!("ph_console_search")),
        ];
        for (input, placeholder) in entries {
            input.update(cx, |state, cx| {
                state.set_placeholder(placeholder, window, cx);
            });
        }
    }
}

/// 切换界面语言：同步输入框占位符、持久化到数据库并触发重绘。
pub fn toggle_language(entity: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let next = i18n::toggle();
    let inputs = entity.read(cx).inputs.clone();
    if let Some(inputs) = inputs {
        inputs.apply_placeholders(window, cx);
    }
    entity.update(cx, |state, cx| {
        if let Err(error) = state.store.set_setting("language", Some(next.code())) {
            state.log_error(error.to_string());
        }
        cx.notify();
    });
}

fn open_store() -> ProfileStore {
    match default_db_path().and_then(|path| ProfileStore::open(&path)) {
        Ok(store) => store,
        Err(_) => ProfileStore::open_in_memory().expect("in-memory profile store"),
    }
}

impl Render for AppState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !gpui_kit::base::TextSelection::has_selection(window, cx) && !self.copy_button_pressed {
            self.last_selection.clear();
        }
        if self.console_search_query.is_empty() {
            let offset = self.console_scroll.offset();
            let current_max = self.console_scroll.max_offset();
            if current_max.y > px(0.0)
                && is_scroll_near_bottom(f32::from(offset.y), f32::from(current_max.y), 4.0)
            {
                self.console_auto_scroll = true;
            }
            if self.console_auto_scroll {
                self.console_scroll.scroll_to_bottom();
            }
            self.console_last_max = current_max.y;
        }
        let entity = cx.entity();
        let app: &App = &**cx;

        let synced = self.inputs.as_ref().map(|inputs| {
            (
                inputs.target_group.read(app).value().to_string(),
                inputs.target_dir.read(app).value().to_string(),
                inputs.branch.read(app).value().to_string(),
                inputs.search.read(app).value().to_string(),
                inputs.command.read(app).value().to_string(),
                inputs.webhook_url.read(app).value().to_string(),
                inputs.webhook_secret.read(app).value().to_string(),
                inputs.op_commit_name.read(app).value().to_string(),
                inputs.op_commit_email.read(app).value().to_string(),
            )
        });
        if let Some((
            target_group,
            target_dir,
            branch,
            search,
            command,
            webhook_url,
            webhook_secret,
            commit_user_name,
            commit_user_email,
        )) = synced
        {
            self.operation.target_group = target_group;
            self.operation.target_directory = target_dir;
            self.operation.branch = branch;
            if self.tree_search != search {
                self.tree_search = search;
                self.local.visible_limit = LOCAL_PAGE_SIZE;
                self.local_scroll.set_offset(point(px(0.0), px(0.0)));
                if self.mode == ViewMode::Remote {
                    let trimmed = self.tree_search.trim().to_string();
                    if trimmed != self.remote.search {
                        self.remote.search = trimmed.clone();
                        self.remote.search_seq = self.remote.search_seq.wrapping_add(1);
                        let search_seq = self.remote.search_seq;
                        let event_tx = self.event_tx.clone();
                        if trimmed.is_empty() {
                            let _ = event_tx.send(UiEvent::RemoteSearchTrigger {
                                search_seq,
                                query: trimmed,
                            });
                        } else {
                            let handle = self.runtime.handle();
                            handle.spawn(async move {
                                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                                let _ = event_tx.send(UiEvent::RemoteSearchTrigger {
                                    search_seq,
                                    query: trimmed,
                                });
                            });
                        }
                    }
                }
            }
            self.operation.custom_command = command;
            self.operation.webhook_url = webhook_url;
            self.operation.webhook_secret = webhook_secret;
            self.operation.commit_user_name = commit_user_name;
            self.operation.commit_user_email = commit_user_email;
        }

        // 支持直接拖动滚动条到底部时触发远端/本地懒加载
        if self.mode == ViewMode::Remote
            && !self.remote.loading
            && !self.remote.loading_more
            && self.remote.has_more()
        {
            let max_y = f32::from(self.remote_scroll.max_offset().y);
            let offset_y = f32::from(self.remote_scroll.offset().y);
            if max_y > 0.0 && is_scroll_near_bottom(offset_y, max_y, 48.0) {
                let load_entity = entity.clone();
                window.defer(cx, move |_, cx| {
                    load_more_remote(&load_entity, cx);
                });
            }
        } else if self.mode == ViewMode::Local && !self.local.scanning && self.local.tree.is_some()
        {
            let max_y = f32::from(self.local_scroll.max_offset().y);
            let offset_y = f32::from(self.local_scroll.offset().y);
            let total_rows = self.local.tree.as_ref().map_or(0, count_local_nodes);
            if max_y > 0.0
                && self.local.visible_limit < total_rows
                && is_scroll_near_bottom(offset_y, max_y, 48.0)
            {
                let load_entity = entity.clone();
                window.defer(cx, move |_, cx| {
                    maybe_load_more_local(&load_entity, cx);
                });
            }
        }

        let inputs = self.inputs.clone();
        let copy_action_entity = entity.clone();
        let mouse_up_entity = entity.clone();
        let mut root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(rgb(BG_PAGE))
            .text_color(rgb(TEXT))
            .on_action(move |_: &gpui_kit::base::input::Copy, window, cx| {
                if !gpui_kit::base::TextSelection::has_selection(window, cx) {
                    cx.propagate();
                    return;
                }
                let text = gpui_kit::base::TextSelection::selected_text(window, cx);
                if text.is_empty() {
                    cx.propagate();
                    return;
                }
                ui::console::copy_or_export_text(text, &copy_action_entity, window, cx);
            })
            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                let entity = mouse_up_entity.clone();
                window.defer(cx, move |window, cx| {
                    if gpui_kit::base::TextSelection::has_selection(window, cx) {
                        let text = gpui_kit::base::TextSelection::selected_text(window, cx);
                        entity.update(cx, |state, cx| {
                            state.copy_button_pressed = false;
                            if !text.is_empty() {
                                state.last_selection = text;
                                cx.notify();
                            }
                        });
                    } else {
                        entity.update(cx, |state, _| {
                            state.copy_button_pressed = false;
                        });
                    }
                });
            });
        match &inputs {
            Some(inputs) => {
                root = root.child(ui::toolbar::render(self, &entity));
                if self.page == Page::Profiles {
                    root = root.child(
                        div()
                            .flex_1()
                            .min_h(px(0.0))
                            .min_w(px(0.0))
                            .px(px(28.0))
                            .pb(px(20.0))
                            .child(ui::profiles::render(self, inputs, &entity)),
                    );
                } else {
                    let top = div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .h_full()
                        .min_h(px(0.0))
                        .gap_3()
                        .pb(px(16.0))
                        .child(
                            div()
                                .w(px(440.0))
                                .flex_shrink_0()
                                .h_full()
                                .child(ui::tree::render(self, inputs, &entity)),
                        )
                        .child(div().flex_1().h_full().min_w(px(0.0)).child(
                            ui::operation_panel::render(self, inputs, &entity, window, cx),
                        ));
                    let console = div()
                        .h_full()
                        .w_full()
                        .min_w(px(0.0))
                        .child(ui::console::render(self, inputs, &entity));
                    let max_console = window.bounds().size.height * 0.5;
                    let split = div()
                        .w_full()
                        .h_full()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .child(
                            gpui_kit::component::v_resizable(ElementId::Name(
                                "main-console-split".into(),
                            ))
                            .child(gpui_kit::component::resizable_panel().child(top))
                            .child(
                                gpui_kit::component::resizable_panel()
                                    .size(px(168.0))
                                    .size_range(px(120.0)..max_console)
                                    .child(console),
                            ),
                        );
                    root = root.child(
                        div()
                            .flex_1()
                            .min_h(px(0.0))
                            .min_w(px(0.0))
                            .px(px(28.0))
                            .pb(px(20.0))
                            .child(split),
                    );
                    if self.profile_menu_open {
                        root = root.child(
                            div()
                                .absolute()
                                .top(px(crate::theme::TITLE_BAR_HEIGHT + 52.0))
                                .right(px(28.0))
                                .child(ui::toolbar::render_profile_menu(self, &entity)),
                        );
                    }
                }
            }
            None => {
                root = root.child(div().size_full());
            }
        }
        root
    }
}

/// 读取后台任务所需的状态快照。
fn snapshot(
    entity: &Entity<AppState>,
    cx: &App,
) -> (
    Option<crate::db::Profile>,
    tokio::runtime::Handle,
    tokio::sync::mpsc::UnboundedSender<UiEvent>,
    tokio::sync::mpsc::UnboundedSender<crate::console::ConsoleLine>,
) {
    entity.read_with(cx, |state, _| {
        (
            state.active.clone(),
            state.runtime.handle(),
            state.event_tx.clone(),
            state.console_tx.clone(),
        )
    })
}

fn count_local_nodes(node: &crate::local::LocalNode) -> usize {
    1 + node.children.iter().map(count_local_nodes).sum::<usize>()
}

async fn fetch_group_children_page(
    tree: &GitLabTree,
    group_id: u64,
    search: Option<&str>,
    include_subgroups: bool,
    mut next_subgroup_page: Option<u32>,
    mut next_project_page: Option<u32>,
    progress: &mut ConsoleProgress,
) -> Result<(Vec<RemoteNode>, Option<u32>, Option<u32>), String> {
    if let Some(page) = next_subgroup_page {
        let result = tree
            .load_subgroups_page(group_id, search, page, progress)
            .await
            .map_err(|error| error.to_string())?;
        next_subgroup_page = result.next_page.filter(|next| *next > page);
        if !result.items.is_empty() {
            let nodes = if search.is_some() {
                build_search_nodes(result.items, Vec::new())
            } else {
                build_child_nodes(result.items, Vec::new())
            };
            return Ok((nodes, next_subgroup_page, next_project_page));
        }
    }

    if let Some(page) = next_project_page {
        let result = tree
            .load_group_projects_page(group_id, include_subgroups, search, page, progress)
            .await
            .map_err(|error| error.to_string())?;
        next_project_page = result.next_page.filter(|next| *next > page);
        return Ok((
            build_child_nodes(Vec::new(), result.items),
            None,
            next_project_page,
        ));
    }

    Ok((Vec::new(), None, None))
}

async fn fetch_remote_list_page(
    tree: &GitLabTree,
    pager: RemoteListPager,
    progress: &mut ConsoleProgress,
) -> Result<(Vec<RemoteNode>, RemoteListPager), String> {
    match pager {
        RemoteListPager::Roots {
            mut top_level_only,
            next_group_page,
            mut personal_loaded,
        } => {
            if let Some(page) = next_group_page {
                let mut result = tree
                    .load_roots_page(top_level_only, None, page, progress)
                    .await
                    .map_err(|error| error.to_string())?;
                if page == 1 && top_level_only && result.items.is_empty() {
                    // 仅具备子分组权限时 top_level_only=true 会返回空，回退拉取可见分组第一页。
                    top_level_only = false;
                    result = tree
                        .load_roots_page(false, None, 1, progress)
                        .await
                        .map_err(|error| error.to_string())?;
                }
                let next_group_page = result.next_page.filter(|next| *next > page);
                let mut nodes = build_top_level_nodes(result.items, Vec::new());
                if next_group_page.is_none() && !personal_loaded && nodes.is_empty() {
                    let personal = tree
                        .load_personal_projects(None, 1, REMOTE_PAGE_SIZE, progress)
                        .await
                        .map(|page| page.items)
                        .unwrap_or_default();
                    personal_loaded = true;
                    nodes = build_top_level_nodes(Vec::new(), personal);
                }
                return Ok((
                    nodes,
                    RemoteListPager::Roots {
                        top_level_only,
                        next_group_page,
                        personal_loaded,
                    },
                ));
            }

            if !personal_loaded {
                let personal = tree
                    .load_personal_projects(None, 1, REMOTE_PAGE_SIZE, progress)
                    .await
                    .map(|page| page.items)
                    .unwrap_or_default();
                return Ok((
                    build_top_level_nodes(Vec::new(), personal),
                    RemoteListPager::Roots {
                        top_level_only,
                        next_group_page: None,
                        personal_loaded: true,
                    },
                ));
            }

            Ok((
                Vec::new(),
                RemoteListPager::Roots {
                    top_level_only,
                    next_group_page: None,
                    personal_loaded: true,
                },
            ))
        }
        RemoteListPager::SearchRoots {
            query,
            mut next_group_page,
            mut next_project_page,
        } => {
            if let Some(page) = next_group_page {
                let result = tree
                    .load_roots_page(false, Some(&query), page, progress)
                    .await
                    .map_err(|error| error.to_string())?;
                next_group_page = result.next_page.filter(|next| *next > page);
                if !result.items.is_empty() {
                    return Ok((
                        build_search_nodes(result.items, Vec::new()),
                        RemoteListPager::SearchRoots {
                            query,
                            next_group_page,
                            next_project_page,
                        },
                    ));
                }
            }

            if let Some(page) = next_project_page {
                let result = tree
                    .search_projects_page(&query, page, progress)
                    .await
                    .map_err(|error| error.to_string())?;
                next_project_page = result.next_page.filter(|next| *next > page);
                return Ok((
                    build_search_nodes(Vec::new(), result.items),
                    RemoteListPager::SearchRoots {
                        query,
                        next_group_page: None,
                        next_project_page,
                    },
                ));
            }

            Ok((
                Vec::new(),
                RemoteListPager::SearchRoots {
                    query,
                    next_group_page: None,
                    next_project_page: None,
                },
            ))
        }
        RemoteListPager::GroupView {
            group_id,
            search,
            next_subgroup_page,
            next_project_page,
        } => {
            let include_subgroups = search.is_some();
            let (nodes, next_subgroup_page, next_project_page) = fetch_group_children_page(
                tree,
                group_id,
                search.as_deref(),
                include_subgroups,
                next_subgroup_page,
                next_project_page,
                progress,
            )
            .await?;
            Ok((
                nodes,
                RemoteListPager::GroupView {
                    group_id,
                    search,
                    next_subgroup_page,
                    next_project_page,
                },
            ))
        }
    }
}

fn spawn_remote_list_page(
    entity: &Entity<AppState>,
    pager: RemoteListPager,
    reset: bool,
    cx: &mut App,
) {
    let (profile, handle, event_tx, console_tx) = snapshot(entity, cx);
    let Some(profile) = profile else {
        entity.update(cx, |state, cx| {
            state.remote.loading = false;
            state.remote.loading_more = false;
            state.remote.error = None;
            state.log_error(tr!("err_configure_profile_first"));
            cx.notify();
        });
        return;
    };
    let request_seq = entity.update(cx, |state, cx| {
        if reset {
            let seq = state.next_remote_request_seq();
            state.remote.loading = true;
            state.remote.loading_more = false;
            state.remote.error = None;
            state.remote.pager = None;
            state.remote.roots.clear();
            state.remote_scroll.set_offset(point(px(0.0), px(0.0)));
            cx.notify();
            seq
        } else {
            state.remote.loading_more = true;
            cx.notify();
            state.remote.request_seq
        }
    });
    handle.spawn(async move {
        let mut progress = ConsoleProgress::new(console_tx);
        let event = match GitLabTree::new(&profile) {
            Ok(tree) => match fetch_remote_list_page(&tree, pager, &mut progress).await {
                Ok((nodes, next_pager)) => UiEvent::RemotePageLoaded {
                    request_seq,
                    reset,
                    nodes,
                    pager: next_pager,
                },
                Err(message) => UiEvent::RemoteFailed {
                    request_seq,
                    message,
                },
            },
            Err(error) => UiEvent::RemoteFailed {
                request_seq,
                message: error.to_string(),
            },
        };
        let _ = event_tx.send(event);
    });
}

pub fn load_remote_roots(entity: &Entity<AppState>, cx: &mut App) {
    spawn_remote_list_page(
        entity,
        RemoteListPager::Roots {
            top_level_only: true,
            next_group_page: Some(1),
            personal_loaded: false,
        },
        true,
        cx,
    );
}

/// 加载指定分组作为当前远端列表视图（按页懒加载该分组下的直接子分组和项目）。
pub fn load_remote_group_view(entity: &Entity<AppState>, group_id: u64, cx: &mut App) {
    spawn_remote_list_page(
        entity,
        RemoteListPager::GroupView {
            group_id,
            search: None,
            next_subgroup_page: Some(1),
            next_project_page: Some(1),
        },
        true,
        cx,
    );
}

/// 按当前远端层级执行服务端分页搜索（支持搜索尚未加载的分组与项目）。
pub fn search_remote_current(entity: &Entity<AppState>, query: String, cx: &mut App) {
    let query = query.trim().to_string();
    let current_group = entity
        .read(cx)
        .remote
        .nav_stack
        .last()
        .map(|crumb| crumb.id);
    if query.is_empty() {
        match current_group {
            Some(group_id) => load_remote_group_view(entity, group_id, cx),
            None => load_remote_roots(entity, cx),
        }
        return;
    }
    let pager = match current_group {
        Some(group_id) => RemoteListPager::GroupView {
            group_id,
            search: Some(query),
            next_subgroup_page: Some(1),
            next_project_page: Some(1),
        },
        None => RemoteListPager::SearchRoots {
            query,
            next_group_page: Some(1),
            next_project_page: Some(1),
        },
    };
    spawn_remote_list_page(entity, pager, true, cx);
}

/// 加载远端主列表的下一页（每次 20 条）。
pub fn load_more_remote(entity: &Entity<AppState>, cx: &mut App) {
    let pager = entity.read_with(cx, |state, _| {
        if state.remote.loading || state.remote.loading_more {
            return None;
        }
        state.remote.pager.clone().filter(RemoteListPager::has_more)
    });
    if let Some(pager) = pager {
        spawn_remote_list_page(entity, pager, false, cx);
    }
}

/// 滚动到底部附近时触发远端下一页加载。
pub fn maybe_load_more_remote(entity: &Entity<AppState>, cx: &mut App) {
    let should_load = entity.read_with(cx, |state, _| {
        if state.remote.loading || state.remote.loading_more || !state.remote.has_more() {
            return false;
        }
        let offset_y = f32::from(state.remote_scroll.offset().y);
        let max_y = f32::from(state.remote_scroll.max_offset().y);
        is_scroll_near_bottom(offset_y, max_y, 64.0)
    });
    if should_load {
        load_more_remote(entity, cx);
    }
}

/// 滚动到底部附近时增量渲染更多本地仓库行（每次 +20 条）。
pub fn maybe_load_more_local(entity: &Entity<AppState>, cx: &mut App) {
    let should_grow = entity.read_with(cx, |state, _| {
        if state.local.scanning || state.local.tree.is_none() {
            return false;
        }
        let offset_y = f32::from(state.local_scroll.offset().y);
        let max_y = f32::from(state.local_scroll.max_offset().y);
        is_scroll_near_bottom(offset_y, max_y, 64.0)
    });
    if should_grow {
        entity.update(cx, |state, cx| {
            state.local.visible_limit = state.local.visible_limit.saturating_add(LOCAL_PAGE_SIZE);
            cx.notify();
        });
    }
}

fn clear_remote_search_input(entity: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let search_input = entity
        .read(cx)
        .inputs
        .as_ref()
        .map(|inputs| inputs.search.clone());
    if let Some(input) = search_input {
        input.update(cx, |state, cx| {
            if !state.value().is_empty() {
                state.set_value(String::new(), window, cx);
            }
        });
    }
    entity.update(cx, |state, _| {
        state.tree_search.clear();
        state.remote.search.clear();
        state.remote.search_seq = state.remote.search_seq.wrapping_add(1);
    });
}

/// 双击进入某个远端分组并刷新展示其成员。
pub fn enter_remote_group(
    entity: &Entity<AppState>,
    group_id: u64,
    window: &mut Window,
    cx: &mut App,
) {
    let entered = entity.update(cx, |state, cx| {
        let ok = state.enter_remote_group(group_id);
        if ok {
            cx.notify();
        }
        ok
    });
    if entered {
        clear_remote_search_input(entity, window, cx);
        load_remote_group_view(entity, group_id, cx);
    }
}

/// 点击“返回上层”：回退一层分组地址并刷新列表。
pub fn navigate_remote_up(entity: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let target = entity.update(cx, |state, cx| {
        let target = state.navigate_remote_up();
        if target.is_some() {
            cx.notify();
        }
        target
    });
    if target.is_some() {
        clear_remote_search_input(entity, window, cx);
    }
    match target {
        Some(Some(parent_id)) => load_remote_group_view(entity, parent_id, cx),
        Some(None) => load_remote_roots(entity, cx),
        None => {}
    }
}

/// 刷新当前远端视图（有搜索词时刷新搜索结果，否则刷新当前分组或最上层列表）。
pub fn reload_remote_current(entity: &Entity<AppState>, cx: &mut App) {
    let (current, search) = entity.update(cx, |state, _| {
        let query = state.tree_search.trim().to_string();
        state.remote.search = query.clone();
        (state.remote.nav_stack.last().map(|crumb| crumb.id), query)
    });
    if !search.is_empty() {
        search_remote_current(entity, search, cx);
        return;
    }
    match current {
        Some(group_id) => load_remote_group_view(entity, group_id, cx),
        None => load_remote_roots(entity, cx),
    }
}

fn spawn_remote_children_page(
    entity: &Entity<AppState>,
    group_id: u64,
    reset: bool,
    next_subgroup_page: Option<u32>,
    next_project_page: Option<u32>,
    cx: &mut App,
) {
    let (profile, handle, event_tx, console_tx) = snapshot(entity, cx);
    let Some(profile) = profile else {
        entity.update(cx, |state, cx| {
            state.set_remote_loading(group_id, false);
            cx.notify();
        });
        return;
    };
    handle.spawn(async move {
        let mut progress = ConsoleProgress::new(console_tx);
        let event = match GitLabTree::new(&profile) {
            Ok(tree) => match fetch_group_children_page(
                &tree,
                group_id,
                None,
                false,
                next_subgroup_page,
                next_project_page,
                &mut progress,
            )
            .await
            {
                Ok((nodes, next_subgroup_page, next_project_page)) => {
                    UiEvent::RemoteChildrenLoaded {
                        group_id,
                        reset,
                        nodes,
                        next_subgroup_page,
                        next_project_page,
                    }
                }
                Err(message) => UiEvent::RemoteChildrenFailed { group_id, message },
            },
            Err(error) => UiEvent::RemoteChildrenFailed {
                group_id,
                message: error.to_string(),
            },
        };
        let _ = event_tx.send(event);
    });
}

pub fn load_remote_children(entity: &Entity<AppState>, group_id: u64, cx: &mut App) {
    spawn_remote_children_page(entity, group_id, true, Some(1), Some(1), cx);
}

/// 加载内联展开分组的下一页子分组/项目（每次 20 条）。
pub fn load_more_remote_children(entity: &Entity<AppState>, group_id: u64, cx: &mut App) {
    let pager = entity.read(cx).remote_group_children_pager(group_id);
    let Some((next_subgroup_page, next_project_page, loading)) = pager else {
        return;
    };
    if loading || (next_subgroup_page.is_none() && next_project_page.is_none()) {
        return;
    }
    entity.update(cx, |state, cx| {
        state.set_remote_loading(group_id, true);
        cx.notify();
    });
    spawn_remote_children_page(
        entity,
        group_id,
        false,
        next_subgroup_page,
        next_project_page,
        cx,
    );
}

/// 打开本地目录：写入历史记录并开始扫描。
pub fn open_local_dir(entity: &Entity<AppState>, root: PathBuf, cx: &mut App) {
    entity.update(cx, |state, cx| {
        state.record_local_dir(&root);
        state.local_dir_menu_open = false;
        cx.notify();
    });
    start_local_scan(entity, root, cx);
}

pub fn start_local_scan(entity: &Entity<AppState>, root: PathBuf, cx: &mut App) {
    let (_, handle, event_tx, _) = snapshot(entity, cx);
    entity.update(cx, |state, cx| {
        state.local.root = Some(root.clone());
        state.local.scanning = true;
        state.local.error = None;
        state.local.visible_limit = LOCAL_PAGE_SIZE;
        state.local_scroll.set_offset(point(px(0.0), px(0.0)));
        state.local.commit_users.clear();
        state.local.commit_users_loading = false;
        state.local.reload_commit_users = false;
        state.local.repo_statuses.clear();
        state.local.repo_statuses_loading = false;
        state.local.reload_repo_statuses = false;
        state.log_info(tr!("log_scan_start", root.display()));
        cx.notify();
    });
    handle.spawn(async move {
        let result = tokio::task::spawn_blocking(move || scan_root(&root)).await;
        let event = match result {
            Ok(Ok(tree)) => UiEvent::LocalLoaded(tree),
            Ok(Err(error)) => UiEvent::LocalFailed(error.to_string()),
            Err(error) => UiEvent::LocalFailed(format!("scan task failed: {error}")),
        };
        let _ = event_tx.send(event);
    });
}

pub fn load_local_commit_users(entity: &Entity<AppState>, cx: &mut App) {
    let (_, handle, event_tx, _) = snapshot(entity, cx);
    let entries = entity.read(cx).local_repo_entries();
    entity.update(cx, |state, cx| {
        state.local.reload_commit_users = false;
        state.local.commit_users_loading = !entries.is_empty();
        if entries.is_empty() {
            state.local.commit_users.clear();
        }
        cx.notify();
    });
    if entries.is_empty() {
        return;
    }
    handle.spawn(async move {
        let result = tokio::task::spawn_blocking(move || {
            entries
                .into_iter()
                .map(|(id, path)| (id, crate::local::repo_commit_user(&path)))
                .collect::<Vec<_>>()
        })
        .await;
        let users = result.unwrap_or_default();
        let _ = event_tx.send(UiEvent::LocalCommitUsersLoaded(users));
    });
}

pub fn load_local_repo_statuses(entity: &Entity<AppState>, cx: &mut App) {
    let (_, handle, event_tx, _) = snapshot(entity, cx);
    let entries = entity.read(cx).local_repo_entries();
    entity.update(cx, |state, cx| {
        state.local.reload_repo_statuses = false;
        state.local.repo_statuses_loading = !entries.is_empty();
        if entries.is_empty() {
            state.local.repo_statuses.clear();
        }
        cx.notify();
    });
    if entries.is_empty() {
        return;
    }
    handle.spawn(async move {
        let result = tokio::task::spawn_blocking(move || {
            entries
                .into_iter()
                .map(|(id, path)| (id, crate::local::repo_status(&path)))
                .collect::<Vec<_>>()
        })
        .await;
        let statuses = result.unwrap_or_default();
        let _ = event_tx.send(UiEvent::LocalRepoStatusesLoaded(statuses));
    });
}

pub fn start_operation(entity: &Entity<AppState>, request: OperationRequest, cx: &mut App) {
    let (profile, handle, event_tx, console_tx) = snapshot(entity, cx);
    let Some(profile) = profile else {
        entity.update(cx, |state, cx| {
            state.operation.status = OperationStatus::Idle;
            state.log_error(tr!("err_configure_profile"));
            cx.notify();
        });
        return;
    };
    let label = request_label(&request);
    let request_kind = request.kind();
    let clone_protocol = entity.read(cx).clone_protocol;
    let cancel = CancelToken::new();
    entity.update(cx, |state, cx| {
        state.operation.status = OperationStatus::Running;
        state.operation.cancel = Some(cancel.clone());
        state.operation.active_kind = Some(request_kind);
        state.operation.confirm = None;
        state.console.push_operation_separator();
        state.log_info(tr!("log_operation_start", label));
        cx.notify();
    });
    handle.spawn(async move {
        let progress = ConsoleProgress::with_cancel(console_tx, cancel.clone());
        let event = tokio::select! {
            biased;
            _ = wait_for_cancel(cancel) => UiEvent::OperationCancelled,
            result = OperationRunner::run(request, &profile, clone_protocol, progress) => {
                UiEvent::OperationFinished(result.map_err(|error| error.to_string()))
            }
        };
        let _ = event_tx.send(event);
    });
}

pub fn stop_operation(entity: &Entity<AppState>, cx: &mut App) {
    entity.update(cx, |state, cx| {
        if state.operation.status != OperationStatus::Running {
            return;
        }
        let Some(cancel) = state.operation.cancel.clone() else {
            return;
        };
        cancel.cancel();
        state.operation.status = OperationStatus::Stopping;
        state.log_warning(tr!("log_stopping_operation"));
        cx.notify();
    });
}

async fn wait_for_cancel(cancel: CancelToken) {
    while !cancel.is_cancelled() {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

fn request_label(request: &OperationRequest) -> &'static str {
    match request {
        OperationRequest::Fork { .. } => i18n::tr("action_fork"),
        OperationRequest::CloneToLocal { .. } => i18n::tr("action_clone_to_local"),
        OperationRequest::SetWebhook { .. } => i18n::tr("action_set_webhook"),
        OperationRequest::Update { .. } => i18n::tr("action_update"),
        OperationRequest::SwitchBranch { .. } => i18n::tr("action_switch_branch"),
        OperationRequest::SetCommitIdentity { .. } => i18n::tr("action_set_commit_identity"),
        OperationRequest::CustomCommand { .. } => i18n::tr("action_custom_command"),
    }
}

pub fn run() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            i18n::init();
            gpui_kit::init(cx);
            crate::theme::apply_material_theme(cx);
            gpui_kit::open_window(crate::theme::window_options(cx), cx, |window, cx| {
                let (console_tx, mut console_rx) = tokio::sync::mpsc::unbounded_channel();
                let (event_tx, mut event_rx) = tokio::sync::mpsc::unbounded_channel();
                let store = Arc::new(open_store());
                if let Ok(Some(value)) = store.get_setting("language")
                    && let Some(lang) = Lang::parse(&value)
                {
                    i18n::set_lang(lang);
                }
                let runtime = AppRuntime::new().expect("tokio runtime");

                let state = cx.new(|cx| {
                    let inputs = UiInputs::new(window, cx);
                    for input in inputs.all() {
                        cx.observe(&input, |_, _, cx| cx.notify()).detach();
                    }
                    cx.subscribe(
                        &inputs.console_search,
                        |state: &mut AppState, input, event: &InputEvent, cx| match event {
                            InputEvent::PressEnter { shift, .. } => {
                                let query = input.read(cx).value().to_string();
                                state.submit_console_search(query, *shift);
                                cx.notify();
                            }
                            InputEvent::Change => {
                                if input.read(cx).value().trim().is_empty()
                                    && !state.console_search_query.is_empty()
                                {
                                    state.clear_console_search();
                                    cx.notify();
                                }
                            }
                            _ => {}
                        },
                    )
                    .detach();
                    let mut app_state = AppState::new(store, runtime, console_tx, event_tx, inputs);
                    app_state.console_focus = Some(cx.focus_handle());
                    app_state
                });

                let console_state = state.clone();
                cx.spawn(async move |cx| {
                    while let Some(line) = console_rx.recv().await {
                        console_state.update(cx, |state, cx| {
                            state.push_console_line(line);
                            cx.notify();
                        });
                    }
                })
                .detach();

                let event_state = state.clone();
                cx.spawn(async move |cx| {
                    while let Some(event) = event_rx.recv().await {
                        if let UiEvent::RemoteSearchTrigger { search_seq, query } = event {
                            let should_run = event_state.read_with(cx, |state, _| {
                                state.mode == ViewMode::Remote
                                    && state.remote.search_seq == search_seq
                            });
                            if should_run {
                                cx.update(|cx| search_remote_current(&event_state, query, cx));
                            }
                            continue;
                        }
                        let (reload_users, reload_statuses) =
                            event_state.update(cx, |state, cx| {
                                state.handle_event(event);
                                let reload_users = state.local.reload_commit_users;
                                state.local.reload_commit_users = false;
                                let reload_statuses = state.local.reload_repo_statuses;
                                state.local.reload_repo_statuses = false;
                                cx.notify();
                                (reload_users, reload_statuses)
                            });
                        if reload_users {
                            cx.update(|cx| load_local_commit_users(&event_state, cx));
                        }
                        if reload_statuses {
                            cx.update(|cx| load_local_repo_statuses(&event_state, cx));
                        }
                    }
                })
                .detach();

                let (mode, has_profile, initial_dir) = state.read_with(cx, |state, _| {
                    (
                        state.mode,
                        state.active_profile().is_some(),
                        state.local.dir_history.first().cloned(),
                    )
                });
                match mode {
                    ViewMode::Local => {
                        if let Some(dir) = initial_dir.filter(|path| path.is_dir()) {
                            start_local_scan(&state, dir, cx);
                        }
                    }
                    ViewMode::Remote => {
                        if has_profile {
                            load_remote_roots(&state, cx);
                        }
                    }
                }
                state
            })
            .detach_and_log_err(cx);
        });
}
