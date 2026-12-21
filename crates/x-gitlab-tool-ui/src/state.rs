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

//! 应用状态：组合 Profile、远端/本地树、选择集、操作状态与控制台。

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{FocusHandle, Pixels, ScrollHandle, point, px};
use tokio::sync::mpsc::UnboundedSender;
use x_gitlab_tool::config::CloneProtocol;
use x_gitlab_tool::service::api::Project;
use x_gitlab_tool::service::progress::CancelToken;

use crate::app::UiInputs;
use crate::console::{ConsoleBuffer, ConsoleLine, ConsoleSearchMatch};
use crate::db::{DbError, Profile, ProfileDraft, ProfileStore};
use crate::gitlab::{RemoteNode, RemoteNodeKind, append_unique_nodes};
use crate::local::{LocalNode, RepoStatus};
use crate::operations::{OperationKind, OperationOutcome};
use crate::runtime::AppRuntime;
use crate::selection::SelectionState;

/// 当前视图模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Remote,
    Local,
}

/// 当前页面。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Main,
    Profiles,
}

/// 本地仓库列表每次滚动懒加载展示的条目增量。
pub const LOCAL_PAGE_SIZE: usize = 20;

/// 远端主列表的滚动分页状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteListPager {
    /// 顶层列表分页（按页拉取最上层 group，必要时回退全部分组，并在末尾补个人项目）。
    Roots {
        top_level_only: bool,
        next_group_page: Option<u32>,
        personal_loaded: bool,
    },
    /// 顶层全量服务端搜索分页（先搜全部可见 group/subgroup，再搜全部可见项目）。
    SearchRoots {
        query: String,
        next_group_page: Option<u32>,
        next_project_page: Option<u32>,
    },
    /// 钻取进入某个分组后的成员分页（无搜索时仅查直接子项，带搜索时查子分组与含子分组项目）。
    GroupView {
        group_id: u64,
        search: Option<String>,
        next_subgroup_page: Option<u32>,
        next_project_page: Option<u32>,
    },
}

impl RemoteListPager {
    pub fn has_more(&self) -> bool {
        match self {
            Self::Roots {
                next_group_page,
                personal_loaded,
                ..
            } => next_group_page.is_some() || !personal_loaded,
            Self::SearchRoots {
                next_group_page,
                next_project_page,
                ..
            } => next_group_page.is_some() || next_project_page.is_some(),
            Self::GroupView {
                next_subgroup_page,
                next_project_page,
                ..
            } => next_subgroup_page.is_some() || next_project_page.is_some(),
        }
    }

    pub fn is_server_search(&self) -> bool {
        matches!(
            self,
            Self::SearchRoots { .. }
                | Self::GroupView {
                    search: Some(_),
                    ..
                }
        )
    }
}

/// 判断滚动容器是否接近底部（GPUI 中向下滚动 `offset_y` 为负，`max_offset_y >= 0`）。
pub fn is_scroll_near_bottom(offset_y: f32, max_offset_y: f32, threshold: f32) -> bool {
    if max_offset_y <= 0.0 {
        return true;
    }
    let scrolled_down = -offset_y;
    scrolled_down >= (max_offset_y - threshold).max(0.0)
}

/// 远端分组钻取面包屑节点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteGroupCrumb {
    pub id: u64,
    pub name: String,
    pub web_url: String,
}

/// 远端树状态。
#[derive(Debug, Default)]
pub struct RemoteState {
    pub roots: Vec<RemoteNode>,
    pub search: String,
    pub page: u32,
    pub next_page: Option<u32>,
    pub total_pages: Option<u32>,
    pub loading: bool,
    pub loading_more: bool,
    pub pager: Option<RemoteListPager>,
    pub error: Option<String>,
    pub current_group: Option<u64>,
    /// 双击钻取进入分组的层级栈（空表示当前位于最上层）。
    pub nav_stack: Vec<RemoteGroupCrumb>,
    /// 远端列表加载请求序号，用于丢弃过期异步响应。
    pub request_seq: u64,
    /// 远端搜索防抖序号。
    pub search_seq: u64,
    pub selected_group_ids: BTreeSet<u64>,
}

impl RemoteState {
    pub fn has_more(&self) -> bool {
        self.pager.as_ref().is_some_and(RemoteListPager::has_more)
    }

    pub fn is_server_search(&self) -> bool {
        self.pager
            .as_ref()
            .is_some_and(RemoteListPager::is_server_search)
    }
}

/// 本地树状态。
#[derive(Debug)]
pub struct LocalState {
    pub root: Option<PathBuf>,
    pub dir_history: Vec<PathBuf>,
    pub tree: Option<LocalNode>,
    pub scanning: bool,
    pub error: Option<String>,
    pub commit_users: BTreeMap<String, Option<String>>,
    pub commit_users_loading: bool,
    pub reload_commit_users: bool,
    pub repo_statuses: BTreeMap<String, Option<RepoStatus>>,
    pub repo_statuses_loading: bool,
    pub reload_repo_statuses: bool,
    /// 当前懒加载可见的本地列表行数上限（滚动到底部时递增）。
    pub visible_limit: usize,
}

impl Default for LocalState {
    fn default() -> Self {
        Self {
            root: None,
            dir_history: Vec::new(),
            tree: None,
            scanning: false,
            error: None,
            commit_users: BTreeMap::new(),
            commit_users_loading: false,
            reload_commit_users: false,
            repo_statuses: BTreeMap::new(),
            repo_statuses_loading: false,
            reload_repo_statuses: false,
            visible_limit: LOCAL_PAGE_SIZE,
        }
    }
}

/// 操作执行状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationStatus {
    Idle,
    Running,
    Stopping,
}

impl OperationStatus {
    pub fn is_active(self) -> bool {
        !matches!(self, Self::Idle)
    }
}

/// 自定义指令二次确认内容。
#[derive(Debug, Clone)]
pub struct ConfirmState {
    pub command: String,
    pub args: Vec<String>,
    pub repo_names: Vec<String>,
}

/// 操作区状态。
#[derive(Debug)]
pub struct OperationState {
    pub kind: OperationKind,
    pub target_group: String,
    pub target_directory: String,
    pub branch: String,
    pub custom_command: String,
    pub commit_user_name: String,
    pub commit_user_email: String,
    pub webhook_url: String,
    pub webhook_secret: String,
    pub webhook_push: bool,
    pub webhook_tag_push: bool,
    pub webhook_merge_requests: bool,
    pub webhook_issues: bool,
    pub webhook_note: bool,
    pub webhook_pipeline: bool,
    pub webhook_job: bool,
    pub webhook_wiki: bool,
    pub webhook_release: bool,
    pub webhook_ssl_verify: bool,
    pub status: OperationStatus,
    pub cancel: Option<CancelToken>,
    pub active_kind: Option<OperationKind>,
    pub confirm: Option<ConfirmState>,
    pub last_outcome: Option<OperationOutcome>,
}

