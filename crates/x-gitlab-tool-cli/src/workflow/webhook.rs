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

//! `set_webhooks` 业务编排：批量给项目创建/更新 Webhook。

use crate::config::GitLabSettings;
use crate::service::api::{GitLabClient, Project, WebhookConfig};
use crate::service::progress::{ProgressEvent, ProgressSink};

use super::WorkflowError;
use super::model::dedupe_projects;

/// 批量设置 Webhook 的输入。
#[derive(Debug)]
pub struct SetWebhookRequest {
    pub projects: Vec<Project>,
    pub config: WebhookConfig,
}

/// 批量设置 Webhook 的结果。
#[derive(Debug, Default)]
pub struct SetWebhookOutcome {
    pub updated: Vec<Project>,
    pub failed: Vec<WebhookFailure>,
}

/// 单个项目设置失败。
#[derive(Debug)]
pub struct WebhookFailure {
    pub project: String,
    pub error: String,
}

/// 对每个项目按 Webhook URL upsert：已存在则更新，否则创建；单个失败继续。
pub async fn set_webhooks(
    settings: &GitLabSettings,
    request: SetWebhookRequest,
    progress: &mut dyn ProgressSink,
) -> Result<SetWebhookOutcome, WorkflowError> {
    if request.projects.is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "selection is empty".to_string(),
        });
    }
    if request.config.url.trim().is_empty() {
        return Err(WorkflowError::InvalidRequest {
            message: "webhook url is empty".to_string(),
        });
    }

    let client = GitLabClient::new(&settings.base_url, &settings.access_token)?;
    let mut outcome = SetWebhookOutcome::default();

    for project in dedupe_projects(request.projects) {
        if progress.is_cancelled() {
            break;
        }
        let display = project.path_with_namespace.clone();
        progress.emit(ProgressEvent::WebhookStarted {
            project: display.clone(),
        });
        let result = match client.list_project_hooks(project.id, progress).await {
            Ok(hooks) => {
                if let Some(hook) = hooks
                    .into_iter()
                    .find(|hook| hook.url == request.config.url)
                {
                    client
                        .update_project_hook(project.id, hook.id, &request.config, progress)
                        .await
                } else {
                    client
                        .create_project_hook(project.id, &request.config, progress)
                        .await
                }
            }
            Err(error) => Err(error),
        };

        match result {
            Ok(_) => {
                outcome.updated.push(project);
                progress.emit(ProgressEvent::WebhookFinished {
                    project: display,
                    success: true,
                    error: None,
                });
            }
            Err(error) => {
                let message = if matches!(
                    &error,
                    crate::service::api::ApiError::ApiMessage { status: 403, .. }
                ) {
                    crate::i18n::tr_fmt("err_token_api_scope", &[error.to_string()])
                } else {
                    error.to_string()
                };
                outcome.failed.push(WebhookFailure {
                    project: display.clone(),
                    error: message.clone(),
                });
                progress.emit(ProgressEvent::WebhookFinished {
                    project: display,
                    success: false,
                    error: Some(message),
                });
            }
        }
    }

    Ok(outcome)
}
