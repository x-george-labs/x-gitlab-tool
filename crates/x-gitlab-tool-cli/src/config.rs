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

//! 基础配置层：负责 `~/.x-gitlab-tool-env`、分组选择和 GitLab 配置优先级。
//!
//! 本层不依赖 clap、不打印、不退出；覆盖值由调用方传入，便于 CLI 与 GPUI 复用。

mod file;

use std::path::{Path, PathBuf};

pub use file::{ConfigFile, parse_config, read_config_file};

/// 配置读取选项。`env_file` 为 `None` 时使用默认路径。
#[derive(Debug, Clone, Default)]
pub struct ConfigOptions {
    pub env_file: Option<PathBuf>,
    pub profile: Option<String>,
}

/// 读取并选择分组后的配置。
#[derive(Debug)]
pub struct AppConfig {
    path: PathBuf,
    file: ConfigFile,
    profile: Option<String>,
}

impl AppConfig {
    /// 读取配置文件并确定当前分组。
    ///
    /// 分组选择规则：
    /// - 显式指定时优先；
    /// - 未指定且文件中只有一个分组时自动使用该分组；
    /// - 存在多个分组但未指定时保持“未选择”，只有真正需要文件中的值时才
    ///   在错误信息里提示用户用 `-p` 指定，避免影响纯命令行用法。
    pub fn load(options: ConfigOptions) -> Result<Self, ConfigError> {
        let path = options.env_file.unwrap_or_else(default_env_file);
        // 文件不存在时按空配置处理，让错误信息聚焦到“缺少哪个配置”；
        // 其他读取错误（如权限不足、格式错误）直接返回，避免掩盖真实问题。
        let file = match read_config_file(&path) {
            Ok(file) => file,
            Err(ConfigError::Read { source, .. })
                if source.kind() == std::io::ErrorKind::NotFound =>
            {
                ConfigFile::default()
            }
            Err(error) => return Err(error),
        };

        let requested = options
            .profile
            .map(|profile| profile.trim().to_string())
            .filter(|profile| !profile.is_empty());

        let profile = match requested {
            Some(name) => {
                if !file.contains_profile(&name) {
                    // 指定了不存在的分组属于明确错误，列出可用分组便于修正。
                    return Err(ConfigError::ProfileNotFound {
                        name,
                        path,
                        available: file.profile_names(),
                    });
                }
                Some(name)
            }
            None => file.only_profile().map(str::to_string),
        };

        Ok(Self {
            path,
            file,
            profile,
        })
    }

    /// 按“当前分组 > 顶层共享配置”的顺序读取配置项。
    pub fn get(&self, key: &str) -> Option<&str> {
        self.file.get(self.profile.as_deref(), key)
    }