impl Default for OperationState {
    fn default() -> Self {
        Self {
            kind: OperationKind::Update,
            target_group: String::new(),
            target_directory: String::new(),
            branch: "*".to_string(),
            custom_command: String::new(),
            commit_user_name: String::new(),
            commit_user_email: String::new(),
            webhook_url: String::new(),
            webhook_secret: String::new(),
            webhook_push: true,
            webhook_tag_push: false,
            webhook_merge_requests: false,
            webhook_issues: false,
            webhook_note: false,
            webhook_pipeline: false,
            webhook_job: false,
            webhook_wiki: false,
            webhook_release: false,
            webhook_ssl_verify: true,
            status: OperationStatus::Idle,
            cancel: None,
            active_kind: None,
            confirm: None,
            last_outcome: None,
        }
    }
}

/// 后台任务回传的高层事件。
#[derive(Debug)]
pub enum UiEvent {
    RemotePageLoaded {
        request_seq: u64,
        reset: bool,
        nodes: Vec<RemoteNode>,
        pager: RemoteListPager,
    },
    RemoteChildrenLoaded {
        group_id: u64,
        reset: bool,
        nodes: Vec<RemoteNode>,
        next_subgroup_page: Option<u32>,
        next_project_page: Option<u32>,
    },
    RemoteChildrenFailed {
        group_id: u64,
        message: String,
    },
    RemoteFailed {
        request_seq: u64,
        message: String,
    },
    RemoteSearchTrigger {
        search_seq: u64,
        query: String,
    },
    LocalLoaded(LocalNode),
    LocalFailed(String),
    LocalCommitUsersLoaded(Vec<(String, Option<String>)>),
    LocalRepoStatusesLoaded(Vec<(String, Option<RepoStatus>)>),
    OperationFinished(Result<OperationOutcome, String>),
    OperationCancelled,
    ConsoleExported(Result<PathBuf, String>),
}

/// 应用全局状态。
pub struct AppState {
    pub store: Arc<ProfileStore>,
    pub runtime: AppRuntime,
    pub profiles: Vec<Profile>,
    pub active: Option<Profile>,
    pub tree_search: String,
    pub mode: ViewMode,
    pub clone_protocol: CloneProtocol,
    pub page: Page,
    pub remote: RemoteState,
    pub remote_scroll: ScrollHandle,
    pub local: LocalState,
    pub local_scroll: ScrollHandle,
    pub local_dir_scroll: ScrollHandle,
    pub collapsed_local: BTreeSet<String>,
    pub selection: SelectionState,
    pub operation: OperationState,
    pub console: ConsoleBuffer,
    pub console_wrap: bool,
    pub console_search_query: String,
    pub console_search_matches: Vec<ConsoleSearchMatch>,
    pub console_search_current: Option<usize>,
    pub console_scroll: ScrollHandle,
    pub console_auto_scroll: bool,
    pub console_last_max: Pixels,
    pub console_focus: Option<FocusHandle>,
    pub console_tx: UnboundedSender<ConsoleLine>,
    pub event_tx: UnboundedSender<UiEvent>,
    pub profile_error: Option<String>,
    pub pending_delete: Option<i64>,
    pub form_editing_id: Option<i64>,
    pub form_protocol: CloneProtocol,
    pub inputs: Option<UiInputs>,
    pub profile_menu_open: bool,
    pub operation_menu_open: bool,
    pub local_dir_menu_open: bool,
    pub profile_form_visible: bool,
    pub last_selection: String,
    pub copy_button_pressed: bool,
}

impl AppState {
    pub fn new(
        store: Arc<ProfileStore>,
        runtime: AppRuntime,
        console_tx: UnboundedSender<ConsoleLine>,
        event_tx: UnboundedSender<UiEvent>,
        inputs: UiInputs,
    ) -> Self {
        let mut state = Self {
            store,
            runtime,
            profiles: Vec::new(),
            active: None,
            tree_search: String::new(),
            mode: ViewMode::Local,
            clone_protocol: CloneProtocol::Ssh,
            page: Page::Main,
            remote: RemoteState {
                page: 1,
                ..Default::default()
            },
            remote_scroll: ScrollHandle::default(),
            local: LocalState::default(),
            local_scroll: ScrollHandle::default(),
            local_dir_scroll: ScrollHandle::default(),
            collapsed_local: BTreeSet::new(),
            selection: SelectionState::default(),
            operation: OperationState::default(),
            console: ConsoleBuffer::default(),
            console_wrap: false,
            console_search_query: String::new(),
            console_search_matches: Vec::new(),
            console_search_current: None,
            console_scroll: ScrollHandle::default(),
            console_auto_scroll: true,
            console_last_max: px(0.0),
            console_focus: None,
            console_tx,
            event_tx,
            profile_error: None,
            pending_delete: None,
            form_editing_id: None,
            form_protocol: CloneProtocol::Ssh,
            inputs: Some(inputs),
            profile_menu_open: false,
            operation_menu_open: false,
            local_dir_menu_open: false,
            profile_form_visible: false,
            last_selection: String::new(),
            copy_button_pressed: false,
        };
        let _ = state.refresh_profiles();
        state.local.dir_history = state.store.list_local_dirs().unwrap_or_default();
        if let Some(active) = &state.active {
            state.clone_protocol = active.clone_protocol;
        }
        state
    }

    /// 从数据库重新载入 Profile 列表与当前 Profile。
    pub fn refresh_profiles(&mut self) -> Result<(), DbError> {
        self.profiles = self.store.list()?;
        let active_id = self.store.active_profile_id()?;
        self.active = match active_id {
            Some(id) => self
                .profiles
                .iter()
                .find(|profile| profile.id == id)
                .cloned(),
            None => None,
        };
        if self.active.is_none()
            && let Some(first) = self.profiles.first().cloned()
        {
            let _ = self.store.set_active_profile_id(Some(first.id));
            self.active = Some(first);
        }
        if self.active.is_none() {
            self.page = Page::Profiles;
            self.profile_form_visible = true;
        }
        Ok(())
    }

    pub fn active_profile(&self) -> Option<&Profile> {
        self.active.as_ref()
    }

    /// 向控制台追加一行，并在搜索激活时实时同步高亮命中列表。
    pub fn push_console_line(&mut self, line: ConsoleLine) {
        self.console.push(line);
        if !self.console_search_query.is_empty() {
            self.recompute_console_search_matches();
        }
    }

    /// 统一把交互/异常信息写入控制台（红色）。
    pub fn log_error(&mut self, message: impl Into<String>) {
        self.push_console_line(ConsoleLine::stderr(message));
    }

    /// 统一把普通关键信息写入控制台（蓝色）。
    pub fn log_info(&mut self, message: impl Into<String>) {
        self.push_console_line(ConsoleLine::info(message));
    }

