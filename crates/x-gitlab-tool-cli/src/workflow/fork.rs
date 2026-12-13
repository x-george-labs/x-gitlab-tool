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

//! `fork` 业务编排：校验目标 group，按项目去重后逐个 fork。

use crate::config::GitLabSettings;
use crate::service::api::GitLabClient;
use crate::service::progress::{Operation, ProgressEvent, ProgressSink};

use super::WorkflowError;
use super::model::{ForkFailure, ForkOutcome, ForkRequest, dedupe_projects};

/// 校验 fork 请求；空选择或空目标整体失败，不执行任何 fork。
pub fn validate_fork_request(request: &ForkRequest) -> Result<(), WorkflowError> {
    if request.projects.is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "selection is empty".to_string(),
        });
    }
    if request.target_group.trim().is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "target group is empty".to_string(),
        });
    }
    Ok(())
}

/// 把目标 group 的 URL 或 path 归一化为 group path（如 `vip/tools`）。
fn normalize_group_path(target: &str) -> String {
    let trimmed = target.trim();
    if let Ok(url) = reqwest::Url::parse(trimmed) {
        return url.path().trim_matches('/').to_string();
    }
    trimmed.trim_matches('/').to_string()
}

/// 执行 fork：先校验目标 group 存在，再顺序 fork，单个失败继续。
pub async fn fork(
    settings: &GitLabSettings,
    request: ForkRequest,
    progress: &mut dyn ProgressSink,
) -> Result<ForkOutcome, WorkflowError> {
    validate_fork_request(&request)?;

    let target_path = normalize_group_path(&request.target_group);
    if target_path.is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "target group is empty".to_string(),
        });
    }

    let client = GitLabClient::new(&settings.base_url, &settings.access_token)?;
    let group = client.get_group(&target_path, progress).await?;

    let mut outcome = ForkOutcome::default();
    for project in dedupe_projects(request.projects) {
        if progress.is_cancelled() {
            break;
        }
        let display = project.path_with_namespace.clone();
        progress.emit(ProgressEvent::ForkStarted {
            project: display.clone(),
            target: group.full_path.clone(),
        });

        match client
            .fork_project(project.id, &group.full_path, progress)
            .await
        {
            Ok(forked) => {
                outcome.forked.push(forked);
                progress.emit(ProgressEvent::ForkFinished {
                    project: display,
                    success: true,
                    code: None,
                });
            }
            Err(error) => {
                outcome.failed.push(ForkFailure {
                    project: display.clone(),
                    error: error.to_string(),
                });
                progress.emit(ProgressEvent::ForkFinished {
                    project: display,
                    success: false,
                    code: None,
                });
            }
        }
    }

    progress.emit(ProgressEvent::Done {
        operation: Operation::Fork,
    });
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::api::Project;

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
    fn rejects_empty_fork_selection() {
        let request = ForkRequest {
            projects: vec![],
            target_group: "vip/tools".into(),
        };
        let err = validate_fork_request(&request).unwrap_err();
        assert!(err.to_string().contains("selection"), "{err}");
    }

    #[test]
    fn rejects_empty_target_group() {
        let request = ForkRequest {
            projects: vec![test_project(1, "a")],
            target_group: "  ".into(),
        };
        assert!(validate_fork_request(&request).is_err());
    }

    #[test]
    fn normalizes_url_and_path_targets() {
        assert_eq!(
            normalize_group_path("https://gitlab.example.com/vip/tools"),
            "vip/tools"
        );
        assert_eq!(normalize_group_path("vip/tools/"), "vip/tools");
    }
}
