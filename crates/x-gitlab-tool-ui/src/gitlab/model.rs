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

//! 远端树数据模型：`RemoteNode` / `RemoteNodeKind` / `GroupChildren`。

use std::collections::{HashMap, HashSet};

use x_gitlab_tool::service::api::{Group, Page, Project};

/// 远端节点种类。
#[derive(Debug, Clone)]
pub enum RemoteNodeKind {
    Group,
    Project(Project),
}

/// 远端 group/project 树节点。
#[derive(Debug, Clone)]
pub struct RemoteNode {
    pub id: String,
    pub name: String,
    pub web_url: String,
    pub kind: RemoteNodeKind,
    pub parent_id: Option<u64>,
    pub group: Option<Group>,
    pub children_loaded: bool,
    pub children: Vec<RemoteNode>,
    pub next_subgroup_page: Option<u32>,
    pub next_project_page: Option<u32>,
    pub expanded: bool,
    pub loading: bool,
    pub error: Option<String>,
}

impl RemoteNode {
    /// 该分组内联展开后是否还有下一页子分组或项目未加载。
    pub fn has_more_children(&self) -> bool {
        self.next_subgroup_page.is_some() || self.next_project_page.is_some()
    }
}

/// 一个 group 的子节点（子 group + 直属 project）。
#[derive(Debug, Clone)]
pub struct GroupChildren {
    pub groups: Page<Group>,
    pub projects: Page<Project>,
}

/// 由可见 group 列表构造最上层 group 节点（按 `parent_id` 过滤出最上层、去重，不预挂载子节点）。
///
/// 所有返回的 group 节点初始均为未展开、未加载状态，待用户点击展开按钮 `>` 时再按需加载子 group 与 project。
pub fn build_root_nodes(groups: Vec<Group>) -> Vec<RemoteNode> {
    build_top_level_nodes(groups, Vec::new())
}

/// 由可见 group 列表与个人根项目构造最上层节点列表（最上层 group 在前，个人项目在后）。
pub fn build_top_level_nodes(groups: Vec<Group>, personal_projects: Vec<Project>) -> Vec<RemoteNode> {
    build_flat_nodes(groups, personal_projects)
}

/// 由直接子 group 与直接 project 构造某 group 展开后的子节点（子 group 在前，project 在后）。
pub fn build_child_nodes(groups: Vec<Group>, projects: Vec<Project>) -> Vec<RemoteNode> {
    build_flat_nodes(groups, projects)
}

/// 由服务端搜索命中的 group 与 project 构造列表节点（保留所有命中分组，不按父子隐藏）。
pub fn build_search_nodes(groups: Vec<Group>, projects: Vec<Project>) -> Vec<RemoteNode> {
    let mut seen_groups = HashSet::new();
    let mut matched_groups: Vec<Group> = groups
        .into_iter()
        .filter(|group| seen_groups.insert(group.id))
        .collect();
    matched_groups.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });

    let mut nodes: Vec<RemoteNode> = matched_groups.iter().map(group_node).collect();

    let mut seen_projects = HashSet::new();
    let mut project_nodes: Vec<RemoteNode> = projects
        .into_iter()
        .filter(|project| seen_projects.insert(project.id))
        .map(|project| project_node(&project))
        .collect();
    project_nodes.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });

    nodes.extend(project_nodes);
    nodes
}

fn build_flat_nodes(groups: Vec<Group>, projects: Vec<Project>) -> Vec<RemoteNode> {
    let mut map: HashMap<u64, Group> = HashMap::new();
    for group in groups {
        map.entry(group.id).or_insert(group);
    }

    let mut top_groups: Vec<Group> = map
        .values()
        .filter(|group| match group.parent_id {
            Some(parent) => !map.contains_key(&parent),
            None => true,
        })
        .cloned()
        .collect();
    top_groups.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });

    let mut nodes: Vec<RemoteNode> = top_groups.iter().map(group_node).collect();

    let mut seen_projects = HashSet::new();
    let mut project_nodes: Vec<RemoteNode> = projects
        .into_iter()
        .filter(|project| seen_projects.insert(project.id))
        .map(|project| project_node(&project))
        .collect();
    project_nodes.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });

    nodes.extend(project_nodes);
    nodes
}

