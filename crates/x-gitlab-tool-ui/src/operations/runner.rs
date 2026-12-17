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

//! 操作执行器：用 `spawn_blocking` 调用核心 workflow 并汇总成功/失败。

use x_gitlab_tool::config::{CloneProtocol, GitLabSettings};
use x_gitlab_tool::service::git::{GitHttpAuth, GitIdentity};
use x_gitlab_tool::workflow::{
    BranchOutcome, CheckoutOutcome, CheckoutRequest, CloneOutcome, CloneRequest, ExecReposOutcome,
    ExecReposRequest, ForkOutcome, ForkRequest, SetCommitIdentityOutcome, SetCommitIdentityRequest,
    SetWebhookRequest, UpdateReposOutcome, UpdateReposRequest, checkout_repos, clone_projects,
    exec_repos, fork, set_commit_identities, set_webhooks, update_repos,
};

use crate::db::Profile;
use crate::progress::ConsoleProgress;

use super::OperationError;
use super::model::{OperationOutcome, OperationRequest, validate_request};

/// 把选择转成核心 workflow 调用，返回成功/失败计数。
pub struct OperationRunner;

impl OperationRunner {
    pub async fn run(
        request: OperationRequest,
        profile: &Profile,
        clone_protocol: CloneProtocol,
        progress: ConsoleProgress,
    ) -> Result<OperationOutcome, OperationError> {
        validate_request(&request)?;

        let identity = GitIdentity {
            name: profile.commit_name.clone(),
            email: profile.commit_email.clone(),
        };
        let settings = GitLabSettings {
            base_url: profile.repo_url.clone(),
            access_token: profile.auth_key.clone(),
            commit_user_name: Some(profile.commit_name.clone()),
            commit_user_email: Some(profile.commit_email.clone()),
            clone_protocol,
        };

        match request {
            OperationRequest::Fork {
                projects,
                target_group,
            } => {
                let mut progress = progress;
                let outcome = fork(
                    &settings,
                    ForkRequest {
                        projects,
                        target_group,
                    },
                    &mut progress,
                )
                .await
                .map_err(workflow_error)?;
                Ok(count_fork(&outcome))
            }
            OperationRequest::CloneToLocal {
                projects,
                target_directory,
                branch,
            } => {
                let request = CloneRequest {
                    projects,
                    directory: target_directory,
                    branch,
                    identity,
                };
                let result = tokio::task::spawn_blocking(move || {
                    let mut progress = progress;
                    clone_projects(&settings, request, &mut progress)
                        .map(|outcome| count_clone(&outcome))
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(join_error)?;
                result.map_err(OperationError::Workflow)
            }
            OperationRequest::SetWebhook { projects, config } => {
                let mut progress = progress;
                let outcome = set_webhooks(
                    &settings,
                    SetWebhookRequest { projects, config },
                    &mut progress,
                )
                .await
                .map_err(workflow_error)?;
                Ok(OperationOutcome {
                    success: outcome.updated.len(),
                    failed: outcome.failed.len(),
                })
            }
            OperationRequest::Update { repos, branches } => {
                let request = UpdateReposRequest {
                    repos,
                    branches,
                    identity: None,
                    http_auth: Some(GitHttpAuth::new(&profile.repo_url, &profile.auth_key)),
                };
                let result = tokio::task::spawn_blocking(move || {
                    let mut progress = progress;
                    update_repos(request, &mut progress)
                        .map(|outcome| count_update(&outcome))
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(join_error)?;
                result.map_err(OperationError::Workflow)
            }
            OperationRequest::SwitchBranch { repos, branch } => {
                let request = CheckoutRequest {
                    repos,
                    branch,
                    identity: None,
                };
                let result = tokio::task::spawn_blocking(move || {
                    let mut progress = progress;
                    checkout_repos(request, &mut progress)
                        .map(|outcome| count_checkout(&outcome))
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(join_error)?;
                result.map_err(OperationError::Workflow)
            }
            OperationRequest::SetCommitIdentity { repos, name, email } => {
                let request = SetCommitIdentityRequest { repos, name, email };
                let result = tokio::task::spawn_blocking(move || {
                    let mut progress = progress;
                    set_commit_identities(request, &mut progress)
                        .map(|outcome| count_set_commit_identity(&outcome))
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(join_error)?;
                result.map_err(OperationError::Workflow)
            }
            OperationRequest::CustomCommand {
                repos,
                args,
                display: _,
            } => {
                let request = ExecReposRequest {
                    repos,
                    args,
                    identity: None,
                };
                let result = tokio::task::spawn_blocking(move || {
                    let mut progress = progress;
                    exec_repos(request, &mut progress)
                        .map(|outcome| count_exec(&outcome))
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(join_error)?;
                result.map_err(OperationError::Workflow)
            }
        }
    }
}

fn workflow_error(error: x_gitlab_tool::workflow::WorkflowError) -> OperationError {
    OperationError::Workflow(error.to_string())
}

fn join_error(error: tokio::task::JoinError) -> OperationError {
    OperationError::Workflow(format!("background task failed: {error}"))
}

fn count_fork(outcome: &ForkOutcome) -> OperationOutcome {
    OperationOutcome {
        success: outcome.forked.len(),
        failed: outcome.failed.len(),
    }
}

fn count_clone(outcome: &CloneOutcome) -> OperationOutcome {
    OperationOutcome {
        success: outcome.cloned.len() + outcome.updated.len(),
        failed: outcome.failed.len(),
    }
}

fn branch_success(outcome: &BranchOutcome) -> bool {
    let checkout_ok = outcome
        .checkout
        .as_ref()
        .map(|result| result.success)
        .unwrap_or(false);
    let pull_ok = outcome.pull.as_ref().map_or(true, |result| result.success);
    checkout_ok && pull_ok
}

fn count_update(outcome: &UpdateReposOutcome) -> OperationOutcome {
    let mut success = 0;
    let mut failed = 0;
    for repo in &outcome.repos {
        for branch in &repo.branches {
            if branch_success(branch) {
                success += 1;
            } else {
                failed += 1;
            }
        }
    }
    OperationOutcome { success, failed }
}

fn count_set_commit_identity(outcome: &SetCommitIdentityOutcome) -> OperationOutcome {
    OperationOutcome {
        success: outcome.updated.len(),
        failed: outcome.failed.len(),
    }
}

fn count_checkout(outcome: &CheckoutOutcome) -> OperationOutcome {
    let mut success = 0;
    let mut failed = 0;
    for repo in &outcome.repos {
        match &repo.result {
            Ok(result) if result.success => success += 1,
            _ => failed += 1,
        }
    }
    OperationOutcome { success, failed }
}

fn count_exec(outcome: &ExecReposOutcome) -> OperationOutcome {
    let mut success = 0;
    let mut failed = 0;
    for repo in &outcome.repos {
        match &repo.result {
            Ok(result) if result.success => success += 1,
            _ => failed += 1,
        }
    }
    OperationOutcome { success, failed }
}
