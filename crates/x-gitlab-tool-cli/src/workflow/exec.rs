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

//! 批量执行原始 git 子命令。
//!
//! 该流程只负责选择仓库、逐个调用 `GitService::run_raw` 并汇总结果；
//! 不经过 shell，也不把用户参数拼成命令字符串。

use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::service::git::{GitService, is_git_repo};
use crate::service::progress::{ProgressEvent, ProgressSink};
use crate::workflow::error::WorkflowError;
use crate::workflow::model::{ExecOutcome, ExecRepoOutcome, ExecRequest, RepoSelection};

/// 执行批量 git 命令。
///
/// `-r` 指定的仓库会先全部校验，任一不存在或不是 git 仓库时直接返回错误，
/// 不执行任何命令；`--all` 只扫描一级子目录。单个仓库的 git 非零退出会
/// 记录在 `ExecOutcome` 中并继续执行后续仓库，是否失败由视图层汇总决定。
pub fn exec(
    request: ExecRequest,
    progress: &mut dyn ProgressSink,
) -> Result<ExecOutcome, WorkflowError> {
    if request.args.is_empty() {
        return Err(WorkflowError::EmptyCommand);
    }

    let ExecRequest {
        directory,
        selection,
        args,
    } = request;
    let mut outcome = ExecOutcome::default();

    let repos = match selection {
        RepoSelection::Names(names) => resolve_names(&directory, &names)?,
        RepoSelection::All => all_repos(&directory, progress, &mut outcome.skipped)?,
    };

    let git = GitService::new();
    for repo in repos {
        progress.emit(ProgressEvent::ExecRepoStarted { path: repo.clone() });
        let result = git.run_raw(&repo, &args, progress);
        let (success, code) = match &result {
            Ok(result) => (result.success, result.code),
            // 进程级失败（git 无法启动/等待）已由 run_raw 通知视图；
            // 这里仍记录为失败并继续后续仓库，最终由 CLI 汇总退出码。
            Err(_) => (false, None),
        };
        progress.emit(ProgressEvent::ExecRepoFinished {
            path: repo.clone(),
            success,
            code,
        });
        outcome.repos.push(ExecRepoOutcome { path: repo, result });
    }

    Ok(outcome)
}

/// 校验并解析 `-r` 指定的相对仓库路径。
///
/// 所有路径先验证再执行，避免“前几个仓库已执行、后面才发现选择非法”的
/// 半完成状态；重复路径按首次出现顺序保留。
fn resolve_names(directory: &Path, names: &[String]) -> Result<Vec<PathBuf>, WorkflowError> {
    let mut seen = HashSet::new();
    let mut paths = Vec::new();

    for name in names {
        let relative = validate_repo_name(name)?;
        if !seen.insert(relative.clone()) {
            continue;
        }

        let path = directory.join(&relative);
        if !path.exists() {
            return Err(WorkflowError::RepoNotFound { path });
        }
        if !is_git_repo(&path) {
            return Err(WorkflowError::NotGitRepo { path });
        }
        paths.push(path);
    }

    Ok(paths)
}

/// 扫描 `directory` 的一级子目录，返回其中所有 git 仓库。
///
/// 读取单个目录项失败只提示并跳过，不中断整个批量任务；非 git 目录会
/// 记录到 `skipped`，供未来视图层展示。
fn all_repos(
    directory: &Path,
    progress: &mut dyn ProgressSink,
    skipped: &mut Vec<PathBuf>,
) -> Result<Vec<PathBuf>, WorkflowError> {
    let entries = fs::read_dir(directory).map_err(|source| WorkflowError::ReadDir {
        path: directory.to_path_buf(),
        source,
    })?;

    let mut repos = Vec::new();
    for entry in entries {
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
        if is_git_repo(&path) {
            repos.push(path);
        } else {
            skipped.push(path);
        }
    }

    // 目录遍历顺序由文件系统决定；排序让批量输出稳定、便于脚本复现。
    repos.sort();
    Ok(repos)
}

