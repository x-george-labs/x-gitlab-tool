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

//! GitLab 树编排层：懒加载、分页、搜索与 group 递归取 project。

pub mod client;
pub mod model;
pub mod tree;

pub use model::{
    RemoteNode, RemoteNodeKind, append_unique_nodes, build_child_nodes, build_search_nodes,
    build_top_level_nodes,
};
pub use tree::{GitLabTree, REMOTE_PAGE_SIZE};
