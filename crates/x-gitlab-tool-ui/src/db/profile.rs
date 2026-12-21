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

//! SQLite ProfileStore 与 `Profile` / `ProfileDraft` 模型。

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::{Connection, OptionalExtension, params};
use x_gitlab_tool::config::CloneProtocol;

use crate::error::DbError;

const SCHEMA: &str = r#"
PRAGMA user_version = 1;

CREATE TABLE IF NOT EXISTS profiles (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    name          TEXT NOT NULL UNIQUE,
    repo_url      TEXT NOT NULL,
    auth_key      TEXT NOT NULL,
    commit_name   TEXT NOT NULL,
    commit_email  TEXT NOT NULL,
    clone_protocol TEXT NOT NULL DEFAULT 'ssh',
    created_at    TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at    TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS app_settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS local_dir_history (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    path TEXT NOT NULL UNIQUE
);
"#;

const ACTIVE_KEY: &str = "active_profile_id";

/// 一个 GitLab 账号配置。
#[derive(Clone, PartialEq, Eq)]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub repo_url: String,
    pub auth_key: String,
    pub commit_name: String,
    pub commit_email: String,
    pub clone_protocol: CloneProtocol,
}

impl std::fmt::Debug for Profile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Profile")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("repo_url", &self.repo_url)
            .field("auth_key", &"<redacted>")
            .field("commit_name", &self.commit_name)
            .field("commit_email", &self.commit_email)
            .field("clone_protocol", &self.clone_protocol)
            .finish()
    }
}

/// 新建或更新 Profile 时提交的字段（无 id）。
#[derive(Debug, Clone)]
pub struct ProfileDraft {
    pub name: String,
    pub repo_url: String,
    pub auth_key: String,
    pub commit_name: String,
    pub commit_email: String,
    pub clone_protocol: CloneProtocol,
}

/// Profile 存储句柄，内部用 `Mutex` 串行化连接访问。
pub struct ProfileStore {
    conn: Mutex<Connection>,
}

