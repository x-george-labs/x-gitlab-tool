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

//! GPUI 侧统一错误类型。

/// Profile 存储错误。
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("failed to open database: {0}")]
    Open(#[source] rusqlite::Error),
    #[error("failed to migrate database: {0}")]
    Migrate(#[source] rusqlite::Error),
    #[error("database query failed: {0}")]
    Query(#[source] rusqlite::Error),
    #[error("profile not found")]
    NotFound,
    #[error("profile name already exists")]
    DuplicateName,
    #[error("invalid profile: {0}")]
    Invalid(String),
    #[error("database path error: {0}")]
    Io(#[source] std::io::Error),
}
