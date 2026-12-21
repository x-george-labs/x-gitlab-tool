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

//! `clone_projects` 业务编排：把选中项目拉取到本地目录，已存在则更新。

use std::fs;
use std::path::{Path, PathBuf};

use crate::config::{CloneProtocol, GitLabSettings};
use crate::service::api::Project;
use crate::service::git::{GitHttpAuth, GitIdentity, GitService, is_git_repo};
use crate::service::progress::{ProgressEvent, ProgressSink};

use super::WorkflowError;
use super::model::{CloneOutcome, CloneRequest, RepoFailure, clone_target_path};

pub fn clone_projects(
    settings: &GitLabSettings,
    request: CloneRequest,
    progress: &mut dyn ProgressSink,
) -> Result<CloneOutcome, WorkflowError> {
    if request.projects.is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "selection is empty".to_string(),
        });
    }
    if request.directory.as_os_str().is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "target directory is empty".to_string(),
        });
    }
    fs::create_dir_all(&request.directory).map_err(|source| WorkflowError::InvalidRequest {
        message: format!(
            "failed to create target directory {}: {source}",
            request.directory.display()
        ),
    })?;

    let git = GitService::new();
    let http_auth = matches!(settings.clone_protocol, CloneProtocol::Http)
        .then(|| GitHttpAuth::new(&settings.base_url, &settings.access_token));
    let multiple = request.projects.len() > 1;
    let mut outcome = CloneOutcome::default();

    for project in &request.projects {
        if progress.is_cancelled() {
            break;
        }
        let target = clone_target_path(&request.directory, project, multiple);
        let url = repo_url(settings, project);

        if target.exists() {
            if is_git_repo(&target) {
                update_existing(
                    &git,
                    &target,
                    project,
                    &request,
                    &url,
                    http_auth.as_ref(),
                    &mut outcome,
                    progress,
                );
            } else {
                let non_empty = fs::read_dir(&target)
                    .map(|mut entries| entries.next().is_some())
                    .unwrap_or(true);
                if non_empty {
                    emit_clone_result(
                        progress,
                        &project.path_with_namespace,
                        crate::i18n::translate("action_clone"),
                        false,
                        Some(crate::i18n::translate("err_target_dir_not_repo").to_string()),
                    );
                    outcome.failed.push(RepoFailure {
                        url,
                        code: None,
                        stderr: "target exists and is not a git repository".to_string(),
                    });
                } else {
                    clone_fresh(
                        &git,
                        &request.directory,
                        &target,
                        &project.path_with_namespace,
                        &url,
                        &request.identity,
                        http_auth.as_ref(),
                        &mut outcome,
                        progress,
                    );
                }
            }
        } else {
            clone_fresh(
                &git,
                &request.directory,
                &target,
                &project.path_with_namespace,
                &url,
                &request.identity,
                http_auth.as_ref(),
                &mut outcome,
                progress,
            );
        }
    }

    Ok(outcome)
}

fn repo_url(settings: &GitLabSettings, project: &Project) -> String {
    match settings.clone_protocol {
        CloneProtocol::Ssh => project.ssh_url_to_repo.clone(),
        CloneProtocol::Http => project.http_url_to_repo.clone(),
    }
}

fn emit_clone_result(
    progress: &mut dyn ProgressSink,
    project: &str,
    detail: &str,
    success: bool,
    error: Option<String>,
) {
    if progress.is_cancelled() {
        return;
    }
    progress.emit(ProgressEvent::ItemFinished {
        action: crate::i18n::translate("action_pull"),
        target: project.to_string(),
        detail: Some(detail.to_string()),
        success,
        error,
    });
}