impl ProfileStore {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(DbError::Io)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }
        let conn = Connection::open(path).map_err(DbError::Open)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        Self::from_conn(conn)
    }

    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory().map_err(DbError::Open)?;
        Self::from_conn(conn)
    }

    fn from_conn(conn: Connection) -> Result<Self, DbError> {
        conn.execute_batch(SCHEMA).map_err(DbError::Migrate)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, DbError> {
        self.conn
            .lock()
            .map_err(|_| DbError::Invalid("database mutex poisoned".to_string()))
    }

    pub fn list(&self) -> Result<Vec<Profile>, DbError> {
        let conn = self.lock()?;
        let mut statement = conn
            .prepare(
                "SELECT id, name, repo_url, auth_key, commit_name, commit_email, clone_protocol \
                 FROM profiles ORDER BY id",
            )
            .map_err(DbError::Query)?;
        let rows = statement
            .query_map([], RawProfile::from_row)
            .map_err(DbError::Query)?;
        let mut profiles = Vec::new();
        for row in rows {
            profiles.push(row.map_err(DbError::Query)?.into_profile()?);
        }
        Ok(profiles)
    }

    pub fn get(&self, id: i64) -> Result<Option<Profile>, DbError> {
        let conn = self.lock()?;
        get_with_conn(&conn, id)
    }

    pub fn create(&self, draft: &ProfileDraft) -> Result<Profile, DbError> {
        let draft = normalize_draft(draft)?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO profiles (name, repo_url, auth_key, commit_name, commit_email, clone_protocol) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                draft.name,
                draft.repo_url,
                draft.auth_key,
                draft.commit_name,
                draft.commit_email,
                protocol_str(draft.clone_protocol),
            ],
        )
        .map_err(map_write_error)?;
        let id = conn.last_insert_rowid();
        get_with_conn(&conn, id)?.ok_or(DbError::NotFound)
    }

    pub fn update(&self, id: i64, draft: &ProfileDraft) -> Result<Profile, DbError> {
        let draft = normalize_draft(draft)?;
        let conn = self.lock()?;
        let changed = conn
            .execute(
                "UPDATE profiles SET name = ?1, repo_url = ?2, auth_key = ?3, commit_name = ?4, \
                 commit_email = ?5, clone_protocol = ?6, updated_at = CURRENT_TIMESTAMP WHERE id = ?7",
                params![
                    draft.name,
                    draft.repo_url,
                    draft.auth_key,
                    draft.commit_name,
                    draft.commit_email,
                    protocol_str(draft.clone_protocol),
                    id,
                ],
            )
            .map_err(map_write_error)?;
        if changed == 0 {
            return Err(DbError::NotFound);
        }
        get_with_conn(&conn, id)?.ok_or(DbError::NotFound)
    }

    pub fn delete(&self, id: i64) -> Result<(), DbError> {
        let conn = self.lock()?;
        let changed = conn
            .execute("DELETE FROM profiles WHERE id = ?1", params![id])
            .map_err(DbError::Query)?;
        if changed == 0 {
            return Err(DbError::NotFound);
        }
        if active_with_conn(&conn)? == Some(id) {
            let next: Option<i64> = conn
                .query_row("SELECT id FROM profiles ORDER BY id LIMIT 1", [], |row| {
                    row.get(0)
                })
                .optional()
                .map_err(DbError::Query)?;
            set_active_with_conn(&conn, next)?;
        }
        Ok(())
    }

    pub fn active_profile_id(&self) -> Result<Option<i64>, DbError> {
        let conn = self.lock()?;
        active_with_conn(&conn)
    }

    pub fn set_active_profile_id(&self, id: Option<i64>) -> Result<(), DbError> {
        let conn = self.lock()?;
        set_active_with_conn(&conn, id)
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, DbError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(DbError::Query)
    }

    pub fn set_setting(&self, key: &str, value: Option<&str>) -> Result<(), DbError> {
        let conn = self.lock()?;
        match value {
            Some(value) => {
                conn.execute(
                    "INSERT INTO app_settings (key, value) VALUES (?1, ?2) \
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![key, value],
                )
                .map_err(DbError::Query)?;
            }
            None => {
                conn.execute("DELETE FROM app_settings WHERE key = ?1", params![key])
                    .map_err(DbError::Query)?;
            }
        }
        Ok(())
    }

    /// 列出所有打开过的本地历史目录（按最近打开倒序）。
    pub fn list_local_dirs(&self) -> Result<Vec<PathBuf>, DbError> {
        let conn = self.lock()?;
        let mut statement = conn
            .prepare("SELECT path FROM local_dir_history ORDER BY id DESC")
            .map_err(DbError::Query)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(DbError::Query)?;
        let mut dirs = Vec::new();
        for row in rows {
            let path = row.map_err(DbError::Query)?;
            if !path.trim().is_empty() {
                dirs.push(PathBuf::from(path));
            }
        }
        Ok(dirs)
    }

    /// 记录一次本地目录打开（若已存在则提升至列表最前）。
    pub fn record_local_dir(&self, path: &Path) -> Result<(), DbError> {
        let normalized = path.to_string_lossy().trim().to_string();
        if normalized.is_empty() {
            return Err(DbError::Invalid(crate::tr!("db_err_local_dir_empty")));
        }
        let conn = self.lock()?;
        conn.execute(
            "INSERT OR REPLACE INTO local_dir_history (path) VALUES (?1)",
            params![normalized],
        )
        .map_err(DbError::Query)?;
        Ok(())
    }

    /// 删除单条本地历史目录记录。
    pub fn delete_local_dir(&self, path: &Path) -> Result<(), DbError> {
        let normalized = path.to_string_lossy().trim().to_string();
        if normalized.is_empty() {
            return Ok(());
        }
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM local_dir_history WHERE path = ?1",
            params![normalized],
        )
        .map_err(DbError::Query)?;
        Ok(())
    }
}

/// 解析数据库中的克隆协议字符串；空值按 SSH。
pub fn parse_clone_protocol(value: Option<&str>) -> Result<CloneProtocol, DbError> {
    match value.map(str::trim).map(str::to_ascii_lowercase) {
        None => Ok(CloneProtocol::Ssh),
        Some(value) if value.is_empty() || value == "ssh" => Ok(CloneProtocol::Ssh),
        Some(value) if value == "http" || value == "https" => Ok(CloneProtocol::Http),
        Some(value) => Err(DbError::Invalid(crate::tr!(
            "db_err_unknown_protocol",
            value
        ))),
    }
}

