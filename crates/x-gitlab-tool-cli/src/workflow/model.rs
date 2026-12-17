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

//! workflow 的请求与结果模型。
//!
//! 这些类型只承载数据，不依赖视图层；CLI/GPUI 可据此展示进度和结果。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::service::api::Project;
use crate::service::git::{GitCommandResult, GitError, GitHttpAuth, GitIdentity};

/// init 的输入：仓库父目录、需 checkout 的分支、GitLab 分组。
#[derive(Debug)]
pub struct InitRequest {
    pub directory: PathBuf,
    pub branches: Vec<String>,
    pub group_id: String,
}

/// update 的输入。
#[derive(Debug)]
pub struct UpdateRequest {
    pub directory: PathBuf,
    pub branches: Vec<String>,
    /// 是否在 checkout 后执行 pull。
    ///
    /// CLI 的 `pull` 与 `checkout` 都传 `true`，保持现有“checkout 也会 pull”的行为。
    pub pull: bool,
}

/// init 的结果：成功克隆的仓库与失败记录，供视图层展示或后续 GPUI 使用。
#[derive(Debug, Default)]
pub struct InitOutcome {
    pub cloned: Vec<PathBuf>,
    pub failed: Vec<RepoFailure>,
}

/// 单个仓库克隆失败的信息。
#[derive(Debug)]
pub struct RepoFailure {
    pub url: String,
    pub code: Option<i32>,
    pub stderr: String,
}

/// update 的结果：已处理仓库、跳过的非仓库目录。
#[derive(Debug, Default)]
pub struct UpdateOutcome {
    pub repos: Vec<RepoOutcome>,
    pub skipped: Vec<PathBuf>,
}

/// 单个仓库的更新结果。
#[derive(Debug)]
pub struct RepoOutcome {
    pub path: PathBuf,
    pub branches: Vec<BranchOutcome>,
}

/// 单个分支的 checkout/pull 结果；命令未执行时为 `None`。
#[derive(Debug)]
pub struct BranchOutcome {
    pub branch: String,
    pub checkout: Option<GitCommandResult>,
    pub pull: Option<GitCommandResult>,
}

/// 批量 exec 的仓库选择。
#[derive(Debug, Clone)]
pub enum RepoSelection {
    /// 扫描 `directory` 下一级子目录中的 git 仓库。
    All,
    /// 用户显式指定的相对路径；执行前会统一校验并去重。
    Names(Vec<String>),
}

/// 批量 exec 的输入。
#[derive(Debug)]
pub struct ExecRequest {
    pub directory: PathBuf,
    pub selection: RepoSelection,
    /// 原样传给 git 的参数；不拼 shell。
    pub args: Vec<String>,
}

/// 批量 exec 的结果：逐个仓库的执行结果与被跳过的目录。
#[derive(Debug, Default)]
pub struct ExecOutcome {
    pub repos: Vec<ExecRepoOutcome>,
    pub skipped: Vec<PathBuf>,
}

/// 单个仓库的 exec 结果；进程级失败放在 `Err`，非零退出放在 `Ok(success=false)`。
#[derive(Debug)]
pub struct ExecRepoOutcome {
    pub path: PathBuf,
    pub result: Result<GitCommandResult, GitError>,
}

/// fork 的输入：待 fork 的项目集合与目标 group。
#[derive(Debug)]
pub struct ForkRequest {
    pub projects: Vec<Project>,
    pub target_group: String,
}

/// fork 的结果。
#[derive(Debug, Default)]
pub struct ForkOutcome {
    pub forked: Vec<Project>,
    pub failed: Vec<ForkFailure>,
}

/// 单个项目 fork 失败的信息。
#[derive(Debug)]
pub struct ForkFailure {
    pub project: String,
    pub error: String,
}

/// 拉取到本地的输入。
#[derive(Debug)]
pub struct CloneRequest {
    pub projects: Vec<Project>,
    pub directory: PathBuf,
    pub branch: Option<String>,
    pub identity: GitIdentity,
}

/// 拉取到本地的结果。
#[derive(Debug, Default)]
pub struct CloneOutcome {
    pub cloned: Vec<PathBuf>,
    pub updated: Vec<PathBuf>,
    pub failed: Vec<RepoFailure>,
}

