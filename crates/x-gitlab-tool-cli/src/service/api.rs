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

//! GitLab HTTP API 访问。
//!
//! 本模块只负责 API 调用与响应解析，不打印、不退出，也不依赖本地 git；
//! 进度通过 [`ProgressSink`] 交给视图层格式化。

use reqwest::Method;
use reqwest::header::HeaderMap;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::service::progress::{ProgressEvent, ProgressSink};

/// GitLab 项目的命名空间（用于区分个人项目与分组的项目）。
#[derive(Debug, Clone, Deserialize)]
pub struct Namespace {
    pub id: u64,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub kind: String,
}

/// GitLab 项目在创建/更新仓库时需要的字段。
///
/// 字段名与 GitLab API 的 JSON 保持一致；未知字段由 serde 忽略，
/// 避免 GitLab 升级新增字段时破坏解析。
#[derive(Debug, Clone, Deserialize)]
pub struct Project {
    pub id: u64,
    pub name: String,
    pub description: Option<String>,
    pub path_with_namespace: String,
    pub ssh_url_to_repo: String,
    pub http_url_to_repo: String,
    pub web_url: String,
    pub default_branch: Option<String>,
    /// `private` / `internal` / `public`，用于列表可见性徽章。
    #[serde(default)]
    pub visibility: Option<String>,
    /// `namespace.kind == "user"` 表示个人（不属于任何分组）的项目。
    #[serde(default)]
    pub namespace: Option<Namespace>,
}

/// GitLab 分组（group / subgroup）。
#[derive(Debug, Clone, Deserialize)]
pub struct Group {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub full_path: String,
    pub web_url: String,
    pub parent_id: Option<u64>,
}

/// 一页分页结果。
#[derive(Debug, Clone)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_page: Option<u32>,
    pub total_pages: Option<u32>,
}

/// Webhook 配置（`POST/PUT /projects/:id/hooks` 的请求体）。
#[derive(Debug, Clone, Serialize)]
pub struct WebhookConfig {
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    pub push_events: bool,
    pub tag_push_events: bool,
    pub merge_requests_events: bool,
    pub issues_events: bool,
    pub note_events: bool,
    pub pipeline_events: bool,
    pub job_events: bool,
    pub wiki_page_events: bool,
    pub releases_events: bool,
    pub enable_ssl_verification: bool,
}

/// 已存在的项目 Webhook（用于按 URL 匹配后更新）。
#[derive(Debug, Clone, Deserialize)]
pub struct ProjectHook {
    pub id: u64,
    pub url: String,
}

/// GitLab API 客户端。
pub struct GitLabClient {
    base_url: String,
    token: String,
    http: reqwest::Client,
}

impl GitLabClient {
    /// 创建客户端。`base_url` 与 `token` 在构造时保存，后续请求复用同一份值。
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Result<Self, ApiError> {
        // 显式构建客户端，把 TLS/代理等初始化失败转成带上下文的错误，
        // 而不是在第一次请求时才暴露。
        let http = reqwest::Client::builder()
            .build()
            .map_err(ApiError::ClientBuild)?;
        Ok(Self {
            base_url: base_url.into(),
            token: token.into(),
            http,
        })
    }

    /// 列出指定 GitLab 分组下的项目。
    ///
    /// 事件顺序与旧 CLI 输出保持一致：先请求地址，再 HTTP 状态，最后响应体。
    /// 令牌只放在请求头中，不会进入任何进度事件或错误文案。
    pub async fn list_group_projects(
        &self,
        group_id: &str,
        progress: &mut dyn ProgressSink,
    ) -> Result<Vec<Project>, ApiError> {
        let api_url = format!("{}/api/v4/groups/{}/projects", self.base_url, group_id);
        progress.emit(ProgressEvent::RequestStarted {
            url: api_url.clone(),
        });

        let response = self
            .http
            .get(&api_url)
            .header("PRIVATE-TOKEN", self.token.as_str())
            .send()
            .await
            .map_err(ApiError::Request)?;

        let status = response.status();
        progress.emit(ProgressEvent::HttpStatus {
            status: status.as_u16(),
        });

        let body = response.text().await.map_err(ApiError::ReadBody)?;
        progress.emit(ProgressEvent::ResponseBody { body: body.clone() });

        parse_projects_response(status.as_u16(), &body)
    }

