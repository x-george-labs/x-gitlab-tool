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

//! 操作请求模型与执行器：把 UI 选择转成核心 workflow 调用并汇总结果。

pub mod model;
pub mod runner;

pub use model::{OperationKind, OperationOutcome, OperationRequest};
pub use runner::OperationRunner;

/// 操作层错误。
#[derive(Debug, thiserror::Error)]
pub enum OperationError {
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    #[error("command is empty")]
    EmptyCommand,
    #[error("failed to parse command: {0}")]
    ParseCommand(String),
    #[error("GitLab error: {0}")]
    Api(String),
    #[error("workflow error: {0}")]
    Workflow(String),
}

/// 把用户输入解析成传给 git 的参数；不经过 shell。
///
/// 规则：用 `shell_words` 拆分；首个 token 为 `git` 时去掉；空列表报错。
pub fn parse_custom_command(input: &str) -> Result<Vec<String>, OperationError> {
    let mut tokens = shell_words::split(input)
        .map_err(|error| OperationError::ParseCommand(error.to_string()))?;
    if tokens.first().map(String::as_str) == Some("git") {
        tokens.remove(0);
    }
    if tokens.is_empty() {
        return Err(OperationError::EmptyCommand);
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_git_prefix_and_quotes() {
        assert_eq!(
            parse_custom_command(r#"git commit -m "a b""#).unwrap(),
            vec!["commit".to_string(), "-m".to_string(), "a b".to_string()]
        );
        assert_eq!(
            parse_custom_command("status --short").unwrap(),
            vec!["status".to_string(), "--short".to_string()]
        );
    }

    #[test]
    fn rejects_empty_command() {
        assert!(matches!(
            parse_custom_command("   "),
            Err(OperationError::EmptyCommand)
        ));
        assert!(matches!(
            parse_custom_command("git"),
            Err(OperationError::EmptyCommand)
        ));
    }

    #[test]
    fn shell_operators_are_plain_arguments() {
        assert_eq!(
            parse_custom_command("status && push").unwrap(),
            vec!["status".to_string(), "&&".to_string(), "push".to_string()]
        );
    }
}
