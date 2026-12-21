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

//! 操作请求模型：`OperationKind` / `OperationRequest` / `OperationOutcome`。

use std::path::PathBuf;

use x_gitlab_tool::service::api::{Project, WebhookConfig};

use super::OperationError;

/// 操作类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    Fork,
    CloneToLocal,
    SetWebhook,
    Update,
    SwitchBranch,
    SetCommitIdentity,
    CustomCommand,
}

/// 一次操作的请求；只接收显式的项目或路径。
#[derive(Debug)]
pub enum OperationRequest {
    Fork {
        projects: Vec<Project>,
        target_group: String,
    },
    CloneToLocal {
        projects: Vec<Project>,
        target_directory: PathBuf,
        branch: Option<String>,
    },
    SetWebhook {
        projects: Vec<Project>,
        config: WebhookConfig,
    },
    Update {
        repos: Vec<PathBuf>,
        branches: Vec<String>,
    },
    SwitchBranch {
        repos: Vec<PathBuf>,
        branch: String,
    },
    SetCommitIdentity {
        repos: Vec<PathBuf>,
        name: String,
        email: Option<String>,
    },
    CustomCommand {
        repos: Vec<PathBuf>,
        args: Vec<String>,
        display: String,
    },
}

impl OperationRequest {
    pub fn kind(&self) -> OperationKind {
        match self {
            Self::Fork { .. } => OperationKind::Fork,
            Self::CloneToLocal { .. } => OperationKind::CloneToLocal,
            Self::SetWebhook { .. } => OperationKind::SetWebhook,
            Self::Update { .. } => OperationKind::Update,
            Self::SwitchBranch { .. } => OperationKind::SwitchBranch,
            Self::SetCommitIdentity { .. } => OperationKind::SetCommitIdentity,
            Self::CustomCommand { .. } => OperationKind::CustomCommand,
        }
    }
}

/// 操作结果汇总。
#[derive(Debug, Default, Clone, Copy)]
pub struct OperationOutcome {
    pub success: usize,
    pub failed: usize,
}

/// 校验请求；参数非法整体失败，不执行任何仓库。
pub fn validate_request(request: &OperationRequest) -> Result<(), OperationError> {
    match request {
        OperationRequest::Fork {
            projects,
            target_group,
        } => {
            if projects.is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_selection_empty"
                )));
            }
            if target_group.trim().is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_target_group_empty"
                )));
            }
        }
        OperationRequest::CloneToLocal {
            projects,
            target_directory,
            ..
        } => {
            if projects.is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_selection_empty"
                )));
            }
            if target_directory.as_os_str().is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_target_dir_empty"
                )));
            }
        }
        OperationRequest::SetWebhook { projects, config } => {
            if projects.is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_selection_empty"
                )));
            }
            if config.url.trim().is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_webhook_url_empty"
                )));
            }
        }
        OperationRequest::Update { repos, branches } => {
            if repos.is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_repos_empty"
                )));
            }
            if branches.iter().all(|branch| branch.trim().is_empty()) {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_branches_empty"
                )));
            }
        }
        OperationRequest::SwitchBranch { repos, branch } => {
            if repos.is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_repos_empty"
                )));
            }
            if branch.trim().is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_branch_empty"
                )));
            }
        }
        OperationRequest::SetCommitIdentity { repos, name, email } => {
            if repos.is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_repos_empty"
                )));
            }
            if name.trim().is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_commit_name_empty"
                )));
            }
            if let Some(email) = email
                && !email.trim().is_empty()
                && !email.contains('@')
            {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_commit_email_invalid"
                )));
            }
        }
        OperationRequest::CustomCommand { repos, args, .. } => {
            if repos.is_empty() {
                return Err(OperationError::InvalidRequest(crate::tr!(
                    "op_val_repos_empty"
                )));
            }
            if args.is_empty() {
                return Err(OperationError::EmptyCommand);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operations::parse_custom_command;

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
    fn rejects_clone_without_target_directory() {
        let request = OperationRequest::CloneToLocal {
            projects: vec![test_project(1, "api")],
            target_directory: PathBuf::new(),
            branch: None,
        };
        assert!(validate_request(&request).is_err());
    }

    #[test]
    fn rejects_empty_branch_for_update() {
        let request = OperationRequest::Update {
            repos: vec![PathBuf::from("/tmp/a")],
            branches: vec![" ".into()],
        };
        assert!(validate_request(&request).is_err());
    }

    #[test]
    fn custom_command_request_carries_parsed_args() {
        let args = parse_custom_command("git status --short").unwrap();
        assert_eq!(args, vec!["status".to_string(), "--short".to_string()]);
    }

    #[test]
    fn rejects_webhook_without_url() {
        let request = OperationRequest::SetWebhook {
            projects: vec![test_project(1, "api")],
            config: WebhookConfig {
                url: "  ".to_string(),
                token: None,
                push_events: true,
                tag_push_events: false,
                merge_requests_events: false,
                issues_events: false,
                note_events: false,
                pipeline_events: false,
                job_events: false,
                wiki_page_events: false,
                releases_events: false,
                enable_ssl_verification: true,
            },
        };
        assert!(validate_request(&request).is_err());
    }
}