    /// 统一把提醒/警告类关键信息写入控制台（黄色）。
    pub fn log_warning(&mut self, message: impl Into<String>) {
        self.push_console_line(ConsoleLine::warning(message));
    }

    /// 统一把执行成功提示写入控制台（绿色）。
    pub fn log_success(&mut self, message: impl Into<String>) {
        self.push_console_line(ConsoleLine::success(message));
    }

    /// 回车提交控制台搜索：
    /// - 关键词为空：清除高亮并恢复自动滚动；
    /// - 关键词与当前一致：类似 Vim 连续回车，跳到下一处（`backwards=true` 时跳到上一处）；
    /// - 关键词变化：重新检索所有命中并跳到首处（反向时跳到末处）。
    pub fn submit_console_search(&mut self, query: String, backwards: bool) {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            self.clear_console_search();
            return;
        }
        if trimmed == self.console_search_query {
            if backwards {
                self.console_search_prev();
            } else {
                self.console_search_next();
            }
            return;
        }
        self.console_search_query = trimmed;
        self.console_search_matches = self.console.search_matches(&self.console_search_query);
        if self.console_search_matches.is_empty() {
            self.console_search_current = None;
        } else {
            let initial = if backwards {
                self.console_search_matches.len() - 1
            } else {
                0
            };
            self.console_search_current = Some(initial);
            self.scroll_to_active_console_match();
        }
    }

    /// 跳到下一个匹配（循环跳转，类似 Vim `n`）。
    pub fn console_search_next(&mut self) {
        let total = self.console_search_matches.len();
        if total == 0 {
            self.console_search_current = None;
            return;
        }
        let next = match self.console_search_current {
            Some(index) => (index + 1) % total,
            None => 0,
        };
        self.console_search_current = Some(next);
        self.scroll_to_active_console_match();
    }

    /// 跳到上一个匹配（循环跳转，类似 Vim `N`）。
    pub fn console_search_prev(&mut self) {
        let total = self.console_search_matches.len();
        if total == 0 {
            self.console_search_current = None;
            return;
        }
        let prev = match self.console_search_current {
            Some(0) | None => total - 1,
            Some(index) => index - 1,
        };
        self.console_search_current = Some(prev);
        self.scroll_to_active_console_match();
    }

    /// 切换控制台自动折行（Wrap）与横向滚动模式。
    pub fn toggle_console_wrap(&mut self) {
        self.console_wrap = !self.console_wrap;
        let current = self.console_scroll.offset();
        self.console_scroll.set_offset(point(px(0.0), current.y));
    }

    /// 清除控制台搜索高亮并恢复自动滚动到底部。
    pub fn clear_console_search(&mut self) {
        self.console_search_query.clear();
        self.console_search_matches.clear();
        self.console_search_current = None;
        self.console_auto_scroll = true;
        let current = self.console_scroll.offset();
        self.console_scroll.set_offset(point(px(0.0), current.y));
        self.console_scroll.scroll_to_bottom();
    }

    /// 当前激活的搜索命中项。
    pub fn active_console_match(&self) -> Option<&ConsoleSearchMatch> {
        let index = self.console_search_current?;
        self.console_search_matches.get(index)
    }

    fn recompute_console_search_matches(&mut self) {
        self.console_search_matches = self.console.search_matches(&self.console_search_query);
        let total = self.console_search_matches.len();
        self.console_search_current = if total == 0 {
            None
        } else {
            Some(self.console_search_current.unwrap_or(0).min(total - 1))
        };
    }

    /// 滚动控制台使当前激活的搜索命中项居中可见（支持非折行横向定位与折行纵向定位）。
    pub fn scroll_to_active_console_match(&mut self) {
        self.console_auto_scroll = false;
        let Some(matched) = self.active_console_match().cloned() else {
            return;
        };
        let line_index = matched.line_index;
        let Some(line) = self.console.lines().get(line_index) else {
            return;
        };
        let formatted = line.formatted();
        let total_cols = crate::console::display_columns(&formatted).max(1) as f32;
        let prefix_cols =
            crate::console::display_columns(&formatted[..matched.byte_range.start]) as f32;
        let match_cols =
            crate::console::display_columns(&formatted[matched.byte_range.clone()]).max(1) as f32;
        let ratio = ((prefix_cols + match_cols * 0.5) / total_cols).clamp(0.0, 1.0);

        let viewport = self.console_scroll.bounds();
        if viewport.size.height > px(0.0)
            && let Some(item_bounds) = self.console_scroll.bounds_for_item(line_index)
        {
            if self.console_wrap {
                let sub_y = if item_bounds.size.height > viewport.size.height {
                    item_bounds.size.height * ratio
                } else {
                    item_bounds.size.height * 0.5
                };
                let target_y =
                    viewport.top() + viewport.size.height * 0.5 - (item_bounds.top() + sub_y);
                self.console_scroll.set_offset(point(px(0.0), target_y));
            } else {
                let target_y = viewport.top()
                    + (viewport.size.height - item_bounds.size.height) * 0.5
                    - item_bounds.top();
                let match_center_x = item_bounds.left() + item_bounds.size.width * ratio;
                let target_x =
                    (viewport.left() + viewport.size.width * 0.5 - match_center_x).min(px(0.0));
                self.console_scroll.set_offset(point(target_x, target_y));
            }
        } else {
            self.console_scroll.scroll_to_item(line_index);
        }
    }

    /// 顶部“项目”栏显示的地址：远端为当前钻取的 group 或根地址，本地为根目录。
    pub fn project_label(&self) -> String {
        match self.mode {
            ViewMode::Remote => {
                if let Some(crumb) = self.remote.nav_stack.last() {
                    return crumb.web_url.clone();
                }
                self.active
                    .as_ref()
                    .map(|profile| profile.repo_url.clone())
                    .unwrap_or_default()
            }
            ViewMode::Local => self
                .local
                .root
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| crate::tr!("label_no_local_dir")),
        }
    }

    /// 递增并返回下一次远端主列表加载序号。
    pub fn next_remote_request_seq(&mut self) -> u64 {
        self.remote.request_seq = self.remote.request_seq.wrapping_add(1);
        self.remote.request_seq
    }

    /// 双击进入目标分组：压入导航栈、更新当前分组并清空当前列表勾选。
    pub fn enter_remote_group(&mut self, group_id: u64) -> bool {
        let mut path = Vec::new();
        if !find_group_crumb_path(&self.remote.roots, group_id, &mut path) || path.is_empty() {
            return false;
        }
        for crumb in path {
            if self.remote.nav_stack.last().map(|last| last.id) != Some(crumb.id) {
                self.remote.nav_stack.push(crumb);
            }
        }
        self.remote.current_group = Some(group_id);
        self.selection.clear();
        self.remote.selected_group_ids.clear();
        self.operation.confirm = None;
        true
    }

    /// 点击“返回上层”：回退一层导航栈，返回目标分组 id（`None` 表示回到根层）；已在根层返回 `None`。
    pub fn navigate_remote_up(&mut self) -> Option<Option<u64>> {
        self.remote.nav_stack.pop()?;
        let parent = self.remote.nav_stack.last().map(|crumb| crumb.id);
        self.remote.current_group = parent;
        self.selection.clear();
        self.remote.selected_group_ids.clear();
        self.operation.confirm = None;
        Some(parent)
    }

    /// 查询某内联展开分组的下一页子分组/项目页码与加载状态。
    pub fn remote_group_children_pager(
        &self,
        group_id: u64,
    ) -> Option<(Option<u32>, Option<u32>, bool)> {
        fn find(nodes: &[RemoteNode], group_id: u64) -> Option<(Option<u32>, Option<u32>, bool)> {
            for node in nodes {
                if matches!(node.kind, RemoteNodeKind::Group)
                    && node
                        .group
                        .as_ref()
                        .is_some_and(|group| group.id == group_id)
                {
                    return Some((
                        node.next_subgroup_page,
                        node.next_project_page,
                        node.loading,
                    ));
                }
                if let Some(found) = find(&node.children, group_id) {
                    return Some(found);
                }
            }
            None
        }
        find(&self.remote.roots, group_id)
    }

    /// 远端 group 的 (是否展开, 子节点是否已加载, 是否加载中)。
    pub fn remote_group_state(&self, group_id: u64) -> (bool, bool, bool) {
        fn find(nodes: &[RemoteNode], group_id: u64) -> Option<(bool, bool, bool)> {
            for node in nodes {
                if matches!(node.kind, RemoteNodeKind::Group)
                    && node
                        .group
                        .as_ref()
                        .is_some_and(|group| group.id == group_id)
                {
                    return Some((node.expanded, node.children_loaded, node.loading));
                }
                if let Some(found) = find(&node.children, group_id) {
                    return Some(found);
                }
            }
            None
        }
        find(&self.remote.roots, group_id).unwrap_or((false, false, false))
    }

    /// 设置远端 group 的加载状态。
    pub fn set_remote_loading(&mut self, group_id: u64, loading: bool) {
        fn set(nodes: &mut [RemoteNode], group_id: u64, loading: bool) -> bool {
            for node in nodes {
                if matches!(node.kind, RemoteNodeKind::Group)
                    && node
                        .group
                        .as_ref()
                        .is_some_and(|group| group.id == group_id)
                {
                    node.loading = loading;
                    return true;
                }
                if set(&mut node.children, group_id, loading) {
                    return true;
                }
            }
            false
        }
        let _ = set(&mut self.remote.roots, group_id, loading);
    }

    /// 设置远端 group 的展开状态（不影响是否已加载）。
    pub fn set_remote_expanded(&mut self, group_id: u64, expanded: bool) {
        fn set(nodes: &mut [RemoteNode], group_id: u64, expanded: bool) -> bool {
            for node in nodes {
                if matches!(node.kind, RemoteNodeKind::Group)
                    && node
                        .group
                        .as_ref()
                        .is_some_and(|group| group.id == group_id)
                {
                    node.expanded = expanded;
                    return true;
                }
                if set(&mut node.children, group_id, expanded) {
                    return true;
                }
            }
            false
        }
        let _ = set(&mut self.remote.roots, group_id, expanded);
    }

    pub fn set_mode(&mut self, mode: ViewMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.local_dir_menu_open = false;
        self.operation_menu_open = false;
        self.selection.clear();
        self.remote.selected_group_ids.clear();
        self.operation.confirm = None;
        self.operation.kind = match mode {
            ViewMode::Remote => OperationKind::CloneToLocal,
            ViewMode::Local => OperationKind::Update,
        };
    }

    /// 记录并置顶打开过的本地目录。
    pub fn record_local_dir(&mut self, path: &std::path::Path) {
        if let Err(error) = self.store.record_local_dir(path) {
            self.log_error(crate::tr!("log_save_dir_history_failed", error));
            self.local.dir_history.retain(|item| item != path);
            self.local.dir_history.insert(0, path.to_path_buf());
            return;
        }
        self.local.dir_history = self.store.list_local_dirs().unwrap_or_else(|_| {
            let mut next = self.local.dir_history.clone();
            next.retain(|item| item != path);
            next.insert(0, path.to_path_buf());
            next
        });
    }

    /// 从历史目录列表中删除指定目录。
    pub fn delete_local_dir(&mut self, path: &std::path::Path) {
        if let Err(error) = self.store.delete_local_dir(path) {
            self.log_error(crate::tr!("log_delete_dir_history_failed", error));
            return;
        }
        self.local.dir_history.retain(|item| item != path);
    }

    pub fn set_operation_kind(&mut self, kind: OperationKind) {
        self.operation.kind = kind;
        self.operation.confirm = None;
        self.operation_menu_open = false;
    }

    pub fn set_page(&mut self, page: Page) {
        self.page = page;
    }

    pub fn set_active_profile(&mut self, id: i64) -> Result<(), DbError> {
        self.store.set_active_profile_id(Some(id))?;
        self.active = self
            .profiles
            .iter()
            .find(|profile| profile.id == id)
            .cloned();
        if let Some(active) = &self.active {
            self.clone_protocol = active.clone_protocol;
        }
        self.selection.clear();
        self.remote.selected_group_ids.clear();
        self.remote.roots.clear();
        self.remote.nav_stack.clear();
        self.remote.current_group = None;
        self.remote.pager = None;
        self.remote.loading = false;
        self.remote.loading_more = false;
        self.local.tree = None;
        self.local.visible_limit = LOCAL_PAGE_SIZE;
        self.local.commit_users.clear();
        self.local.repo_statuses.clear();
        self.operation.confirm = None;
        Ok(())
    }

    pub fn save_profile(
        &mut self,
        editing_id: Option<i64>,
        draft: &ProfileDraft,
    ) -> Result<(), DbError> {
        match editing_id {
            Some(id) => {
                self.store.update(id, draft)?;
            }
            None => {
                self.store.create(draft)?;
            }
        }
        self.profile_error = None;
        self.refresh_profiles()?;
        self.profile_form_visible = false;
        self.form_editing_id = None;
        Ok(())
    }

    pub fn delete_profile(&mut self, id: i64) -> Result<(), DbError> {
        self.store.delete(id)?;
        self.pending_delete = None;
        self.refresh_profiles()
    }

    pub fn handle_event(&mut self, event: UiEvent) {
        match event {
            UiEvent::RemotePageLoaded {
                request_seq,
                reset,
                nodes,
                pager,
            } => {
                if request_seq != self.remote.request_seq {
                    return;
                }
                let matches_view = match &pager {
                    RemoteListPager::Roots { .. } | RemoteListPager::SearchRoots { .. } => {
                        self.remote.nav_stack.is_empty()
                    }
                    RemoteListPager::GroupView { group_id, .. } => {
                        self.remote.current_group == Some(*group_id)
                    }
                };
                if !matches_view {
                    return;
                }
                if reset {
                    self.remote.roots = nodes;
                } else {
                    append_unique_nodes(&mut self.remote.roots, nodes);
                }
                self.remote.pager = Some(pager);
                self.remote.next_page = None;
                self.remote.total_pages = None;
                self.remote.loading = false;
                self.remote.loading_more = false;
                self.remote.error = None;
            }
            UiEvent::RemoteChildrenLoaded {
                group_id,
                reset,
                nodes,
                next_subgroup_page,
                next_project_page,
            } => {
                if self.remote.selected_group_ids.contains(&group_id) {
                    for child in &nodes {
                        match &child.kind {
                            RemoteNodeKind::Project(_) => {
                                self.selection.toggle_repo(&child.id, true);
                            }
                            RemoteNodeKind::Group => {
                                if let Some(group) = &child.group {
                                    self.remote.selected_group_ids.insert(group.id);
                                }
                            }
                        }
                    }
                }
                attach_children(
                    &mut self.remote.roots,
                    group_id,
                    reset,
                    nodes,
                    next_subgroup_page,
                    next_project_page,
                );
            }
            UiEvent::RemoteChildrenFailed { group_id, message } => {
                self.set_remote_loading(group_id, false);
                self.log_error(message);
            }
            UiEvent::RemoteFailed {
                request_seq,
                message,
            } => {
                if request_seq != self.remote.request_seq {
                    return;
                }
                self.remote.loading = false;
                self.remote.loading_more = false;
                self.remote.error = None;
                self.log_error(message);
            }
            UiEvent::RemoteSearchTrigger { .. } => {}
            UiEvent::LocalLoaded(tree) => {
                let filtered = crate::local::filter_repo_tree(tree);
                let count = filtered.as_ref().map(count_repos).unwrap_or(0);
                self.local.tree = filtered;
                self.local.visible_limit = LOCAL_PAGE_SIZE;
                self.collapsed_local.clear();
                self.local.scanning = false;
                self.local.error = None;
                self.local.commit_users.clear();
                self.local.repo_statuses.clear();
                if self.operation.kind == OperationKind::SetCommitIdentity {
                    self.local.reload_commit_users = true;
                } else {
                    self.local.reload_repo_statuses = true;
                }
                if count > 0 {
                    self.log_success(crate::tr!("log_local_scan_found", count));
                } else {
                    self.log_warning(crate::tr!("log_local_scan_empty"));
                }
            }
            UiEvent::LocalFailed(message) => {
                self.local.scanning = false;
                self.local.error = None;
                self.local.commit_users_loading = false;
                self.local.repo_statuses_loading = false;
                self.log_error(message);
            }
            UiEvent::LocalCommitUsersLoaded(users) => {
                self.local.commit_users = users.into_iter().collect();
                self.local.commit_users_loading = false;
            }
            UiEvent::LocalRepoStatusesLoaded(statuses) => {
                self.local.repo_statuses = statuses.into_iter().collect();
                self.local.repo_statuses_loading = false;
            }
            UiEvent::OperationFinished(result) => {
                let finished_kind = self.operation.active_kind.take();
                self.operation.status = OperationStatus::Idle;
                self.operation.cancel = None;
                self.operation.confirm = None;
                match finished_kind {
                    Some(OperationKind::SetCommitIdentity) => {
                        self.local.reload_commit_users = true;
                    }
                    Some(
                        OperationKind::Update
                        | OperationKind::SwitchBranch
                        | OperationKind::CustomCommand,
                    ) => {
                        self.local.reload_repo_statuses = true;
                    }
                    _ => {}
                }
                match result {
                    Ok(outcome) => {
                        self.operation.last_outcome = Some(outcome);
                        let summary =
                            crate::tr!("log_operation_summary", outcome.success, outcome.failed);
                        if outcome.failed == 0 && outcome.success > 0 {
                            self.log_success(summary);
                        } else if outcome.success == 0 && outcome.failed > 0 {
                            self.log_error(summary);
                        } else if outcome.success > 0 && outcome.failed > 0 {
                            self.log_warning(summary);
                        } else {
                            self.log_info(summary);
                        }
                    }
                    Err(message) => {
                        self.log_error(message);
                    }
                }
            }
            UiEvent::OperationCancelled => {
                let finished_kind = self.operation.active_kind.take();
                self.operation.status = OperationStatus::Idle;
                self.operation.cancel = None;
                self.operation.confirm = None;
                match finished_kind {
                    Some(OperationKind::SetCommitIdentity) => {
                        self.local.reload_commit_users = true;
                    }
                    Some(
                        OperationKind::Update
                        | OperationKind::SwitchBranch
                        | OperationKind::CustomCommand,
                    ) => {
                        self.local.reload_repo_statuses = true;
                    }
                    _ => {}
                }
                self.log_warning(crate::tr!("log_operation_stopped"));
            }
            UiEvent::ConsoleExported(result) => match result {
                Ok(path) => {
                    self.log_success(crate::tr!("log_logs_exported", path.display()));
                }
                Err(message) => {
                    self.log_error(crate::tr!("log_export_logs_failed", message));
                }
            },
        }
    }

    /// 收集勾选的远端项目（已加载部分；选中 group 会展开其已加载后代）。
    pub fn selected_projects(&self) -> Vec<Project> {
        let mut projects = Vec::new();
        for node in &self.remote.roots {
            collect_projects(
                node,
                &self.selection,
                &self.remote.selected_group_ids,
                &mut projects,
            );
        }
        projects
    }

    /// 收集勾选的本地仓库路径。
    pub fn selected_repos(&self) -> Vec<PathBuf> {
        let mut repos = Vec::new();
        if let Some(tree) = &self.local.tree {
            collect_repos(tree, &self.selection, &mut repos);
        }
        repos
    }

    /// 本地树中所有仓库的节点 id 与路径。
    pub fn local_repo_entries(&self) -> Vec<(String, PathBuf)> {
        let mut entries = Vec::new();
        if let Some(tree) = &self.local.tree {
            collect_local_repo_entries(tree, &mut entries);
        }
        entries
    }

    /// 本地仓库名称（用于确认弹窗展示）。
    pub fn selected_repo_names(&self) -> Vec<String> {
        self.selected_repos()
            .into_iter()
            .map(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string())
            })
            .collect()
    }

    #[cfg(test)]
    pub fn test_default() -> Self {
        let store = Arc::new(ProfileStore::open_in_memory().expect("in-memory store"));
        let runtime = AppRuntime::new().expect("runtime");
        let (console_tx, _) = tokio::sync::mpsc::unbounded_channel();
        let (event_tx, _) = tokio::sync::mpsc::unbounded_channel();
        Self {
            store,
            runtime,
            profiles: Vec::new(),
            active: None,
            tree_search: String::new(),
            mode: ViewMode::Local,
            clone_protocol: CloneProtocol::Ssh,
            page: Page::Main,
            remote: RemoteState::default(),
            remote_scroll: ScrollHandle::default(),
            local: LocalState::default(),
            local_scroll: ScrollHandle::default(),
            local_dir_scroll: ScrollHandle::default(),
            collapsed_local: BTreeSet::new(),
            selection: SelectionState::default(),
            operation: OperationState::default(),
            console: ConsoleBuffer::default(),
            console_wrap: false,
            console_search_query: String::new(),
            console_search_matches: Vec::new(),
            console_search_current: None,
            console_scroll: ScrollHandle::default(),
            console_auto_scroll: true,
            console_last_max: px(0.0),
            console_focus: None,
            console_tx,
            event_tx,
            profile_error: None,
            pending_delete: None,
            form_editing_id: None,
            form_protocol: CloneProtocol::Ssh,
            inputs: None,
            profile_menu_open: false,
            operation_menu_open: false,
            local_dir_menu_open: false,
            profile_form_visible: false,
            last_selection: String::new(),
            copy_button_pressed: false,
        }
    }
}

