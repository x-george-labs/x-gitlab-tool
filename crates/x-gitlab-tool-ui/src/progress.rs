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
}

impl ConsoleProgress {
    pub fn new(tx: UnboundedSender<ConsoleLine>) -> Self {
        Self { tx, cancel: None }
    }

    pub fn with_cancel(tx: UnboundedSender<ConsoleLine>, cancel: CancelToken) -> Self {
        Self {
            tx,
            cancel: Some(cancel),
        }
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
            ProgressEvent::RequestStarted { url } => self.info(format!("→ 请求 {url}")),
            ProgressEvent::HttpStatus { status } => self.info(format!("HTTP {status}")),
            ProgressEvent::ResponseBody { body } => self.info(format!("响应: {body}")),
            ProgressEvent::CloneStarted { display_path, url } => {
                self.info(format!("克隆 {display_path} <- {url}"))
            }
            ProgressEvent::GitCommandStarted { args, cwd } => {
                self.info(format!("git {} @ {}", args.join(" "), cwd.display()))
            }
            ProgressEvent::GitStdout { line } => self.send(ConsoleStream::Stdout, line),
            ProgressEvent::GitStderr { line } => self.send(ConsoleStream::Stderr, line),
            ProgressEvent::GitFinished { code, .. } => {
                self.info(format!("git 结束 (code {})", code.unwrap_or(-1)))
            }
            ProgressEvent::ExecRepoStarted { path } => {
                self.info(format!("== {} ==", path.display()))
            }
            ProgressEvent::ExecRepoFinished { .. } => {}
            ProgressEvent::RepoCheck { path } => self.info(format!("检查 {}", path.display())),
            ProgressEvent::NotGitRepo { path } => {
                self.info(format!("跳过非 git 目录: {}", path.display()))
            }
            ProgressEvent::BranchMissing { repo, branch } => {
                self.info(format!("{} 缺少分支 {branch}", repo.display()))
            }
            ProgressEvent::BranchCheck { branch } => self.info(format!("切换分支 {branch}")),
            ProgressEvent::CommitIdentity { name, email } => self.info(format!(
                "提交身份: {} <{}>",
                name.unwrap_or_else(|| "-".to_string()),
                email.unwrap_or_else(|| "-".to_string())
            )),
            ProgressEvent::EntryReadError { message } => {
                self.stderr(format!("读取目录项失败: {message}"))
            }
            ProgressEvent::Done { .. } => {}
            ProgressEvent::ForkStarted { project, target } => {
                self.info(format!("fork {project} -> {target}"))
            }
            ProgressEvent::ForkFinished {
                project, success, ..
            } => self.info(format!(
                "fork {project}: {}",
                if success { "成功" } else { "失败" }
            )),
            ProgressEvent::WebhookStarted { project } => {
                self.info(format!("配置 Webhook: {project}"))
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
}
