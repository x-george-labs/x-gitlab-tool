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

//! 本地目录扫描与仓库识别（不跟随符号链接，最大深度 8）。

use std::path::{Path, PathBuf};

/// 最大递归深度，避免扫描失控。
pub const MAX_DEPTH: usize = 8;

const IGNORED_DIRS: &[&str] = &["target", "node_modules"];

/// 本地目录树节点。
#[derive(Debug, Clone)]
pub struct LocalNode {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub is_repo: bool,
    /// 当前所在分支（非 git 仓库或 detached 时为 `None`）。
    pub branch: Option<String>,
    pub children: Vec<LocalNode>,
}

/// 本地扫描错误。
#[derive(Debug, thiserror::Error)]
pub enum LocalError {
    #[error("path not found: {path:?}")]
    NotFound { path: PathBuf },
    #[error("not a directory: {path:?}")]
    NotDirectory { path: PathBuf },
    #[error("failed to read directory {path:?}: {source}")]
    ReadDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// 扫描根目录，返回以 `root` 为根的目录树。
pub fn scan_root(root: &Path) -> Result<LocalNode, LocalError> {
    let metadata = std::fs::symlink_metadata(root).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            LocalError::NotFound {
                path: root.to_path_buf(),
            }
        } else {
            LocalError::ReadDir {
                path: root.to_path_buf(),
                source,
            }
        }
    })?;
    if !metadata.is_dir() {
        // 根目录可能是符号链接/目录联接，跟随一次再判断。
        let followed_is_dir = std::fs::metadata(root)
            .map(|meta| meta.is_dir())
            .unwrap_or(false);
        if !followed_is_dir {
            return Err(LocalError::NotDirectory {
                path: root.to_path_buf(),
            });
        }
    }

    let name = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| root.display().to_string());

    let repo = is_repo(root);
    Ok(LocalNode {
        id: canonical_id(root),
        name,
        path: root.to_path_buf(),
        is_repo: repo,
        branch: if repo { current_branch(root) } else { None },
        children: scan_children(root, 0)?,
    })
}

fn scan_children(dir: &Path, depth: usize) -> Result<Vec<LocalNode>, LocalError> {
    if depth >= MAX_DEPTH {
        return Ok(Vec::new());
    }

    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(source) => {
            // 根目录不可读才整体失败；子目录不可读时跳过，避免因个别受保护目录导致整次扫描失败。
            if depth == 0 {
                return Err(LocalError::ReadDir {
                    path: dir.to_path_buf(),
                    source,
                });
            }
            return Ok(Vec::new());
        }
    };

    let mut nodes = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        let metadata = match std::fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(_) => continue,
        };
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || IGNORED_DIRS.contains(&name.as_str()) {
            continue;
        }

        let children = scan_children(&path, depth + 1).unwrap_or_default();
        let repo = is_repo(&path);
        nodes.push(LocalNode {
            id: canonical_id(&path),
            name,
            path: path.clone(),
            is_repo: repo,
            branch: if repo { current_branch(&path) } else { None },
            children,
        });
    }

    nodes.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(nodes)
}

/// 判断是否为 git 仓库：`.git` 可能是目录（普通仓库）或文件（worktree/submodule）。
fn is_repo(path: &Path) -> bool {
    path.join(".git").exists()
}

/// 读取仓库当前分支；detached HEAD 或失败时返回 `None`。
fn current_branch(path: &Path) -> Option<String> {
    let output = std::process::Command::new("git")
        .args(["branch", "--show-current"])
        .current_dir(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if name.is_empty() { None } else { Some(name) }
}

/// 读取仓库当前生效的 git user.name。
pub fn repo_commit_user(path: &Path) -> Option<String> {
    let output = std::process::Command::new("git")
        .args(["config", "--get", "user.name"])
        .current_dir(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if name.is_empty() { None } else { Some(name) }
}

fn canonical_id(path: &Path) -> String {
    std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

/// 只保留 git 仓库节点及其祖先目录；不含任何仓库的目录会被裁剪。
pub fn filter_repo_tree(node: LocalNode) -> Option<LocalNode> {
    let children: Vec<LocalNode> = node
        .children
        .into_iter()
        .filter_map(filter_repo_tree)
        .collect();
    if node.is_repo || !children.is_empty() {
        Some(LocalNode { children, ..node })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "x-gitlab-tool-local-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp root");
        path
    }

    fn cleanup(path: &Path) {
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn scans_repos_and_skips_ignored_dirs() {
        let root = temp_root("scan");
        std::fs::create_dir_all(root.join("api/.git")).unwrap();
        std::fs::create_dir_all(root.join("target/debug")).unwrap();
        std::fs::create_dir_all(root.join(".hidden")).unwrap();
        let tree = scan_root(&root).unwrap();
        let names: Vec<_> = tree
            .children
            .iter()
            .map(|node| node.name.as_str())
            .collect();
        assert_eq!(names, vec!["api"]);
        assert!(tree.children[0].is_repo);
        cleanup(&root);
    }

    #[test]
    fn filters_nested_git_projects() {
        let root = temp_root("nested");
        std::fs::create_dir_all(root.join("company/proj1/.git")).unwrap();
        std::fs::create_dir_all(root.join("company/proj2/.git")).unwrap();
        std::fs::create_dir_all(root.join("misc/notes")).unwrap();
        let tree = filter_repo_tree(scan_root(&root).unwrap()).expect("repos found");
        let company = tree
            .children
            .iter()
            .find(|node| node.name == "company")
            .expect("company group kept");
        let names: Vec<_> = company
            .children
            .iter()
            .map(|node| node.name.as_str())
            .collect();
        assert_eq!(names, vec!["proj1", "proj2"]);
        assert!(!tree.children.iter().any(|node| node.name == "misc"));
        cleanup(&root);
    }

    #[test]
    fn does_not_follow_symlinks() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let root = temp_root("symlink");
            let outside = temp_root("outside");
            std::fs::create_dir_all(outside.join("real/.git")).unwrap();
            symlink(&outside, root.join("link")).unwrap();
            let tree = scan_root(&root).unwrap();
            assert!(tree.children.is_empty());
            cleanup(&root);
            cleanup(&outside);
        }
    }
}
