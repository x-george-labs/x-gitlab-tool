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

//! CLI 视图：唯一依赖 clap、唯一打印、唯一决定退出码的层。

mod args;
mod error;
mod progress;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::ArgMatches;
use x_gitlab_tool::config::{AppConfig, ConfigOptions, GitLabOverrides};
use x_gitlab_tool::i18n::init;
use x_gitlab_tool::tr;
use x_gitlab_tool::workflow::{self, ExecRequest, InitRequest, RepoSelection, UpdateRequest};

use args::build_cli;
use error::CliError;
use progress::{CliProgress, errln, outln};

/// CLI 入口：先初始化语言，再解析参数并分发子命令。
pub async fn run() -> ExitCode {
    let _ = init();
    let matches = build_cli().get_matches();

    let result = match matches.subcommand() {
        Some(("pull", sub_matches)) => run_update(sub_matches).await,
        Some(("checkout", sub_matches)) => run_update(sub_matches).await,
        Some(("init", sub_matches)) => run_init(sub_matches).await,
        Some(("exec", sub_matches)) => run_exec(sub_matches),
        _ => {
            // clap 的 subcommand_required 已保证不会走到这里；保留旧兜底文案。
            errln!("❌ {}", tr!("err_no_command"));
            return ExitCode::FAILURE;
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error.report();
            ExitCode::FAILURE
        }
    }
}

/// 执行 init：读取配置、打印连接信息，然后交给 workflow 编排。
async fn run_init(matches: &ArgMatches) -> Result<(), CliError> {
    // 配置只读取一次，后续所有键从同一份快照解析，避免文件运行中被修改
    // 导致不同配置项来自不同分组。
    let config = AppConfig::load(ConfigOptions {
        env_file: matches.get_one::<String>("env_file").map(PathBuf::from),
        profile: matches.get_one::<String>("profile").cloned(),
    })?;

    let settings = config.resolve_gitlab(GitLabOverrides {
        base_url: matches.get_one::<String>("gitlab_base").cloned(),
        access_token: matches.get_one::<String>("gitlab_access_token").cloned(),
        commit_user_name: env_non_empty("GITLAB_COMMIT_USER_NAME"),
        commit_user_email: env_non_empty("GITLAB_COMMIT_USER_EMAIL"),
        // clap 已通过 .env 把 GITLAB_CLONE_PROTOCOL 注入为参数值；未传时
        // 配置层继续按分组/共享配置解析，最终默认 SSH。
        clone_protocol: matches.get_one::<String>("clone_protocol").cloned(),
    })?;

    // clap 的 required 已保证组 ID 存在；保留空值兜底避免 panic。
    let group_id = matches
        .get_one::<String>("gitlab_repo_group")
        .cloned()
        .unwrap_or_default();
    let directory = matches
        .get_one::<String>("directory")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    // -b 支持逗号分隔多个分支，clap 已按分隔符拆成多个值。
    let branches: Vec<String> = matches
        .get_many::<String>("branches")
        .unwrap_or_default()
        .cloned()
        .collect();

    if let Some(profile) = config.profile() {
        outln!("{}", tr!("init_profile", profile));
    }
    outln!("{}", tr!("init_gitlab", settings.base_url));
    outln!("{}", tr!("init_gitlab_group", group_id));
    // 日志中只显示脱敏后的令牌，防止完整凭证进入终端记录或 CI 日志。
    outln!(
        "{}",
        tr!("init_gitlab_token", mask_token(&settings.access_token))
    );

    let mut progress = CliProgress::new();
    workflow::init(
        &settings,
        InitRequest {
            directory,
            branches,
            group_id,
        },
        &mut progress,
    )
    .await?;
    Ok(())
}

/// 执行 pull/checkout：两者都走 update，且都会执行 pull（保持旧行为）。
async fn run_update(matches: &ArgMatches) -> Result<(), CliError> {
    let directory = matches
        .get_one::<String>("directory")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let branches: Vec<String> = matches
        .get_many::<String>("branches")
        .unwrap_or_default()
        .cloned()
        .collect();

    outln!("{}", tr!("updating_branches", format!("{:?}", branches)));
    outln!("{}", tr!("updating_directory", directory.display()));

    let mut progress = CliProgress::new();
    workflow::update(
        UpdateRequest {
            directory,
            branches,
            // checkout 子命令在旧实现中同样会 pull，不能改成 false。
            pull: true,
        },
        &mut progress,
    )?;
    Ok(())
}

/// 执行批量原始 git 命令：选择仓库、逐个执行并汇总成功/失败。
fn run_exec(matches: &ArgMatches) -> Result<(), CliError> {
    let directory = matches
        .get_one::<String>("directory")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    // --all 与 -r 由 clap 的 ArgGroup/conflicts_with 保证互斥且必选其一。
    let selection = if matches.get_flag("all") {
        RepoSelection::All
    } else {
        RepoSelection::Names(
            matches
                .get_many::<String>("repo")
                .unwrap_or_default()
                .cloned()
                .collect(),
        )
    };

    // -- 后的参数由 clap 收集；工作流会再次拒绝空列表。
    let args: Vec<String> = matches
        .get_many::<String>("git_args")
        .unwrap_or_default()
        .cloned()
        .collect();

    let mut progress = CliProgress::new_exec();
    let outcome = workflow::exec(
        ExecRequest {
            directory,
            selection,
            args,
        },
        &mut progress,
    )?;

    let success = outcome
        .repos
        .iter()
        .filter(|repo| matches!(&repo.result, Ok(result) if result.success))
        .count();
    let failed = outcome.repos.len() - success;

    // --all 在空目录/没有 git 仓库时是正常结果，不打印 0/0 汇总。
    if matches.get_flag("all") && outcome.repos.is_empty() {
        outln!("{}", tr!("exec_no_repos"));
        return Ok(());
    }

    outln!("{}", tr!("exec_summary", success, failed));
    if failed > 0 {
        // 汇总已经打印；ExecFailed 只负责把退出码变成 1，不再重复报错。
        return Err(CliError::ExecFailed);
    }
    Ok(())
}

/// 读取可选环境变量；空值视为未设置。
fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// 令牌展示脱敏：只保留前 4 位和后 3 位，避免日志/终端记录完整凭证。
/// 长度不足 8 位时无法安全保留片段，整体以 `****` 代替。
fn mask_token(token: &str) -> String {
    let chars: Vec<char> = token.chars().collect();
    if chars.len() < 8 {
        return "****".to_string();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 3..].iter().collect();
    format!("{}***{}", head, tail)
}