fn attach_children(
    nodes: &mut [RemoteNode],
    group_id: u64,
    reset: bool,
    children: Vec<RemoteNode>,
    next_subgroup_page: Option<u32>,
    next_project_page: Option<u32>,
) {
    let _ = attach_children_inner(
        nodes,
        group_id,
        reset,
        &children,
        next_subgroup_page,
        next_project_page,
    );
}

fn attach_children_inner(
    nodes: &mut [RemoteNode],
    group_id: u64,
    reset: bool,
    children: &[RemoteNode],
    next_subgroup_page: Option<u32>,
    next_project_page: Option<u32>,
) -> bool {
    for node in nodes {
        let is_target = matches!(node.kind, RemoteNodeKind::Group)
            && node
                .group
                .as_ref()
                .is_some_and(|group| group.id == group_id);
        if is_target {
            if reset {
                node.children = children.to_vec();
            } else {
                append_unique_nodes(&mut node.children, children.to_vec());
            }
            node.next_subgroup_page = next_subgroup_page;
            node.next_project_page = next_project_page;
            node.children_loaded = true;
            node.expanded = true;
            node.loading = false;
            node.error = None;
            return true;
        }
        if attach_children_inner(
            &mut node.children,
            group_id,
            reset,
            children,
            next_subgroup_page,
            next_project_page,
        ) {
            return true;
        }
    }
    false
}

