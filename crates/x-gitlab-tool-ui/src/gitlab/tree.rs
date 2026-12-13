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

//! 远端树编排：根 group 加载、子节点懒加载、group 递归取 project。

use std::collections::HashSet;

use x_gitlab_tool::service::api::{GitLabClient, Group, Page, Project};
use x_gitlab_tool::service::progress::ProgressSink;

use crate::db::Profile;

use super::model::GroupChildren;

/// 远端树错误：包装核心 API 错误。
#[derive(Debug, thiserror::Error)]
pub enum GitLabError {
    #[error(transparent)]
    Api(#[from] x_gitlab_tool::service::api::ApiError),
}

/// 远端 GitLab 树编排器。
pub struct GitLabTree {
    client: GitLabClient,
}

impl GitLabTree {
    pub fn new(profile: &Profile) -> Result<Self, x_gitlab_tool::service::api::ApiError> {
        Ok(Self {
            client: GitLabClient::new(profile.repo_url.clone(), profile.auth_key.clone())?,
        })
    }

    pub async fn load_roots(
        &self,
        search: Option<&str>,
        page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Group>, GitLabError> {
        self.client
            .list_groups(search, page, 50, progress)
            .await
            .map_err(GitLabError::Api)
    }

    pub async fn load_children(
        &self,
        group_id: u64,
        search: Option<&str>,
        page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<GroupChildren, GitLabError> {
        let groups = self
            .client
            .list_subgroups(group_id, search, page, 50, progress)
            .await
            .map_err(GitLabError::Api)?;
        let projects = self
            .client
            .list_group_projects_page(group_id, false, search, page, 50, progress)
            .await
            .map_err(GitLabError::Api)?;
        Ok(GroupChildren { groups, projects })
    }

    /// 递归取 group 下全部 project（分页取完并按 id 去重）。
    pub async fn collect_group_projects(
        &self,
        group_id: u64,
        progress: &mut dyn ProgressSink,
    ) -> Result<Vec<Project>, GitLabError> {
        let mut page = 1;
        let mut seen = HashSet::new();
        let mut projects = Vec::new();
        loop {
            let result = self
                .client
                .list_group_projects_page(group_id, true, None, page, 100, progress)
                .await
                .map_err(GitLabError::Api)?;
            for project in result.items {
                if seen.insert(project.id) {
                    projects.push(project);
                }
            }
            match result.next_page {
                Some(next) => page = next,
                None => break,
            }
        }
        Ok(projects)
    }

    /// 列出不属于任何分组的个人项目（根级项目）。
    pub async fn load_personal_projects(
        &self,
        search: Option<&str>,
        page: u32,
        per_page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Project>, GitLabError> {
        let result = self
            .client
            .list_projects(search, page, per_page, progress)
            .await
            .map_err(GitLabError::Api)?;
        let items = result
            .items
            .into_iter()
            .filter(|project| {
                project
                    .namespace
                    .as_ref()
                    .is_some_and(|namespace| namespace.kind == "user")
            })
            .collect();
        Ok(Page {
            items,
            next_page: result.next_page,
            total_pages: result.total_pages,
        })
    }

    pub async fn resolve_target_group(
        &self,
        path: &str,
        progress: &mut dyn ProgressSink,
    ) -> Result<Group, GitLabError> {
        self.client
            .get_group(path, progress)
            .await
            .map_err(GitLabError::Api)
    }
}