/// 校验单个 `-r` 值：只允许相对路径，拒绝绝对路径、根前缀和 `..`。
///
/// 拒绝 `..` 是为了把批量操作限制在用户指定的 `-d` 目录内，避免误删或
/// 误操作父目录中的仓库。
pub(crate) fn validate_repo_name(name: &str) -> Result<PathBuf, WorkflowError> {
    let trimmed = name.trim();
    let path = Path::new(trimmed);
    let invalid = trimmed.is_empty()
        || path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        });

    if invalid {
        return Err(WorkflowError::InvalidSelection {
            value: name.to_string(),
        });
    }

    Ok(path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use crate::service::progress::NoopProgress;

    use super::*;

    static TEMP_DIR_SEQ: AtomicUsize = AtomicUsize::new(0);

    fn temp_root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "x-gitlab-tool-exec-{label}-{}-{}",
            std::process::id(),
            TEMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create test directory");
        root
    }

    /// 只创建 `.git` 标记，不初始化真实仓库；用于选择逻辑测试。
    fn make_repo(root: &Path, name: &str) -> PathBuf {
        let repo = root.join(name);
        fs::create_dir_all(repo.join(".git")).expect("create fake git repo");
        repo
    }

    #[test]
    fn rejects_parent_and_absolute_paths() {
        assert!(validate_repo_name("repo").is_ok());
        assert!(validate_repo_name("../repo").is_err());
        assert!(validate_repo_name("/tmp/repo").is_err());
        assert!(validate_repo_name("a/../../b").is_err());
    }

    #[test]
    fn resolve_names_dedupes_and_preserves_order() {
        let root = temp_root("dedupe");
        make_repo(&root, "a");
        make_repo(&root, "b");

        let paths = resolve_names(&root, &["b".to_string(), "a".to_string(), "b".to_string()])
            .expect("resolve names");

        assert_eq!(paths, vec![root.join("b"), root.join("a")]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn resolve_names_validates_every_path_before_returning() {
        let root = temp_root("validate-all");
        make_repo(&root, "valid");

        let error = resolve_names(&root, &["valid".to_string(), "missing".to_string()])
            .expect_err("missing path must fail");

        match error {
            WorkflowError::RepoNotFound { path } => {
                assert!(path.ends_with("missing"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn resolve_names_rejects_non_git_directory() {
        let root = temp_root("non-git");
        fs::create_dir_all(root.join("plain")).expect("create plain dir");

        let error = resolve_names(&root, &["plain".to_string()]).expect_err("non-git must fail");

        assert!(matches!(error, WorkflowError::NotGitRepo { .. }));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn all_repos_selects_only_direct_child_git_dirs() {
        let root = temp_root("all");
        let repo = make_repo(&root, "repo");
        fs::create_dir_all(root.join("plain")).expect("create plain dir");
        fs::write(root.join("file.txt"), b"x").expect("create file");

        let mut skipped = Vec::new();
        let mut progress = NoopProgress;
        let repos = all_repos(&root, &mut progress, &mut skipped).expect("scan repos");

        assert_eq!(repos, vec![repo]);
        assert!(skipped.contains(&root.join("plain")));
        assert!(skipped.contains(&root.join("file.txt")));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn exec_continues_after_per_repo_failure() {
        let root = temp_root("continue");
        make_repo(&root, "a");
        make_repo(&root, "b");

        let outcome = exec(
            ExecRequest {
                directory: root.clone(),
                selection: RepoSelection::Names(vec!["a".to_string(), "b".to_string()]),
                // 对没有真实仓库的 `.git` 目录执行 status，git 会返回非零；
                // 两个仓库都必须留下结果，证明循环没有在第一个失败处中断。
                args: vec!["status".to_string()],
            },
            &mut NoopProgress,
        )
        .expect("exec should aggregate per-repo failures");

        assert_eq!(outcome.repos.len(), 2);
        for repo in &outcome.repos {
            match &repo.result {
                Ok(result) => assert!(!result.success, "fake repo status must fail"),
                Err(_) => {} // 环境没有 git 时也允许，重点是两个仓库都被处理。
            }
        }
        let _ = fs::remove_dir_all(root);
    }
}
