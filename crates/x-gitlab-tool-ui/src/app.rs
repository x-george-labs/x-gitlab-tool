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

use gpui_kit::component::input::InputState;
use gpui_kit::*;
use x_gitlab_tool::service::progress::CancelToken;

use crate::db::{ProfileStore, default_db_path};
use crate::gitlab::{GitLabTree, build_child_nodes};
use crate::local::scan_root;
use crate::operations::{OperationRequest, OperationRunner};
use crate::progress::ConsoleProgress;
use crate::runtime::AppRuntime;
use crate::state::{AppState, OperationStatus, Page, UiEvent};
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
    pub local_root: Entity<InputState>,
    pub form_name: Entity<InputState>,
    pub form_repo: Entity<InputState>,
    pub form_token: Entity<InputState>,
    pub form_commit_name: Entity<InputState>,
    pub form_commit_email: Entity<InputState>,
    pub op_commit_name: Entity<InputState>,
    pub op_commit_email: Entity<InputState>,
}

impl UiInputs {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            target_group: cx.new(|cx| InputState::new(window, cx).placeholder("vip/tools")),
            target_dir: cx.new(|cx| InputState::new(window, cx).placeholder("本地目标目录")),
            branch: cx.new(|cx| InputState::new(window, cx).default_value("*")),
            search: cx.new(|cx| InputState::new(window, cx).placeholder("搜索项目")),
            command: cx.new(|cx| InputState::new(window, cx).placeholder("status --short")),
            webhook_url: cx
                .new(|cx| InputState::new(window, cx).placeholder("https://hooks.example.com/...")),
            webhook_secret: cx
                .new(|cx| InputState::new(window, cx).placeholder("Secret 令牌（可选）")),
            local_root: cx.new(|cx| InputState::new(window, cx).placeholder("本地仓库根目录")),
            form_name: cx.new(|cx| InputState::new(window, cx).placeholder("Profile 名称")),
            form_repo: cx
                .new(|cx| InputState::new(window, cx).placeholder("https://gitlab.example.com")),
            form_token: cx
                .new(|cx| InputState::new(window, cx).placeholder("Personal Access Token")),
            form_commit_name: cx.new(|cx| InputState::new(window, cx).placeholder("提交人")),
            form_commit_email: cx.new(|cx| InputState::new(window, cx).placeholder("邮箱")),
            op_commit_name: cx.new(|cx| InputState::new(window, cx).placeholder("提交人 username")),
            op_commit_email: cx
                .new(|cx| InputState::new(window, cx).placeholder("提交邮箱（可选）")),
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
            self.local_root.clone(),
            self.form_name.clone(),
            self.form_repo.clone(),
            self.form_token.clone(),
            self.form_commit_name.clone(),
            self.form_commit_email.clone(),
            self.op_commit_name.clone(),
            self.op_commit_email.clone(),
        ]
    }
}

fn open_store() -> ProfileStore {
    match default_db_path().and_then(|path| ProfileStore::open(&path)) {
        Ok(store) => store,
        Err(_) => ProfileStore::open_in_memory().expect("in-memory profile store"),
    }
}

