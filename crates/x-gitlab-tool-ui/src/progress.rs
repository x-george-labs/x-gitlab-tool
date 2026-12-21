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

//! `ProgressSink` 的 GPUI 控制台实现：把进度事件转成控制台行。
//!
//! Debug 模式下输出完整请求与命令明细；Release 模式下仅输出执行结果与错误信息，
//! 避免海量请求明细刷屏导致界面卡顿。

use tokio::sync::mpsc::UnboundedSender;
use x_gitlab_tool::service::progress::{
    CancelToken, GitFailureKind, GitOperation, ProgressEvent, ProgressSink,
};

use crate::console::{ConsoleLine, ConsoleStream};

/// 通过 channel 把进度写入 UI 控制台；`Clone` 以便 `spawn_blocking`。
#[derive(Debug, Clone)]
pub struct ConsoleProgress {
    tx: UnboundedSender<ConsoleLine>,
    cancel: Option<CancelToken>,
    /// 为 `true` 时输出 HTTP 请求与 git 命令明细（默认仅 Debug 模式开启）。
    verbose: bool,
}

impl ConsoleProgress {
    pub fn new(tx: UnboundedSender<ConsoleLine>) -> Self {
        Self {
            tx,
            cancel: None,
            verbose: cfg!(debug_assertions),
        }
    }

    pub fn with_cancel(tx: UnboundedSender<ConsoleLine>, cancel: CancelToken) -> Self {
        Self {
            tx,
            cancel: Some(cancel),
            verbose: cfg!(debug_assertions),
        }
    }

    #[cfg(test)]
    pub fn with_verbose(mut self, verbose: bool) -> Self {
        self.verbose = verbose;
        self
    }

    fn cancelled(&self) -> bool {
        self.cancel.as_ref().is_some_and(CancelToken::is_cancelled)
    }

    fn send(&self, stream: ConsoleStream, text: impl Into<String>) {
        if self.cancelled() {
            return;
        }
        let _ = self.tx.send(ConsoleLine::new(stream, text));
    }

    fn info(&self, text: impl Into<String>) {
        self.send(ConsoleStream::Info, text);
    }

    fn warning(&self, text: impl Into<String>) {
        self.send(ConsoleStream::Warning, text);
    }

    fn success(&self, text: impl Into<String>) {
        self.send(ConsoleStream::Success, text);
    }

    fn stderr(&self, text: impl Into<String>) {
        self.send(ConsoleStream::Stderr, text);
    }
}

impl ProgressSink for ConsoleProgress {
    fn is_cancelled(&self) -> bool {
        self.cancelled()
    }