fn count_repos(node: &LocalNode) -> usize {
    let mut count = if node.is_repo { 1 } else { 0 };
    for child in &node.children {
        count += count_repos(child);
    }
    count
}

fn find_group_crumb_path(
    nodes: &[RemoteNode],
    group_id: u64,
    out: &mut Vec<RemoteGroupCrumb>,
) -> bool {
    for node in nodes {
        if matches!(node.kind, RemoteNodeKind::Group)
            && let Some(group) = &node.group
        {
            out.push(RemoteGroupCrumb {
                id: group.id,
                name: node.name.clone(),
                web_url: node.web_url.clone(),
            });
            if group.id == group_id {
                return true;
            }
            if find_group_crumb_path(&node.children, group_id, out) {
                return true;
            }
            out.pop();
        }
    }
    false
}

fn collect_projects(
    node: &RemoteNode,
    selection: &SelectionState,
    selected_groups: &BTreeSet<u64>,
    out: &mut Vec<Project>,
) {
    match &node.kind {
        RemoteNodeKind::Project(project) => {
            if selection.is_repo_checked(&node.id) {
                out.push(project.clone());
            }
        }
        RemoteNodeKind::Group => {
            let group_selected = node
                .group
                .as_ref()
                .is_some_and(|group| selected_groups.contains(&group.id));
            if group_selected {
                collect_group_projects(node, out);
            } else {
                for child in &node.children {
                    collect_projects(child, selection, selected_groups, out);
                }
            }
        }
    }
}

