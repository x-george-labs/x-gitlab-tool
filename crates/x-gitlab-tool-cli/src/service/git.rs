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

//! 本地 git 服务：命令执行、输出流式转发与分支解析。

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::mpsc::RecvTimeoutError;
use std::thread;
use std::time::Duration;

use crate::service::progress::{GitFailureKind, GitOperation, ProgressEvent, ProgressSink};

/// 构造 `git` 子进程命令；在 Windows 上附加 `CREATE_NO_WINDOW`，
/// 避免 GUI（`windows_subsystem = "windows"`）调用 git 时闪烁黑色控制台窗口。
pub fn git_command() -> Command {
    let mut cmd = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// git 提交身份；用作 `git -c user.name=... -c user.email=...`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitIdentity {
    pub name: String,
    pub email: String,
}

/// 把身份展开成 `-c user.name=... -c user.email=...`；无身份时为空。
pub fn git_config_args(identity: Option<&GitIdentity>) -> Vec<String> {
    match identity {
        Some(identity) => vec![
            "-c".to_string(),
            format!("user.name={}", identity.name),
            "-c".to_string(),
            format!("user.email={}", identity.email),
        ],
        None => Vec::new(),
    }
}

/// 构造 HTTP(S) 克隆/拉取用的 git 参数与子进程环境。
///
/// 通过临时 credential helper（从环境变量读取令牌）提供 GitLab 凭据，
/// 令牌不会出现在命令行参数、进度日志或错误文案中；同时禁用 GCM 交互提示，
/// 避免无终端环境下因凭据提示失败。
fn http_auth_args(token: Option<&str>) -> (Vec<String>, Option<(&'static str, &str)>, bool) {
    match token {
        Some(token) => (
            vec![
                "-c".to_string(),
                "credential.helper=".to_string(),
                "-c".to_string(),
                "credential.helper=!f() { echo username=oauth2; echo password=$X_GITLAB_TOOL_HTTP_TOKEN; }; f".to_string(),
            ],
            Some(("X_GITLAB_TOOL_HTTP_TOKEN", token)),
            true,
        ),
        None => (Vec::new(), None, false),
    }
}

/// 计算 `git clone` 的目标目录：`<parent>/<dir_name>`。
pub fn clone_target(parent: &Path, dir_name: &str) -> PathBuf {
    parent.join(dir_name)
}

/// git 命令执行结果。
///
/// 非零退出码是正常结果（`success = false`），只有进程无法启动或无法等待
/// 才是 `Err`；调用方据此决定继续还是中止。
#[derive(Debug, Clone)]
pub struct GitCommandResult {
    pub success: bool,
    pub code: Option<i32>,
    pub stderr: String,
}

/// git 服务错误：仅覆盖进程级失败。
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("failed to start git {operation:?} in {cwd}: {source}")]
    Spawn {
        operation: GitOperation,
        cwd: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("git {operation:?} failed in {cwd} (status {status:?}): {stderr}")]
    NonZero {
        operation: GitOperation,
        cwd: PathBuf,
        status: Option<i32>,
        stderr: String,
    },
    #[error("failed to wait for git {operation:?} in {cwd}: {source}")]
    Wait {
        operation: GitOperation,
        cwd: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// 无状态的本地 git 服务。
pub struct GitService;

impl GitService {
    pub fn new() -> Self {
        Self
    }

    /// 在父目录中执行 `git clone <url>`；不显式指定目录名，保持现有行为。
    pub fn clone_repo(
        &self,
        parent: &Path,
        url: &str,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        self.run(parent, GitOperation::Clone, &["clone", url], None, progress)
    }

    /// 在 `<parent>/<dir_name>` 处执行 `git clone <url> <target>`（可带身份）。
    ///
    /// `http_token` 用于 HTTP(S) 克隆：通过临时 credential helper + 环境变量提供
    /// GitLab 令牌，令牌不进入 URL、参数日志或错误文案；SSH 克隆传 `None`。
    pub fn clone_into(
        &self,
        parent: &Path,
        dir_name: &str,
        url: &str,
        identity: Option<&GitIdentity>,
        http_token: Option<&str>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        let target = clone_target(parent, dir_name);
        let args = vec![
            "clone".to_string(),
            url.to_string(),
            target.to_string_lossy().to_string(),
        ];
        let (extra, env, deny_prompt) = http_auth_args(http_token);
        self.run_vec_auth(
            parent,
            GitOperation::Clone,
            &args,
            identity,
            &extra,
            env,
            deny_prompt,
            progress,
        )
    }

    /// 列出本地与远端分支；非零退出视为错误，且不发送进度事件。
    pub fn list_branches(&self, repo: &Path) -> Result<Vec<String>, GitError> {
        let output = git_command()
            .args(["branch", "-a"])
            .current_dir(repo)
            .output()
            .map_err(|source| GitError::Spawn {
                operation: GitOperation::ListBranches,
                cwd: repo.to_path_buf(),
                source,
            })?;

        if !output.status.success() {
            return Err(GitError::NonZero {
                operation: GitOperation::ListBranches,
                cwd: repo.to_path_buf(),
                status: output.status.code(),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }

        Ok(parse_branches(&String::from_utf8_lossy(&output.stdout)))
    }

    /// 仓库的默认分支：优先 `origin/HEAD`，其次当前 HEAD 分支。
    pub fn default_branch(&self, repo: &Path) -> Result<String, GitError> {
        let symbolic = git_command()
            .args(["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
            .current_dir(repo)
            .output()
            .map_err(|source| GitError::Spawn {
                operation: GitOperation::ListBranches,
                cwd: repo.to_path_buf(),
                source,
            })?;
        if symbolic.status.success() {
            let name = String::from_utf8_lossy(&symbolic.stdout).trim().to_string();
            if !name.is_empty() {
                return Ok(name.strip_prefix("origin/").unwrap_or(&name).to_string());
            }
        }

        let head = git_command()
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .current_dir(repo)
            .output()
            .map_err(|source| GitError::Spawn {
                operation: GitOperation::ListBranches,
                cwd: repo.to_path_buf(),
                source,
            })?;
        let name = String::from_utf8_lossy(&head.stdout).trim().to_string();
        if head.status.success() && !name.is_empty() && name != "HEAD" {
            return Ok(name);
        }
        Err(GitError::NonZero {
            operation: GitOperation::ListBranches,
            cwd: repo.to_path_buf(),
            status: head.status.code(),
            stderr: String::from_utf8_lossy(&head.stderr).trim().to_string(),
        })
    }

    /// 在仓库目录中执行 `git checkout <branch>`。
    pub fn checkout(
        &self,
        repo: &Path,
        branch: &str,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        self.checkout_with_identity(repo, branch, None, progress)
    }

    pub fn checkout_with_identity(
        &self,
        repo: &Path,
        branch: &str,
        identity: Option<&GitIdentity>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        self.run(
            repo,
            GitOperation::Checkout,
            &["checkout", branch],
            identity,
            progress,
        )
    }

    /// 在仓库目录中执行 `git pull <remote> <branch>`。
    pub fn pull(
        &self,
        repo: &Path,
        remote: &str,
        branch: &str,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        self.pull_with_identity(repo, remote, branch, None, progress)
    }

    pub fn pull_with_identity(
        &self,
        repo: &Path,
        remote: &str,
        branch: &str,
        identity: Option<&GitIdentity>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        self.pull_with_identity_auth(repo, remote, branch, identity, None, progress)
    }

    /// 带 HTTP 令牌的 `git pull`；令牌通过 credential helper 环境变量提供。
    pub fn pull_with_identity_auth(
        &self,
        repo: &Path,
        remote: &str,
        branch: &str,
        identity: Option<&GitIdentity>,
        http_token: Option<&str>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        let args = vec!["pull".to_string(), remote.to_string(), branch.to_string()];
        let (extra, env, deny_prompt) = http_auth_args(http_token);
        self.run_vec_auth(
            repo,
            GitOperation::Pull,
            &args,
            identity,
            &extra,
            env,
            deny_prompt,
            progress,
        )
    }

    /// 在仓库目录中执行 `git fetch`。
    pub fn fetch(
        &self,
        repo: &Path,
        identity: Option<&GitIdentity>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        self.fetch_auth(repo, identity, None, progress)
    }

    /// 带 HTTP 令牌的 `git fetch`；令牌通过 credential helper 环境变量提供。
    pub fn fetch_auth(
        &self,
        repo: &Path,
        identity: Option<&GitIdentity>,
        http_token: Option<&str>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        let args = vec!["fetch".to_string()];
        let (extra, env, deny_prompt) = http_auth_args(http_token);
        self.run_vec_auth(
            repo,
            GitOperation::Fetch,
            &args,
            identity,
            &extra,
            env,
            deny_prompt,
            progress,
        )
    }

    /// 写入仓库本地配置（例如 `user.name` / `user.email`）。
    pub fn set_config(
        &self,
        repo: &Path,
        key: &str,
        value: &str,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        self.run(
            repo,
            GitOperation::Config,
            &["config", key, value],
            None,
            progress,
        )
    }

    /// 执行批量命令调用方提供的原始 git 参数；参数原样传给 git，不经过 shell。
    pub fn run_raw(
        &self,
        repo: &Path,
        args: &[String],
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        self.run_raw_with_identity(repo, args, None, progress)
    }

    pub fn run_raw_with_identity(
        &self,
        repo: &Path,
        args: &[String],
        identity: Option<&GitIdentity>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        self.run_vec(repo, GitOperation::Exec, args, identity, progress)
    }

    /// 固定参数版本的内部入口，供 clone/checkout/pull/config 使用。
    fn run(
        &self,
        cwd: &Path,
        operation: GitOperation,
        args: &[&str],
        identity: Option<&GitIdentity>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
        self.run_vec(cwd, operation, &args, identity, progress)
    }

    /// 执行 git 命令并把 stdout/stderr 逐行转发给进度接收器。
    ///
    /// 两个读取线程分别消费 stdout/stderr，避免输出较多时管道写满导致
    /// 子进程与父进程互相等待；`ProgressSink` 只在调用线程上使用。
    fn run_vec(
        &self,
        cwd: &Path,
        operation: GitOperation,
        args: &[String],
        identity: Option<&GitIdentity>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        self.run_vec_auth(cwd, operation, args, identity, &[], None, false, progress)
    }

    #[allow(clippy::too_many_arguments)]
    fn run_vec_auth(
        &self,
        cwd: &Path,
        operation: GitOperation,
        args: &[String],
        identity: Option<&GitIdentity>,
        extra_args: &[String],
        env: Option<(&'static str, &str)>,
        deny_prompt: bool,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        if progress.is_cancelled() {
            return Ok(GitCommandResult {
                success: false,
                code: None,
                stderr: "cancelled".to_string(),
            });
        }
        let mut full_args = git_config_args(identity);
        full_args.extend(extra_args.iter().cloned());
        full_args.extend(args.iter().cloned());

        progress.emit(ProgressEvent::GitCommandStarted {
            args: full_args.clone(),
            cwd: cwd.to_path_buf(),
        });

        let mut command = git_command();
        command
            .args(&full_args)
            .current_dir(cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some((key, value)) = env {
            command.env(key, value);
        }
        if deny_prompt {
            command.env("GIT_TERMINAL_PROMPT", "0");
        }
        let mut child = command.spawn().map_err(|source| {
            progress.git_failure(operation, GitFailureKind::Spawn, &source.to_string());
            GitError::Spawn {
                operation,
                cwd: cwd.to_path_buf(),
                source,
            }
        })?;

        // 两个读取线程只负责把行送进 channel；channel 关闭意味着两个管道都已 EOF。
        let (sender, receiver) = mpsc::channel::<(bool, String)>();
        if let Some(stdout) = child.stdout.take() {
            let sender = sender.clone();
            thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if sender.send((false, line)).is_err() {
                        break;
                    }
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let sender = sender.clone();
            thread::spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    if sender.send((true, line)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(sender);

        let mut stderr_text = String::new();
        let mut cancelled = false;
        loop {
            if progress.is_cancelled() {
                cancelled = true;
                break;
            }
            match receiver.recv_timeout(Duration::from_millis(100)) {
                Ok((is_stderr, line)) => {
                    if is_stderr {
                        stderr_text.push_str(&line);
                        stderr_text.push('\n');
                        progress.emit(ProgressEvent::GitStderr { line });
                    } else {
                        progress.emit(ProgressEvent::GitStdout { line });
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }

        if cancelled {
            let _ = child.kill();
            let _ = child.wait();
            progress.emit(ProgressEvent::GitFinished {
                args: full_args,
                code: None,
                success: false,
            });
            return Ok(GitCommandResult {
                success: false,
                code: None,
                stderr: "cancelled".to_string(),
            });
        }

        let status = child.wait().map_err(|source| {
            progress.git_failure(operation, GitFailureKind::Wait, &source.to_string());
            GitError::Wait {
                operation,
                cwd: cwd.to_path_buf(),
                source,
            }
        })?;

        let code = status.code();
        let success = status.success();
        progress.emit(ProgressEvent::GitFinished {
            args: full_args,
            code,
            success,
        });

        Ok(GitCommandResult {
            success,
            code,
            stderr: stderr_text,
        })
    }
}

impl Default for GitService {
    fn default() -> Self {
        Self::new()
    }
}

/// 解析 `git branch -a` 的输出：去空白、跳过远端 HEAD 符号引用，
/// 并把 `remotes/origin/x` 归一化为 `x`。
pub fn parse_branches(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| {
            let name = line.trim().trim_start_matches("* ").trim();
            if name.is_empty() || name.contains(" -> ") {
                return None;
            }
            Some(
                name.strip_prefix("remotes/origin/")
                    .unwrap_or(name)
                    .to_string(),
            )
        })
        .collect()
}

/// 仅用于“目标分支是否存在”的查找名：去掉一个 `origin/` 前缀。
/// checkout/pull 仍使用调用方传入的原始分支名，保持现有行为。
pub fn branch_lookup_name(branch: &str) -> &str {
    branch.strip_prefix("origin/").unwrap_or(branch)
}

/// 从仓库 URL 推断 `git clone` 生成的目录名。
/// 同时兼容 `git@host:group/repo.git`、`https://host/group/repo.git` 与尾部 `/`。
pub fn repo_dir_name(url: &str) -> Option<&str> {
    url.trim_end_matches('/')
        .rsplit('/')
        .next()
        .map(|name| name.strip_suffix(".git").unwrap_or(name))
        .filter(|name| !name.is_empty())
}

/// 判断路径是否为 git 仓库：必须是目录且包含 `.git`。
pub fn is_git_repo(path: &Path) -> bool {
    path.is_dir() && path.join(".git").exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_branches_like_current_code() {
        let out = "* master\n  dev\n  remotes/origin/feature/x\n  remotes/origin/HEAD -> origin/master\n\n";
        assert_eq!(parse_branches(out), vec!["master", "dev", "feature/x"]);
    }

    #[test]
    fn strips_origin_only_for_lookup() {
        assert_eq!(branch_lookup_name("origin/foo"), "foo");
        assert_eq!(branch_lookup_name("foo"), "foo");
        assert_eq!(branch_lookup_name("origin/origin/foo"), "origin/foo");
        assert_eq!(branch_lookup_name(""), "");
    }

    #[test]
    fn extracts_repo_dir_name() {
        assert_eq!(repo_dir_name("git@host:group/repo.git"), Some("repo"));
        assert_eq!(repo_dir_name("https://host/group/repo.git"), Some("repo"));
        assert_eq!(repo_dir_name("https://host/group/repo/"), Some("repo"));
        assert_eq!(repo_dir_name(""), None);
    }

    #[test]
    fn identity_becomes_git_config_args() {
        let identity = GitIdentity {
            name: "Alice".into(),
            email: "alice@example.com".into(),
        };
        assert_eq!(
            git_config_args(Some(&identity)),
            vec![
                "-c".to_string(),
                "user.name=Alice".to_string(),
                "-c".to_string(),
                "user.email=alice@example.com".to_string(),
            ]
        );
        assert!(git_config_args(None).is_empty());
    }

    #[test]
    fn clone_into_targets_named_child() {
        let parent = Path::new("/tmp/repos");
        assert_eq!(clone_target(parent, "api"), Path::new("/tmp/repos/api"));
    }

    #[test]
    fn http_auth_args_do_not_leak_token_in_args() {
        let (extra, env, deny_prompt) = http_auth_args(Some("secret-token"));
        let joined = extra.join(" ");
        assert!(joined.contains("credential.helper="));
        assert!(!joined.contains("secret-token"), "{joined}");
        assert_eq!(env, Some(("X_GITLAB_TOOL_HTTP_TOKEN", "secret-token")));
        assert!(deny_prompt);

        let (extra, env, deny_prompt) = http_auth_args(None);
        assert!(extra.is_empty());
        assert!(env.is_none());
        assert!(!deny_prompt);
    }
}
