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
#[derive(Debug)]
pub enum LocalError {
    NotFound {
        path: PathBuf,
    },
    NotDirectory {
        path: PathBuf,
    },
    ReadDir {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl std::fmt::Display for LocalError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LocalError::NotFound { path } => {
                write!(
                    formatter,
                    "{}",
                    crate::tr!("local_err_not_found", path.display())
                )
            }
            LocalError::NotDirectory { path } => {
                write!(
                    formatter,
                    "{}",
                    crate::tr!("local_err_not_dir", path.display())
                )
            }
            LocalError::ReadDir { path, source } => {
                write!(
                    formatter,
                    "{}",
                    crate::tr!("local_err_read_dir", path.display(), source)
                )
            }
        }
    }
}

impl std::error::Error for LocalError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LocalError::ReadDir { source, .. } => Some(source),
            LocalError::NotFound { .. } | LocalError::NotDirectory { .. } => None,
        }
    }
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
    let output = x_gitlab_tool::service::git::git_command()
        .args(["branch", "--show-current"])
        .current_dir(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

/// 本地 Git 仓库工作区与同步状态统计（由 `git status --porcelain=v1 --branch` 解析）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepoStatus {
    /// 领先远端分支的提交数（`↑`）。
    pub ahead: usize,
    /// 落后远端分支的提交数（`↓`）。
    pub behind: usize,
    /// 已暂存变更数（index 变更）。
    pub staged: usize,
    /// 工作区未暂存变更数（已跟踪文件的修改/删除）。
    pub modified: usize,
    /// 未跟踪文件/目录数（`??`）。
    pub untracked: usize,
    /// 合并冲突文件数（`UU`/`AA`/`DD`/`AU`/`UA`/`DU`/`UD`）。
    pub conflicts: usize,
}

impl RepoStatus {
    pub fn is_clean(&self) -> bool {
        self.ahead == 0
            && self.behind == 0
            && self.staged == 0
            && self.modified == 0
            && self.untracked == 0
            && self.conflicts == 0
    }

    /// 生成适合 Tooltip 展示的完整状态说明。
    pub fn tooltip_summary(&self) -> String {
        if self.is_clean() {
            return crate::tr!("status_clean");
        }
        let mut parts = Vec::new();
        if self.conflicts > 0 {
            parts.push(crate::tr!("status_conflicts", self.conflicts));
        }
        if self.ahead > 0 {
            parts.push(crate::tr!("status_ahead", self.ahead));
        }
        if self.behind > 0 {
            parts.push(crate::tr!("status_behind", self.behind));
        }
        if self.staged > 0 {
            parts.push(crate::tr!("status_staged", self.staged));
        }
        if self.modified > 0 {
            parts.push(crate::tr!("status_modified", self.modified));
        }
        if self.untracked > 0 {
            parts.push(crate::tr!("status_untracked", self.untracked));
        }
        parts.join(" · ")
    }
}

/// 从 `## branch...origin/branch [ahead 2, behind 1]` 行解析领先/落后提交数。
fn parse_branch_tracking(line: &str) -> (usize, usize) {
    let Some(start) = line.rfind('[') else {
        return (0, 0);
    };
    let Some(end) = line[start..].find(']') else {
        return (0, 0);
    };
    let inner = &line[start + 1..start + end];
    let mut ahead = 0;
    let mut behind = 0;
    for part in inner.split(',') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix("ahead ") {
            ahead = rest.trim().parse().unwrap_or(0);
        } else if let Some(rest) = part.strip_prefix("behind ") {
            behind = rest.trim().parse().unwrap_or(0);
        }
    }
    (ahead, behind)
}

/// 解析 `git status --porcelain=v1 --branch` 输出。
pub fn parse_porcelain_status(output: &str) -> RepoStatus {
    let mut status = RepoStatus::default();
    for line in output.lines() {
        if let Some(header) = line.strip_prefix("## ") {
            let (ahead, behind) = parse_branch_tracking(header);
            status.ahead = ahead;
            status.behind = behind;
            continue;
        }
        let bytes = line.as_bytes();
        if bytes.len() < 2 {
            continue;
        }
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        match (x, y) {
            ('?', '?') => status.untracked += 1,
            ('!', '!') => {}
            ('U', _) | (_, 'U') | ('A', 'A') | ('D', 'D') => status.conflicts += 1,
            _ => {
                if x != ' ' {
                    status.staged += 1;
                }
                if y != ' ' {
                    status.modified += 1;
                }
            }
        }
    }
    status
}

/// 读取仓库当前本地工作区状态（领先/落后/暂存/修改/未跟踪/冲突）。
pub fn repo_status(path: &Path) -> Option<RepoStatus> {
    let output = x_gitlab_tool::service::git::git_command()
        .args(["status", "--porcelain=v1", "--branch"])
        .current_dir(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Some(parse_porcelain_status(&text))
}

/// 读取仓库当前生效的 git user.name。
pub fn repo_commit_user(path: &Path) -> Option<String> {
    let output = x_gitlab_tool::service::git::git_command()
        .args(["config", "--get", "user.name"])
        .current_dir(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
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
    fn parses_porcelain_status_counts_and_conflicts() {
        let output = "\
## main...origin/main [ahead 2, behind 1]
M  staged_only.rs
 M modified_only.rs
MM staged_and_modified.rs
A  added.rs
 D deleted_worktree.rs
?? untracked.txt
UU conflict_both_modified.rs
AA conflict_both_added.rs
DD conflict_both_deleted.rs
AU conflict_added_by_us.rs
!! ignored.log
";
        let status = parse_porcelain_status(output);
        assert_eq!(
            status,
            RepoStatus {
                ahead: 2,
                behind: 1,
                staged: 3,
                modified: 3,
                untracked: 1,
                conflicts: 4,
            }
        );
        assert!(!status.is_clean());
        assert_eq!(
            status.tooltip_summary(),
            "冲突 4 · 领先 2 提交 · 落后 1 提交 · 暂存 3 · 修改 3 · 未跟踪 1"
        );
    }

    #[test]
    fn empty_porcelain_status_is_clean() {
        let status = parse_porcelain_status("## main...origin/main\n");
        assert!(status.is_clean());
        assert_eq!(status.tooltip_summary(), "工作区干净");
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
