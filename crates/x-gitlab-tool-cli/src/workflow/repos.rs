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

//! 显式路径仓库操作：update / checkout / exec，顺序执行、单仓库失败继续。

use std::path::Path;

use crate::service::git::{GitCommandResult, GitError, GitService, is_git_repo};
use crate::service::progress::{GitOperation, ProgressEvent, ProgressSink};

use super::WorkflowError;
use super::model::{
    BranchOutcome, CheckoutOutcome, CheckoutRepoOutcome, CheckoutRequest, CommitIdentityFailure,
    ExecRepoOutcome, ExecReposOutcome, ExecReposRequest, RepoOutcome, SetCommitIdentityOutcome,
    SetCommitIdentityRequest, UpdateReposOutcome, UpdateReposRequest,
};

fn not_git_repo_error(operation: GitOperation, path: &Path) -> GitError {
    GitError::Spawn {
        operation,
        cwd: path.to_path_buf(),
        source: std::io::Error::new(std::io::ErrorKind::NotFound, "not a git repository"),
    }
}

fn requested_branches(branches: Vec<String>) -> Vec<String> {
    branches
        .into_iter()
        .filter(|branch| !branch.trim().is_empty())
        .collect()
}

fn summarize_stderr(stderr: &str) -> Option<String> {
    stderr
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .find(|line| {
            let lower = line.to_ascii_lowercase();
            lower.starts_with("fatal:")
                || lower.starts_with("error:")
                || lower.contains("conflict")
                || lower.contains("rejected")
        })
        .or_else(|| {
            stderr
                .lines()
                .rev()
                .map(str::trim)
                .find(|line| !line.is_empty())
        })
        .map(str::to_string)
}

fn emit_item_result(
    progress: &mut dyn ProgressSink,
    action: &'static str,
    target: &Path,
    detail: Option<String>,
    success: bool,
    error: Option<String>,
) {
    progress.emit(ProgressEvent::ItemFinished {
        action,
        target: target.display().to_string(),
        detail,
        success,
        error,
    });
}

/// 对每个仓库依次切换并拉取给定分支；非 git 仓库记为失败但继续。
pub fn update_repos(
    request: UpdateReposRequest,
    progress: &mut dyn ProgressSink,
) -> Result<UpdateReposOutcome, WorkflowError> {
    let UpdateReposRequest {
        repos,
        branches,
        identity,
        http_auth,
    } = request;
    if repos.is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "repositories are empty".to_string(),
        });
    }
    let branches = requested_branches(branches);
    if branches.is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "branches are empty".to_string(),
        });
    }

    let git = GitService::new();
    let mut outcome = UpdateReposOutcome::default();

    for repo in repos {
        if progress.is_cancelled() {
            break;
        }
        let mut repo_outcome = RepoOutcome {
            path: repo.clone(),
            branches: Vec::new(),
        };

        if !is_git_repo(&repo) {
            for branch in &branches {
                let err = format!("not a git repository: {}", repo.display());
                emit_item_result(
                    progress,
                    crate::i18n::translate("action_update"),
                    &repo,
                    Some(branch.clone()),
                    false,
                    Some(crate::i18n::translate("err_not_git_repo_short").to_string()),
                );
                repo_outcome.branches.push(BranchOutcome {
                    branch: branch.clone(),
                    checkout: Some(GitCommandResult {
                        success: false,
                        code: None,
                        stderr: err,
                    }),
                    pull: None,
                });
            }
            outcome.repos.push(repo_outcome);
            continue;
        }

        for branch in &branches {
            if progress.is_cancelled() {
                break;
            }
            // `*` 表示使用仓库的默认分支。
            let branch = if branch.trim() == "*" {
                match git.default_branch(&repo) {
                    Ok(name) => name,
                    Err(error) => {
                        let msg = error.to_string();
                        emit_item_result(
                            progress,
                            crate::i18n::translate("action_update"),
                            &repo,
                            Some("*".to_string()),
                            false,
                            Some(msg.clone()),
                        );
                        repo_outcome.branches.push(BranchOutcome {
                            branch: branch.clone(),
                            checkout: Some(GitCommandResult {
                                success: false,
                                code: None,
                                stderr: msg,
                            }),
                            pull: None,
                        });
                        continue;
                    }
                }
            } else {
                branch.clone()
            };
            let checkout_res =
                git.checkout_with_identity(&repo, &branch, identity.as_ref(), progress);
            let pull_res = git.pull_with_identity_auth(
                &repo,
                "origin",
                &branch,
                identity.as_ref(),
                http_auth.as_ref(),
                progress,
            );
            let checkout_ok = matches!(&checkout_res, Ok(res) if res.success);
            let pull_ok = matches!(&pull_res, Ok(res) if res.success);
            let success = checkout_ok && pull_ok;
            let error = if success {
                None
            } else if !checkout_ok {
                match &checkout_res {
                    Ok(res) => summarize_stderr(&res.stderr).or_else(|| {
                        Some(crate::i18n::translate("err_switch_branch_failed").to_string())
                    }),
                    Err(err) => Some(err.to_string()),
                }
            } else {
                match &pull_res {
                    Ok(res) => summarize_stderr(&res.stderr)
                        .or_else(|| Some(crate::i18n::translate("err_pull_failed").to_string())),
                    Err(err) => Some(err.to_string()),
                }
            };
            let checkout = checkout_res.ok();
            let pull = match pull_res {
                Ok(res) => Some(res),
                Err(err) => Some(GitCommandResult {
                    success: false,
                    code: None,
                    stderr: err.to_string(),
                }),
            };
            if !progress.is_cancelled() {
                emit_item_result(
                    progress,
                    crate::i18n::translate("action_update"),
                    &repo,
                    Some(branch.clone()),
                    success,
                    error,
                );
            }
            repo_outcome.branches.push(BranchOutcome {
                branch,
                checkout,
                pull,
            });
        }
        outcome.repos.push(repo_outcome);
    }

    Ok(outcome)
}

