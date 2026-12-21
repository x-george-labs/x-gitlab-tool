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

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    pub fn parse(s: &str) -> Option<Lang> {
        match s.to_ascii_lowercase().as_str() {
            "zh" => Some(Lang::Zh),
            "en" => Some(Lang::En),
            _ => None,
        }
    }

    /// Scan raw args for a `--lang`/`-L` override so help is localized too.
    fn from_args() -> Option<Lang> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            if let Some(value) = arg.strip_prefix("--lang=") {
                return Lang::parse(value);
            }
            if let Some(value) = arg.strip_prefix("-L=") {
                return Lang::parse(value);
            }
            if arg == "--lang" || arg == "-L" {
                if let Some(value) = iter.next() {
                    return Lang::parse(value);
                }
            }
        }
        None
    }

    fn from_env() -> Lang {
        for key in ["X_GITLAB_TOOL_LANG", "LANGUAGE", "LC_ALL", "LANG"] {
            if let Ok(value) = std::env::var(key) {
                if let Some(lang) = Lang::parse(&value) {
                    return lang;
                }
                if value.to_ascii_lowercase().contains("zh") {
                    return Lang::Zh;
                }
            }
        }
        Lang::En
    }
}

static LANG: AtomicU8 = AtomicU8::new(1);

pub fn current_lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == 0 {
        Lang::Zh
    } else {
        Lang::En
    }
}

pub fn set_lang(lang: Lang) {
    LANG.store(
        match lang {
            Lang::Zh => 0,
            Lang::En => 1,
        },
        Ordering::Relaxed,
    );
}

/// 初始化全局语言：`--lang`/`-L` 优先，其次环境变量，最后 en。
/// 必须在构建 clap Command 之前调用，保证帮助文本使用正确语言。
pub fn init() -> Lang {
    let lang = Lang::from_args().unwrap_or_else(Lang::from_env);
    set_lang(lang);
    lang
}

