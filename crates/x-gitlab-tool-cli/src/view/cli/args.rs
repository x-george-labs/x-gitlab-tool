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

//! CLI 参数定义；只属于视图层，核心库不依赖 clap。

use clap::{Arg, ArgAction, ArgGroup, Command};
use x_gitlab_tool::tr;

/// 构建 `x-gitlab-tool` 的命令行定义。
///
/// 帮助文本通过 `tr!` 本地化，因此调用方必须先执行 `i18n::init()`。
pub fn build_cli() -> Command {
    Command::new("x-gitlab-tool")
        .version("1.0")
        .author("x-george <work.george@outlook.com>")
        .about(tr!("about"))
        .subcommand_required(true)
        .arg_required_else_help(true)
        .arg(
            Arg::new("lang")
                .short('L')
                .long("lang")
                .global(true)
                .value_parser(["zh", "en"])
                .help(tr!("lang_help")),
        )
        .subcommand(
            Command::new("pull")
                .about(tr!("pull_about"))
                .arg(
                    Arg::new("directory")
                        .short('d')
                        .long("directory")
                        .default_value(".")
                        .help(tr!("directory_help")),
                )
                .arg(
                    Arg::new("branches")
                        .short('b')
                        .long("branches")
                        .help(tr!("branches_pull_help"))
                        .value_delimiter(',')
                        .default_value("master"),
                ),
        )
        .subcommand(
            Command::new("checkout")
                .about(tr!("checkout_about"))
                .arg(
                    Arg::new("directory")
                        .short('d')
                        .long("directory")
                        .default_value(".")
                        .help(tr!("directory_help")),
                )
                .arg(
                    Arg::new("branches")
                        .short('b')
                        .long("branches")
                        .help(tr!("branches_pull_help"))
                        .value_delimiter(',')
                        .default_value("master"),
                ),
        )
        .subcommand(
            Command::new("init")
                .about(tr!("init_about"))
                .arg(
                    Arg::new("profile")
                        .short('p')
                        .long("profile")
                        .help(tr!("profile_help"))
                        // 支持通过环境变量选择分组，便于在脚本/CI 中切换身份。
                        .env("X_GITLAB_TOOL_PROFILE"),
                )
                .arg(
                    Arg::new("gitlab_base")
                        .short('l')
                        .long("gitlab_base")
                        .help(tr!("gitlab_base_help"))
                        // 兼容旧用法：命令行显式指定时优先级最高；
                        // 未指定时从进程环境变量或环境文件读取。
                        .env("GITLAB_BASE_URL"),
                )
                .arg(
                    Arg::new("gitlab_repo_group")
                        .short('g')
                        .long("gitlab_repo_group")
                        .help(tr!("gitlab_repo_group_help"))
                        // 组 ID 每次 init 的目标都可能不同，必须由用户实时指定，
                        // 因此不提供环境变量或配置文件回退，避免误用上次的组。
                        .required(true),
                )
                .arg(
                    Arg::new("gitlab_access_token")
                        .short('k')
                        .long("gitlab_access_token")
                        .help(tr!("gitlab_access_token_help"))
                        // 兼容旧用法：命令行显式指定时优先级最高；
                        // 未指定时从进程环境变量或环境文件读取。
                        .env("GITLAB_ACCESS_TOKEN"),
                )
                .arg(
                    Arg::new("clone_protocol")
                        .long("clone-protocol")
                        .value_parser(["ssh", "http", "https"])
                        .help(tr!("clone_protocol_help"))
                        // 不设置 clap 默认值：未显式传入时让配置层按
                        // 分组/共享配置决定，最终回退到 SSH。
                        .env("GITLAB_CLONE_PROTOCOL"),
                )
                .arg(
                    Arg::new("env_file")
                        .short('e')
                        .long("env-file")
                        .help(tr!("env_file_help")),
                )
                .arg(
                    Arg::new("directory")
                        .short('d')
                        .long("directory")
                        .help(tr!("directory_help"))
                        .default_value("."),
                )
                .arg(
                    Arg::new("branches")
                        .short('b')
                        .long("branches")
                        .help(tr!("branches_init_help"))
                        .value_delimiter(',')
                        .default_value("master"),
                ),
        )
        .subcommand(
            Command::new("exec")
                .about(tr!("exec_about"))
                .arg(
                    Arg::new("directory")
                        .short('d')
                        .long("directory")
                        .default_value(".")
                        .help(tr!("directory_help")),
                )
                .arg(
                    Arg::new("repo")
                        .short('r')
                        .long("repo")
                        .action(ArgAction::Append)
                        .help(tr!("exec_repo_help")),
                )
                .arg(
                    Arg::new("all")
                        .long("all")
                        .action(ArgAction::SetTrue)
                        .conflicts_with("repo")
                        .help(tr!("exec_all_help")),
                )
                // 必须显式选择 -r 或 --all，避免用户忘记选择时对当前目录
                // 意外执行命令。
                .group(
                    ArgGroup::new("selection")
                        .required(true)
                        .args(["repo", "all"]),
                )
                .arg(
                    Arg::new("git_args")
                        // last(true) 要求参数写在 `--` 之后，防止 git 的
                        // 选项被 clap 误解析成 x-gitlab-tool 自己的选项。
                        .last(true)
                        .num_args(1..)
                        .allow_hyphen_values(true)
                        .required(true)
                        .help(tr!("exec_args_help")),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_accepts_clone_protocol() {
        let m = build_cli()
            .try_get_matches_from([
                "x-gitlab-tool",
                "init",
                "-g",
                "1",
                "--clone-protocol",
                "http",
            ])
            .unwrap();
        let (_, sub) = m.subcommand().unwrap();
        assert_eq!(
            sub.get_one::<String>("clone_protocol").map(String::as_str),
            Some("http")
        );
    }

    #[test]
    fn exec_parses_multiple_repos_and_git_args() {
        let m = build_cli()
            .try_get_matches_from([
                "x-gitlab-tool",
                "exec",
                "-d",
                ".",
                "-r",
                "a",
                "-r",
                "b",
                "--",
                "status",
                "--short",
            ])
            .unwrap();
        let (_, sub) = m.subcommand().unwrap();
        let repos: Vec<_> = sub
            .get_many::<String>("repo")
            .unwrap()
            .map(String::as_str)
            .collect();
        let args: Vec<_> = sub
            .get_many::<String>("git_args")
            .unwrap()
            .map(String::as_str)
            .collect();
        assert_eq!(repos, vec!["a", "b"]);
        assert_eq!(args, vec!["status", "--short"]);
    }
}