/// 按 `id` 去重后把新一页节点追加到已有列表末尾，保持已渲染项顺序稳定。
pub fn append_unique_nodes(existing: &mut Vec<RemoteNode>, incoming: Vec<RemoteNode>) {
    let mut seen: HashSet<String> = existing.iter().map(|node| node.id.clone()).collect();
    for node in incoming {
        if seen.insert(node.id.clone()) {
            existing.push(node);
        }
    }
}

fn group_node(group: &Group) -> RemoteNode {
    RemoteNode {
        id: format!("group:{}", group.id),
        name: group.name.clone(),
        web_url: group.web_url.clone(),
        kind: RemoteNodeKind::Group,
        parent_id: group.parent_id,
        group: Some(group.clone()),
        children_loaded: false,
        children: Vec::new(),
        next_subgroup_page: None,
        next_project_page: None,
        expanded: false,
        loading: false,
        error: None,
    }
}

fn project_node(project: &Project) -> RemoteNode {
    RemoteNode {
        id: format!("project:{}", project.id),
        name: project.name.clone(),
        web_url: project.web_url.clone(),
        kind: RemoteNodeKind::Project(project.clone()),
        parent_id: None,
        group: None,
        children_loaded: true,
        children: Vec::new(),
        next_subgroup_page: None,
        next_project_page: None,
        expanded: false,
        loading: false,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(id: u64, name: &str, parent_id: Option<u64>) -> Group {
        Group {
            id,
            name: name.to_string(),
            path: name.to_string(),
            full_path: format!("vip/{name}"),
            web_url: format!("https://g.example.com/vip/{name}"),
            parent_id,
        }
    }

    fn project(id: u64, name: &str) -> Project {
        Project {
            id,
            name: name.to_string(),
            description: None,
            path_with_namespace: format!("vip/{name}"),
            ssh_url_to_repo: format!("git@g.example.com:vip/{name}.git"),
            http_url_to_repo: format!("https://g.example.com/vip/{name}.git"),
            web_url: format!("https://g.example.com/vip/{name}"),
            default_branch: Some("main".to_string()),
            visibility: Some("private".to_string()),
            namespace: None,
        }
    }

    #[test]
    fn root_nodes_keep_only_top_level_groups_unloaded_and_collapsed() {
        let groups = vec![
            group(1, "vip", None),
            group(2, "tools", Some(1)),
            group(3, "other", None),
            group(4, "deep", Some(2)),
        ];
        let roots = build_root_nodes(groups);
        assert_eq!(roots.len(), 2);
        let names: Vec<&str> = roots.iter().map(|node| node.name.as_str()).collect();
        assert_eq!(names, vec!["other", "vip"]);
        for root in &roots {
            assert!(root.children.is_empty());
            assert!(!root.children_loaded);
            assert!(!root.expanded);
        }
    }

    #[test]
    fn subgroup_without_visible_parent_is_kept_as_top_level_root() {
        let groups = vec![
            group(20, "team", Some(10)),
            group(30, "subteam", Some(20)),
        ];
        let roots = build_root_nodes(groups);
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].name, "team");
        assert!(roots[0].children.is_empty());
        assert!(!roots[0].children_loaded);
    }

    #[test]
    fn child_nodes_place_subgroups_before_projects_and_leave_subgroups_unloaded() {
        let nodes = build_child_nodes(
            vec![group(2, "zeta", Some(1)), group(3, "alpha", Some(1))],
            vec![project(10, "app-b"), project(11, "app-a")],
        );
        let names: Vec<&str> = nodes.iter().map(|node| node.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "zeta", "app-a", "app-b"]);
        assert!(!nodes[0].children_loaded);
        assert!(!nodes[0].expanded);
        assert!(nodes[2].children_loaded);
    }

    #[test]
    fn search_nodes_keep_both_parent_and_matched_subgroup() {
        let nodes = build_search_nodes(
            vec![
                group(1, "pay-root", None),
                group(2, "pay-core", Some(1)),
            ],
            vec![project(10, "pay-api")],
        );
        let names: Vec<&str> = nodes.iter().map(|node| node.name.as_str()).collect();
        assert_eq!(names, vec!["pay-core", "pay-root", "pay-api"]);
        assert!(!nodes[0].children_loaded);
        assert!(!nodes[1].children_loaded);
    }

    #[test]
    fn dedupes_roots_and_children_by_id() {
        let groups = vec![group(1, "vip", None), group(1, "vip", None)];
        assert_eq!(build_root_nodes(groups).len(), 1);
    }
}