    pub fn profile(&self) -> Option<&str> {
        self.profile.as_deref()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn profile_names(&self) -> Vec<String> {
        self.file.profile_names()
    }

    /// 解析 GitLab 连接配置。
    ///
    /// 优先级：调用方覆盖值（CLI/env） > 当前分组 > 顶层共享 > 默认值。
    /// 必填项缺失时返回 `MissingSetting`，由视图层决定如何展示。
    pub fn resolve_gitlab(
        &self,
        overrides: GitLabOverrides,
    ) -> Result<GitLabSettings, ConfigError> {
        let base_url = non_empty(overrides.base_url.as_deref())
            .map(str::to_string)
            .or_else(|| non_empty(self.get("GITLAB_BASE_URL")).map(str::to_string))
            .ok_or_else(|| ConfigError::MissingSetting {
                key: "GITLAB_BASE_URL".to_string(),
                path: self.path.clone(),
                available: self.profile_names(),
            })?;

        let access_token = non_empty(overrides.access_token.as_deref())
            .map(str::to_string)
            .or_else(|| non_empty(self.get("GITLAB_ACCESS_TOKEN")).map(str::to_string))
            .ok_or_else(|| ConfigError::MissingSetting {
                key: "GITLAB_ACCESS_TOKEN".to_string(),
                path: self.path.clone(),
                available: self.profile_names(),
            })?;

        let commit_user_name = non_empty(overrides.commit_user_name.as_deref())
            .map(str::to_string)
            .or_else(|| non_empty(self.get("GITLAB_COMMIT_USER_NAME")).map(str::to_string));
        let commit_user_email = non_empty(overrides.commit_user_email.as_deref())
            .map(str::to_string)
            .or_else(|| non_empty(self.get("GITLAB_COMMIT_USER_EMAIL")).map(str::to_string));

        // 克隆协议：显式覆盖 > 配置文件 > 默认 SSH。
        // 非法值直接报错，避免静默回退到 SSH 让用户以为 HTTP 生效。
        let protocol_value = non_empty(overrides.clone_protocol.as_deref())
            .or_else(|| non_empty(self.get("GITLAB_CLONE_PROTOCOL")));
        let clone_protocol = match protocol_value {
            Some(value) => {
                CloneProtocol::parse(value).ok_or_else(|| ConfigError::InvalidValue {
                    key: "GITLAB_CLONE_PROTOCOL".to_string(),
                    value: value.to_string(),
                })?
            }
            None => CloneProtocol::Ssh,
        };

        Ok(GitLabSettings {
            base_url,
            access_token,
            commit_user_name,
            commit_user_email,
            clone_protocol,
        })
    }

    /// 仅供单元测试构造配置快照，不读取文件系统。
    #[cfg(test)]
    pub(crate) fn from_parts_for_test(content: &str, profile: Option<&str>) -> Self {
        let file = parse_config(content).expect("test config must parse");
        Self {
            path: PathBuf::from("<test>"),
            file,
            profile: profile.map(str::to_string),
        }
    }
}

/// 克隆协议：默认 SSH；HTTP 使用 GitLab 返回的 `http_url_to_repo`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CloneProtocol {
    #[default]
    Ssh,
    Http,
}

impl CloneProtocol {
    /// 解析用户输入；`https` 视为 HTTP 克隆。
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "ssh" => Some(Self::Ssh),
            "http" | "https" => Some(Self::Http),
            _ => None,
        }
    }
}

/// 调用方传入的覆盖值；CLI 参数与 clap 注入的环境变量都在这里。
#[derive(Debug, Clone, Default)]
pub struct GitLabOverrides {
    pub base_url: Option<String>,
    pub access_token: Option<String>,
    pub commit_user_name: Option<String>,
    pub commit_user_email: Option<String>,
    pub clone_protocol: Option<String>,
}

/// 解析后的 GitLab 连接配置，供 workflow 使用。
#[derive(Debug, Clone)]
pub struct GitLabSettings {
    pub base_url: String,
    pub access_token: String,
    pub commit_user_name: Option<String>,
    pub commit_user_email: Option<String>,
    pub clone_protocol: CloneProtocol,
}

