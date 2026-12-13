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
    pub expanded: bool,
    pub loading: bool,
    pub error: Option<String>,
}

/// 一个 group 的子节点（子 group + 直属 project）。
#[derive(Debug, Clone)]
pub struct GroupChildren {
    pub groups: Page<Group>,
    pub projects: Page<Project>,
}

/// 由 group 列表构造根节点层级（按 `parent_id` 组树、去重）。
pub fn build_root_nodes(groups: Vec<Group>) -> Vec<RemoteNode> {
    build_nodes(groups, Vec::new())
}

/// 由子 group 与 project 构造某 group 的子节点。
pub fn build_child_nodes(groups: Vec<Group>, projects: Vec<Project>) -> Vec<RemoteNode> {
    build_nodes(groups, projects)
}

fn build_nodes(groups: Vec<Group>, projects: Vec<Project>) -> Vec<RemoteNode> {
    let mut seen = HashSet::new();
    let mut map: HashMap<u64, Group> = HashMap::new();
    for group in groups {
        if seen.insert(group.id) {
            map.insert(group.id, group);
        }
    }

    let mut nodes = Vec::new();
    let mut roots: Vec<u64> = map
        .values()
        .filter(|group| match group.parent_id {
            Some(parent) => !map.contains_key(&parent),
            None => true,
        })
        .map(|group| group.id)
        .collect();
    roots.sort_by(|left, right| map[left].name.cmp(&map[right].name));

    for id in roots {
        let mut visiting = HashSet::new();
        if let Some(node) = build_group(id, &map, &mut visiting) {
            nodes.push(node);
        }
    }

    for project in projects {
        nodes.push(project_node(&project));
    }
    nodes.sort_by(|left, right| left.name.cmp(&right.name));
    nodes
}

fn build_group(
    id: u64,
    map: &HashMap<u64, Group>,
    visiting: &mut HashSet<u64>,
) -> Option<RemoteNode> {
    let group = map.get(&id)?;
    if !visiting.insert(id) {
        return Some(group_node(group));
    }

    let mut node = group_node(group);
    let mut children: Vec<Group> = map
        .values()
        .filter(|candidate| candidate.parent_id == Some(id))
        .cloned()
        .collect();
    children.sort_by(|left, right| left.name.cmp(&right.name));
    for child in children {
        if let Some(child_node) = build_group(child.id, map, visiting) {
            node.children.push(child_node);
        }
    }
    node.children_loaded = !node.children.is_empty();
    visiting.remove(&id);
    Some(node)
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

    #[test]
    fn builds_hierarchy_from_parent_ids() {
        let groups = vec![
            group(1, "vip", None),
            group(2, "tools", Some(1)),
            group(3, "other", None),
        ];
        let roots = build_root_nodes(groups);
        assert_eq!(roots.len(), 2);
        let vip = roots.iter().find(|node| node.name == "vip").unwrap();
        assert_eq!(vip.children.len(), 1);
        assert_eq!(vip.children[0].name, "tools");
    }

    #[test]
    fn dedupes_roots_and_children_by_id() {
        let groups = vec![group(1, "vip", None), group(1, "vip", None)];
        assert_eq!(build_root_nodes(groups).len(), 1);
    }
}