/// 更新本地仓库的输入。
#[derive(Debug)]
pub struct UpdateReposRequest {
    pub repos: Vec<PathBuf>,
    pub branches: Vec<String>,
    /// 仅初始化拉取时注入；其他操作沿用仓库已有 git 身份。
    pub identity: Option<GitIdentity>,
    /// 限定目标站点的 HTTP(S) 认证凭据；仅在仓库远端与 `base_url` 同源时生效。
    pub http_auth: Option<GitHttpAuth>,
}

/// 更新本地仓库的结果。
#[derive(Debug, Default)]
pub struct UpdateReposOutcome {
    pub repos: Vec<RepoOutcome>,
}

/// 切换单个分支的输入。
#[derive(Debug)]
pub struct CheckoutRequest {
    pub repos: Vec<PathBuf>,
    pub branch: String,
    /// 仅初始化拉取时注入；其他操作沿用仓库已有 git 身份。
    pub identity: Option<GitIdentity>,
}

/// 单个仓库的 checkout 结果。
#[derive(Debug)]
pub struct CheckoutRepoOutcome {
    pub path: PathBuf,
    pub result: Result<GitCommandResult, GitError>,
}

/// 切换分支的结果。
#[derive(Debug, Default)]
pub struct CheckoutOutcome {
    pub repos: Vec<CheckoutRepoOutcome>,
}

/// 在显式仓库中执行原始 git 命令的输入。
#[derive(Debug)]
pub struct ExecReposRequest {
    pub repos: Vec<PathBuf>,
    pub args: Vec<String>,
    /// 仅初始化拉取时注入；其他操作沿用仓库已有 git 身份。
    pub identity: Option<GitIdentity>,
}

/// 在显式仓库中执行原始 git 命令的结果。
#[derive(Debug, Default)]
pub struct ExecReposOutcome {
    pub repos: Vec<ExecRepoOutcome>,
}

/// 批量修改仓库提交身份的输入。
#[derive(Debug)]
pub struct SetCommitIdentityRequest {
    pub repos: Vec<PathBuf>,
    pub name: String,
    pub email: Option<String>,
}

/// 批量修改仓库提交身份的结果。
#[derive(Debug, Default)]
pub struct SetCommitIdentityOutcome {
    pub updated: Vec<PathBuf>,
    pub failed: Vec<CommitIdentityFailure>,
}

/// 单个仓库修改提交身份失败。
#[derive(Debug)]
pub struct CommitIdentityFailure {
    pub path: PathBuf,
    pub error: String,
}

/// 按 `id` 去重，保留首次出现顺序。
pub fn dedupe_projects(projects: Vec<Project>) -> Vec<Project> {
    let mut seen = HashSet::new();
    let mut deduped = Vec::with_capacity(projects.len());
    for project in projects {
        if seen.insert(project.id) {
            deduped.push(project);
        }
    }
    deduped
}

/// 计算 clone 目标路径：单项目用 `项目名`，多项目用 `path_with_namespace`。
pub fn clone_target_path(directory: &Path, project: &Project, multiple: bool) -> PathBuf {
    if multiple && !project.path_with_namespace.is_empty() {
        directory.join(&project.path_with_namespace)
    } else {
        directory.join(&project.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_project(id: u64, name: &str) -> Project {
        Project {
            id,
            name: name.to_string(),
            description: None,
            path_with_namespace: format!("vip/tools/{name}"),
            ssh_url_to_repo: format!("git@example.com:vip/tools/{name}.git"),
            http_url_to_repo: format!("https://example.com/vip/tools/{name}.git"),
            web_url: format!("https://example.com/vip/tools/{name}"),
            default_branch: Some("main".to_string()),
            visibility: Some("private".to_string()),
            namespace: None,
        }
    }

    #[test]
    fn dedupes_projects_by_id_preserving_order() {
        let a = test_project(1, "a");
        let b = test_project(2, "b");
        let deduped = dedupe_projects(vec![a.clone(), b.clone(), a.clone()]);
        assert_eq!(deduped.iter().map(|p| p.id).collect::<Vec<_>>(), vec![1, 2]);
    }

    #[test]
    fn clone_target_uses_project_name_for_single() {
        let target = clone_target_path(Path::new("/tmp/out"), &test_project(1, "api"), false);
        assert_eq!(target, Path::new("/tmp/out/api"));
    }

    #[test]
    fn clone_target_uses_namespace_for_multiple() {
        let project = test_project(1, "api");
        let target = clone_target_path(Path::new("/tmp/out"), &project, true);
        assert!(target.ends_with("vip/tools/api"));
    }
}