    fn emit(&mut self, event: ProgressEvent) {
        match event {
            // 请求与执行过程明细：仅在 Debug 模式打印
            ProgressEvent::RequestStarted { url } => {
                if self.verbose {
                    self.info(crate::tr!("progress_request", url));
                }
            }
            ProgressEvent::HttpStatus { status } => {
                if self.verbose {
                    if (200..300).contains(&status) {
                        self.success(format!("HTTP {status}"));
                    } else if status >= 400 {
                        self.stderr(format!("HTTP {status}"));
                    } else {
                        self.info(format!("HTTP {status}"));
                    }
                }
            }
            ProgressEvent::ResponseBody { body } => {
                if self.verbose {
                    self.info(crate::tr!("progress_response", body));
                }
            }
            ProgressEvent::CloneStarted { display_path, url } => {
                if self.verbose {
                    self.info(crate::tr!("progress_clone", display_path, url));
                }
            }
            ProgressEvent::GitCommandStarted { args, cwd } => {
                if self.verbose {
                    self.info(format!("git {} @ {}", args.join(" "), cwd.display()));
                }
            }
            ProgressEvent::GitFinished { code, .. } => {
                if self.verbose {
                    self.info(crate::tr!("progress_git_finished", code.unwrap_or(-1)));
                }
            }
            ProgressEvent::RepoCheck { path } => {
                if self.verbose {
                    self.info(crate::tr!("progress_check", path.display()));
                }
            }
            ProgressEvent::BranchCheck { branch } => {
                if self.verbose {
                    self.info(crate::tr!("progress_switch_branch", branch));
                }
            }
            ProgressEvent::ForkStarted { project, target } => {
                if self.verbose {
                    self.info(format!("fork {project} -> {target}"));
                }
            }
            ProgressEvent::WebhookStarted { project } => {
                if self.verbose {
                    self.info(crate::tr!("progress_configure_webhook", project));
                }
            }

            // 执行结果与错误输出：Debug 与 Release 模式均保留
            ProgressEvent::GitStdout { line } => self.send(ConsoleStream::Stdout, line),
            ProgressEvent::GitStderr { line } => {
                // git 会把正常进度（如 Cloning into / From ... / Switched to branch）也输出到 stderr；
                // 只有明确错误行标红，其余按普通输出展示，避免成功操作出现大面积红色误导。
                if is_git_error_line(&line) {
                    self.stderr(line);
                } else {
                    self.send(ConsoleStream::Stdout, line);
                }
            }
            ProgressEvent::ExecRepoStarted { path } => {
                self.info(format!("== {} ==", path.display()))
            }
            ProgressEvent::ExecRepoFinished { .. } => {}
            ProgressEvent::NotGitRepo { path } => {
                self.warning(crate::tr!("progress_skip_non_git", path.display()))
            }
            ProgressEvent::BranchMissing { repo, branch } => self.warning(crate::tr!(
                "progress_branch_missing",
                repo.display(),
                branch
            )),
            ProgressEvent::CommitIdentity { name, email } => self.info(crate::tr!(
                "progress_commit_identity",
                name.unwrap_or_else(|| "-".to_string()),
                email.unwrap_or_else(|| "-".to_string())
            )),
            ProgressEvent::EntryReadError { message } => {
                self.stderr(crate::tr!("progress_read_entry_failed", message))
            }
            ProgressEvent::Done { .. } => {}
            ProgressEvent::ForkFinished {
                project, success, ..
            } => {
                if success {
                    self.success(crate::tr!("progress_fork_ok", project));
                } else {
                    self.stderr(crate::tr!("progress_fork_failed", project));
                }
            }
            ProgressEvent::WebhookFinished {
                project,
                success,
                error,
            } => {
                if success {
                    self.success(crate::tr!("progress_webhook_ok", project));
                } else {
                    self.stderr(crate::tr!(
                        "progress_webhook_failed",
                        project,
                        error.unwrap_or_else(|| crate::tr!("progress_failed"))
                    ));
                }
            }
            ProgressEvent::ItemFinished {
                action,
                target,
                detail,
                success,
                error,
            } => {
                let suffix = detail
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(|value| format!(" ({value})"))
                    .unwrap_or_default();
                if success {
                    self.success(crate::tr!("progress_item_ok", action, target, suffix));
                } else {
                    let reason = error
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(|value| format!(" - {value}"))
                        .unwrap_or_default();
                    self.stderr(crate::tr!(
                        "progress_item_failed",
                        action,
                        target,
                        suffix,
                        reason
                    ));
                }
            }
        }
    }

    fn git_failure(&mut self, operation: GitOperation, kind: GitFailureKind, message: &str) {
        self.stderr(crate::tr!(
            "progress_git_op_failed",
            format!("{operation:?}"),
            format!("{kind:?}"),
            message
        ));
    }
}