/// 默认数据库路径：`<HOME>/.x-gitlab-tool/x-gitlab-tool.db`。
pub fn default_db_path() -> Result<PathBuf, DbError> {
    if let Some(path) = std::env::var_os("X_GITLAB_TOOL_GPUI_DB")
        && !path.is_empty()
    {
        return Ok(PathBuf::from(path));
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .ok_or_else(|| DbError::Invalid(crate::tr!("db_err_no_home")))?;
    Ok(PathBuf::from(home)
        .join(".x-gitlab-tool")
        .join("x-gitlab-tool.db"))
}

fn normalize_draft(draft: &ProfileDraft) -> Result<ProfileDraft, DbError> {
    let name = draft.name.trim().to_string();
    if name.is_empty() {
        return Err(DbError::Invalid(crate::tr!("err_profile_name_empty")));
    }
    let repo_url = draft.repo_url.trim().trim_end_matches('/').to_string();
    if !(repo_url.starts_with("http://") || repo_url.starts_with("https://")) {
        return Err(DbError::Invalid(crate::tr!("err_profile_repo_url_invalid")));
    }
    if draft.auth_key.trim().is_empty() {
        return Err(DbError::Invalid(crate::tr!("err_profile_auth_key_empty")));
    }
    let commit_name = draft.commit_name.trim().to_string();
    if commit_name.is_empty() {
        return Err(DbError::Invalid(crate::tr!(
            "err_profile_commit_name_empty"
        )));
    }
    let commit_email = draft.commit_email.trim().to_string();
    if commit_email.is_empty() || !commit_email.contains('@') {
        return Err(DbError::Invalid(crate::tr!(
            "err_profile_commit_email_invalid"
        )));
    }
    Ok(ProfileDraft {
        name,
        repo_url,
        auth_key: draft.auth_key.clone(),
        commit_name,
        commit_email,
        clone_protocol: draft.clone_protocol,
    })
}

fn protocol_str(protocol: CloneProtocol) -> &'static str {
    match protocol {
        CloneProtocol::Ssh => "ssh",
        CloneProtocol::Http => "http",
    }
}

fn get_with_conn(conn: &Connection, id: i64) -> Result<Option<Profile>, DbError> {
    let raw = conn
        .query_row(
            "SELECT id, name, repo_url, auth_key, commit_name, commit_email, clone_protocol \
             FROM profiles WHERE id = ?1",
            params![id],
            RawProfile::from_row,
        )
        .optional()
        .map_err(DbError::Query)?;
    match raw {
        Some(raw) => Ok(Some(raw.into_profile()?)),
        None => Ok(None),
    }
}

fn active_with_conn(conn: &Connection) -> Result<Option<i64>, DbError> {
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![ACTIVE_KEY],
            |row| row.get(0),
        )
        .optional()
        .map_err(DbError::Query)?;
    Ok(value.and_then(|value| value.parse::<i64>().ok()))
}

fn set_active_with_conn(conn: &Connection, id: Option<i64>) -> Result<(), DbError> {
    match id {
        Some(id) => {
            conn.execute(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2) \
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![ACTIVE_KEY, id.to_string()],
            )
            .map_err(DbError::Query)?;
        }
        None => {
            conn.execute(
                "DELETE FROM app_settings WHERE key = ?1",
                params![ACTIVE_KEY],
            )
            .map_err(DbError::Query)?;
        }
    }
    Ok(())
}

fn map_write_error(error: rusqlite::Error) -> DbError {
    if let rusqlite::Error::SqliteFailure(inner, _) = &error
        && inner.code == rusqlite::ErrorCode::ConstraintViolation
    {
        return DbError::DuplicateName;
    }
    DbError::Query(error)
}

struct RawProfile {
    id: i64,
    name: String,
    repo_url: String,
    auth_key: String,
    commit_name: String,
    commit_email: String,
    clone_protocol: String,
}

