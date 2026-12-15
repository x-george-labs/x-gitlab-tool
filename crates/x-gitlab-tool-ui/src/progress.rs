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
                    self.info(format!("→ 请求 {url}"));
                }
            }
            ProgressEvent::HttpStatus { status } => {
                if self.verbose {
                    self.info(format!("HTTP {status}"));
                }
            }
            ProgressEvent::ResponseBody { body } => {
                if self.verbose {
                    self.info(format!("响应: {body}"));
                }
            }
            ProgressEvent::CloneStarted { display_path, url } => {
                if self.verbose {
                    self.info(format!("克隆 {display_path} <- {url}"));
                }
            }
            ProgressEvent::GitCommandStarted { args, cwd } => {
                if self.verbose {
                    self.info(format!("git {} @ {}", args.join(" "), cwd.display()));
                }
            }
            ProgressEvent::GitFinished { code, .. } => {
                if self.verbose {
                    self.info(format!("git 结束 (code {})", code.unwrap_or(-1)));
                }
            }
            ProgressEvent::RepoCheck { path } => {
                if self.verbose {
                    self.info(format!("检查 {}", path.display()));
                }
            }
            ProgressEvent::BranchCheck { branch } => {
                if self.verbose {
                    self.info(format!("切换分支 {branch}"));
                }
            }
            ProgressEvent::ForkStarted { project, target } => {
                if self.verbose {
                    self.info(format!("fork {project} -> {target}"));
                }
            }
            ProgressEvent::WebhookStarted { project } => {
                if self.verbose {
                    self.info(format!("配置 Webhook: {project}"));
                }
            }

            // 执行结果与错误输出：Debug 与 Release 模式均保留
            ProgressEvent::GitStdout { line } => self.send(ConsoleStream::Stdout, line),
            ProgressEvent::GitStderr { line } => self.send(ConsoleStream::Stderr, line),
            ProgressEvent::ExecRepoStarted { path } => {
                self.info(format!("== {} ==", path.display()))
            }
            ProgressEvent::ExecRepoFinished { .. } => {}
            ProgressEvent::NotGitRepo { path } => {
                self.info(format!("跳过非 git 目录: {}", path.display()))
            }
            ProgressEvent::BranchMissing { repo, branch } => {
                self.info(format!("{} 缺少分支 {branch}", repo.display()))
            }
            ProgressEvent::CommitIdentity { name, email } => self.info(format!(
                "提交身份: {} <{}>",
                name.unwrap_or_else(|| "-".to_string()),
                email.unwrap_or_else(|| "-".to_string())
            )),
            ProgressEvent::EntryReadError { message } => {
                self.stderr(format!("读取目录项失败: {message}"))
            }
            ProgressEvent::Done { .. } => {}
            ProgressEvent::ForkFinished {
                project, success, ..
            } => {
                if success {
                    self.info(format!("fork {project}: 成功"));
                } else {
                    self.stderr(format!("fork {project}: 失败"));
                }
            }
            ProgressEvent::WebhookFinished {
                project,
                success,
                error,
            } => {
                if success {
                    self.info(format!("Webhook {project}: 成功"));
                } else {
                    self.stderr(format!(
                        "Webhook {project}: {}",
                        error.unwrap_or_else(|| "失败".to_string())
                    ));
                }
            }
        }
    }

    fn git_failure(&mut self, operation: GitOperation, kind: GitFailureKind, message: &str) {
        self.stderr(format!("git {operation:?} {kind:?} 失败: {message}"));
    }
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
        assert_eq!(rx.try_recv().unwrap().text, "fork org/api: 成功");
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