    /// 列出租户可见的所有 group（可搜索、分页）。
    pub async fn list_groups(
        &self,
        search: Option<&str>,
        page: u32,
        per_page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Group>, ApiError> {
        let url = groups_url(&self.base_url, search, page, per_page);
        let (items, next_page, total_pages) = self
            .request(Method::GET, url, ApiError::ParseGroups, progress)
            .await?;
        Ok(Page {
            items,
            next_page,
            total_pages,
        })
    }

    /// 仅列出租户可见的最上层 group（`top_level_only=true`，支持按页懒加载）。
    pub async fn list_top_level_groups(
        &self,
        search: Option<&str>,
        page: u32,
        per_page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Group>, ApiError> {
        let url = top_level_groups_url(&self.base_url, search, page, per_page);
        let (items, next_page, total_pages) = self
            .request(Method::GET, url, ApiError::ParseGroups, progress)
            .await?;
        Ok(Page {
            items,
            next_page,
            total_pages,
        })
    }

    /// 列出某个 group 的子 group。
    pub async fn list_subgroups(
        &self,
        group_id: u64,
        search: Option<&str>,
        page: u32,
        per_page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Group>, ApiError> {
        let url = subgroups_url(&self.base_url, group_id, search, page, per_page);
        let (items, next_page, total_pages) = self
            .request(Method::GET, url, ApiError::ParseGroups, progress)
            .await?;
        Ok(Page {
            items,
            next_page,
            total_pages,
        })
    }

    /// 列出某个 group 下的项目（可选择包含子 group）。
    pub async fn list_group_projects_page(
        &self,
        group_id: u64,
        include_subgroups: bool,
        search: Option<&str>,
        page: u32,
        per_page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Project>, ApiError> {
        let url = projects_url(
            &self.base_url,
            group_id,
            include_subgroups,
            search,
            page,
            per_page,
        );
        let (items, next_page, total_pages) = self
            .request(Method::GET, url, ApiError::ParseProjects, progress)
            .await?;
        Ok(Page {
            items,
            next_page,
            total_pages,
        })
    }

    /// 列出当前账号可见/参与的项目（含个人命名空间项目），用于补全根级项目。
    pub async fn list_projects(
        &self,
        search: Option<&str>,
        page: u32,
        per_page: u32,
        progress: &mut dyn ProgressSink,
    ) -> Result<Page<Project>, ApiError> {
        let url = membership_projects_url(&self.base_url, search, page, per_page);
        let (items, next_page, total_pages) = self
            .request(Method::GET, url, ApiError::ParseProjects, progress)
            .await?;
        Ok(Page {
            items,
            next_page,
            total_pages,
        })
    }

    /// 按 group path（如 `vip/tools`）查询 group，用于校验 fork 目标。
    pub async fn get_group(
        &self,
        group_path: &str,
        progress: &mut dyn ProgressSink,
    ) -> Result<Group, ApiError> {
        let url = group_url(&self.base_url, group_path);
        let (group, _, _) = self
            .request(Method::GET, url, ApiError::ParseGroup, progress)
            .await?;
        Ok(group)
    }

    /// 把项目 fork 到目标 namespace，返回 fork 后的项目。
    pub async fn fork_project(
        &self,
        project_id: u64,
        namespace: &str,
        progress: &mut dyn ProgressSink,
    ) -> Result<Project, ApiError> {
        let url = fork_url(&self.base_url, project_id, namespace);
        let (project, _, _) = self
            .request(Method::POST, url, ApiError::ParseProject, progress)
            .await?;
        Ok(project)
    }

    /// 发请求、读分页头并解析 JSON；`on_parse` 决定解析失败映射到哪个错误变体。
    /// 列出项目已有的 Webhook。
    pub async fn list_project_hooks(
        &self,
        project_id: u64,
        progress: &mut dyn ProgressSink,
    ) -> Result<Vec<ProjectHook>, ApiError> {
        let url = project_hooks_url(&self.base_url, project_id);
        let (hooks, _, _) = self
            .request_with_body(
                Method::GET,
                url,
                None,
                false,
                ApiError::ParseWebhook,
                progress,
            )
            .await?;
        Ok(hooks)
    }

    /// 新建项目 Webhook。
    pub async fn create_project_hook(
        &self,
        project_id: u64,
        config: &WebhookConfig,
        progress: &mut dyn ProgressSink,
    ) -> Result<ProjectHook, ApiError> {
        let url = project_hooks_url(&self.base_url, project_id);
        let body = serde_json::to_value(config).map_err(ApiError::ParseWebhook)?;
        let (hook, _, _) = self
            .request_with_body(
                Method::POST,
                url,
                Some(body),
                false,
                ApiError::ParseWebhook,
                progress,
            )
            .await?;
        Ok(hook)
    }

    /// 更新项目 Webhook。
    pub async fn update_project_hook(
        &self,
        project_id: u64,
        hook_id: u64,
        config: &WebhookConfig,
        progress: &mut dyn ProgressSink,
    ) -> Result<ProjectHook, ApiError> {
        let url = project_hook_url(&self.base_url, project_id, hook_id);
        let body = serde_json::to_value(config).map_err(ApiError::ParseWebhook)?;
        let (hook, _, _) = self
            .request_with_body(
                Method::PUT,
                url,
                Some(body),
                false,
                ApiError::ParseWebhook,
                progress,
            )
            .await?;
        Ok(hook)
    }

    async fn request<T: DeserializeOwned>(
        &self,
        method: Method,
        url: String,
        on_parse: fn(serde_json::Error) -> ApiError,
        progress: &mut dyn ProgressSink,
    ) -> Result<(T, Option<u32>, Option<u32>), ApiError> {
        self.request_with_body(method, url, None, true, on_parse, progress)
            .await
    }

    async fn request_with_body<T: DeserializeOwned>(
        &self,
        method: Method,
        url: String,
        body: Option<Value>,
        log_body: bool,
        on_parse: fn(serde_json::Error) -> ApiError,
        progress: &mut dyn ProgressSink,
    ) -> Result<(T, Option<u32>, Option<u32>), ApiError> {
        progress.emit(ProgressEvent::RequestStarted { url: url.clone() });

        let mut builder = self
            .http
            .request(method, &url)
            .header("PRIVATE-TOKEN", self.token.as_str());
        if let Some(body) = &body {
            builder = builder.json(body);
        }
        let response = builder.send().await.map_err(ApiError::Request)?;

        let status = response.status();
        progress.emit(ProgressEvent::HttpStatus {
            status: status.as_u16(),
        });

        let headers = response.headers().clone();
        let body = response.text().await.map_err(ApiError::ReadBody)?;
        if log_body {
            progress.emit(ProgressEvent::ResponseBody { body: body.clone() });
        }

        let (next_page, total_pages) = parse_page_headers(&headers);

        if !status.is_success() {
            return Err(api_error_from_body(status.as_u16(), &body));
        }

        let value: T = serde_json::from_str(&body).map_err(on_parse)?;
        Ok((value, next_page, total_pages))
    }
}

/// 把 GitLab 错误响应（`message`/`error`）转成可读错误。
fn api_error_from_body(status: u16, body: &str) -> ApiError {
    if let Ok(value) = serde_json::from_str::<Value>(body)
        && let Some(error) = value.get("message").or_else(|| value.get("error"))
    {
        let message = error
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| error.to_string());
        return ApiError::ApiMessage { status, message };
    }
    ApiError::ApiMessage {
        status,
        message: body.to_string(),
    }
}

/// 解析分页响应头 `X-Next-Page` / `X-Total-Pages`；空字符串或 `0` 视为 `None`。
pub fn parse_page_headers(headers: &HeaderMap) -> (Option<u32>, Option<u32>) {
    fn parse(headers: &HeaderMap, name: &str) -> Option<u32> {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|page| *page != 0)
    }
    (
        parse(headers, "x-next-page"),
        parse(headers, "x-total-pages"),
    )
}

/// 解析分页 JSON 数组体。
pub fn parse_page_body<T: DeserializeOwned>(body: &str) -> Result<Vec<T>, serde_json::Error> {
    serde_json::from_str::<Vec<T>>(body)
}

fn api_url(base: &str, path: &str, query: &[(&str, String)]) -> String {
    let mut url = reqwest::Url::parse(&format!("{}/api/v4/{}", base.trim_end_matches('/'), path))
        .expect("base url was validated by GitLabClient::new");
    if !query.is_empty() {
        let mut pairs = url.query_pairs_mut();
        for (key, value) in query {
            pairs.append_pair(key, value);
        }
    }
    url.to_string()
}

pub fn groups_url(base: &str, search: Option<&str>, page: u32, per_page: u32) -> String {
    groups_url_with_scope(base, false, search, page, per_page)
}

pub fn top_level_groups_url(
    base: &str,
    search: Option<&str>,
    page: u32,
    per_page: u32,
) -> String {
    groups_url_with_scope(base, true, search, page, per_page)
}

fn groups_url_with_scope(
    base: &str,
    top_level_only: bool,
    search: Option<&str>,
    page: u32,
    per_page: u32,
) -> String {
    let mut query: Vec<(&str, String)> = vec![
        ("all_available", "true".to_string()),
        (
            "top_level_only",
            if top_level_only { "true" } else { "false" }.to_string(),
        ),
    ];
    if let Some(search) = search.filter(|value| !value.is_empty()) {
        query.push(("search", search.to_string()));
    }
    query.push(("page", page.to_string()));
    query.push(("per_page", per_page.to_string()));
    api_url(base, "groups", &query)
}

pub fn subgroups_url(
    base: &str,
    group_id: u64,
    search: Option<&str>,
    page: u32,
    per_page: u32,
) -> String {
    let mut query: Vec<(&str, String)> = vec![("all_available", "true".to_string())];
    if let Some(search) = search.filter(|value| !value.is_empty()) {
        query.push(("search", search.to_string()));
    }
    query.push(("page", page.to_string()));
    query.push(("per_page", per_page.to_string()));
    api_url(base, &format!("groups/{group_id}/subgroups"), &query)
}

pub fn projects_url(
    base: &str,
    group_id: u64,
    include_subgroups: bool,
    search: Option<&str>,
    page: u32,
    per_page: u32,
) -> String {
    let mut query: Vec<(&str, String)> = vec![(
        "include_subgroups",
        if include_subgroups { "true" } else { "false" }.to_string(),
    )];
    if let Some(search) = search.filter(|value| !value.is_empty()) {
        query.push(("search", search.to_string()));
    }
    query.push(("page", page.to_string()));
    query.push(("per_page", per_page.to_string()));
    api_url(base, &format!("groups/{group_id}/projects"), &query)
}

pub fn membership_projects_url(
    base: &str,
    search: Option<&str>,
    page: u32,
    per_page: u32,
) -> String {
    let mut query: Vec<(&str, String)> = vec![("membership", "true".to_string())];
    if let Some(search) = search.filter(|value| !value.is_empty()) {
        query.push(("search", search.to_string()));
    }
    query.push(("page", page.to_string()));
    query.push(("per_page", per_page.to_string()));
    api_url(base, "projects", &query)
}

pub fn project_hooks_url(base: &str, project_id: u64) -> String {
    api_url(base, &format!("projects/{project_id}/hooks"), &[])
}

pub fn project_hook_url(base: &str, project_id: u64, hook_id: u64) -> String {
    api_url(base, &format!("projects/{project_id}/hooks/{hook_id}"), &[])
}

pub fn group_url(base: &str, group_path: &str) -> String {
    let encoded = group_path.replace('/', "%2F");
    api_url(base, &format!("groups/{encoded}"), &[])
}

pub fn fork_url(base: &str, project_id: u64, namespace: &str) -> String {
    api_url(
        base,
        &format!("projects/{project_id}/fork"),
        &[("namespace", namespace.to_string())],
    )
}

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("failed to build HTTP client: {0}")]
    ClientBuild(#[source] reqwest::Error),
    #[error("request failed: {0}")]
    Request(#[source] reqwest::Error),
    #[error("failed to read response body: {0}")]
    ReadBody(#[source] reqwest::Error),
    #[error("invalid JSON (HTTP {status}): {source}; body: {body}")]
    InvalidJson {
        status: u16,
        body: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("GitLab API error (HTTP {status}): {message}")]
    ApiMessage { status: u16, message: String },
    #[error("invalid project list: {0}")]
    ParseProjects(#[source] serde_json::Error),
    #[error("invalid group list: {0}")]
    ParseGroups(#[source] serde_json::Error),
    #[error("invalid group: {0}")]
    ParseGroup(#[source] serde_json::Error),
    #[error("invalid project: {0}")]
    ParseProject(#[source] serde_json::Error),
    #[error("invalid webhook response: {0}")]
    ParseWebhook(#[source] serde_json::Error),
}

/// 解析 GitLab 项目列表响应。
///
/// 先按通用 JSON 解析，以便把 GitLab 的 `message`/`error` 错误响应
/// 转成可读的 [`ApiError::ApiMessage`]；否则再反序列化为项目列表。
pub fn parse_projects_response(status: u16, body: &str) -> Result<Vec<Project>, ApiError> {
    let value: Value = serde_json::from_str(body).map_err(|source| ApiError::InvalidJson {
        status,
        body: body.to_string(),
        source,
    })?;

    // GitLab 的常见错误响应形如 {"message": "401 Unauthorized"}，
    // 直接提取 message/error，避免只显示笼统的失败提示。
    if value.is_object()
        && let Some(error) = value.get("message").or_else(|| value.get("error"))
    {
        let message = error
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| error.to_string());
        return Err(ApiError::ApiMessage { status, message });
    }

    serde_json::from_value(value).map_err(ApiError::ParseProjects)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project_json() -> &'static str {
        r#"[{
            "id": 42,
            "name": "a",
            "description": "d",
            "path_with_namespace": "g/a",
            "ssh_url_to_repo": "git@h:g/a.git",
            "http_url_to_repo": "https://h/g/a.git",
            "web_url": "https://h/g/a",
            "default_branch": "main"
        }]"#
    }

    #[test]
    fn parses_project_list() {
        let projects = parse_projects_response(200, project_json()).unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].path_with_namespace, "g/a");
        assert_eq!(projects[0].id, 42);
    }

    #[test]
    fn surfaces_gitlab_message() {
        let err = parse_projects_response(401, r#"{"message":"401 Unauthorized"}"#).unwrap_err();
        assert!(matches!(err, ApiError::ApiMessage { status: 401, .. }));
    }

    #[test]
    fn rejects_non_json() {
        assert!(matches!(
            parse_projects_response(500, "oops"),
            Err(ApiError::InvalidJson { .. })
        ));
    }

    #[test]
    fn project_deserializes_gpui_fields() {
        let json = r#"{
            "id": 42,
            "name": "api",
            "description": "demo",
            "path_with_namespace": "vip/tools/api",
            "ssh_url_to_repo": "git@example.com:vip/tools/api.git",
            "http_url_to_repo": "https://example.com/vip/tools/api.git",
            "web_url": "https://example.com/vip/tools/api",
            "default_branch": "main"
        }"#;
        let project: Project = serde_json::from_str(json).unwrap();
        assert_eq!(project.id, 42);
        assert_eq!(project.web_url, "https://example.com/vip/tools/api");
        assert_eq!(project.default_branch.as_deref(), Some("main"));
    }

    #[test]
    fn project_allows_null_default_branch() {
        let json = r#"{
            "id": 1, "name": "empty", "description": null,
            "path_with_namespace": "g/empty",
            "ssh_url_to_repo": "git@example.com:g/empty.git",
            "http_url_to_repo": "https://example.com/g/empty.git",
            "web_url": "https://example.com/g/empty",
            "default_branch": null
        }"#;
        let project: Project = serde_json::from_str(json).unwrap();
        assert_eq!(project.default_branch, None);
    }

    #[test]
    fn parses_pagination_headers() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("x-next-page", "2".parse().unwrap());
        headers.insert("x-total-pages", "7".parse().unwrap());
        assert_eq!(parse_page_headers(&headers), (Some(2), Some(7)));
    }