/// 对每个仓库切换分支；非 git 仓库记为失败但继续。
pub fn checkout_repos(
    request: CheckoutRequest,
    progress: &mut dyn ProgressSink,
) -> Result<CheckoutOutcome, WorkflowError> {
    let CheckoutRequest {
        repos,
        branch,
        identity,
    } = request;
    if repos.is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "repositories are empty".to_string(),
        });
    }
    if branch.trim().is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "branch is empty".to_string(),
        });
    }

    let git = GitService::new();
    let mut outcome = CheckoutOutcome::default();

    for repo in repos {
        if progress.is_cancelled() {
            break;
        }
        let (target_branch, result) = if is_git_repo(&repo) {
            let target = if branch.trim() == "*" {
                match git.default_branch(&repo) {
                    Ok(name) => name,
                    Err(error) => {
                        emit_item_result(
                            progress,
                            crate::i18n::translate("action_switch_branch"),
                            &repo,
                            Some("*".to_string()),
                            false,
                            Some(error.to_string()),
                        );
                        outcome.repos.push(CheckoutRepoOutcome {
                            path: repo,
                            result: Err(error),
                        });
                        continue;
                    }
                }
            } else {
                branch.clone()
            };
            let res = git.checkout_with_identity(&repo, &target, identity.as_ref(), progress);
            (target, res)
        } else {
            (
                branch.clone(),
                Err(not_git_repo_error(GitOperation::Checkout, &repo)),
            )
        };
        if !progress.is_cancelled() {
            match &result {
                Ok(res) if res.success => emit_item_result(
                    progress,
                    crate::i18n::translate("action_switch_branch"),
                    &repo,
                    Some(target_branch),
                    true,
                    None,
                ),
                Ok(res) => emit_item_result(
                    progress,
                    crate::i18n::translate("action_switch_branch"),
                    &repo,
                    Some(target_branch),
                    false,
                    summarize_stderr(&res.stderr),
                ),
                Err(err) => emit_item_result(
                    progress,
                    crate::i18n::translate("action_switch_branch"),
                    &repo,
                    Some(target_branch),
                    false,
                    Some(err.to_string()),
                ),
            }
        }
        outcome
            .repos
            .push(CheckoutRepoOutcome { path: repo, result });
    }

    Ok(outcome)
}

/// 对每个仓库执行原始 git 参数；非 git 仓库记为失败但继续。
pub fn exec_repos(
    request: ExecReposRequest,
    progress: &mut dyn ProgressSink,
) -> Result<ExecReposOutcome, WorkflowError> {
    if request.repos.is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "repositories are empty".to_string(),
        });
    }
    if request.args.is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "command is empty".to_string(),
        });
    }

    let git = GitService::new();
    let mut outcome = ExecReposOutcome::default();

    for repo in request.repos {
        if progress.is_cancelled() {
            break;
        }
        let result = if is_git_repo(&repo) {
            git.run_raw_with_identity(&repo, &request.args, request.identity.as_ref(), progress)
        } else {
            Err(not_git_repo_error(GitOperation::Exec, &repo))
        };
        if !progress.is_cancelled() {
            match &result {
                Ok(res) if res.success => {
                    emit_item_result(
                        progress,
                        crate::i18n::translate("action_execute_command"),
                        &repo,
                        None,
                        true,
                        None,
                    );
                }
                Ok(res) => {
                    emit_item_result(
                        progress,
                        crate::i18n::translate("action_execute_command"),
                        &repo,
                        None,
                        false,
                        summarize_stderr(&res.stderr),
                    );
                }
                Err(err) => {
                    emit_item_result(
                        progress,
                        crate::i18n::translate("action_execute_command"),
                        &repo,
                        None,
                        false,
                        Some(err.to_string()),
                    );
                }
            }
        }
        outcome.repos.push(ExecRepoOutcome { path: repo, result });
    }

    Ok(outcome)
}

