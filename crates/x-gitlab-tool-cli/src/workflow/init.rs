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

//! `init` 业务编排：拉取 GitLab 项目并按配置克隆、设置提交身份、切换分支。

use crate::config::{CloneProtocol, GitLabSettings};
use crate::service::api::GitLabClient;
use crate::service::git::{GitService, repo_dir_name};
use crate::service::progress::{Operation, ProgressEvent, ProgressSink};

use super::WorkflowError;
use super::model::{InitOutcome, InitRequest, RepoFailure};

/// 执行初始化流程。
///
/// 只有 API 请求、客户端构建、目录读取（由上层处理）等整体性失败才返回
/// `Err`；单个仓库克隆失败会记录到 [`InitOutcome::failed`] 后继续，
/// 保持旧 CLI “一个仓库失败不影响其他仓库”的行为。
pub async fn init(
    settings: &GitLabSettings,
    request: InitRequest,
    progress: &mut dyn ProgressSink,
) -> Result<InitOutcome, WorkflowError> {
    let client = GitLabClient::new(&settings.base_url, &settings.access_token)?;
    let projects = client
        .list_group_projects(&request.group_id, progress)
        .await?;

    let git = GitService::new();
    let mut outcome = InitOutcome::default();

    for project in projects {
        // 旧 CLI 用“描述/命名空间”作为展示路径；description 可能为空。
        let display_path = format!(
            "{}/{}",
            project.description.as_deref().unwrap_or_default(),
            project.path_with_namespace
        );
        // 克隆协议由配置决定：默认 SSH；HTTP 只使用 API 返回的 http_url_to_repo，
        // 不把访问令牌拼进 URL，避免凭证进入 .git/config 或日志。
        let url = match settings.clone_protocol {
            CloneProtocol::Ssh => project.ssh_url_to_repo,
            CloneProtocol::Http => project.http_url_to_repo,
        };

        progress.emit(ProgressEvent::CloneStarted {
            display_path,
            url: url.clone(),
        });

        let result = match git.clone_repo(&request.directory, &url, progress) {
            Ok(result) => result,
            // 进程级失败（例如目标目录不存在、git 未安装）与 git 非零退出
            // 一样属于单个仓库的失败：记录后继续处理后续项目。`run` 已经
            // 通过 `git_failure` 通知视图，这里不能再向上传播，否则会重复
            // 打印错误并中断整批。
            Err(error) => {
                outcome.failed.push(RepoFailure {
                    url,
                    code: None,
                    stderr: error.to_string(),
                });
                continue;
            }
        };
        if !result.success {
            // 非零退出是正常结果：记录失败并继续处理下一个项目，不中断整批。
            outcome.failed.push(RepoFailure {
                url,
                code: result.code,
                stderr: result.stderr,
            });
            continue;
        }

        // 目录名从克隆 URL 推导；与旧行为一致，推导失败时跳过后续本地操作。
        let Some(repo_name) = repo_dir_name(&url) else {
            continue;
        };
        let repo_path = request.directory.join(repo_name);

        // 只在克隆成功后写入提交身份，避免覆盖已存在仓库的用户配置。
        // 身份只写入该仓库的 .git/config，不修改全局配置。
        if settings.commit_user_name.is_some() || settings.commit_user_email.is_some() {
            progress.emit(ProgressEvent::CommitIdentity {
                name: settings.commit_user_name.clone(),
                email: settings.commit_user_email.clone(),
            });
            if let Some(name) = settings.commit_user_name.as_deref() {
                let _ = git.set_config(&repo_path, "user.name", name, progress);
            }
            if let Some(email) = settings.commit_user_email.as_deref() {
                let _ = git.set_config(&repo_path, "user.email", email, progress);
            }
        }

        // 按用户给定顺序切换分支；单个分支失败不阻断后续分支或仓库。
        for branch in &request.branches {
            let _ = git.checkout(&repo_path, branch, progress);
        }

        outcome.cloned.push(repo_path);
    }

    progress.emit(ProgressEvent::Done {
        operation: Operation::Init,
    });
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;
    use std::time::{SystemTime, UNIX_EPOCH};

    use crate::service::progress::{GitFailureKind, GitOperation};

    use super::*;

    #[derive(Default)]
    struct RecordingProgress {
        done: bool,
        git_failures: usize,
    }

    impl ProgressSink for RecordingProgress {
        fn emit(&mut self, event: ProgressEvent) {
            if matches!(
                event,
                ProgressEvent::Done {
                    operation: Operation::Init
                }
            ) {
                self.done = true;
            }
        }

        fn git_failure(&mut self, _operation: GitOperation, _kind: GitFailureKind, _message: &str) {
            self.git_failures += 1;
        }
    }

    /// Serve one GitLab project-list response on localhost.
    fn spawn_projects_server() -> (u16, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
        let port = listener.local_addr().expect("server address").port();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept request");
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request);

            let body = r#"[{"id":1,"name":"demo","description":"","path_with_namespace":"group/demo","ssh_url_to_repo":"git@example.com:group/demo.git","http_url_to_repo":"https://example.com/group/demo.git","web_url":"https://example.com/group/demo","default_branch":"main"}]"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream
                .write_all(response.as_bytes())
                .expect("write response");
        });
        (port, handle)
    }

    fn missing_temp_dir() -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "x-gitlab-tool-init-missing-{}-{}",
            std::process::id(),
            nanos
        ))
    }

    #[tokio::test]
    async fn spawn_failure_is_recorded_and_does_not_abort() {
        let (port, server) = spawn_projects_server();
        let settings = GitLabSettings {
            base_url: format!("http://127.0.0.1:{port}"),
            access_token: "token".to_string(),
            commit_user_name: None,
            commit_user_email: None,
            clone_protocol: CloneProtocol::Ssh,
        };
        let request = InitRequest {
            // 不存在的目标目录会让 git clone 在 spawn 阶段失败；旧实现用 `?`
            // 直接中断整批，这里锁定“记录失败后继续并正常结束”的契约。
            directory: missing_temp_dir(),
            branches: vec!["master".to_string()],
            group_id: "1".to_string(),
        };
        let mut progress = RecordingProgress::default();

        let outcome = init(&settings, request, &mut progress)
            .await
            .expect("spawn failure must not abort init");

        assert_eq!(outcome.failed.len(), 1);
        assert!(outcome.cloned.is_empty());
        assert_eq!(outcome.failed[0].url, "git@example.com:group/demo.git");
        assert_eq!(outcome.failed[0].code, None);
        assert!(progress.done, "Done event must still be emitted");
        assert_eq!(progress.git_failures, 1, "failure must be reported once");
        server.join().expect("server thread");
    }
}