pub fn translate(key: &str) -> &'static str {
    let (zh, en) = match key {
        "about" => ("简易git工具", "Simple git tool"),
        "lang_help" => (
            "语言: zh(中文) 或 en(英文), 可选, 默认自动检测",
            "Language: zh (Chinese) or en (English), optional, default: auto-detect",
        ),
        "pull_about" => ("批量更新指定分支代码", "Batch update specified branch code"),
        "checkout_about" => ("批量切换分支", "Batch switch branches"),
        "init_about" => (
            "登录gitlab,拉取指定目录下的所有项目的指定分支",
            "Log in to GitLab and clone specified branches of all projects in a group",
        ),
        "directory_help" => (
            "指定项目文件夹的父文件夹(可选,默认当前文件夹)",
            "Parent folder of project folders (optional, default: current folder)",
        ),
        "branches_pull_help" => (
            "指定要更新的分支名称,多个分支用英文逗号分割(可选,默认master)",
            "Branch names to update, comma-separated (optional, default: master)",
        ),
        "branches_init_help" => (
            "克隆后要切换的分支名称,多个分支用英文逗号分割(可选,默认master)",
            "Branches to check out after cloning, comma-separated (optional, default: master)",
        ),
        "gitlab_base_help" => (
            "gitlab地址(未指定时读取环境变量或配置文件中的GITLAB_BASE_URL)",
            "GitLab base URL (falls back to GITLAB_BASE_URL env var or config file)",
        ),
        "gitlab_repo_group_help" => (
            "gitlab组ID(每次init时手动指定,不写入配置文件)",
            "GitLab group ID (specify manually for each init; not read from config)",
        ),
        "gitlab_access_token_help" => (
            "gitlab个人访问令牌(可选,未指定时读取环境变量或配置文件)",
            "GitLab personal access token (optional, falls back to env var or config file)",
        ),
        "clone_protocol_help" => (
            "克隆协议: ssh(默认) 或 http/https",
            "Clone protocol: ssh (default) or http/https",
        ),
        "exec_about" => (
            "批量执行原始 git 命令",
            "Run raw git commands across repositories",
        ),
        "exec_repo_help" => (
            "仓库相对路径，可重复指定（相对 -d 目录）",
            "Relative repo path; repeatable (relative to -d)",
        ),
        "exec_all_help" => (
            "对一级子目录中的所有 git 仓库执行",
            "Run in every git repository directly under the directory",
        ),
        "exec_args_help" => (
            "要传给 git 的参数，放在 -- 之后",
            "Arguments passed to git; must follow --",
        ),
        "exec_repo" => ("== 仓库: {}", "== Repo: {}"),
        "exec_summary" => ("完成: {} 成功, {} 失败", "Done: {} succeeded, {} failed"),
        "exec_no_repos" => ("没有找到可执行的 git 仓库", "No git repositories found"),
        "env_file_help" => (
            "配置文件路径(默认 ~/.x-gitlab-tool-env)",
            "Config file path (default: ~/.x-gitlab-tool-env)",
        ),
        "profile_help" => (
            "配置分组名称(对应配置文件中的[分组名],多个分组时必填)",
            "Config profile name (matches [section] in the config file; required when multiple exist)",
        ),
        "init_gitlab" => ("初始化 GitLab: {}", "Initializing GitLab: {}"),
        "init_gitlab_group" => ("初始化 GitLab 组: {}", "Initializing GitLab group: {}"),
        "init_gitlab_token" => (
            "初始化 GitLab 访问令牌: {}",
            "Initializing GitLab access token: {}",
        ),
        "init_profile" => ("使用配置分组: {}", "Using config profile: {}"),
        "setting_git_identity" => (
            "设置仓库提交作者: {} <{}>",
            "Setting repo commit identity: {} <{}>",
        ),
        "request_url" => ("请求 URL: {}", "Request URL: {}"),
        "http_status" => ("HTTP 状态: {}", "HTTP status: {}"),
        "response_body" => ("响应内容: {}", "Response body: {}"),
        "cloning_repo" => ("拉取仓库: {}", "Cloning repo: {}"),
        "init_done" => ("所有仓库拉取完成！", "All repositories cloned!"),
        "updating_branches" => ("更新分支: {}", "Updating branches: {}"),
        "updating_directory" => ("更新目录: {}", "Updating directory: {}"),
        "checking_repo" => ("检查仓库: {}", "Checking repo: {}"),
        "not_git_repo" => ("仓库 {} 不是git仓库", "{} is not a git repository"),
        "branch_not_found" => (
            "仓库 {} 没有找到 {} 分支",
            "Repo {} does not have branch {}",
        ),
        "checking_branch" => ("检查分支: {}", "Checking branch: {}"),
        "running_git" => (
            "运行 git 命令: git {} in {}",
            "Running git command: git {} in {}",
        ),
        "git_done" => (
            "git {} 执行完成, 退出状态码: {}",
            "git {} finished, exit code: {}",
        ),
        "err_setting_missing" => (
            "未找到配置 {}: 命令行/环境变量未提供, 配置文件 {} 中也没有。可用分组: {} (多个分组时用 -p 指定)",
            "Missing {}: not provided via CLI/env vars or config file {}. Available profiles: {} (use -p when multiple exist)",
        ),
        "err_profile_not_found" => (
            "配置文件中不存在分组 [{}]: {}。可用分组: {}",
            "Profile [{}] not found in config file {}. Available profiles: {}",
        ),
        "no_profiles" => ("无", "none"),
        "err_env_file_read" => (
            "读取配置文件 {} 失败: {}",
            "Failed to read config file {}: {}",
        ),
        "err_empty_profile" => (
            "配置文件第 {} 行的分组名为空",
            "Empty profile name at config file line {}",
        ),
        "err_no_command" => (
            "请指定要执行的子命令: init、pull 或 checkout",
            "Please specify a subcommand: init, pull, or checkout",
        ),
        "err_directory" => (
            "请输入项目存储目录",
            "Please provide the project storage directory",
        ),
        "err_client" => (
            "初始化 HTTP 客户端失败: {}",
            "Failed to initialize the HTTP client: {}",
        ),
        "err_request" => (
            "请求 GitLab 失败: {}。请检查网络连接、GitLab 地址和代理设置。",
            "Failed to request GitLab: {}. Check your network, GitLab URL, and proxy settings.",
        ),
        "err_read_body" => (
            "读取 GitLab 响应失败: {}",
            "Failed to read the GitLab response: {}",
        ),
        "err_response_not_json" => (
            "GitLab 返回的内容不是有效 JSON (HTTP {}): {}。请确认地址和令牌是否正确。",
            "GitLab returned invalid JSON (HTTP {}): {}. Check the URL and access token.",
        ),
        "err_parse_projects" => (
            "GitLab 返回的项目列表格式不正确: {}",
            "The project list returned by GitLab has an invalid format: {}",
        ),
        "err_parse_groups" => (
            "GitLab 返回的分组格式不正确: {}",
            "The group returned by GitLab has an invalid format: {}",
        ),
        "err_gitlab_api" => (
            "GitLab 接口返回错误 (HTTP {}): {}。请检查访问令牌、组 ID 和 GitLab 地址。",
            "GitLab API error (HTTP {}): {}. Check the access token, group ID, and GitLab URL.",
        ),
        "err_invalid_value" => ("配置项 {} 的值无效: {}", "Invalid value for {}: {}"),
        "err_repo_not_found" => ("仓库路径不存在: {}", "Repo path not found: {}"),
        "err_not_git_repo" => ("路径不是 git 仓库: {}", "Path is not a git repository: {}"),
        "err_invalid_selection" => (
            "无效的仓库选择 \"{}\": 只允许 -d 目录下的相对路径，且不能包含 ..",
            "Invalid repo selection \"{}\": use a relative path under -d without ..",
        ),
        "err_empty_command" => (
            "请在 -- 之后提供要执行的 git 参数",
            "Provide git arguments after --",
        ),
        "err_invalid_request" => ("请求参数无效: {}", "Invalid request: {}"),
        "err_read_dir" => ("读取目录 {} 失败: {}", "Failed to read directory {}: {}"),
        "err_read_entry" => ("读取目录项失败: {}", "Failed to read a directory entry: {}"),
        "err_git_branch" => (
            "无法执行 git branch -a: {}。请确认已安装 git 并在 PATH 中。",
            "Failed to run git branch -a: {}. Make sure git is installed and on PATH.",
        ),
        "err_git_branch_status" => (
            "git branch -a 在 {} 执行失败: {}",
            "git branch -a failed in {}: {}",
        ),
        "err_run_git" => (
            "无法启动 git 命令: {}。请确认已安装 git 并在 PATH 中。",
            "Failed to start git: {}. Make sure git is installed and on PATH.",
        ),
        "err_wait_git" => (
            "等待 git 命令结束失败: {}",
            "Failed to wait for the git command: {}",
        ),
        "action_clone" => ("克隆", "Clone"),
        "action_pull" => ("拉取", "Pull"),
        "action_update" => ("更新", "Update"),
        "action_switch_branch" => ("切换分支", "Switch branch"),
        "action_execute_command" => ("执行指令", "Run command"),
        "action_set_commit_identity" => ("修改提交人", "Change committer"),
        "err_not_git_repo_short" => ("不是 git 仓库", "Not a git repository"),
        "err_target_dir_not_repo" => (
            "目标目录已存在且不是 git 仓库",
            "Target directory exists and is not a git repository",
        ),
        "err_no_default_branch" => ("项目没有默认分支", "Project has no default branch"),
        "err_switch_branch_failed" => ("切换分支失败", "Failed to switch branch"),
        "err_pull_failed" => ("拉取失败", "Pull failed"),
        "err_token_api_scope" => (
            "{}（Token 需要 api 读写权限）",
            "{} (the token needs api read/write scope)",
        ),
        _ => ("", ""),
    };
    match current_lang() {
        Lang::Zh => zh,
        Lang::En => en,
    }
}

pub fn tr_fmt(template: &str, args: &[String]) -> String {
    let mut out = template.to_string();
    for arg in args {
        out = out.replacen("{}", arg, 1);
    }
    out
}

#[macro_export]
macro_rules! tr {
    ($key:literal) => {
        $crate::i18n::translate($key).to_string()
    };
    ($key:literal, $($arg:expr),+ $(,)?) => {
        $crate::i18n::tr_fmt($crate::i18n::translate($key), &[$($arg.to_string()),+])
    };
}