    #[test]
    fn missing_or_invalid_pagination_headers_are_none() {
        let mut headers = reqwest::header::HeaderMap::new();
        assert_eq!(parse_page_headers(&headers), (None, None));
        headers.insert("x-next-page", "".parse().unwrap());
        headers.insert("x-total-pages", "abc".parse().unwrap());
        assert_eq!(parse_page_headers(&headers), (None, None));
        headers.insert("x-next-page", "0".parse().unwrap());
        headers.insert("x-total-pages", "0".parse().unwrap());
        assert_eq!(parse_page_headers(&headers), (None, None));
    }

    #[test]
    fn builds_group_and_project_urls() {
        assert_eq!(
            groups_url("https://g.example.com/", Some("vip tools"), 2, 50),
            "https://g.example.com/api/v4/groups?all_available=true&top_level_only=false&search=vip+tools&page=2&per_page=50"
        );
        assert_eq!(
            top_level_groups_url("https://g.example.com/", None, 1, 20),
            "https://g.example.com/api/v4/groups?all_available=true&top_level_only=true&page=1&per_page=20"
        );
        assert_eq!(
            subgroups_url("https://g.example.com", 7, None, 1, 50),
            "https://g.example.com/api/v4/groups/7/subgroups?all_available=true&page=1&per_page=50"
        );
        assert_eq!(
            projects_url("https://g.example.com", 7, true, None, 1, 100),
            "https://g.example.com/api/v4/groups/7/projects?include_subgroups=true&page=1&per_page=100"
        );
        assert_eq!(
            fork_url("https://g.example.com", 42, "vip/tools"),
            "https://g.example.com/api/v4/projects/42/fork?namespace=vip%2Ftools"
        );
        assert_eq!(
            group_url("https://g.example.com", "vip/tools"),
            "https://g.example.com/api/v4/groups/vip%2Ftools"
        );
        assert_eq!(
            project_hooks_url("https://g.example.com", 42),
            "https://g.example.com/api/v4/projects/42/hooks"
        );
        assert_eq!(
            project_hook_url("https://g.example.com", 42, 7),
            "https://g.example.com/api/v4/projects/42/hooks/7"
        );
    }

    #[test]
    fn parses_groups_page_from_json() {
        let body = r#"[{"id":7,"name":"tools","path":"tools","full_path":"vip/tools","web_url":"https://g.example.com/vip/tools","parent_id":3}]"#;
        let groups: Vec<Group> = parse_page_body(body).unwrap();
        assert_eq!(groups[0].full_path, "vip/tools");
        assert_eq!(groups[0].parent_id, Some(3));
    }
}
