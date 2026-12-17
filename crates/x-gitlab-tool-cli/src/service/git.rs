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

/// 限定目标站点的 Git HTTP(S) 认证凭据。
///
/// 只有当目标仓库 URL 与 `base_url` 同源（协议、主机、端口一致，且满足
/// `base_url` 的路径前缀）时，才会启用临时 credential helper 注入令牌，
/// 避免将 GitLab Token 发送给第三方主机或通过协议降级泄露。
#[derive(Clone, PartialEq, Eq)]
pub struct GitHttpAuth {
    pub base_url: String,
    pub token: String,
}

impl GitHttpAuth {
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            token: token.into(),
        }
    }
}

impl std::fmt::Debug for GitHttpAuth {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GitHttpAuth")
            .field("base_url", &self.base_url)
            .field("token", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedHttpTarget {
    /// 规范化后的 origin（含非默认端口、小写主机、IPv6 方括号），如 `https://gitlab.example.com`。
    origin: String,
    /// 去掉末尾 `/` 后的路径前缀；根路径为空串 `""`，子路径如 `"/gitlab"`。
    path_prefix: String,
}

fn parse_http_target(raw: &str) -> Option<ParsedHttpTarget> {
    let url = reqwest::Url::parse(raw.trim()).ok()?;
    let scheme = url.scheme();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    if url.host_str().is_none() {
        return None;
    }
    let origin = url.origin().ascii_serialization();
    if origin == "null" {
        return None;
    }
    let trimmed = url.path().trim_end_matches('/');
    let path_prefix = if trimmed.is_empty() || trimmed == "/" {
        String::new()
    } else {
        trimmed.to_string()
    };
    Some(ParsedHttpTarget {
        origin,
        path_prefix,
    })
}

/// 校验目标仓库 URL 是否与 `base_url` 匹配，决定是否允许附带 HTTP(S) 令牌。
///
/// 要求双方均为 `http`/`https` 且同源（scheme、host、有效端口一致）；
/// 若 `base_url` 包含子路径（如 `https://example.com/gitlab`），目标 URL 路径也必须位于该前缀下。
pub fn url_matches_http_auth(target_url: &str, base_url: &str) -> bool {
    let (Some(target), Some(base)) = (parse_http_target(target_url), parse_http_target(base_url))
    else {
        return false;
    };
    if target.origin != base.origin {
        return false;
    }
    if base.path_prefix.is_empty() {
        return true;
    }
    target.path_prefix == base.path_prefix
        || target
            .path_prefix
            .strip_prefix(&base.path_prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// 构造 HTTP(S) 克隆/拉取用的 git 参数与子进程环境。
///
/// 仅当 `target_url` 与 `auth.base_url` 同源且满足路径前缀时才注入令牌：
/// 1. 使用按站点限定的 `credential.<scope>.helper`，即使服务端重定向或子模块指向第三方域名，
///    git 也不会对非目标域名调用该 helper；
/// 2. 令牌通过环境变量传入且仅在 `get` 阶段输出，不进入命令行参数、进度日志或错误文案；
/// 3. 目标不匹配（如 SSH、GitHub 或其他站点）时不设置令牌环境变量，也不覆盖用户原有凭据助手。
fn http_auth_args<'a>(
    target_url: Option<&str>,
    auth: Option<&'a GitHttpAuth>,
) -> (Vec<String>, Option<(&'static str, &'a str)>, bool) {
    let (Some(target_url), Some(auth)) = (target_url, auth) else {
        return (Vec::new(), None, false);
    };
    if auth.token.is_empty() || !url_matches_http_auth(target_url, &auth.base_url) {
        return (Vec::new(), None, false);
    }
    let Some(base) = parse_http_target(&auth.base_url) else {
        return (Vec::new(), None, false);
    };
    let scope = format!("{}{}", base.origin, base.path_prefix);
    let key = format!("credential.{scope}.helper");
    (
        vec![
            "-c".to_string(),
            format!("{key}="),
            "-c".to_string(),
            format!(
                "{key}=!f() {{ test \"$1\" = get && printf '%s\\n' \"username=oauth2\" \"password=$X_GITLAB_TOOL_HTTP_TOKEN\"; }}; f"
            ),
        ],
        Some(("X_GITLAB_TOOL_HTTP_TOKEN", auth.token.as_str())),
        true,
    )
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
    /// `http_auth` 用于 HTTP(S) 克隆：仅当 `url` 与 `http_auth.base_url` 同源且满足路径前缀时，
    /// 才通过按站点限定的临时 credential helper + 环境变量提供 GitLab 令牌；SSH 克隆传 `None`。
    pub fn clone_into(
        &self,
        parent: &Path,
        dir_name: &str,
        url: &str,
        identity: Option<&GitIdentity>,
        http_auth: Option<&GitHttpAuth>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        let target = clone_target(parent, dir_name);
        let args = vec![
            "clone".to_string(),
            url.to_string(),
            target.to_string_lossy().to_string(),
        ];
        let (extra, env, deny_prompt) = http_auth_args(Some(url), http_auth);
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

    /// 读取仓库指定 remote（如 `origin`）的实际拉取 URL（包含 git `insteadOf` 展开）。
    pub fn remote_url(&self, repo: &Path, remote: &str) -> Result<String, GitError> {
        let output = git_command()
            .args(["remote", "get-url", remote])
            .current_dir(repo)
            .output()
            .map_err(|source| GitError::Spawn {
                operation: GitOperation::Config,
                cwd: repo.to_path_buf(),
                source,
            })?;
        if !output.status.success() {
            return Err(GitError::NonZero {
                operation: GitOperation::Config,
                cwd: repo.to_path_buf(),
                status: output.status.code(),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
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

    /// 带 HTTP 认证的 `git pull`；仅当 `remote` 指向 URL 与 `http_auth.base_url` 匹配时才注入令牌。
    pub fn pull_with_identity_auth(
        &self,
        repo: &Path,
        remote: &str,
        branch: &str,
        identity: Option<&GitIdentity>,
        http_auth: Option<&GitHttpAuth>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        let args = vec!["pull".to_string(), remote.to_string(), branch.to_string()];
        let remote_url = http_auth.and_then(|_| self.remote_url(repo, remote).ok());
        let (extra, env, deny_prompt) = http_auth_args(remote_url.as_deref(), http_auth);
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

    /// 带 HTTP 认证的 `git fetch`；仅当 `origin` 指向 URL 与 `http_auth.base_url` 匹配时才注入令牌。
    pub fn fetch_auth(
        &self,
        repo: &Path,
        identity: Option<&GitIdentity>,
        http_auth: Option<&GitHttpAuth>,
        progress: &mut dyn ProgressSink,
    ) -> Result<GitCommandResult, GitError> {
        let args = vec!["fetch".to_string()];
        let remote_url = http_auth.and_then(|_| self.remote_url(repo, "origin").ok());
        let (extra, env, deny_prompt) = http_auth_args(remote_url.as_deref(), http_auth);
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
    fn http_auth_args_are_scoped_and_do_not_leak_token() {
        let auth = GitHttpAuth::new("https://gitlab.example.com", "secret-token");
        let (extra, env, deny_prompt) =
            http_auth_args(Some("https://gitlab.example.com/group/repo.git"), Some(&auth));
        let joined = extra.join(" ");
        assert!(joined.contains("credential.https://gitlab.example.com.helper="));
        assert!(!joined.contains("secret-token"), "{joined}");
        assert_eq!(env, Some(("X_GITLAB_TOOL_HTTP_TOKEN", "secret-token")));
        assert!(deny_prompt);

        // 第三方域名：不注入令牌环境变量，也不覆盖默认凭据助手。
        let (extra, env, deny_prompt) =
            http_auth_args(Some("https://github.com/other/repo.git"), Some(&auth));
        assert!(extra.is_empty());
        assert!(env.is_none());
        assert!(!deny_prompt);

        // 无认证信息
        let (extra, env, deny_prompt) =
            http_auth_args(Some("https://gitlab.example.com/group/repo.git"), None);
        assert!(extra.is_empty());
        assert!(env.is_none());
        assert!(!deny_prompt);
    }

    #[test]
    fn url_matches_http_auth_checks_origin_and_subpath() {
        assert!(url_matches_http_auth(
            "https://GITLAB.EXAMPLE.COM:443/group/repo.git",
            "https://gitlab.example.com/"
        ));
        assert!(url_matches_http_auth(
            "http://127.0.0.1:8080/group/repo.git",
            "http://127.0.0.1:8080"
        ));
        assert!(url_matches_http_auth(
            "https://example.com/gitlab/group/repo.git",
            "https://example.com/gitlab"
        ));

        // 禁止跨主机、端口不一致、协议降级、子路径前缀伪造及非 HTTP 协议。
        assert!(!url_matches_http_auth(
            "https://github.com/group/repo.git",
            "https://gitlab.example.com"
        ));
        assert!(!url_matches_http_auth(
            "https://gitlab.example.com.evil.com/group/repo.git",
            "https://gitlab.example.com"
        ));
        assert!(!url_matches_http_auth(
            "https://gitlab.example.com@evil.com/group/repo.git",
            "https://gitlab.example.com"
        ));
        assert!(!url_matches_http_auth(
            "http://gitlab.example.com/group/repo.git",
            "https://gitlab.example.com"
        ));
        assert!(!url_matches_http_auth(
            "http://127.0.0.1:9090/group/repo.git",
            "http://127.0.0.1:8080"
        ));
        assert!(!url_matches_http_auth(
            "https://example.com/gitlab-evil/repo.git",
            "https://example.com/gitlab"
        ));
        assert!(!url_matches_http_auth(
            "git@gitlab.example.com:group/repo.git",
            "https://gitlab.example.com"
        ));
        assert!(!url_matches_http_auth(
            "ssh://git@gitlab.example.com:22/group/repo.git",
            "https://gitlab.example.com"
        ));
    }

    #[test]
    fn git_http_auth_debug_redacts_token() {
        let auth = GitHttpAuth::new("https://gitlab.example.com", "glpat-secret-value");
        let rendered = format!("{auth:?}");
        assert!(!rendered.contains("glpat-secret-value"), "{rendered}");
        assert!(rendered.contains("<redacted>"), "{rendered}");
    }

    #[test]
    fn remote_url_gates_http_auth_per_repository() {
        use std::fs;
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "x-gitlab-tool-remote-auth-test-{}-{}",
            std::process::id(),
            nanos
        ));
        let matching_repo = base.join("gitlab-repo");
        let third_party_repo = base.join("github-repo");
        fs::create_dir_all(&matching_repo).unwrap();
        fs::create_dir_all(&third_party_repo).unwrap();

        let init_repo = |dir: &Path, url: &str| {
            assert!(git_command().args(["init", "-q"]).current_dir(dir).status().unwrap().success());
            assert!(
                git_command()
                    .args(["remote", "add", "origin", url])
                    .current_dir(dir)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        init_repo(&matching_repo, "https://gitlab.example.com/group/demo.git");
        init_repo(&third_party_repo, "https://github.com/other/demo.git");

        let git = GitService::new();
        let auth = GitHttpAuth::new("https://gitlab.example.com", "glpat-test-token");

        let matching_url = git.remote_url(&matching_repo, "origin").unwrap();
        let (extra, env, deny_prompt) = http_auth_args(Some(&matching_url), Some(&auth));
        assert!(extra.iter().any(|arg| arg.starts_with("credential.https://gitlab.example.com.helper=")));
        assert_eq!(env, Some(("X_GITLAB_TOOL_HTTP_TOKEN", "glpat-test-token")));
        assert!(deny_prompt);

        let third_party_url = git.remote_url(&third_party_repo, "origin").unwrap();
        let (extra, env, deny_prompt) = http_auth_args(Some(&third_party_url), Some(&auth));
        assert!(extra.is_empty());
        assert!(env.is_none());
        assert!(!deny_prompt);

        let _ = fs::remove_dir_all(&base);
    }
}
