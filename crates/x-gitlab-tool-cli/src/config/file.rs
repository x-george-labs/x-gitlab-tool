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

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::ConfigError;

/// 配置文件内容：分组前的键为顶层共享配置，`[分组名]` 下的键归入对应分组。
#[derive(Debug, Default)]
pub struct ConfigFile {
    pub(crate) shared: HashMap<String, String>,
    pub(crate) profiles: HashMap<String, HashMap<String, String>>,
}

impl ConfigFile {
    /// 按“当前分组 > 顶层共享配置”的顺序读取配置项。
    /// 分组内没有的键会回退到顶层，方便把提交身份等公共项只写一次。
    pub(crate) fn get(&self, profile: Option<&str>, key: &str) -> Option<&str> {
        profile
            .and_then(|name| self.profiles.get(name))
            .and_then(|values| values.get(key))
            .or_else(|| self.shared.get(key))
            .map(String::as_str)
    }

    /// 生成错误提示用的分组列表；排序保证同一份配置每次提示顺序稳定。
    pub(crate) fn profile_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.profiles.keys().cloned().collect();
        names.sort_unstable();
        names
    }

    pub(crate) fn contains_profile(&self, name: &str) -> bool {
        self.profiles.contains_key(name)
    }

    /// 只有一个分组时自动选中；多个分组且未指定时保持 `None`，
    /// 只有真正需要配置值时才在错误信息里提示用户用 `-p` 指定。
    pub(crate) fn only_profile(&self) -> Option<&str> {
        if self.profiles.len() == 1 {
            self.profiles.keys().next().map(String::as_str)
        } else {
            None
        }
    }
}

/// 解析 INI 风格的分组配置。
///
/// 规则：
/// - `[分组名]` 开始一个分组，分组前的键作为顶层共享配置；
/// - 忽略空行和整行 `#` 注释，兼容 `export KEY=VALUE`；
/// - 去掉值两端的单/双引号，不做变量展开；
/// - 同名键后出现的覆盖先出现的，同名分组会合并。
pub fn parse_config(content: &str) -> Result<ConfigFile, ConfigError> {
    let mut file = ConfigFile::default();
    let mut current: Option<String> = None;

    for (index, raw_line) in content.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // 分组头必须独占一行，形如 `[work]`；行号从 1 开始，方便用户定位。
        if let Some(inner) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let name = inner.trim();
            if name.is_empty() {
                return Err(ConfigError::EmptyProfile { line: index + 1 });
            }
            file.profiles.entry(name.to_string()).or_default();
            current = Some(name.to_string());
            continue;
        }

        // 兼容 shell 中常见的 `export KEY=VALUE` 写法，方便用户直接 source 该文件。
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            continue;
        }

        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
            .unwrap_or(value)
            .to_string();

        match &current {
            Some(name) => {
                // 正常流程中分组头已插入；用 entry 兼容重复分组头等边界情况。
                file.profiles
                    .entry(name.clone())
                    .or_default()
                    .insert(key.to_string(), value);
            }
            None => {
                file.shared.insert(key.to_string(), value);
            }
        }
    }

    Ok(file)
}

/// 读取并解析配置文件；文件不存在由调用方决定是否按空配置处理。
pub fn read_config_file(path: &Path) -> Result<ConfigFile, ConfigError> {
    let content = fs::read_to_string(path).map_err(|source| ConfigError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    parse_config(&content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_shared_and_profile() {
        let file =
            parse_config("[work]\nGITLAB_BASE_URL=https://gitlab.example.com\nA=1\n").unwrap();
        assert_eq!(file.get(Some("work"), "A"), Some("1"));
        assert_eq!(file.get(None, "A"), None);
    }

    #[test]
    fn later_key_wins_and_duplicate_profile_merges() {
        let file = parse_config("A=1\nA=2\n[work]\nA=3\n[work]\nB=4\n").unwrap();
        assert_eq!(file.get(Some("work"), "A"), Some("3"));
        assert_eq!(file.get(Some("work"), "B"), Some("4"));
    }

    #[test]
    fn rejects_empty_profile() {
        assert!(matches!(
            parse_config("[]\nA=1\n"),
            Err(ConfigError::EmptyProfile { .. })
        ));
    }

    #[test]
    fn parses_export_quotes_and_comments() {
        let file = parse_config("# comment\nexport A=\"1\"\nB='two'\n\nC=3\n").unwrap();
        assert_eq!(file.get(None, "A"), Some("1"));
        assert_eq!(file.get(None, "B"), Some("two"));
        assert_eq!(file.get(None, "C"), Some("3"));
    }

    #[test]
    fn profile_falls_back_to_shared() {
        let file = parse_config("A=shared\n[work]\nB=2\n").unwrap();
        assert_eq!(file.get(Some("work"), "A"), Some("shared"));
        assert_eq!(file.get(Some("work"), "B"), Some("2"));
    }
}