fn collect_group_projects(node: &RemoteNode, out: &mut Vec<Project>) {
    match &node.kind {
        RemoteNodeKind::Project(project) => out.push(project.clone()),
        RemoteNodeKind::Group => {
            for child in &node.children {
                collect_group_projects(child, out);
            }
        }
    }
}

fn collect_local_repo_entries(node: &LocalNode, out: &mut Vec<(String, PathBuf)>) {
    if node.is_repo {
        out.push((node.id.clone(), node.path.clone()));
    }
    for child in &node.children {
        collect_local_repo_entries(child, out);
    }
}

fn collect_repos(node: &LocalNode, selection: &SelectionState, out: &mut Vec<PathBuf>) {
    if node.is_repo && selection.is_repo_checked(&node.id) {
        out.push(node.path.clone());
    }
    for child in &node.children {
        collect_repos(child, selection, out);
    }
}

/// 远端 group 下已加载的 project id 列表，供三态复选框使用。
pub fn remote_descendant_ids(node: &RemoteNode) -> Vec<String> {
    let mut ids = Vec::new();
    collect_descendant_ids(node, &mut ids);
    ids
}

/// 远端 group 下已加载的所有子 group id 列表（含自身）。
pub fn remote_descendant_group_ids(node: &RemoteNode) -> Vec<u64> {
    let mut ids = Vec::new();
    collect_descendant_group_ids(node, &mut ids);
    ids
}

fn collect_descendant_group_ids(node: &RemoteNode, out: &mut Vec<u64>) {
    if matches!(node.kind, RemoteNodeKind::Group) {
        if let Some(group) = &node.group {
            out.push(group.id);
        }
        for child in &node.children {
            collect_descendant_group_ids(child, out);
        }
    }
}

fn collect_descendant_ids(node: &RemoteNode, out: &mut Vec<String>) {
    match &node.kind {
        RemoteNodeKind::Project(_) => out.push(node.id.clone()),
        RemoteNodeKind::Group => {
            for child in &node.children {
                collect_descendant_ids(child, out);
            }
        }
    }
}

/// 本地目录下已扫描到的仓库 id 列表。
pub fn local_descendant_ids(node: &LocalNode) -> Vec<String> {
    let mut ids = Vec::new();
    collect_local_ids(node, &mut ids);
    ids
}