/// 判断 git stderr 行是否为真正的错误信息（区分正常的进度提示）。
fn is_git_error_line(line: &str) -> bool {
    let trimmed = line.trim();
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("fatal:")
        || lower.starts_with("error:")
        || lower.starts_with("aborting")
        || lower.contains("conflict")
        || lower.contains("permission denied")
        || lower.contains("could not read from remote")
        || lower.contains("authentication failed")
        || lower.contains("non-fast-forward")
        || lower.contains("[rejected]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_maps_git_stdout_to_stdout_line() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut progress = ConsoleProgress::new(tx);
        progress.emit(ProgressEvent::GitStdout {
            line: "hello".into(),
        });
        let line = rx.try_recv().unwrap();
        assert_eq!(line.stream, ConsoleStream::Stdout);
        assert_eq!(line.text, "hello");
    }

    #[test]
    fn cancelled_progress_stops_forwarding_events() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let cancel = CancelToken::new();
        let mut progress = ConsoleProgress::with_cancel(tx, cancel.clone());
        progress.emit(ProgressEvent::GitStdout {
            line: "before".into(),
        });
        cancel.cancel();
        progress.emit(ProgressEvent::GitStdout {
            line: "after".into(),
        });
        assert!(progress.is_cancelled());
        assert_eq!(rx.try_recv().unwrap().text, "before");
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn release_mode_suppresses_request_details_but_keeps_execution_results() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut progress = ConsoleProgress::new(tx).with_verbose(false);
        progress.emit(ProgressEvent::RequestStarted {
            url: "https://g.example.com/api/v4/groups".into(),
        });
        progress.emit(ProgressEvent::HttpStatus { status: 200 });
        progress.emit(ProgressEvent::ResponseBody {
            body: "[{\"id\":1}]".into(),
        });
        progress.emit(ProgressEvent::ForkStarted {
            project: "org/api".into(),
            target: "team".into(),
        });
        assert!(rx.try_recv().is_err());

        progress.emit(ProgressEvent::ForkFinished {
            project: "org/api".into(),
            success: true,
            code: Some(0),
        });
        let line = rx.try_recv().unwrap();
        assert_eq!(line.stream, ConsoleStream::Success);
        assert_eq!(line.text, "✓ Fork 成功: org/api");
    }

    #[test]
    fn item_finished_emits_green_success_and_red_failure() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut progress = ConsoleProgress::new(tx).with_verbose(false);
        progress.emit(ProgressEvent::ItemFinished {
            action: "更新",
            target: "repo-a".into(),
            detail: Some("main".into()),
            success: true,
            error: None,
        });
        progress.emit(ProgressEvent::ItemFinished {
            action: "更新",
            target: "repo-b".into(),
            detail: Some("main".into()),
            success: false,
            error: Some("fatal: couldn't find remote ref main".into()),
        });

        let ok = rx.try_recv().unwrap();
        assert_eq!(ok.stream, ConsoleStream::Success);
        assert_eq!(ok.text, "✓ 更新成功: repo-a (main)");

        let err = rx.try_recv().unwrap();
        assert_eq!(err.stream, ConsoleStream::Stderr);
        assert_eq!(
            err.text,
            "✗ 更新失败: repo-b (main) - fatal: couldn't find remote ref main"
        );
    }

    #[test]
    fn git_stderr_distinguishes_progress_from_errors() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut progress = ConsoleProgress::new(tx).with_verbose(false);
        progress.emit(ProgressEvent::GitStderr {
            line: "From https://gitlab.example.com/org/repo".into(),
        });
        progress.emit(ProgressEvent::GitStderr {
            line: "fatal: Authentication failed".into(),
        });

        assert_eq!(rx.try_recv().unwrap().stream, ConsoleStream::Stdout);
        assert_eq!(rx.try_recv().unwrap().stream, ConsoleStream::Stderr);
    }

    #[test]
    fn debug_mode_emits_request_details() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut progress = ConsoleProgress::new(tx).with_verbose(true);
        progress.emit(ProgressEvent::RequestStarted {
            url: "https://g.example.com/api/v4/groups".into(),
        });
        progress.emit(ProgressEvent::HttpStatus { status: 200 });
        assert!(rx.try_recv().unwrap().text.contains("→ 请求"));
        assert_eq!(rx.try_recv().unwrap().text, "HTTP 200");
    }
}
