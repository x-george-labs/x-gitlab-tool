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

/// 远端列表每页懒加载条数（10~20 条区间，避免单次渲染过多节点造成卡顿）。
pub const REMOTE_PAGE_SIZE: u32 = 20;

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

    /// 按页加载根级 group（优先 `top_level_only=true`，每页 20 条）。
    pub async fn load_roots_page(
        &self,
        top_level_only: bool,
        search: Option<&str>,
        page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Group>, GitLabError> {
        let result = if top_level_only {
            self.client
                .list_top_level_groups(search, page, REMOTE_PAGE_SIZE, progress)
                .await
        } else {
            self.client
                .list_groups(search, page, REMOTE_PAGE_SIZE, progress)
                .await
        };
        result.map_err(GitLabError::Api)
    }

    /// 按页加载某 group 下的直接子 group（每页 20 条）。
    pub async fn load_subgroups_page(
        &self,
        group_id: u64,
        search: Option<&str>,
        page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Group>, GitLabError> {
        self.client
            .list_subgroups(group_id, search, page, REMOTE_PAGE_SIZE, progress)
            .await
            .map_err(GitLabError::Api)
    }

    /// 按页加载某 group 下的 project（可选择是否包含子分组，每页 20 条）。
    pub async fn load_group_projects_page(
        &self,
        group_id: u64,
        include_subgroups: bool,
        search: Option<&str>,
        page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Project>, GitLabError> {
        self.client
            .list_group_projects_page(
                group_id,
                include_subgroups,
                search,
                page,
                REMOTE_PAGE_SIZE,
                progress,
            )
            .await
            .map_err(GitLabError::Api)
    }

    /// 按页搜索当前账号有权限的全部项目（覆盖未加载的分组与个人项目，每页 20 条）。
    pub async fn search_projects_page(
        &self,
        search: &str,
        page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Project>, GitLabError> {
        self.client
            .list_projects(Some(search), page, REMOTE_PAGE_SIZE, progress)
            .await
            .map_err(GitLabError::Api)
    }

    pub async fn load_roots(
        &self,
        search: Option<&str>,
        page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Group>, GitLabError> {
        self.load_roots_page(true, search, page, progress).await
    }

    /// 分页拉取当前账号可见的全部 group（按 id 去重），用于准确识别最上层 group。
    pub async fn load_all_roots(
        &self,
        search: Option<&str>,
        progress: &mut dyn ProgressSink,
    ) -> Result<Vec<Group>, GitLabError> {
        let mut page = 1;
        let mut seen = HashSet::new();
        let mut groups = Vec::new();
        loop {
            let result = self
                .client
                .list_groups(search, page, 100, progress)
                .await
                .map_err(GitLabError::Api)?;
            for group in result.items {
                if seen.insert(group.id) {
                    groups.push(group);
                }
            }
            match result.next_page {
                Some(next) if next > page => page = next,
                _ => break,
            }
        }
        Ok(groups)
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
            .list_subgroups(group_id, search, page, 100, progress)
            .await
            .map_err(GitLabError::Api)?;
        let projects = self
            .client
            .list_group_projects_page(group_id, false, search, page, 100, progress)
            .await
            .map_err(GitLabError::Api)?;
        Ok(GroupChildren { groups, projects })
    }

    /// 分页拉取某 group 下的全部直接子 group 与直接 project（按 id 去重）。
    pub async fn load_all_children(
        &self,
        group_id: u64,
        search: Option<&str>,
        progress: &mut dyn ProgressSink,
    ) -> Result<(Vec<Group>, Vec<Project>), GitLabError> {
        let mut page = 1;
        let mut seen_groups = HashSet::new();
        let mut groups = Vec::new();
        loop {
            let result = self
                .client
                .list_subgroups(group_id, search, page, 100, progress)
                .await
                .map_err(GitLabError::Api)?;
            for group in result.items {
                if seen_groups.insert(group.id) {
                    groups.push(group);
                }
            }
            match result.next_page {
                Some(next) if next > page => page = next,
                _ => break,
            }
        }

        let mut page = 1;
        let mut seen_projects = HashSet::new();
        let mut projects = Vec::new();
        loop {
            let result = self
                .client
                .list_group_projects_page(group_id, false, search, page, 100, progress)
                .await
                .map_err(GitLabError::Api)?;
            for project in result.items {
                if seen_projects.insert(project.id) {
                    projects.push(project);
                }
            }
            match result.next_page {
                Some(next) if next > page => page = next,
                _ => break,
            }
        }

        Ok((groups, projects))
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
