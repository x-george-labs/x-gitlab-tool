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

//! CLI 进度输出：把服务层事件格式化为现有终端文案。
//!
//! 视图层是唯一允许打印的地方；事件本身不含文案，方便未来 GPUI 复用同一套
//! 服务与编排逻辑。

use x_gitlab_tool::service::progress::{
    GitFailureKind, GitOperation, Operation, ProgressEvent, ProgressSink,
};
use x_gitlab_tool::tr;

/// 输出到 stdout；写入失败（例如管道已关闭）时忽略，不中断命令。
macro_rules! outln {
    ($($arg:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), $($arg)*);
    }};
}

/// 输出到 stderr；写入失败时忽略，不中断命令。
macro_rules! errln {
    ($($arg:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

pub(crate) use errln;
pub(crate) use outln;

/// 把 workflow/service 发出的事件按旧 CLI 的格式打印到终端。
pub struct CliProgress {
    /// exec 模式下给每行输出加仓库前缀，便于区分并发/连续执行的仓库。
    exec_mode: bool,
    /// 当前正在执行的仓库名；仅在 exec 模式下使用。
    current_repo: Option<String>,
}

impl CliProgress {
    pub fn new() -> Self {
        Self {
            exec_mode: false,
            current_repo: None,
        }
    }

    pub fn new_exec() -> Self {
        Self {
            exec_mode: true,
            current_repo: None,
        }
    }
}

impl Default for CliProgress {
    fn default() -> Self {
        Self::new()
    }
}

impl ProgressSink for CliProgress {
    fn emit(&mut self, event: ProgressEvent) {
        match event {
            ProgressEvent::RequestStarted { url } => {
                outln!("{}", tr!("request_url", url));
            }
            ProgressEvent::HttpStatus { status } => {
                outln!("{}", tr!("http_status", status));
            }
            ProgressEvent::ResponseBody { body } => {
                outln!("{}", tr!("response_body", body));
            }
            ProgressEvent::CloneStarted { display_path, .. } => {
                outln!("=========================================================");
                outln!("{}", tr!("cloning_repo", display_path));
            }
            ProgressEvent::GitCommandStarted { args, cwd } => {
                if !self.exec_mode && is_pull(&args) {
                    outln!("--------------------------------------------------------------");
                }
                outln!("{}", tr!("running_git", args.join(" "), cwd.display()));
            }
            ProgressEvent::GitStdout { line } => {
                if self.exec_mode {
                    if let Some(repo) = &self.current_repo {
                        outln!("[{}] 📥 {}", repo, line);
                        return;
                    }
                }
                outln!("📥 {}", line);
            }
            ProgressEvent::GitStderr { line } => {
                if self.exec_mode {
                    if let Some(repo) = &self.current_repo {
                        errln!("[{}] ⚠️  {}", repo, line);
                        return;
                    }
                }
                errln!("⚠️  {}", line);
            }
            ProgressEvent::GitFinished { args, code, .. } => {
                outln!("✅ {}", tr!("git_done", args.join(" "), code.unwrap_or(-1)));
                if !self.exec_mode && is_pull(&args) {
                    outln!("========================================================\r\n");
                }
            }
            ProgressEvent::ExecRepoStarted { path } => {
                outln!("=========================================================");
                outln!("{}", tr!("exec_repo", path.display()));
                self.current_repo = Some(
                    path.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string()),
                );
            }
            // 成功/失败汇总由 CLI 统一打印；此处不重复输出。
            ProgressEvent::ExecRepoFinished { .. } => {}
            ProgressEvent::RepoCheck { path } => {
                outln!("=========================================================");
                outln!("{}", tr!("checking_repo", path.display()));
            }
            ProgressEvent::NotGitRepo { path } => {
                outln!("{}", tr!("not_git_repo", path.display()));
            }
            ProgressEvent::BranchMissing { repo, branch } => {
                outln!("{}", tr!("branch_not_found", repo.display(), branch));
            }
            ProgressEvent::BranchCheck { branch } => {
                outln!("{}", tr!("checking_branch", branch));
            }
            ProgressEvent::CommitIdentity { name, email } => {
                outln!(
                    "{}",
                    tr!(
                        "setting_git_identity",
                        name.as_deref().unwrap_or("-"),
                        email.as_deref().unwrap_or("-")
                    )
                );
            }
            ProgressEvent::EntryReadError { message } => {
                errln!("⚠️  {}", tr!("err_read_entry", message));
            }
            ProgressEvent::Done { operation } => {
                // update 完成后旧 CLI 没有汇总输出；init 仍打印完成提示。
                if operation == Operation::Init {
                    outln!("{}", tr!("init_done"));
                }
            }
            // fork 是 GPUI 专用事件；CLI 不触发也不输出，保持现有文案不变。
            ProgressEvent::ForkStarted { .. } => {}
            ProgressEvent::ForkFinished { .. } => {}
            // webhook 是 GPUI 专用事件；CLI 静默。
            ProgressEvent::WebhookStarted { .. } => {}
            ProgressEvent::WebhookFinished { .. } => {}
            // 逐项汇总提示是 GPUI 控制台专用事件；CLI 保持原有输出格式。
            ProgressEvent::ItemFinished { .. } => {}
        }
    }

    fn git_failure(&mut self, _operation: GitOperation, kind: GitFailureKind, message: &str) {
        // 启动/等待失败是进程级错误；git 非零退出仍由 GitFinished 正常打印。
        match kind {
            GitFailureKind::Spawn => errln!("❌ {}", tr!("err_run_git", message)),
            GitFailureKind::Wait => errln!("❌ {}", tr!("err_wait_git", message)),
        }
    }
}

/// 只有 pull 命令需要额外的分隔线；参数为空时不应误判。
fn is_pull(args: &[String]) -> bool {
    args.first().is_some_and(|arg| arg == "pull")
}