fn first_error_line(stderr: &str) -> Option<String> {
    stderr
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .find(|line| {
            let lower = line.to_ascii_lowercase();
            lower.starts_with("fatal:") || lower.starts_with("error:")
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

#[allow(clippy::too_many_arguments)]
fn clone_fresh(
    git: &GitService,
    root: &Path,
    target: &Path,
    project_name: &str,
    url: &str,
    identity: &GitIdentity,
    http_auth: Option<&GitHttpAuth>,
    outcome: &mut CloneOutcome,
    progress: &mut dyn ProgressSink,
) {
    let parent: PathBuf = target
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| root.to_path_buf());
    if let Err(source) = fs::create_dir_all(&parent) {
        let err = format!("failed to create {}: {source}", parent.display());
        emit_clone_result(
            progress,
            project_name,
            crate::i18n::translate("action_clone"),
            false,
            Some(err.clone()),
        );
        outcome.failed.push(RepoFailure {
            url: url.to_string(),
            code: None,
            stderr: err,
        });
        return;
    }
    let dir_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("repo")
        .to_string();

    match git.clone_into(&parent, &dir_name, url, Some(identity), http_auth, progress) {
        Ok(result) if result.success => {
            let _ = git.set_config(target, "user.name", &identity.name, progress);
            let _ = git.set_config(target, "user.email", &identity.email, progress);
            emit_clone_result(
                progress,
                project_name,
                crate::i18n::translate("action_clone"),
                true,
                None,
            );
            outcome.cloned.push(target.to_path_buf());
        }
        Ok(result) => {
            emit_clone_result(
                progress,
                project_name,
                crate::i18n::translate("action_clone"),
                false,
                first_error_line(&result.stderr),
            );
            outcome.failed.push(RepoFailure {
                url: url.to_string(),
                code: result.code,
                stderr: result.stderr,
            });
        }
        Err(error) => {
            let err = error.to_string();
            emit_clone_result(
                progress,
                project_name,
                crate::i18n::translate("action_clone"),
                false,
                Some(err.clone()),
            );
            outcome.failed.push(RepoFailure {
                url: url.to_string(),
                code: None,
                stderr: err,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_existing(
    git: &GitService,
    target: &Path,
    project: &Project,
    request: &CloneRequest,
    url: &str,
    http_auth: Option<&GitHttpAuth>,
    outcome: &mut CloneOutcome,
    progress: &mut dyn ProgressSink,
) {
    let project_name = &project.path_with_namespace;
    let branch = request
        .branch
        .clone()
        .filter(|branch| !branch.trim().is_empty())
        .or_else(|| project.default_branch.clone());
    let Some(branch) = branch else {
        emit_clone_result(
            progress,
            project_name,
            crate::i18n::translate("action_update"),
            false,
            Some(crate::i18n::translate("err_no_default_branch").to_string()),
        );
        outcome.failed.push(RepoFailure {
            url: url.to_string(),
            code: None,
            stderr: "no default branch".to_string(),
        });
        return;
    };

    match git.fetch_auth(target, Some(&request.identity), http_auth, progress) {
        Ok(result) if result.success => {}
        Ok(result) => {
            emit_clone_result(
                progress,
                project_name,
                crate::i18n::translate("action_update"),
                false,
                first_error_line(&result.stderr),
            );
            outcome.failed.push(RepoFailure {
                url: url.to_string(),
                code: result.code,
                stderr: result.stderr,
            });
            return;
        }
        Err(error) => {
            let err = error.to_string();
            emit_clone_result(
                progress,
                project_name,
                crate::i18n::translate("action_update"),
                false,
                Some(err.clone()),
            );
            outcome.failed.push(RepoFailure {
                url: url.to_string(),
                code: None,
                stderr: err,
            });
            return;
        }
    }

    match git.checkout_with_identity(target, &branch, Some(&request.identity), progress) {
        Ok(result) if result.success => {}
        Ok(result) => {
            emit_clone_result(
                progress,
                project_name,
                crate::i18n::translate("action_update"),
                false,
                first_error_line(&result.stderr),
            );
            outcome.failed.push(RepoFailure {
                url: url.to_string(),
                code: result.code,
                stderr: result.stderr,
            });
            return;
        }
        Err(error) => {
            let err = error.to_string();
            emit_clone_result(
                progress,
                project_name,
                crate::i18n::translate("action_update"),
                false,
                Some(err.clone()),
            );
            outcome.failed.push(RepoFailure {
                url: url.to_string(),
                code: None,
                stderr: err,
            });
            return;
        }
    }

    match git.pull_with_identity_auth(
        target,
        "origin",
        &branch,
        Some(&request.identity),
        http_auth,
        progress,
    ) {
        Ok(result) if result.success => {
            emit_clone_result(
                progress,
                project_name,
                crate::i18n::translate("action_update"),
                true,
                None,
            );
            outcome.updated.push(target.to_path_buf());
        }
        Ok(result) => {
            emit_clone_result(
                progress,
                project_name,
                crate::i18n::translate("action_update"),
                false,
                first_error_line(&result.stderr),
            );
            outcome.failed.push(RepoFailure {
                url: url.to_string(),
                code: result.code,
                stderr: result.stderr,
            });
        }
        Err(error) => {
            let err = error.to_string();
            emit_clone_result(
                progress,
                project_name,
                crate::i18n::translate("action_update"),
                false,
                Some(err.clone()),
            );
            outcome.failed.push(RepoFailure {
                url: url.to_string(),
                code: None,
                stderr: err,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_selection() {
        let settings = GitLabSettings {
            base_url: "https://gitlab.example.com".to_string(),
            access_token: "token".to_string(),
            commit_user_name: None,
            commit_user_email: None,
            clone_protocol: CloneProtocol::Ssh,
        };
        let request = CloneRequest {
            projects: vec![],
            directory: std::env::temp_dir(),
            branch: None,
            identity: GitIdentity {
                name: "Alice".to_string(),
                email: "alice@example.com".to_string(),
            },
        };
        assert!(
            clone_projects(
                &settings,
                request,
                &mut crate::service::progress::NoopProgress
            )
            .is_err()
        );
    }
}