fn collect_local_ids(node: &LocalNode, out: &mut Vec<String>) {
    if node.is_repo {
        out.push(node.id.clone());
    }
    for child in &node.children {
        collect_local_ids(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gitlab::{build_child_nodes, build_top_level_nodes};
    use x_gitlab_tool::service::api::Group;

    fn sample_group(id: u64, name: &str, parent_id: Option<u64>) -> Group {
        Group {
            id,
            name: name.to_string(),
            path: name.to_string(),
            full_path: name.to_string(),
            web_url: format!("https://g.example.com/{name}"),
            parent_id,
        }
    }

    fn sample_project(id: u64, name: &str) -> Project {
        Project {
            id,
            name: name.to_string(),
            description: None,
            path_with_namespace: format!("org/{name}"),
            ssh_url_to_repo: format!("git@g.example.com:org/{name}.git"),
            http_url_to_repo: format!("https://g.example.com/org/{name}.git"),
            web_url: format!("https://g.example.com/org/{name}"),
            default_branch: Some("main".to_string()),
            visibility: Some("private".to_string()),
            namespace: None,
        }
    }

    #[test]
    fn remote_roots_start_collapsed_and_expand_only_after_children_loaded() {
        let mut state = AppState::test_default();
        let roots = build_top_level_nodes(
            vec![
                sample_group(1, "org", None),
                sample_group(2, "sub", Some(1)),
            ],
            Vec::new(),
        );
        let seq = state.next_remote_request_seq();
        state.handle_event(UiEvent::RemotePageLoaded {
            request_seq: seq,
            reset: true,
            nodes: roots,
            pager: RemoteListPager::Roots {
                top_level_only: true,
                next_group_page: None,
                personal_loaded: true,
            },
        });

        assert_eq!(state.remote.roots.len(), 1);
        assert_eq!(state.remote.group_state_tuple(1), (false, false, false));

        state.remote.selected_group_ids.insert(1);
        state.set_remote_loading(1, true);
        assert_eq!(state.remote.group_state_tuple(1), (false, false, true));

        let children = build_child_nodes(
            vec![sample_group(2, "sub", Some(1))],
            vec![sample_project(10, "api")],
        );
        state.handle_event(UiEvent::RemoteChildrenLoaded {
            group_id: 1,
            reset: true,
            nodes: children,
            next_subgroup_page: None,
            next_project_page: Some(2),
        });

        assert_eq!(state.remote.group_state_tuple(1), (true, true, false));
        assert_eq!(state.remote.roots[0].children.len(), 2);
        assert!(state.remote.roots[0].has_more_children());
        assert_eq!(state.remote.roots[0].children[0].name, "sub");
        assert_eq!(state.remote.roots[0].children[1].name, "api");
        assert!(state.remote.selected_group_ids.contains(&2));
        assert!(state.selection.is_repo_checked("project:10"));
    }

    #[test]
    fn remote_children_failed_clears_loading_and_logs_error() {
        let mut state = AppState::test_default();
        state.remote.roots = build_top_level_nodes(vec![sample_group(1, "org", None)], Vec::new());
        state.set_remote_loading(1, true);

        state.handle_event(UiEvent::RemoteChildrenFailed {
            group_id: 1,
            message: "network timeout".to_string(),
        });

        assert_eq!(state.remote_group_state(1), (false, false, false));
        assert!(
            state
                .console
                .lines()
                .iter()
                .any(|line| line.text.contains("network timeout"))
        );
    }

    #[test]
    fn console_exported_event_logs_result() {
        let mut state = AppState::test_default();
        state.handle_event(UiEvent::ConsoleExported(Ok(PathBuf::from(
            "C:/tmp/log.txt",
        ))));
        assert!(
            state
                .console
                .lines()
                .last()
                .unwrap()
                .text
                .contains("C:/tmp/log.txt")
        );

        state.handle_event(UiEvent::ConsoleExported(Err(
            "permission denied".to_string()
        )));
        assert!(
            state
                .console
                .lines()
                .last()
                .unwrap()
                .text
                .contains("permission denied")
        );
    }

    #[test]
    fn local_loaded_and_operations_schedule_repo_status_reload_except_commit_identity() {
        let mut state = AppState::test_default();
        state.set_mode(ViewMode::Local);
        assert_eq!(state.operation.kind, OperationKind::Update);

        let tree = LocalNode {
            id: "root".into(),
            name: "root".into(),
            path: PathBuf::from("/tmp/root"),
            is_repo: false,
            branch: None,
            children: vec![LocalNode {
                id: "repo-1".into(),
                name: "repo-1".into(),
                path: PathBuf::from("/tmp/root/repo-1"),
                is_repo: true,
                branch: Some("main".into()),
                children: Vec::new(),
            }],
        };

        state.handle_event(UiEvent::LocalLoaded(tree.clone()));
        assert!(state.local.reload_repo_statuses);
        assert!(!state.local.reload_commit_users);

        let status = RepoStatus {
            ahead: 1,
            behind: 0,
            staged: 1,
            modified: 2,
            untracked: 0,
            conflicts: 1,
        };
        state.local.repo_statuses_loading = true;
        state.handle_event(UiEvent::LocalRepoStatusesLoaded(vec![(
            "repo-1".into(),
            Some(status.clone()),
        )]));
        assert!(!state.local.repo_statuses_loading);
        assert_eq!(state.local.repo_statuses.get("repo-1"), Some(&Some(status)));

        state.local.reload_repo_statuses = false;
        state.operation.active_kind = Some(OperationKind::SwitchBranch);
        state.handle_event(UiEvent::OperationFinished(Ok(OperationOutcome {
            success: 1,
            failed: 0,
        })));
        assert!(state.local.reload_repo_statuses);
        assert!(!state.local.reload_commit_users);

        state.local.reload_repo_statuses = false;
        state.set_operation_kind(OperationKind::SetCommitIdentity);
        state.handle_event(UiEvent::LocalLoaded(tree));
        assert!(state.local.reload_commit_users);
        assert!(!state.local.reload_repo_statuses);
    }

    #[test]
    fn remote_drill_down_and_navigate_up_updates_project_label_and_ignores_stale() {
        let mut state = AppState::test_default();
        state.set_mode(ViewMode::Remote);
        state.active = Some(Profile {
            id: 1,
            name: "work".into(),
            repo_url: "https://g.example.com".into(),
            auth_key: "token".into(),
            commit_name: "dev".into(),
            commit_email: "dev@example.com".into(),
            clone_protocol: CloneProtocol::Ssh,
        });

        let seq1 = state.next_remote_request_seq();
        state.handle_event(UiEvent::RemotePageLoaded {
            request_seq: seq1,
            reset: true,
            nodes: build_top_level_nodes(
                vec![sample_group(1, "org", None), sample_group(9, "other", None)],
                Vec::new(),
            ),
            pager: RemoteListPager::Roots {
                top_level_only: true,
                next_group_page: Some(2),
                personal_loaded: false,
            },
        });
        assert_eq!(state.project_label(), "https://g.example.com");
        assert!(state.remote.has_more());
        assert!(state.navigate_remote_up().is_none());

        // 滚动懒加载追加第 2 页（按 id 去重）
        state.handle_event(UiEvent::RemotePageLoaded {
            request_seq: seq1,
            reset: false,
            nodes: build_top_level_nodes(
                vec![
                    sample_group(9, "other", None),
                    sample_group(12, "zeta", None),
                ],
                Vec::new(),
            ),
            pager: RemoteListPager::Roots {
                top_level_only: true,
                next_group_page: None,
                personal_loaded: true,
            },
        });
        assert_eq!(state.remote.roots.len(), 3);
        assert!(!state.remote.has_more());

        // 进入一级分组 org
        assert!(state.enter_remote_group(1));
        assert_eq!(state.project_label(), "https://g.example.com/org");
        let seq2 = state.next_remote_request_seq();
        state.handle_event(UiEvent::RemotePageLoaded {
            request_seq: seq2,
            reset: true,
            nodes: build_child_nodes(
                vec![sample_group(2, "sub", Some(1))],
                vec![sample_project(10, "api")],
            ),
            pager: RemoteListPager::GroupView {
                group_id: 1,
                search: None,
                next_subgroup_page: None,
                next_project_page: None,
            },
        });
        assert_eq!(state.remote.roots.len(), 2);
        assert_eq!(state.remote.roots[0].name, "sub");
        assert_eq!(state.remote.roots[1].name, "api");

        // 继续进入二级分组 sub
        assert!(state.enter_remote_group(2));
        assert_eq!(state.project_label(), "https://g.example.com/sub");
        assert_eq!(state.remote.nav_stack.len(), 2);

        // 过期响应不应覆盖当前视图
        state.handle_event(UiEvent::RemotePageLoaded {
            request_seq: seq2,
            reset: true,
            nodes: Vec::new(),
            pager: RemoteListPager::GroupView {
                group_id: 1,
                search: None,
                next_subgroup_page: None,
                next_project_page: None,
            },
        });
        assert_eq!(state.remote.current_group, Some(2));

        // 返回上层 -> 回到 org
        assert_eq!(state.navigate_remote_up(), Some(Some(1)));
        assert_eq!(state.project_label(), "https://g.example.com/org");

        // 再返回上层 -> 回到根层
        assert_eq!(state.navigate_remote_up(), Some(None));
        assert_eq!(state.project_label(), "https://g.example.com");
        assert!(state.remote.nav_stack.is_empty());
    }

    #[test]
    fn server_search_pager_reports_active_and_pagination_state() {
        let mut state = AppState::test_default();
        let seq = state.next_remote_request_seq();
        state.handle_event(UiEvent::RemotePageLoaded {
            request_seq: seq,
            reset: true,
            nodes: build_top_level_nodes(vec![sample_group(5, "pay", None)], Vec::new()),
            pager: RemoteListPager::SearchRoots {
                query: "pay".into(),
                next_group_page: None,
                next_project_page: Some(1),
            },
        });
        assert!(state.remote.is_server_search());
        assert!(state.remote.has_more());

        state.handle_event(UiEvent::RemotePageLoaded {
            request_seq: seq,
            reset: false,
            nodes: build_child_nodes(Vec::new(), vec![sample_project(99, "pay-service")]),
            pager: RemoteListPager::SearchRoots {
                query: "pay".into(),
                next_group_page: None,
                next_project_page: None,
            },
        });
        assert_eq!(state.remote.roots.len(), 2);
        assert!(!state.remote.has_more());
    }

    #[test]
    fn scroll_near_bottom_handles_negative_gpui_offsets() {
        assert!(is_scroll_near_bottom(0.0, 0.0, 64.0));
        assert!(!is_scroll_near_bottom(0.0, 400.0, 64.0));
        assert!(!is_scroll_near_bottom(-300.0, 400.0, 64.0));
        assert!(is_scroll_near_bottom(-350.0, 400.0, 64.0));
        assert!(is_scroll_near_bottom(-400.0, 400.0, 64.0));
    }

    #[test]
    fn operation_finished_summary_uses_semantic_console_streams() {
        use crate::console::ConsoleStream;

        let mut state = AppState::test_default();
        state.handle_event(UiEvent::OperationFinished(Ok(OperationOutcome {
            success: 10,
            failed: 0,
        })));
        assert_eq!(
            state.console.lines().last().unwrap().stream,
            ConsoleStream::Success
        );

        state.handle_event(UiEvent::OperationFinished(Ok(OperationOutcome {
            success: 8,
            failed: 2,
        })));
        assert_eq!(
            state.console.lines().last().unwrap().stream,
            ConsoleStream::Warning
        );

        state.handle_event(UiEvent::OperationFinished(Ok(OperationOutcome {
            success: 0,
            failed: 2,
        })));
        assert_eq!(
            state.console.lines().last().unwrap().stream,
            ConsoleStream::Stderr
        );

        state.submit_console_search("  失败 ".to_string(), false);
        assert_eq!(state.console_search_query, "失败");
        assert_eq!(state.console_search_matches.len(), 3);
        assert_eq!(state.console_search_current, Some(0));
        assert!(!state.console_auto_scroll);

        // 连续回车 / next 循环跳转
        state.submit_console_search("失败".to_string(), false);
        assert_eq!(state.console_search_current, Some(1));
        state.console_search_next();
        assert_eq!(state.console_search_current, Some(2));
        state.console_search_next();
        assert_eq!(state.console_search_current, Some(0));

        // Shift+Enter / prev 反向循环跳转
        state.console_search_prev();
        assert_eq!(state.console_search_current, Some(2));
        state.submit_console_search("失败".to_string(), true);
        assert_eq!(state.console_search_current, Some(1));

        state.clear_console_search();
        assert!(state.console_search_query.is_empty());
        assert!(state.console_search_matches.is_empty());
        assert_eq!(state.console_search_current, None);
        assert!(state.console_auto_scroll);

        assert!(!state.console_wrap);
        state.toggle_console_wrap();
        assert!(state.console_wrap);
        state.toggle_console_wrap();
        assert!(!state.console_wrap);
    }

    #[test]
    fn default_mode_is_local_and_dir_history_updates_and_deletes() {
        let mut state = AppState::test_default();
        assert_eq!(state.mode, ViewMode::Local);
        assert_eq!(state.operation.kind, OperationKind::Update);
        assert!(state.local.dir_history.is_empty());

        let dir_a = PathBuf::from("/tmp/ws-a");
        let dir_b = PathBuf::from("/tmp/ws-b");
        state.record_local_dir(&dir_a);
        state.record_local_dir(&dir_b);
        assert_eq!(state.local.dir_history, vec![dir_b.clone(), dir_a.clone()]);

        // 再次打开已有目录应置顶
        state.record_local_dir(&dir_a);
        assert_eq!(state.local.dir_history, vec![dir_a.clone(), dir_b.clone()]);

        // 删除单个历史目录
        state.delete_local_dir(&dir_a);
        assert_eq!(state.local.dir_history, vec![dir_b]);
    }

    impl RemoteState {
        fn group_state_tuple(&self, group_id: u64) -> (bool, bool, bool) {
            self.roots
                .iter()
                .find(|node| node.group.as_ref().is_some_and(|g| g.id == group_id))
                .map(|node| (node.expanded, node.children_loaded, node.loading))
                .unwrap_or((false, false, false))
        }
    }
}
