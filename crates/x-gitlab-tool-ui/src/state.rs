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

use gpui_kit::{Pixels, ScrollHandle, px};
use tokio::sync::mpsc::UnboundedSender;
use x_gitlab_tool::config::CloneProtocol;
use x_gitlab_tool::service::api::Project;
use x_gitlab_tool::service::progress::CancelToken;

use crate::app::UiInputs;
use crate::console::{ConsoleBuffer, ConsoleLine};
use crate::db::{DbError, Profile, ProfileDraft, ProfileStore};
use crate::gitlab::{RemoteNode, RemoteNodeKind};
use crate::local::LocalNode;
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

/// 远端树状态。
#[derive(Debug, Default)]
pub struct RemoteState {
    pub roots: Vec<RemoteNode>,
    pub search: String,
    pub page: u32,
    pub next_page: Option<u32>,
    pub total_pages: Option<u32>,
    pub loading: bool,
    pub error: Option<String>,
    pub current_group: Option<u64>,
    pub selected_group_ids: BTreeSet<u64>,
}

/// 本地树状态。
#[derive(Debug, Default)]
pub struct LocalState {
    pub root: Option<PathBuf>,
    pub tree: Option<LocalNode>,
    pub scanning: bool,
    pub error: Option<String>,
    pub commit_users: BTreeMap<String, Option<String>>,
    pub commit_users_loading: bool,
    pub reload_commit_users: bool,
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
            kind: OperationKind::CloneToLocal,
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
    RemoteRootsLoaded {
        nodes: Vec<RemoteNode>,
        next_page: Option<u32>,
        total_pages: Option<u32>,
    },
    RemoteChildrenLoaded {
        group_id: u64,
        nodes: Vec<RemoteNode>,
    },
    RemoteFailed(String),
    LocalLoaded(LocalNode),
    LocalFailed(String),
    LocalCommitUsersLoaded(Vec<(String, Option<String>)>),
    OperationFinished(Result<OperationOutcome, String>),
    OperationCancelled,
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
    pub local: LocalState,
    pub collapsed_local: BTreeSet<String>,
    pub selection: SelectionState,
    pub operation: OperationState,
    pub console: ConsoleBuffer,
    pub console_scroll: ScrollHandle,
    pub console_auto_scroll: bool,
    pub console_last_max: Pixels,
    pub console_tx: UnboundedSender<ConsoleLine>,
    pub event_tx: UnboundedSender<UiEvent>,
    pub profile_error: Option<String>,
    pub pending_delete: Option<i64>,
    pub form_editing_id: Option<i64>,
    pub form_protocol: CloneProtocol,
    pub inputs: Option<UiInputs>,
    pub profile_menu_open: bool,
    pub operation_menu_open: bool,
    pub profile_form_visible: bool,
    pub last_selection: String,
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
            mode: ViewMode::Remote,
            clone_protocol: CloneProtocol::Ssh,
            page: Page::Main,
            remote: RemoteState {
                page: 1,
                ..Default::default()
            },
            local: LocalState::default(),
            collapsed_local: BTreeSet::new(),
            selection: SelectionState::default(),
            operation: OperationState::default(),
            console: ConsoleBuffer::default(),
            console_scroll: ScrollHandle::default(),
            console_auto_scroll: true,
            console_last_max: px(0.0),
            console_tx,
            event_tx,
            profile_error: None,
            pending_delete: None,
            form_editing_id: None,
            form_protocol: CloneProtocol::Ssh,
            inputs: Some(inputs),
            profile_menu_open: false,
            operation_menu_open: false,
            profile_form_visible: false,
            last_selection: String::new(),
        };
        let _ = state.refresh_profiles();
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

    /// 统一把交互/异常信息写入控制台。
    pub fn log_error(&mut self, message: impl Into<String>) {
        self.console.push(ConsoleLine::stderr(message));
    }

    /// 统一把一般交互信息写入控制台。
    pub fn log_info(&mut self, message: impl Into<String>) {
        self.console.push(ConsoleLine::info(message));
    }

    /// 顶部“项目”栏显示的地址：远端为当前 group/根地址，本地为根目录。
    pub fn project_label(&self) -> String {
        match self.mode {
            ViewMode::Remote => {
                if let Some(group_id) = self.remote.current_group
                    && let Some(url) = group_web_url(&self.remote.roots, group_id)
                {
                    return url;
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
                .unwrap_or_else(|| "未选择本地目录".to_string()),
        }
    }

    /// 远端 group 的 (是否展开, 子节点是否已加载)。
    pub fn remote_group_state(&self, group_id: u64) -> (bool, bool) {
        fn find(nodes: &[RemoteNode], group_id: u64) -> Option<(bool, bool)> {
            for node in nodes {
                if matches!(node.kind, RemoteNodeKind::Group)
                    && node
                        .group
                        .as_ref()
                        .is_some_and(|group| group.id == group_id)
                {
                    return Some((node.expanded, node.children_loaded));
                }
                if let Some(found) = find(&node.children, group_id) {
                    return Some(found);
                }
            }
            None
        }
        find(&self.remote.roots, group_id).unwrap_or((false, false))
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
        self.selection.clear();
        self.remote.selected_group_ids.clear();
        self.operation.confirm = None;
        self.operation.kind = match mode {
            ViewMode::Remote => OperationKind::CloneToLocal,
            ViewMode::Local => OperationKind::Update,
        };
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
        self.local.tree = None;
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
            UiEvent::RemoteRootsLoaded {
                nodes,
                next_page,
                total_pages,
            } => {
                self.remote.roots = nodes;
                self.remote.next_page = next_page;
                self.remote.total_pages = total_pages;
                self.remote.loading = false;
                self.remote.error = None;
            }
            UiEvent::RemoteChildrenLoaded { group_id, nodes } => {
                attach_children(&mut self.remote.roots, group_id, nodes);
            }
            UiEvent::RemoteFailed(message) => {
                self.remote.loading = false;
                self.remote.error = None;
                self.log_error(message);
            }
            UiEvent::LocalLoaded(tree) => {
                let filtered = crate::local::filter_repo_tree(tree);
                let count = filtered.as_ref().map(count_repos).unwrap_or(0);
                self.local.tree = filtered;
                self.collapsed_local.clear();
                self.local.scanning = false;
                self.local.error = None;
                self.local.commit_users.clear();
                if self.operation.kind == OperationKind::SetCommitIdentity {
                    self.local.reload_commit_users = true;
                }
                self.log_info(format!("本地扫描完成：发现 {count} 个 git 项目"));
            }
            UiEvent::LocalFailed(message) => {
                self.local.scanning = false;
                self.local.error = None;
                self.local.commit_users_loading = false;
                self.log_error(message);
            }
            UiEvent::LocalCommitUsersLoaded(users) => {
                self.local.commit_users = users.into_iter().collect();
                self.local.commit_users_loading = false;
            }
            UiEvent::OperationFinished(result) => {
                let finished_kind = self.operation.active_kind.take();
                self.operation.status = OperationStatus::Idle;
                self.operation.cancel = None;
                self.operation.confirm = None;
                if finished_kind == Some(OperationKind::SetCommitIdentity) {
                    self.local.reload_commit_users = true;
                }
                match result {
                    Ok(outcome) => {
                        self.operation.last_outcome = Some(outcome);
                        self.console.push(ConsoleLine::info(format!(
                            "操作完成: 成功 {} / 失败 {}",
                            outcome.success, outcome.failed
                        )));
                    }
                    Err(message) => {
                        self.console.push(ConsoleLine::stderr(message));
                    }
                }
            }
            UiEvent::OperationCancelled => {
                let finished_kind = self.operation.active_kind.take();
                self.operation.status = OperationStatus::Idle;
                self.operation.cancel = None;
                self.operation.confirm = None;
                if finished_kind == Some(OperationKind::SetCommitIdentity) {
                    self.local.reload_commit_users = true;
                }
                self.console.push(ConsoleLine::info("操作已停止"));
            }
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
            mode: ViewMode::Remote,
            clone_protocol: CloneProtocol::Ssh,
            page: Page::Main,
            remote: RemoteState::default(),
            local: LocalState::default(),
            collapsed_local: BTreeSet::new(),
            selection: SelectionState::default(),
            operation: OperationState::default(),
            console: ConsoleBuffer::default(),
            console_scroll: ScrollHandle::default(),
            console_auto_scroll: true,
            console_last_max: px(0.0),
            console_tx,
            event_tx,
            profile_error: None,
            pending_delete: None,
            form_editing_id: None,
            form_protocol: CloneProtocol::Ssh,
            inputs: None,
            profile_menu_open: false,
            operation_menu_open: false,
            profile_form_visible: false,
            last_selection: String::new(),
        }
    }
}

fn attach_children(nodes: &mut [RemoteNode], group_id: u64, children: Vec<RemoteNode>) {
    let _ = attach_children_inner(nodes, group_id, &children);
}

fn attach_children_inner(nodes: &mut [RemoteNode], group_id: u64, children: &[RemoteNode]) -> bool {
    for node in nodes {
        let is_target = matches!(node.kind, RemoteNodeKind::Group)
            && node
                .group
                .as_ref()
                .is_some_and(|group| group.id == group_id);
        if is_target {
            node.children = children.to_vec();
            node.children_loaded = true;
            node.expanded = true;
            node.loading = false;
            node.error = None;
            return true;
        }
        if attach_children_inner(&mut node.children, group_id, children) {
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

fn group_web_url(nodes: &[RemoteNode], group_id: u64) -> Option<String> {
    for node in nodes {
        if matches!(node.kind, RemoteNodeKind::Group)
            && node
                .group
                .as_ref()
                .is_some_and(|group| group.id == group_id)
        {
            return Some(node.web_url.clone());
        }
        if let Some(url) = group_web_url(&node.children, group_id) {
            return Some(url);
        }
    }
    None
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
