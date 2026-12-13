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

//! CLI 错误本地化：把核心层的结构化错误映射回现有的 `err_*` 文案。

use x_gitlab_tool::config::ConfigError;
use x_gitlab_tool::service::api::ApiError;
use x_gitlab_tool::service::git::GitError;
use x_gitlab_tool::service::progress::GitOperation;
use x_gitlab_tool::tr;
use x_gitlab_tool::workflow::WorkflowError;

use super::progress::errln;

/// 视图层需要展示的错误来源。
pub enum CliError {
    Config(ConfigError),
    Workflow(WorkflowError),
    /// exec 已有逐仓库输出和汇总，不再额外打印错误。
    ExecFailed,
}

impl From<ConfigError> for CliError {
    fn from(error: ConfigError) -> Self {
        Self::Config(error)
    }
}

impl From<WorkflowError> for CliError {
    fn from(error: WorkflowError) -> Self {
        Self::Workflow(error)
    }
}

impl CliError {
    /// 按现有 `err_*` key 打印，保证用户可见文案与旧版一致。
    pub fn report(&self) {
        let message = match self {
            Self::Config(error) => config_message(error),
            Self::Workflow(error) => workflow_message(error),
            // 汇总行已经由 run_exec 打印，这里只用于返回失败退出码。
            Self::ExecFailed => return,
        };
        errln!("❌ {}", message);
    }
}

fn config_message(error: &ConfigError) -> String {
    match error {
        ConfigError::Read { path, source } => {
            tr!("err_env_file_read", path.display(), source)
        }
        ConfigError::EmptyProfile { line } => tr!("err_empty_profile", line),
        ConfigError::ProfileNotFound {
            name,
            path,
            available,
        } => tr!(
            "err_profile_not_found",
            name,
            path.display(),
            available_text(available)
        ),
        ConfigError::MissingSetting {
            key,
            path,
            available,
        } => tr!(
            "err_setting_missing",
            key,
            path.display(),
            available_text(available)
        ),
        ConfigError::InvalidValue { key, value } => {
            tr!("err_invalid_value", key, value)
        }
    }
}

fn workflow_message(error: &WorkflowError) -> String {
    match error {
        WorkflowError::Api(error) => api_message(error),
        WorkflowError::Git(error) => git_message(error),
        WorkflowError::ReadDir { path, source } => {
            tr!("err_read_dir", path.display(), source)
        }
        WorkflowError::RepoNotFound { path } => tr!("err_repo_not_found", path.display()),
        WorkflowError::NotGitRepo { path } => tr!("err_not_git_repo", path.display()),
        WorkflowError::InvalidSelection { value } => tr!("err_invalid_selection", value),
        WorkflowError::EmptyCommand => tr!("err_empty_command"),
        WorkflowError::InvalidRequest { message } => tr!("err_invalid_request", message),
    }
}

fn api_message(error: &ApiError) -> String {
    match error {
        ApiError::ClientBuild(source) => tr!("err_client", source),
        ApiError::Request(source) => tr!("err_request", source),
        ApiError::ReadBody(source) => tr!("err_read_body", source),
        ApiError::InvalidJson { status, source, .. } => {
            tr!("err_response_not_json", status, source)
        }
        ApiError::ApiMessage { status, message } => {
            tr!("err_gitlab_api", status, message)
        }
        ApiError::ParseProjects(source) => tr!("err_parse_projects", source),
        ApiError::ParseGroups(source) | ApiError::ParseGroup(source) => {
            tr!("err_parse_groups", source)
        }
        ApiError::ParseProject(source) => tr!("err_parse_projects", source),
        ApiError::ParseWebhook(source) => tr!("err_parse_projects", source),
    }
}

fn git_message(error: &GitError) -> String {
    match error {
        GitError::Spawn {
            operation, source, ..
        } => {
            if *operation == GitOperation::ListBranches {
                tr!("err_git_branch", source)
            } else {
                tr!("err_run_git", source)
            }
        }
        GitError::NonZero {
            operation,
            cwd,
            stderr,
            ..
        } => {
            // list_branches 的失败是整体性错误；其他 git 命令的非零退出
            // 已在 service 层作为正常结果处理，这里仅作兜底。
            if *operation == GitOperation::ListBranches {
                tr!("err_git_branch_status", cwd.display(), stderr.trim())
            } else {
                tr!("err_run_git", stderr)
            }
        }
        GitError::Wait { source, .. } => tr!("err_wait_git", source),
    }
}

/// 配置文件里的可用分组列表；空列表使用本地化的“无”。
fn available_text(available: &[String]) -> String {
    if available.is_empty() {
        tr!("no_profiles")
    } else {
        available.join(", ")
    }
}