impl RawProfile {
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            repo_url: row.get(2)?,
            auth_key: row.get(3)?,
            commit_name: row.get(4)?,
            commit_email: row.get(5)?,
            clone_protocol: row.get(6)?,
        })
    }

    fn into_profile(self) -> Result<Profile, DbError> {
        Ok(Profile {
            id: self.id,
            name: self.name,
            repo_url: self.repo_url,
            auth_key: self.auth_key,
            commit_name: self.commit_name,
            commit_email: self.commit_email,
            clone_protocol: parse_clone_protocol(Some(&self.clone_protocol))?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl ProfileDraft {
        fn sample(name: &str) -> Self {
            Self {
                name: name.to_string(),
                repo_url: "https://gitlab.example.com".to_string(),
                auth_key: "token".to_string(),
                commit_name: "Alice".to_string(),
                commit_email: "alice@example.com".to_string(),
                clone_protocol: CloneProtocol::Ssh,
            }
        }
    }

    #[test]
    fn creates_lists_and_updates_profiles() {
        let store = ProfileStore::open_in_memory().unwrap();
        let draft = ProfileDraft::sample("公司");
        let created = store.create(&draft).unwrap();
        assert_eq!(created.name, "公司");
        assert_eq!(store.list().unwrap().len(), 1);
        let mut changed = draft.clone();
        changed.commit_name = "Alice".into();
        let updated = store.update(created.id, &changed).unwrap();
        assert_eq!(updated.commit_name, "Alice");
    }

    #[test]
    fn duplicate_name_is_rejected() {
        let store = ProfileStore::open_in_memory().unwrap();
        store.create(&ProfileDraft::sample("公司")).unwrap();
        let err = store.create(&ProfileDraft::sample("公司")).unwrap_err();
        assert!(matches!(err, DbError::DuplicateName));
    }

    #[test]
    fn deleting_active_profile_falls_back_to_first() {
        let store = ProfileStore::open_in_memory().unwrap();
        let a = store.create(&ProfileDraft::sample("A")).unwrap();
        let b = store.create(&ProfileDraft::sample("B")).unwrap();
        store.set_active_profile_id(Some(b.id)).unwrap();
        store.delete(b.id).unwrap();
        assert_eq!(store.active_profile_id().unwrap(), Some(a.id));
    }

    #[test]
    fn clone_protocol_roundtrips_and_parses() {
        let draft = ProfileDraft::sample("A");
        let p = ProfileStore::open_in_memory()
            .unwrap()
            .create(&draft)
            .unwrap();
        assert_eq!(p.clone_protocol, CloneProtocol::Ssh);

        assert_eq!(parse_clone_protocol(None).unwrap(), CloneProtocol::Ssh);
        assert_eq!(parse_clone_protocol(Some("")).unwrap(), CloneProtocol::Ssh);
        assert_eq!(
            parse_clone_protocol(Some("ssh")).unwrap(),
            CloneProtocol::Ssh
        );
        assert_eq!(
            parse_clone_protocol(Some("http")).unwrap(),
            CloneProtocol::Http
        );
        assert_eq!(
            parse_clone_protocol(Some("HTTPS")).unwrap(),
            CloneProtocol::Http
        );
        assert!(parse_clone_protocol(Some("ftp")).is_err());
    }

    #[test]
    fn debug_hides_auth_key() {
        let store = ProfileStore::open_in_memory().unwrap();
        let profile = store.create(&ProfileDraft::sample("A")).unwrap();
        let rendered = format!("{profile:?}");
        assert!(!rendered.contains("token"), "{rendered}");
        assert!(rendered.contains("<redacted>"), "{rendered}");
    }

    #[test]
    fn local_dir_history_records_deduplicates_orders_and_deletes() {
        let store = ProfileStore::open_in_memory().unwrap();
        let dir_a = PathBuf::from("/tmp/repo-a");
        let dir_b = PathBuf::from("/tmp/repo-b");
        let dir_c = PathBuf::from("/tmp/repo-c");

        assert!(store.list_local_dirs().unwrap().is_empty());

        store.record_local_dir(&dir_a).unwrap();
        store.record_local_dir(&dir_b).unwrap();
        store.record_local_dir(&dir_c).unwrap();
        assert_eq!(
            store.list_local_dirs().unwrap(),
            vec![dir_c.clone(), dir_b.clone(), dir_a.clone()]
        );

        // 重新打开已存在目录时应去重并置顶
        store.record_local_dir(&dir_a).unwrap();
        assert_eq!(
            store.list_local_dirs().unwrap(),
            vec![dir_a.clone(), dir_c.clone(), dir_b.clone()]
        );

        // 支持逐个删除
        store.delete_local_dir(&dir_c).unwrap();
        assert_eq!(
            store.list_local_dirs().unwrap(),
            vec![dir_a.clone(), dir_b.clone()]
        );
        store.delete_local_dir(&dir_a).unwrap();
        assert_eq!(store.list_local_dirs().unwrap(), vec![dir_b]);
    }
}