/// 批量修改显式仓库的 `user.name` / `user.email`；单仓库失败继续。
pub fn set_commit_identities(
    request: SetCommitIdentityRequest,
    progress: &mut dyn ProgressSink,
) -> Result<SetCommitIdentityOutcome, WorkflowError> {
    if request.repos.is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "repositories are empty".to_string(),
        });
    }
    let name = request.name.trim().to_string();
    if name.is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "commit name is empty".to_string(),
        });
    }
    let email = request
        .email
        .as_deref()
        .map(str::trim)
        .filter(|email| !email.is_empty())
        .map(str::to_string);

    let git = GitService::new();
    let mut outcome = SetCommitIdentityOutcome::default();

    for repo in request.repos {
        if progress.is_cancelled() {
            break;
        }
        if !is_git_repo(&repo) {
            emit_item_result(
                progress,
                crate::i18n::translate("action_set_commit_identity"),
                &repo,
                None,
                false,
                Some(crate::i18n::translate("err_not_git_repo_short").to_string()),
            );
            outcome.failed.push(CommitIdentityFailure {
                path: repo,
                error: "not a git repository".to_string(),
            });
            continue;
        }

        match git.set_config(&repo, "user.name", &name, progress) {
            Ok(result) if result.success => {}
            Ok(result) => {
                let err = format!(
                    "git config user.name failed (code {:?}): {}",
                    result.code,
                    result.stderr.trim()
                );
                emit_item_result(
                    progress,
                    crate::i18n::translate("action_set_commit_identity"),
                    &repo,
                    None,
                    false,
                    Some(err.clone()),
                );
                outcome.failed.push(CommitIdentityFailure {
                    path: repo,
                    error: err,
                });
                continue;
            }
            Err(error) => {
                let err = error.to_string();
                emit_item_result(
                    progress,
                    crate::i18n::translate("action_set_commit_identity"),
                    &repo,
                    None,
                    false,
                    Some(err.clone()),
                );
                outcome.failed.push(CommitIdentityFailure {
                    path: repo,
                    error: err,
                });
                continue;
            }
        }

        if let Some(email) = &email {
            match git.set_config(&repo, "user.email", email, progress) {
                Ok(result) if result.success => {}
                Ok(result) => {
                    let err = format!(
                        "git config user.email failed (code {:?}): {}",
                        result.code,
                        result.stderr.trim()
                    );
                    emit_item_result(
                        progress,
                        crate::i18n::translate("action_set_commit_identity"),
                        &repo,
                        None,
                        false,
                        Some(err.clone()),
                    );
                    outcome.failed.push(CommitIdentityFailure {
                        path: repo,
                        error: err,
                    });
                    continue;
                }
                Err(error) => {
                    let err = error.to_string();
                    emit_item_result(
                        progress,
                        crate::i18n::translate("action_set_commit_identity"),
                        &repo,
                        None,
                        false,
                        Some(err.clone()),
                    );
                    outcome.failed.push(CommitIdentityFailure {
                        path: repo,
                        error: err,
                    });
                    continue;
                }
            }
        }

        if !progress.is_cancelled() {
            emit_item_result(
                progress,
                crate::i18n::translate("action_set_commit_identity"),
                &repo,
                None,
                true,
                None,
            );
        }
        outcome.updated.push(repo);
    }

    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::git::GitIdentity;
    use crate::service::progress::NoopProgress;

    fn identity() -> GitIdentity {
        GitIdentity {
            name: "Alice".to_string(),
            email: "alice@example.com".to_string(),
        }
    }

    #[test]
    fn rejects_empty_repositories() {
        let request = UpdateReposRequest {
            repos: vec![],
            branches: vec!["main".to_string()],
            identity: Some(identity()),
            http_auth: None,
        };
        assert!(update_repos(request, &mut NoopProgress).is_err());
    }

    #[test]
    fn rejects_empty_branches() {
        let request = UpdateReposRequest {
            repos: vec![std::path::PathBuf::from("/tmp/a")],
            branches: vec!["  ".to_string()],
            identity: Some(identity()),
            http_auth: None,
        };
        assert!(update_repos(request, &mut NoopProgress).is_err());
    }

    #[test]
    fn rejects_empty_exec_command() {
        let request = ExecReposRequest {
            repos: vec![std::path::PathBuf::from("/tmp/a")],
            args: vec![],
            identity: Some(identity()),
        };
        assert!(exec_repos(request, &mut NoopProgress).is_err());
    }

    #[test]
    fn rejects_empty_commit_identity_name() {
        let request = SetCommitIdentityRequest {
            repos: vec![std::path::PathBuf::from("/tmp/a")],
            name: "  ".to_string(),
            email: None,
        };
        assert!(set_commit_identities(request, &mut NoopProgress).is_err());
    }
}