impl Render for AppState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selection = gpui_kit::base::TextSelection::selected_text(window, cx);
        if !selection.is_empty() {
            self.last_selection = selection;
        }
        {
            let offset = self.console_scroll.offset();
            let current_max = self.console_scroll.max_offset();
            if f32::from(offset.y) >= f32::from(self.console_last_max) - 2.0 {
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
            self.tree_search = search;
            self.operation.custom_command = command;
            self.operation.webhook_url = webhook_url;
            self.operation.webhook_secret = webhook_secret;
            self.operation.commit_user_name = commit_user_name;
            self.operation.commit_user_email = commit_user_email;
        }

        let inputs = self.inputs.clone();
        let mut root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(rgb(BG_PAGE))
            .text_color(rgb(TEXT));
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
                        .child(ui::console::render(self, &entity));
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
                                .top(px(62.0))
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

pub fn load_remote_roots(entity: &Entity<AppState>, cx: &mut App) {
    let (profile, handle, event_tx, console_tx) = snapshot(entity, cx);
    let Some(profile) = profile else {
        entity.update(cx, |state, cx| {
            state.remote.loading = false;
            state.remote.error = None;
            state.log_error("请先在 Profile 页配置账号");
            cx.notify();
        });
        return;
    };
    entity.update(cx, |state, cx| {
        state.remote.loading = true;
        state.remote.error = None;
        cx.notify();
    });
    handle.spawn(async move {
        let mut progress = ConsoleProgress::new(console_tx);
        let result = match GitLabTree::new(&profile) {
            Ok(tree) => match tree.load_roots(None, 1, &mut progress).await {
                Ok(page) => {
                    let personal = tree
                        .load_personal_projects(None, 1, 100, &mut progress)
                        .await
                        .map(|page| page.items)
                        .unwrap_or_default();
                    Ok((page.items, personal, page.next_page, page.total_pages))
                }
                Err(error) => Err(error.to_string()),
            },
            Err(error) => Err(error.to_string()),
        };
        let event = match result {
            Ok((groups, personal, next_page, total_pages)) => UiEvent::RemoteRootsLoaded {
                nodes: build_child_nodes(groups, personal),
                next_page,
                total_pages,
            },
            Err(message) => UiEvent::RemoteFailed(message),
        };
        let _ = event_tx.send(event);
    });
}

pub fn load_remote_children(entity: &Entity<AppState>, group_id: u64, cx: &mut App) {
    let (profile, handle, event_tx, console_tx) = snapshot(entity, cx);
    let Some(profile) = profile else {
        return;
    };
    handle.spawn(async move {
        let mut progress = ConsoleProgress::new(console_tx);
        let event = match GitLabTree::new(&profile) {
            Ok(tree) => match tree.load_children(group_id, None, 1, &mut progress).await {
                Ok(children) => UiEvent::RemoteChildrenLoaded {
                    group_id,
                    nodes: build_child_nodes(children.groups.items, children.projects.items),
                },
                Err(error) => UiEvent::RemoteFailed(error.to_string()),
            },
            Err(error) => UiEvent::RemoteFailed(error.to_string()),
        };
        let _ = event_tx.send(event);
    });
}

pub fn start_local_scan(entity: &Entity<AppState>, root: PathBuf, cx: &mut App) {
    let (_, handle, event_tx, _) = snapshot(entity, cx);
    entity.update(cx, |state, cx| {
        state.local.root = Some(root.clone());
        state.local.scanning = true;
        state.local.error = None;
        state.local.commit_users.clear();
        state.local.commit_users_loading = false;
        state.local.reload_commit_users = false;
        state.log_info(format!("开始扫描本地目录: {}", root.display()));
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

pub fn start_operation(entity: &Entity<AppState>, request: OperationRequest, cx: &mut App) {
    let (profile, handle, event_tx, console_tx) = snapshot(entity, cx);
    let Some(profile) = profile else {
        entity.update(cx, |state, cx| {
            state.operation.status = OperationStatus::Idle;
            state
                .console
                .push(crate::console::ConsoleLine::stderr("请先配置 Profile"));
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
        state
            .console
            .push(crate::console::ConsoleLine::info(format!(
                "开始执行: {label}"
            )));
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
        state
            .console
            .push(crate::console::ConsoleLine::info("正在停止操作…"));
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
        OperationRequest::Fork { .. } => "fork到新仓库",
        OperationRequest::CloneToLocal { .. } => "拉取到本地",
        OperationRequest::SetWebhook { .. } => "设置Webhook",
        OperationRequest::Update { .. } => "更新",
        OperationRequest::SwitchBranch { .. } => "切换分支",
        OperationRequest::SetCommitIdentity { .. } => "修改提交人",
        OperationRequest::CustomCommand { .. } => "自定义指令",
    }
}

pub fn run() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            crate::theme::apply_material_theme(cx);
            gpui_kit::open_window(crate::theme::window_options(cx), cx, |window, cx| {
                let (console_tx, mut console_rx) = tokio::sync::mpsc::unbounded_channel();
                let (event_tx, mut event_rx) = tokio::sync::mpsc::unbounded_channel();
                let store = Arc::new(open_store());
                let runtime = AppRuntime::new().expect("tokio runtime");

                let state = cx.new(|cx| {
                    let inputs = UiInputs::new(window, cx);
                    for input in inputs.all() {
                        cx.observe(&input, |_, _, cx| cx.notify()).detach();
                    }
                    AppState::new(store, runtime, console_tx, event_tx, inputs)
                });

                let console_state = state.clone();
                cx.spawn(async move |cx| {
                    while let Some(line) = console_rx.recv().await {
                        console_state.update(cx, |state, cx| {
                            state.console.push(line);
                            cx.notify();
                        });
                    }
                })
                .detach();

                let event_state = state.clone();
                cx.spawn(async move |cx| {
                    while let Some(event) = event_rx.recv().await {
                        let reload = event_state.update(cx, |state, cx| {
                            state.handle_event(event);
                            let reload = state.local.reload_commit_users;
                            state.local.reload_commit_users = false;
                            cx.notify();
                            reload
                        });
                        if reload {
                            cx.update(|cx| load_local_commit_users(&event_state, cx));
                        }
                    }
                })
                .detach();

                if state.read(cx).active_profile().is_some() {
                    load_remote_roots(&state, cx);
                }
                state
            })
            .detach_and_log_err(cx);
        });
}
