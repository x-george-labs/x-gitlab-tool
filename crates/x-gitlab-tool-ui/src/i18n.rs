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

//! 界面国际化：中文 / English 运行时切换。

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    pub fn parse(value: &str) -> Option<Lang> {
        let normalized = value.trim().to_ascii_lowercase().replace('_', "-");
        if normalized == "zh"
            || normalized.starts_with("zh-")
            || normalized == "chinese"
            || normalized == "cn"
        {
            Some(Lang::Zh)
        } else if normalized == "en" || normalized.starts_with("en-") || normalized == "english" {
            Some(Lang::En)
        } else {
            None
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::En => "en",
        }
    }

    pub fn other(self) -> Lang {
        match self {
            Lang::Zh => Lang::En,
            Lang::En => Lang::Zh,
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Lang {
    if LANG.load(Ordering::Relaxed) == 1 {
        Lang::En
    } else {
        Lang::Zh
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
    let core_lang = match lang {
        Lang::Zh => x_gitlab_tool::i18n::Lang::Zh,
        Lang::En => x_gitlab_tool::i18n::Lang::En,
    };
    x_gitlab_tool::i18n::set_lang(core_lang);
}

pub fn toggle() -> Lang {
    let next = current().other();
    set_lang(next);
    next
}

fn from_env() -> Option<Lang> {
    for key in ["X_GITLAB_TOOL_LANG", "LANGUAGE", "LC_ALL", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            if let Some(lang) = Lang::parse(&value) {
                return Some(lang);
            }
            let lower = value.to_ascii_lowercase();
            if lower.contains("zh") {
                return Some(Lang::Zh);
            }
            if lower.starts_with("en") || lower.contains("english") {
                return Some(Lang::En);
            }
        }
    }
    None
}

/// 初始化界面语言：优先系统语言环境变量（`LANG`/`LC_ALL` 等），无法识别时默认中文。
pub fn init() -> Lang {
    let lang = from_env().unwrap_or(Lang::Zh);
    set_lang(lang);
    lang
}

pub fn tr(key: &str) -> &'static str {
    let (zh, en) = match key {
        // 输入框占位符
        "ph_target_dir" => ("本地目标目录", "Local target directory"),
        "ph_search_projects" => ("搜索项目", "Search projects"),
        "ph_webhook_secret" => ("Secret 令牌（可选）", "Secret token (optional)"),
        "ph_profile_name" => ("Profile 名称", "Profile name"),
        "ph_committer" => ("提交人", "Committer"),
        "ph_email" => ("邮箱", "Email"),
        "ph_committer_username" => ("提交人 username", "Committer username"),
        "ph_commit_email_optional" => ("提交邮箱（可选）", "Committer email (optional)"),
        "ph_console_search" => ("搜索日志，回车确认", "Search logs, press Enter"),

        // 应用与操作日志
        "err_configure_profile_first" => (
            "请先在 Profile 页配置账号",
            "Configure an account on the Profile page first",
        ),
        "log_scan_start" => ("开始扫描本地目录: {}", "Scanning local directory: {}"),
        "err_configure_profile" => ("请先配置 Profile", "Configure a Profile first"),
        "log_operation_start" => ("开始执行: {}", "Starting: {}"),
        "log_stopping_operation" => ("正在停止操作…", "Stopping operation…"),
        "action_fork" => ("fork到新仓库", "Fork to new repository"),
        "action_clone_to_local" => ("拉取到本地", "Clone to local"),
        "action_set_webhook" => ("设置Webhook", "Set webhook"),
        "action_update" => ("更新", "Update"),
        "action_switch_branch" => ("切换分支", "Switch branch"),
        "action_set_commit_identity" => ("修改提交人", "Change committer"),
        "action_custom_command" => ("自定义指令", "Custom command"),

        // 状态栏与本地扫描日志
        "label_no_local_dir" => ("未选择本地目录", "No local directory selected"),
        "log_save_dir_history_failed" => (
            "保存历史目录失败: {}",
            "Failed to save directory history: {}",
        ),
        "log_delete_dir_history_failed" => (
            "删除历史目录失败: {}",
            "Failed to delete directory history: {}",
        ),
        "log_local_scan_found" => (
            "本地扫描完成：发现 {} 个 git 项目",
            "Local scan complete: found {} Git projects",
        ),
        "log_local_scan_empty" => (
            "本地扫描完成：未发现 git 项目",
            "Local scan complete: no Git projects found",
        ),
        "log_operation_summary" => (
            "操作完成: 成功 {} / 失败 {}",
            "Operation complete: {} succeeded / {} failed",
        ),
        "log_operation_stopped" => ("操作已停止", "Operation stopped"),
        "log_logs_exported" => ("已导出日志到: {}", "Logs exported to: {}"),
        "log_export_logs_failed" => ("导出日志失败: {}", "Failed to export logs: {}"),

        // 本地仓库状态摘要
        "status_clean" => ("工作区干净", "Working tree clean"),
        "status_conflicts" => ("冲突 {}", "Conflicts {}"),
        "status_ahead" => ("领先 {} 提交", "{} commits ahead"),
        "status_behind" => ("落后 {} 提交", "{} commits behind"),
        "status_staged" => ("暂存 {}", "Staged {}"),
        "status_modified" => ("修改 {}", "Modified {}"),
        "status_untracked" => ("未跟踪 {}", "Untracked {}"),

        // 进度事件输出
        "progress_request" => ("→ 请求 {}", "→ Request {}"),
        "progress_response" => ("响应: {}", "Response: {}"),
        "progress_clone" => ("克隆 {} <- {}", "Clone {} <- {}"),
        "progress_git_finished" => ("git 结束 (code {})", "git finished (code {})"),
        "progress_check" => ("检查 {}", "Check {}"),
        "progress_switch_branch" => ("切换分支 {}", "Switch branch {}"),
        "progress_configure_webhook" => ("配置 Webhook: {}", "Configure webhook: {}"),
        "progress_skip_non_git" => ("跳过非 git 目录: {}", "Skipping non-git directory: {}"),
        "progress_branch_missing" => ("{} 缺少分支 {}", "{} is missing branch {}"),
        "progress_commit_identity" => ("提交身份: {} <{}>", "Commit identity: {} <{}>"),
        "progress_read_entry_failed" => {
            ("读取目录项失败: {}", "Failed to read directory entry: {}")
        }
        "progress_fork_ok" => ("✓ Fork 成功: {}", "✓ Fork succeeded: {}"),
        "progress_fork_failed" => ("✗ Fork 失败: {}", "✗ Fork failed: {}"),
        "progress_webhook_ok" => ("✓ Webhook 设置成功: {}", "✓ Webhook configured: {}"),
        "progress_webhook_failed" => (
            "✗ Webhook 设置失败: {} - {}",
            "✗ Webhook setup failed: {} - {}",
        ),
        "progress_failed" => ("失败", "failed"),
        "progress_item_ok" => ("✓ {}成功: {}{}", "✓ {} succeeded: {}{}"),
        "progress_item_failed" => ("✗ {}失败: {}{}{}", "✗ {} failed: {}{}{}"),
        "progress_git_op_failed" => ("git {} {} 失败: {}", "git {} {} failed: {}"),

        // 通用标签/徽标
        "badge_private" => ("私有", "Private"),
        "badge_internal" => ("内部", "Internal"),

        // 确认卡片
        "confirm_execute" => ("确认执行", "Execute"),
        "btn_cancel" => ("取消", "Cancel"),
        "confirm_custom_title" => ("确认执行自定义指令", "Confirm custom command"),
        "confirm_custom_desc" => (
            "该操作会直接执行命令，请确认参数与仓库范围。",
            "This will run the command directly. Confirm the arguments and target repositories.",
        ),
        "field_command" => ("命令", "Command"),
        "confirm_args" => ("参数: {}", "Arguments: {}"),
        "confirm_repos" => ("选中仓库 {} 个: {}", "Selected {} repositories: {}"),

        // 控制台
        "console_text_too_large" => (
            "文本过大（{}），将导出为 .txt 文件，请选择存储位置",
            "Text is too large ({}); it will be exported to a .txt file. Choose a save location.",
        ),
        "console_log_too_large" => (
            "控制台日志过大（{}），将导出为 .txt 文件，请选择存储位置",
            "Console log is too large ({}); it will be exported to a .txt file. Choose a save location.",
        ),
        "log_export_cancelled" => ("已取消导出日志", "Log export cancelled"),
        "console_err_select_export_path" => {
            ("选择导出路径失败: {}", "Failed to choose export path: {}")
        }
        "console_err_export_task_failed" => ("导出任务失败: {}", "Export task failed: {}"),
        "console_copy_tooltip_large" => (
            "日志较大，点击将导出为 .txt 文件",
            "Log is large; click to export as a .txt file",
        ),
        "console_copy_tooltip" => (
            "复制选中内容或全部日志（过大时自动导出 .txt）",
            "Copy selection or all logs (exports .txt when too large)",
        ),
        "console_prev_tooltip" => (
            "上一个匹配（Shift+Enter 或控制台内按 N）",
            "Previous match (Shift+Enter, or N in console)",
        ),
        "console_next_tooltip" => (
            "下一个匹配（Enter 或控制台内按 n）",
            "Next match (Enter, or n in console)",
        ),
        "console_wrap_on_tooltip" => (
            "自动折行已开启（点击切换为横向滚动）",
            "Word wrap is on (click to switch to horizontal scrolling)",
        ),
        "console_wrap_off_tooltip" => (
            "自动折行已关闭（点击开启自动折行）",
            "Word wrap is off (click to enable word wrap)",
        ),
        "console_copy" => ("复制", "Copy"),
        "console_clear" => ("清空", "Clear"),
        "console_wrap" => ("折行", "Wrap"),
        "console_status_live" => ("实时", "Live"),
        "console_status_stopping" => ("停止中", "Stopping"),
        "console_status_ready" => ("就绪", "Ready"),
        "console_title" => ("执行日志", "Execution log"),
        "console_empty_title" => ("暂无日志", "No logs yet"),
        "console_empty_subtitle" => (
            "执行操作后将在此显示实时输出",
            "Live output will appear here after an operation starts",
        ),

        // 操作面板
        "field_select_operation" => ("选择操作", "Operation"),
        "token_hint_api" => (
            "当前功能所需 Token 权限：api（读写）",
            "Required token scope: api (read/write)",
        ),
        "token_hint_clone" => (
            "当前功能所需 Token 权限：read_api + read_repository（HTTP/S 克隆时）",
            "Required token scope: read_api + read_repository (for HTTP/S clone)",
        ),
        "token_hint_local" => (
            "本地 git 操作，无需 GitLab API Token",
            "Local git operation; no GitLab API token needed",
        ),
        "webhook_events" => ("触发事件", "Trigger events"),
        "select_operation_a11y" => ("选择操作", "Select operation"),
        "op_choose_dir" => ("请选择目标目录", "Select a target directory"),
        "btn_browse" => ("选择", "Browse"),
        "prompt_select_target_dir" => ("选择目标目录", "Select target directory"),
        "err_select_dir_failed" => ("选择目录失败: {}", "Failed to select directory: {}"),
        "field_target_path" => ("目标地址", "Target path"),
        "field_target_directory" => ("目标地址", "Target directory"),
        "helper_target_dir" => (
            "支持绝对路径，目录不存在时自动创建",
            "Absolute path supported; created automatically if missing",
        ),
        "helper_target_group" => (
            "目标 group 路径，例如 group/subgroup",
            "Target group path, e.g. group/subgroup",
        ),
        "field_default_branch" => ("默认分支", "Default branch"),
        "helper_default_branch" => (
            "留空则使用项目默认分支",
            "Leave empty to use the project's default branch",
        ),
        "field_committer" => ("提交人", "Committer"),
        "field_email" => ("邮箱", "Email"),
        "field_webhook_url" => ("Webhook 地址", "Webhook URL"),
        "field_secret" => ("Secret", "Secret"),
        "helper_webhook_secret" => (
            "可选：用于验证请求的签名密钥",
            "Optional: secret used to verify request signatures",
        ),
        "webhook_ssl_verify" => ("启用 SSL 校验", "Enable SSL verification"),
        "field_branch" => ("分支", "Branch"),
        "helper_branches_multi" => (
            "支持多个分支，使用逗号分隔",
            "Multiple branches supported, separated by commas",
        ),
        "helper_git_user_name" => ("新的 git user.name", "New git user.name"),
        "field_commit_email" => ("提交邮箱", "Committer email"),
        "helper_commit_email_optional" => (
            "可选；留空则只修改提交人",
            "Optional; leave empty to change only the committer name",
        ),
        "helper_command" => ("例如：git status", "For example: git status"),
        "btn_stopping" => ("停止中", "Stopping"),
        "btn_stop" => ("停止", "Stop"),
        "btn_start" => ("开始执行", "Start"),
        "hint_running" => ("正在执行，点击停止可中断", "Running; click Stop to abort"),
        "hint_stopping" => ("正在停止…", "Stopping…"),
        "hint_selected" => ("已选择 {} 个可执行项目", "{} executable projects selected"),
        "hint_idle" => (
            "选择项目并填写必填项后可执行",
            "Select projects and fill in required fields to start",
        ),

        // Profile 管理
        "profiles_title" => ("Profile 管理", "Profile management"),
        "profiles_subtitle" => (
            "管理 GitLab 账号、访问 Token 与提交身份",
            "Manage GitLab accounts, access tokens, and commit identities",
        ),
        "btn_new_profile" => ("新增 Profile", "New Profile"),
        "btn_back" => ("返回", "Back"),
        "profiles_empty_title" => ("还没有 Profile", "No Profiles yet"),
        "profiles_empty_subtitle" => (
            "新增一个 GitLab 账号后即可浏览仓库",
            "Add a GitLab account to browse repositories",
        ),
        "profiles_list_title" => ("账号列表", "Accounts"),
        "profiles_edit_title" => ("编辑 Profile", "Edit Profile"),
        "field_name" => ("名称", "Name"),
        "field_repo" => ("仓库", "Repository"),
        "helper_profile_repo" => (
            "GitLab 站点地址，例如 https://gitlab.example.com",
            "GitLab site URL, e.g. https://gitlab.example.com",
        ),
        "field_auth_key" => ("AuthKey", "AuthKey"),
        "helper_profile_token" => (
            "Personal Access Token，需要 api / read_api 权限",
            "Personal Access Token with api / read_api scope",
        ),
        "btn_save_changes" => ("保存修改", "Save changes"),
        "profiles_token_note" => (
            "Token 仅保存在本地，不会上传到任何服务器",
            "The token is stored locally and never uploaded to any server",
        ),
        "field_clone_protocol" => ("克隆协议", "Clone protocol"),
        "badge_active" => ("当前", "Active"),
        "btn_confirm_delete" => ("确认删除", "Confirm delete"),
        "tooltip_edit" => ("编辑", "Edit"),
        "tooltip_delete" => ("删除", "Delete"),
        "err_profile_name_empty" => ("名称不能为空", "Name is empty"),
        "err_profile_repo_url_invalid" => (
            "仓库地址必须以 http:// 或 https:// 开头",
            "Repository URL must start with http:// or https://",
        ),
        "err_profile_auth_key_empty" => ("访问令牌不能为空", "Access token is empty"),
        "err_profile_commit_name_empty" => ("提交人不能为空", "Committer name is empty"),
        "err_profile_commit_email_invalid" => ("提交邮箱格式无效", "Committer email is invalid"),

        // 顶部工具栏
        "mode_local" => ("本地仓库", "Local repos"),
        "mode_remote" => ("远端仓库", "Remote repos"),
        "lang_tooltip_to_en" => ("切换到英文", "Switch to English"),
        "lang_tooltip_to_zh" => ("切换到中文", "Switch to Chinese"),

        // 树与列表
        "tree_title" => ("项目列表", "Projects"),
        "tree_no_repo_configured" => ("未配置仓库", "No repository configured"),
        "tree_refresh_remote" => ("刷新远端仓库列表", "Refresh remote repository list"),
        "tree_rescan_local" => ("重新扫描本地目录", "Rescan local directory"),
        "tree_selected_count" => ("已选择 {} 个项目", "{} projects selected"),
        "tree_total_count" => ("共 {} 项", "{} total"),
        "tree_loading" => ("加载中…", "Loading…"),
        "tree_loading_remote_list" => (
            "正在获取 GitLab 仓库列表",
            "Fetching GitLab repository list",
        ),
        "tree_loading_remote_search" => (
            "正在远端搜索分组与项目",
            "Searching groups and projects remotely",
        ),
        "tree_no_visible_repos" => ("没有可见仓库", "No visible repositories"),
        "tree_check_account" => (
            "切换视图或检查账号权限",
            "Switch view or check account permissions",
        ),
        "tree_no_match" => ("没有匹配的项目", "No matching projects"),
        "tree_try_other_keyword" => ("试试其他关键词", "Try a different keyword"),
        "tree_loading_more" => ("正在加载更多…", "Loading more…"),
        "tree_scroll_or_click_more" => (
            "向下滚动或点击加载更多",
            "Scroll down or click to load more",
        ),
        "tree_at_top" => ("已在最上层", "Already at top level"),
        "tree_top_level" => ("最上层", "Top level"),
        "tree_back_up" => ("返回上层", "Up one level"),
        "tree_load_more_children" => ("加载更多子项", "Load more items"),
        "tree_select_dir" => ("选择目录", "Select directory"),
        "tree_select_local_dir_a11y" => ("选择本地目录", "Select local directory"),
        "tree_delete_history_dir" => ("删除历史目录", "Delete directory from history"),
        "tree_no_history_dirs" => ("暂无历史目录", "No directory history"),
        "tree_open_new_dir" => ("打开新目录", "Open new directory"),
        "prompt_select_local_repo_dir" => ("选择本地仓库目录", "Select local repository directory"),
        "err_select_path_failed" => ("选择路径失败: {}", "Failed to select path: {}"),
        "tree_scanning" => ("扫描中…", "Scanning…"),
        "tree_scanning_local_repos" => (
            "正在查找本地 Git 仓库",
            "Looking for local Git repositories",
        ),
        "tree_no_git_projects" => ("未发现 Git 项目", "No Git projects found"),
        "tree_no_git_dir_found" => (
            "该目录下没有扫描到 .git",
            "No .git directories found under this folder",
        ),
        "tree_select_local_dir_title" => ("选择本地目录", "Select a local directory"),
        "tree_select_local_dir_subtitle" => (
            "选择一个包含 Git 仓库的目录开始",
            "Choose a folder containing Git repositories to start",
        ),
        "tree_commit_user_unset" => ("未设置", "Not set"),

        // 数据库与操作层错误
        "db_err_open" => ("打开数据库失败: {}", "Failed to open database: {}"),
        "db_err_migrate" => ("数据库升级失败: {}", "Failed to migrate database: {}"),
        "db_err_query" => ("数据库查询失败: {}", "Database query failed: {}"),
        "db_err_profile_not_found" => ("未找到 Profile", "Profile not found"),
        "db_err_profile_duplicate" => ("Profile 名称已存在", "Profile name already exists"),
        "db_err_invalid_profile" => ("无效的 Profile: {}", "Invalid profile: {}"),
        "db_err_io" => ("数据库路径错误: {}", "Database path error: {}"),
        "db_err_unknown_protocol" => ("未知的克隆协议: {}", "Unknown clone protocol: {}"),
        "db_err_local_dir_empty" => ("本地目录路径为空", "Local directory path is empty"),
        "db_err_no_home" => ("无法确定用户主目录", "Cannot determine home directory"),
        "op_err_invalid_request" => ("请求参数无效: {}", "Invalid request: {}"),
        "op_err_empty_command" => ("命令不能为空", "Command is empty"),
        "op_err_parse_command" => ("命令解析失败: {}", "Failed to parse command: {}"),
        "op_err_api" => ("GitLab 错误: {}", "GitLab error: {}"),
        "op_err_workflow" => ("工作流错误: {}", "Workflow error: {}"),
        "op_val_selection_empty" => ("未选择任何项目", "No projects selected"),
        "op_val_target_group_empty" => ("目标分组不能为空", "Target group is empty"),
        "op_val_target_dir_empty" => ("目标目录不能为空", "Target directory is empty"),
        "op_val_webhook_url_empty" => ("Webhook 地址不能为空", "Webhook URL is empty"),
        "op_val_repos_empty" => ("未选择任何仓库", "No repositories selected"),
        "op_val_branches_empty" => ("分支不能为空", "Branches are empty"),
        "op_val_branch_empty" => ("分支不能为空", "Branch is empty"),
        "op_val_commit_name_empty" => ("提交人不能为空", "Commit name is empty"),
        "op_val_commit_email_invalid" => ("提交邮箱格式无效", "Commit email is invalid"),
        "local_err_not_found" => ("路径不存在: {}", "Path not found: {}"),
        "local_err_not_dir" => ("不是目录: {}", "Not a directory: {}"),
        "local_err_read_dir" => ("读取目录失败 {}: {}", "Failed to read directory {}: {}"),

        _ => ("", ""),
    };
    match current() {
        Lang::Zh => zh,
        Lang::En => en,
    }
}

pub fn tr_fmt(key: &str, args: &[String]) -> String {
    let mut out = tr(key).to_string();
    for arg in args {
        out = out.replacen("{}", arg, 1);
    }
    out
}

#[macro_export]
macro_rules! tr {
    ($key:literal) => {
        $crate::i18n::tr($key).to_string()
    };
    ($key:literal, $($arg:expr),+ $(,)?) => {
        $crate::i18n::tr_fmt($key, &[$($arg.to_string()),+])
    };
}
