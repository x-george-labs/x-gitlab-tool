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

//! `update` 业务编排：扫描目录中的 git 仓库，按分支列表执行 checkout/pull。

use std::fs;

use crate::service::git::{GitService, branch_lookup_name, is_git_repo};
use crate::service::progress::{Operation, ProgressEvent, ProgressSink};

use super::WorkflowError;
use super::model::{BranchOutcome, RepoOutcome, UpdateOutcome, UpdateRequest};

/// 扫描一级子目录并更新其中的 git 仓库。
///
/// 目录整体读取失败或 `git branch -a` 失败会返回 `Err`（对应旧 CLI 的 `fail`）；
/// 单个仓库的 checkout/pull 非零退出只记录到 outcome，不中断后续仓库。
pub fn update(
    request: UpdateRequest,
    progress: &mut dyn ProgressSink,
) -> Result<UpdateOutcome, WorkflowError> {
    let entries = fs::read_dir(&request.directory).map_err(|source| WorkflowError::ReadDir {
        path: request.directory.clone(),
        source,
    })?;

    let git = GitService::new();
    let mut outcome = UpdateOutcome::default();

    for entry in entries {
        if progress.is_cancelled() {
            break;
        }
        // 单个目录项读取失败不应中断整个批处理，提示后继续处理其他仓库。
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                progress.emit(ProgressEvent::EntryReadError {
                    message: error.to_string(),
                });
                continue;
            }
        };

        let path = entry.path();
        // 只处理一级子目录中的 git 仓库；其他目录/文件加入 skipped。
        if !path.is_dir() || !is_git_repo(&path) {
            progress.emit(ProgressEvent::NotGitRepo { path: path.clone() });
            outcome.skipped.push(path);
            continue;
        }

        progress.emit(ProgressEvent::RepoCheck { path: path.clone() });
        // list_branches 失败属于整体错误：无法判断分支是否存在，
        // 与旧 CLI 的 fail 行为一致，直接终止本次更新。
        let branches = git.list_branches(&path)?;
        let mut repo_outcome = RepoOutcome {
            path: path.clone(),
            branches: Vec::new(),
        };

        for branch in &request.branches {
            if progress.is_cancelled() {
                break;
            }
            // origin/ 前缀只用于“分支是否存在”的查找；
            // checkout/pull 仍传用户原始分支名，保持 origin/foo 的 detached-HEAD 行为。
            let lookup = branch_lookup_name(branch);
            if !branches.iter().any(|existing| existing.as_str() == lookup) {
                progress.emit(ProgressEvent::BranchMissing {
                    repo: path.clone(),
                    branch: branch.clone(),
                });
                continue;
            }

            progress.emit(ProgressEvent::BranchCheck {
                branch: branch.clone(),
            });
            // checkout/pull 的进程级错误已经通过 git_failure 事件反馈；
            // 这里转成 None 继续处理后续分支，不把单仓库失败升级为整体错误。
            let checkout = git.checkout(&path, branch, progress).ok();
            let pull = if request.pull {
                git.pull(&path, "origin", branch, progress).ok()
            } else {
                None
            };

            repo_outcome.branches.push(BranchOutcome {
                branch: branch.clone(),
                checkout,
                pull,
            });
        }

        outcome.repos.push(repo_outcome);
    }

    progress.emit(ProgressEvent::Done {
        operation: Operation::Update,
    });
    Ok(outcome)
}
