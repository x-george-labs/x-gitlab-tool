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

use std::fmt;

/// Profile 存储错误。
#[derive(Debug)]
pub enum DbError {
    Open(rusqlite::Error),
    Migrate(rusqlite::Error),
    Query(rusqlite::Error),
    NotFound,
    DuplicateName,
    Invalid(String),
    Io(std::io::Error),
}

impl fmt::Display for DbError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbError::Open(error) => {
                write!(formatter, "{}", crate::tr!("db_err_open", error))
            }
            DbError::Migrate(error) => {
                write!(formatter, "{}", crate::tr!("db_err_migrate", error))
            }
            DbError::Query(error) => {
                write!(formatter, "{}", crate::tr!("db_err_query", error))
            }
            DbError::NotFound => write!(formatter, "{}", crate::tr!("db_err_profile_not_found")),
            DbError::DuplicateName => {
                write!(formatter, "{}", crate::tr!("db_err_profile_duplicate"))
            }
            DbError::Invalid(message) => {
                write!(
                    formatter,
                    "{}",
                    crate::tr!("db_err_invalid_profile", message)
                )
            }
            DbError::Io(error) => {
                write!(formatter, "{}", crate::tr!("db_err_io", error))
            }
        }
    }
}

impl std::error::Error for DbError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DbError::Open(error) | DbError::Migrate(error) | DbError::Query(error) => Some(error),
            DbError::Io(error) => Some(error),
            DbError::NotFound | DbError::DuplicateName | DbError::Invalid(_) => None,
        }
    }
}
