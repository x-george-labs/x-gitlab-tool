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

//! 共享进度契约：服务层通过它向视图层报告执行过程。
//!
//! 事件只携带数据，不包含本地化文案；CLI/GPUI 各自决定如何展示。
//! 令牌等敏感信息绝不能进入事件。

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// 协作式取消令牌；进度接收器与执行器共享同一个标记。
#[derive(Clone, Debug, Default)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// 本地 git 命令类型，用于错误提示与进度展示。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitOperation {
    ListBranches,
    Clone,
    Fetch,
    Checkout,
    Pull,
    Config,
    Exec,
}

/// git 进程无法启动或无法等待的失败类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitFailureKind {
    Spawn,
    Wait,
}

/// 业务操作类型，用于结束事件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Init,
    Update,
    Fork,
}

/// 服务层向视图层发送的进度事件。
#[derive(Debug, Clone)]
pub enum ProgressEvent {
    RequestStarted {
        url: String,
    },
    HttpStatus {
        status: u16,
    },
    ResponseBody {
        body: String,
    },
    CloneStarted {
        display_path: String,
        url: String,
    },
    GitCommandStarted {
        args: Vec<String>,
        cwd: PathBuf,
    },
    GitStdout {
        line: String,
    },
    GitStderr {
        line: String,
    },
    GitFinished {
        args: Vec<String>,
        code: Option<i32>,
        success: bool,
    },
    /// 批量 exec 即将在指定仓库执行命令；视图层据此打印仓库分隔标题。
    ExecRepoStarted {
        path: PathBuf,
    },
    /// 批量 exec 单个仓库执行结束；成功/失败供汇总统计。
    ExecRepoFinished {
        path: PathBuf,
        success: bool,
        code: Option<i32>,
    },
    RepoCheck {
        path: PathBuf,
    },
    NotGitRepo {
        path: PathBuf,
    },
    BranchMissing {
        repo: PathBuf,
        branch: String,
    },
    BranchCheck {
        branch: String,
    },
    CommitIdentity {
        name: Option<String>,
        email: Option<String>,
    },
    EntryReadError {
        message: String,
    },
    Done {
        operation: Operation,
    },
    /// 即将 fork 某个项目到目标 group。
    ForkStarted {
        project: String,
        target: String,
    },
    /// 单个项目 fork 结束。
    ForkFinished {
        project: String,
        success: bool,
        code: Option<i32>,
    },
    /// 即将为某个项目配置 Webhook。
    WebhookStarted {
        project: String,
    },
    /// 单个项目的 Webhook 配置结束。
    WebhookFinished {
        project: String,
        success: bool,
        error: Option<String>,
    },
    /// 单个仓库/项目执行项结束（用于 UI 实时输出绿色成功 / 红色失败提示）。
    ItemFinished {
        action: &'static str,
        target: String,
        detail: Option<String>,
        success: bool,
        error: Option<String>,
    },
}

/// 服务层使用的进度接收器。
///
/// `Send` 约束保证未来 GPUI 在后台执行器里 spawn 时 future 仍可 `Send`。
pub trait ProgressSink: Send {
    fn emit(&mut self, event: ProgressEvent);

    /// 是否已请求取消当前操作；默认不取消，供 CLI/测试实现忽略。
    fn is_cancelled(&self) -> bool {
        false
    }

    /// git 进程启动/等待失败时的通知；默认空实现，CLI 用它打印本地化错误。
    fn git_failure(&mut self, operation: GitOperation, kind: GitFailureKind, message: &str) {
        let _ = (operation, kind, message);
    }
}

/// 不关心进度的接收器，供测试或非交互调用使用。
pub struct NoopProgress;

impl ProgressSink for NoopProgress {
    fn emit(&mut self, _event: ProgressEvent) {}
}
