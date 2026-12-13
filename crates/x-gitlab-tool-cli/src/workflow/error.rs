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

//! workflow 层错误。
//!
//! 编排层只把服务层错误聚合起来，不负责本地化；视图层根据变体决定文案和退出码。

use std::path::PathBuf;

use crate::service::api::ApiError;
use crate::service::git::GitError;

#[derive(Debug, thiserror::Error)]
pub enum WorkflowError {
    #[error(transparent)]
    Api(#[from] ApiError),
    #[error(transparent)]
    Git(#[from] GitError),
    #[error("failed to read directory {path}: {source}")]
    ReadDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("repo path not found: {path}")]
    RepoNotFound { path: PathBuf },
    #[error("path is not a git repository: {path}")]
    NotGitRepo { path: PathBuf },
    #[error("invalid repo selection: {value}")]
    InvalidSelection { value: String },
    #[error("git command arguments are empty")]
    EmptyCommand,
    #[error("invalid request: {message}")]
    InvalidRequest { message: String },
}