/// 默认的令牌配置文件路径：用户主目录下的 `.x-gitlab-tool-env`。
/// Unix 使用 HOME，Windows 使用 USERPROFILE；两者都缺失时回退到当前目录，
/// 以便后续报出明确的“文件不存在”错误。
pub fn default_env_file() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".x-gitlab-tool-env")
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// 配置层错误。视图层负责把这些错误映射成本地化文案。
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config file {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("empty profile name at line {line}")]
    EmptyProfile { line: usize },
    #[error("profile {name} not found in {path}; available: {available:?}")]
    ProfileNotFound {
        name: String,
        path: PathBuf,
        available: Vec<String>,
    },
    #[error("missing setting {key} in {path}; available: {available:?}")]
    MissingSetting {
        key: String,
        path: PathBuf,
        available: Vec<String>,
    },
    #[error("invalid value for {key}: {value}")]
    InvalidValue { key: String, value: String },
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    static TEMP_FILE_SEQ: AtomicUsize = AtomicUsize::new(0);

    /// 写一份临时配置文件；测试结束后由调用方删除，避免依赖 tempfile crate。
    fn write_temp_config(content: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "x-gitlab-tool-config-test-{}-{}.env",
            std::process::id(),
            TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&path, content).expect("write test config");
        path
    }

    #[test]
    fn single_profile_is_auto_selected() {
        let path = write_temp_config("[work]\nGITLAB_BASE_URL=https://config.example\n");
        let config = AppConfig::load(ConfigOptions {
            env_file: Some(path.clone()),
            profile: None,
        })
        .expect("load config");

        assert_eq!(config.profile(), Some("work"));
        assert_eq!(
            config.get("GITLAB_BASE_URL"),
            Some("https://config.example")
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn multiple_profiles_stay_unselected_without_explicit_profile() {
        let path = write_temp_config("[work]\nA=1\n[personal]\nA=2\n");
        let config = AppConfig::load(ConfigOptions {
            env_file: Some(path.clone()),
            profile: None,
        })
        .expect("load config");

        assert_eq!(config.profile(), None);
        // 未选择分组时不能偷偷读取某个分组的值，只能读取顶层共享配置。
        assert_eq!(config.get("A"), None);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn explicit_missing_profile_is_reported_with_available_names() {
        let path = write_temp_config("[work]\nA=1\n[personal]\nB=2\n");
        let error = AppConfig::load(ConfigOptions {
            env_file: Some(path.clone()),
            profile: Some("missing".to_string()),
        })
        .expect_err("missing profile must fail");

        match error {
            ConfigError::ProfileNotFound {
                name, available, ..
            } => {
                assert_eq!(name, "missing");
                assert_eq!(available, vec!["personal", "work"]);
            }
            other => panic!("unexpected error: {other:?}"),
        }
        let _ = fs::remove_file(path);
    }

    #[test]
    fn profile_values_beat_shared_and_shared_is_fallback() {
        let config = AppConfig::from_parts_for_test(
            "GITLAB_BASE_URL=https://shared.example\nGITLAB_ACCESS_TOKEN=shared-token\n[work]\nGITLAB_BASE_URL=https://profile.example\n",
            Some("work"),
        );

        let settings = config
            .resolve_gitlab(GitLabOverrides::default())
            .expect("resolve settings");

        assert_eq!(settings.base_url, "https://profile.example");
        assert_eq!(settings.access_token, "shared-token");
        assert_eq!(settings.clone_protocol, CloneProtocol::Ssh);
    }

    #[test]
    fn explicit_overrides_beat_profile_values() {
        let config = AppConfig::from_parts_for_test(
            "[work]\nGITLAB_BASE_URL=https://profile.example\nGITLAB_ACCESS_TOKEN=profile-token\nGITLAB_CLONE_PROTOCOL=http\n",
            Some("work"),
        );

        let settings = config
            .resolve_gitlab(GitLabOverrides {
                base_url: Some("https://override.example".to_string()),
                access_token: Some("override-token".to_string()),
                clone_protocol: Some("ssh".to_string()),
                ..Default::default()
            })
            .expect("resolve settings");

        assert_eq!(settings.base_url, "https://override.example");
        assert_eq!(settings.access_token, "override-token");
        assert_eq!(settings.clone_protocol, CloneProtocol::Ssh);
    }

    #[test]
    fn parses_clone_protocol() {
        assert_eq!(CloneProtocol::parse("ssh"), Some(CloneProtocol::Ssh));
        assert_eq!(CloneProtocol::parse("SSH"), Some(CloneProtocol::Ssh));
        assert_eq!(CloneProtocol::parse("https"), Some(CloneProtocol::Http));
        assert_eq!(CloneProtocol::parse("ftp"), None);
    }

    #[test]
    fn clone_protocol_defaults_to_ssh() {
        let config = AppConfig::from_parts_for_test("A=1\n", None);
        let settings = config
            .resolve_gitlab(GitLabOverrides {
                base_url: Some("https://gitlab.example.com".into()),
                access_token: Some("token".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(settings.clone_protocol, CloneProtocol::Ssh);
    }

    #[test]
    fn rejects_invalid_clone_protocol() {
        let config = AppConfig::from_parts_for_test("A=1\n", None);
        let error = config
            .resolve_gitlab(GitLabOverrides {
                base_url: Some("https://gitlab.example.com".into()),
                access_token: Some("token".into()),
                clone_protocol: Some("ftp".into()),
                ..Default::default()
            })
            .unwrap_err();
        assert!(matches!(error, ConfigError::InvalidValue { .. }));
    }

    #[test]
    fn missing_base_url_uses_config_error() {
        let config = AppConfig::from_parts_for_test("A=1\n", None);
        let error = config
            .resolve_gitlab(GitLabOverrides {
                access_token: Some("token".into()),
                ..Default::default()
            })
            .unwrap_err();
        assert!(matches!(error, ConfigError::MissingSetting { .. }));
    }
}
