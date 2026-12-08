use crate::connection::provider::Provider;
use crate::error::{AppError, error_code};
use crate::settings::AppSettings;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

const SCHEMA_VERSION: i64 = 1;
const ACTIVE_CONNECTION_KEY: &str = "active_connection_id";
const SETTINGS_KEY: &str = "app_settings";
const HISTORY_KEEP: u32 = 1000;

// Keyset paging: the cursor is the last row of the previous page. Ordering by
// (finished_at DESC, rowid DESC) is a total order, so rows archived between
// two requests cannot shift the window and cause skipped entries.
const HISTORY_PAGE_QUERY: &str = "
SELECT task_id, attempt, connection_id, kind, file_name, source,
       destination, status, bytes, error_code, finished_at, rowid
  FROM transfer_history
 ORDER BY finished_at DESC, rowid DESC
 LIMIT ?1";
const HISTORY_CURSOR_QUERY: &str = "
SELECT task_id, attempt, connection_id, kind, file_name, source,
       destination, status, bytes, error_code, finished_at, rowid
  FROM transfer_history
 WHERE finished_at < ?1 OR (finished_at = ?1 AND rowid < ?2)
 ORDER BY finished_at DESC, rowid DESC
 LIMIT ?3";

const SCHEMA_V1: &str = r#"
CREATE TABLE IF NOT EXISTS connections (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    provider        TEXT NOT NULL,
    endpoint        TEXT NOT NULL,
    region          TEXT NOT NULL,
    bucket          TEXT,
    allow_http      INTEGER NOT NULL DEFAULT 0,
    has_credential  INTEGER NOT NULL DEFAULT 0,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL,
    last_used_at    INTEGER
);

CREATE TABLE IF NOT EXISTS kv (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS transfer_history (
    task_id       TEXT NOT NULL,
    attempt       INTEGER NOT NULL,
    connection_id TEXT,
    kind          TEXT NOT NULL,
    file_name     TEXT NOT NULL,
    source        TEXT NOT NULL,
    destination   TEXT NOT NULL,
    status        TEXT NOT NULL,
    bytes         INTEGER NOT NULL,
    error_code    TEXT,
    finished_at   INTEGER NOT NULL,
    PRIMARY KEY (task_id, attempt)
);

CREATE INDEX IF NOT EXISTS idx_history_finished
    ON transfer_history (finished_at DESC);
"#;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectionRecord {
    pub id: String,
    pub name: String,
    pub provider: Provider,
    pub endpoint: String,
    pub region: String,
    pub bucket: Option<String>,
    pub allow_insecure_http: bool,
    pub has_credential: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_used_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferHistoryEntry {
    pub task_id: String,
    pub attempt: i64,
    pub connection_id: Option<String>,
    pub kind: String,
    pub file_name: String,
    pub source: String,
    pub destination: String,
    pub status: String,
    pub bytes: i64,
    pub error_code: Option<String>,
    pub finished_at: i64,
}

/// Terminal counts for the whole archive, not just the loaded page.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferHistoryStats {
    pub succeeded: i64,
    pub failed: i64,
    pub cancelled: i64,
}

/// Keyset cursor for history pages. `row_id` breaks ties between rows that
/// share the same second-level `finished_at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryCursor {
    pub finished_at: i64,
    pub row_id: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferHistoryPage {
    pub entries: Vec<TransferHistoryEntry>,
    pub next_cursor: Option<HistoryCursor>,
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                AppError::new(error_code::CONFIG_DB_ERROR, "无法创建配置数据库目录", false)
                    .with_detail(error.to_string())
            })?;
        }

        match Self::open_connection(path) {
            Ok(database) => Ok(database),
            Err(error) => {
                // A corrupt or unreadable file must not keep the whole app from
                // starting. Preserve it for inspection and begin with a fresh
                // database; the user can reconfigure in the UI.
                let Some(backup) = quarantine_corrupt(path) else {
                    return Err(error);
                };
                tracing::warn!(
                    backup = %backup.display(),
                    code = %error.code,
                    "configuration database was unreadable; starting fresh"
                );
                Self::open_connection(path)
            }
        }
    }

    fn open_connection(path: &Path) -> Result<Self, AppError> {
        let mut conn = Connection::open(path).map_err(map_sqlite_error)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;
             PRAGMA foreign_keys = ON;",
        )
        .map_err(map_sqlite_error)?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, AppError> {
        self.conn
            .lock()
            .map_err(|_| AppError::new(error_code::CONFIG_DB_ERROR, "配置数据库连接异常", false))
    }

    pub fn list_connections(&self) -> Result<Vec<ConnectionRecord>, AppError> {
        let conn = self.lock()?;
        let mut statement = conn
            .prepare(
                "SELECT id, name, provider, endpoint, region, bucket, allow_http,
                        has_credential, created_at, updated_at, last_used_at
                   FROM connections
                  ORDER BY COALESCE(last_used_at, 0) DESC, created_at DESC",
            )
            .map_err(map_sqlite_error)?;
        let rows = statement
            .query_map([], row_to_connection)
            .map_err(map_sqlite_error)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(map_sqlite_error)
    }

    pub fn get_connection(&self, id: &str) -> Result<Option<ConnectionRecord>, AppError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, name, provider, endpoint, region, bucket, allow_http,
                    has_credential, created_at, updated_at, last_used_at
               FROM connections WHERE id = ?1",
            params![id],
            row_to_connection,
        )
        .optional()
        .map_err(map_sqlite_error)
    }

    /// Inserts or updates a connection and optionally makes it the active one
    /// in the same transaction.
    pub fn upsert_connection(
        &self,
        record: &ConnectionRecord,
        make_active: bool,
    ) -> Result<(), AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(map_sqlite_error)?;
        // Timestamps are owned by the database so callers never have to guess
        // them; created_at survives updates and last_used_at is only set on
        // insert (touch_connection moves it).
        let now = now();
        tx.execute(
            "INSERT INTO connections
                 (id, name, provider, endpoint, region, bucket, allow_http,
                  has_credential, created_at, updated_at, last_used_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, ?10)
             ON CONFLICT(id) DO UPDATE SET
                 name = excluded.name,
                 provider = excluded.provider,
                 endpoint = excluded.endpoint,
                 region = excluded.region,
                 bucket = excluded.bucket,
                 allow_http = excluded.allow_http,
                 has_credential = excluded.has_credential,
                 updated_at = excluded.updated_at",
            params![
                record.id,
                record.name,
                record.provider.as_str(),
                record.endpoint,
                record.region,
                record.bucket,
                record.allow_insecure_http as i64,
                record.has_credential as i64,
                now,
                record.last_used_at,
            ],
        )
        .map_err(map_sqlite_error)?;
        if make_active {
            set_kv(&tx, ACTIVE_CONNECTION_KEY, &record.id)?;
        }
        tx.commit().map_err(map_sqlite_error)
    }

    /// Removes the connection, its history, and the active pointer.
    pub fn delete_connection(&self, id: &str) -> Result<(), AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(map_sqlite_error)?;
        tx.execute(
            "DELETE FROM transfer_history WHERE connection_id = ?1",
            params![id],
        )
        .map_err(map_sqlite_error)?;
        tx.execute("DELETE FROM connections WHERE id = ?1", params![id])
            .map_err(map_sqlite_error)?;
        let active = active_id(&tx)?;
        if active.as_deref() == Some(id) {
            tx.execute(
                "DELETE FROM kv WHERE key = ?1",
                params![ACTIVE_CONNECTION_KEY],
            )
            .map_err(map_sqlite_error)?;
        }
        tx.commit().map_err(map_sqlite_error)
    }

    pub fn active_connection_id(&self) -> Result<Option<String>, AppError> {
        let conn = self.lock()?;
        active_id(&conn)
    }

    pub fn set_active_connection(&self, id: Option<&str>) -> Result<(), AppError> {
        let conn = self.lock()?;
        match id {
            Some(id) => set_kv(&conn, ACTIVE_CONNECTION_KEY, id),
            None => {
                conn.execute(
                    "DELETE FROM kv WHERE key = ?1",
                    params![ACTIVE_CONNECTION_KEY],
                )
                .map_err(map_sqlite_error)?;
                Ok(())
            }
        }
    }

    pub fn touch_connection(&self, id: &str) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE connections SET last_used_at = ?2 WHERE id = ?1",
            params![id, now()],
        )
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    pub fn update_bucket(&self, id: &str, bucket: Option<&str>) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE connections SET bucket = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, bucket, now()],
        )
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    pub fn set_has_credential(&self, id: &str, has_credential: bool) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE connections SET has_credential = ?2 WHERE id = ?1",
            params![id, has_credential as i64],
        )
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    pub fn load_settings(&self) -> Result<AppSettings, AppError> {
        let conn = self.lock()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM kv WHERE key = ?1",
                params![SETTINGS_KEY],
                |row| row.get(0),
            )
            .optional()
            .map_err(map_sqlite_error)?;
        Ok(raw
            .and_then(|value| serde_json::from_str(&value).ok())
            .unwrap_or_default())
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), AppError> {
        let json = serde_json::to_string(settings).map_err(|error| {
            AppError::new(error_code::INTERNAL_ERROR, "应用设置序列化失败", false)
                .with_detail(error.to_string())
        })?;
        let conn = self.lock()?;
        set_kv(&conn, SETTINGS_KEY, &json)
    }

    /// History rows are keyed by (task id, attempt) so duplicate terminal
    /// events overwrite instead of piling up. `DO UPDATE` (not `OR REPLACE`)
    /// keeps the rowid stable, which the keyset cursor relies on.
    pub fn record_task(&self, entry: &TransferHistoryEntry) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO transfer_history
                 (task_id, attempt, connection_id, kind, file_name, source,
                  destination, status, bytes, error_code, finished_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(task_id, attempt) DO UPDATE SET
                 connection_id = excluded.connection_id,
                 kind = excluded.kind,
                 file_name = excluded.file_name,
                 source = excluded.source,
                 destination = excluded.destination,
                 status = excluded.status,
                 bytes = excluded.bytes,
                 error_code = excluded.error_code,
                 finished_at = excluded.finished_at",
            params![
                entry.task_id,
                entry.attempt,
                entry.connection_id,
                entry.kind,
                entry.file_name,
                entry.source,
                entry.destination,
                entry.status,
                entry.bytes,
                entry.error_code,
                entry.finished_at,
            ],
        )
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Pages the archive newest-first with a keyset cursor. The cursor is the
    /// last row of the previous page, so rows archived while the user reads
    /// cannot shift the window and cause skipped entries.
    pub fn list_history(
        &self,
        limit: u32,
        cursor: Option<HistoryCursor>,
    ) -> Result<TransferHistoryPage, AppError> {
        let conn = self.lock()?;
        let limit = limit.clamp(1, 500);
        let fetch = i64::from(limit) + 1;
        let mut rows: Vec<(TransferHistoryEntry, i64)> = Vec::new();

        match cursor {
            Some(cursor) => {
                let mut statement = conn
                    .prepare(HISTORY_CURSOR_QUERY)
                    .map_err(map_sqlite_error)?;
                let mapped = statement
                    .query_map(
                        params![cursor.finished_at, cursor.row_id, fetch],
                        history_row,
                    )
                    .map_err(map_sqlite_error)?;
                for row in mapped {
                    rows.push(row.map_err(map_sqlite_error)?);
                }
            }
            None => {
                let mut statement = conn.prepare(HISTORY_PAGE_QUERY).map_err(map_sqlite_error)?;
                let mapped = statement
                    .query_map(params![fetch], history_row)
                    .map_err(map_sqlite_error)?;
                for row in mapped {
                    rows.push(row.map_err(map_sqlite_error)?);
                }
            }
        }

        // One extra row tells us whether a next page exists without a separate
        // COUNT query; the extra row is not returned.
        let has_more = rows.len() > limit as usize;
        rows.truncate(limit as usize);
        let next_cursor = if has_more {
            rows.last().map(|(entry, row_id)| HistoryCursor {
                finished_at: entry.finished_at,
                row_id: *row_id,
            })
        } else {
            None
        };

        Ok(TransferHistoryPage {
            entries: rows.into_iter().map(|(entry, _)| entry).collect(),
            next_cursor,
        })
    }

    pub fn trim_history(&self, keep: u32) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM transfer_history
              WHERE rowid NOT IN (
                    SELECT rowid FROM transfer_history
                     ORDER BY finished_at DESC LIMIT ?1)",
            params![keep],
        )
        .map_err(map_sqlite_error)?;
        Ok(())
    }

    /// Removes every archived attempt. Running tasks live in memory and are
    /// not affected by clearing the archive.
    pub fn clear_history(&self) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM transfer_history", [])
            .map_err(map_sqlite_error)?;
        Ok(())
    }

    pub fn history_stats(&self) -> Result<TransferHistoryStats, AppError> {
        let conn = self.lock()?;
        let mut statement = conn
            .prepare("SELECT status, COUNT(*) FROM transfer_history GROUP BY status")
            .map_err(map_sqlite_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(map_sqlite_error)?;

        let mut stats = TransferHistoryStats::default();
        for row in rows {
            let (status, count) = row.map_err(map_sqlite_error)?;
            match status.as_str() {
                "succeeded" => stats.succeeded = count,
                "failed" => stats.failed = count,
                "cancelled" => stats.cancelled = count,
                _ => {}
            }
        }
        Ok(stats)
    }
}

pub fn history_keep_limit() -> u32 {
    HISTORY_KEEP
}

fn migrate(conn: &mut Connection) -> Result<(), AppError> {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(map_sqlite_error)?;
    if version >= SCHEMA_VERSION {
        return Ok(());
    }
    let tx = conn.transaction().map_err(map_sqlite_error)?;
    tx.execute_batch(SCHEMA_V1).map_err(map_sqlite_error)?;
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)
        .map_err(map_sqlite_error)?;
    tx.commit().map_err(map_sqlite_error)
}

fn active_id(conn: &Connection) -> Result<Option<String>, AppError> {
    conn.query_row(
        "SELECT value FROM kv WHERE key = ?1",
        params![ACTIVE_CONNECTION_KEY],
        |row| row.get(0),
    )
    .optional()
    .map_err(map_sqlite_error)
}

fn set_kv(conn: &Connection, key: &str, value: &str) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO kv (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(map_sqlite_error)?;
    Ok(())
}

fn history_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<(TransferHistoryEntry, i64)> {
    Ok((
        TransferHistoryEntry {
            task_id: row.get(0)?,
            attempt: row.get(1)?,
            connection_id: row.get(2)?,
            kind: row.get(3)?,
            file_name: row.get(4)?,
            source: row.get(5)?,
            destination: row.get(6)?,
            status: row.get(7)?,
            bytes: row.get(8)?,
            error_code: row.get(9)?,
            finished_at: row.get(10)?,
        },
        row.get(11)?,
    ))
}

fn row_to_connection(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConnectionRecord> {
    Ok(ConnectionRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        provider: Provider::from_db(&row.get::<_, String>(2)?),
        endpoint: row.get(3)?,
        region: row.get(4)?,
        bucket: row.get(5)?,
        allow_insecure_http: row.get::<_, i64>(6)? != 0,
        has_credential: row.get::<_, i64>(7)? != 0,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
        last_used_at: row.get(10)?,
    })
}

/// Moves an unreadable database and its WAL sidecars out of the way. Returns
/// `None` when there is nothing to move or the rename failed, so the caller
/// can surface the original error.
fn quarantine_corrupt(path: &Path) -> Option<std::path::PathBuf> {
    if !path.exists() {
        return None;
    }
    let stamp = now();
    let mut backup = path.with_file_name(format!("clouddesk.db.corrupt-{stamp}"));
    let mut counter = 1;
    while backup.exists() {
        backup = path.with_file_name(format!("clouddesk.db.corrupt-{stamp}-{counter}"));
        counter += 1;
    }
    std::fs::rename(path, &backup).ok()?;
    for suffix in ["-wal", "-shm"] {
        let source = sidecar(path, suffix);
        if source.exists() {
            let _ = std::fs::rename(&source, sidecar(&backup, suffix));
        }
    }
    Some(backup)
}

fn sidecar(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    std::path::PathBuf::from(name)
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

/// Seconds since the Unix epoch; shared with anything that stamps history.
pub fn now_seconds() -> i64 {
    now()
}

fn map_sqlite_error(error: rusqlite::Error) -> AppError {
    AppError::new(error_code::CONFIG_DB_ERROR, "本地配置数据库访问失败", false)
        .with_detail(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database() -> (tempfile::TempDir, Database) {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("test.db")).unwrap();
        (dir, db)
    }

    fn history_entry(task: &str, finished_at: i64) -> TransferHistoryEntry {
        TransferHistoryEntry {
            task_id: task.into(),
            attempt: 1,
            connection_id: None,
            kind: "upload".into(),
            file_name: format!("{task}.txt"),
            source: "C:\\tmp\\a.txt".into(),
            destination: "s3://docs/a.txt".into(),
            status: "succeeded".into(),
            bytes: 1,
            error_code: None,
            finished_at,
        }
    }

    fn history_ids(page: &TransferHistoryPage) -> Vec<&str> {
        page.entries
            .iter()
            .map(|entry| entry.task_id.as_str())
            .collect()
    }

    fn record(id: &str) -> ConnectionRecord {
        ConnectionRecord {
            id: id.into(),
            name: format!("连接 {id}"),
            provider: Provider::Minio,
            endpoint: "https://minio.example.com".into(),
            region: "us-east-1".into(),
            bucket: None,
            allow_insecure_http: false,
            has_credential: true,
            created_at: 1,
            updated_at: 1,
            last_used_at: None,
        }
    }

    #[test]
    fn stores_connections_and_tracks_the_active_one() {
        let (_dir, db) = database();
        db.upsert_connection(&record("a"), true).unwrap();
        db.upsert_connection(&record("b"), false).unwrap();

        assert_eq!(db.active_connection_id().unwrap().as_deref(), Some("a"));
        let all = db.list_connections().unwrap();
        assert_eq!(all.len(), 2);

        db.set_active_connection(Some("b")).unwrap();
        assert_eq!(db.active_connection_id().unwrap().as_deref(), Some("b"));
    }

    #[test]
    fn updates_existing_rows_without_duplicating() {
        let (_dir, db) = database();
        db.upsert_connection(&record("a"), true).unwrap();

        let mut updated = record("a");
        updated.name = "重命名".into();
        updated.bucket = Some("docs".into());
        db.upsert_connection(&updated, true).unwrap();

        let all = db.list_connections().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].name, "重命名");
        assert_eq!(all[0].bucket.as_deref(), Some("docs"));
    }

    #[test]
    fn deleting_a_connection_clears_the_active_pointer() {
        let (_dir, db) = database();
        db.upsert_connection(&record("a"), true).unwrap();

        db.delete_connection("a").unwrap();

        assert!(db.list_connections().unwrap().is_empty());
        assert_eq!(db.active_connection_id().unwrap(), None);
    }

    #[test]
    fn settings_round_trip() {
        let (_dir, db) = database();
        assert!(db.load_settings().unwrap().close_to_tray);

        let settings = AppSettings {
            default_download_dir: Some("C:\\Downloads".into()),
            close_to_tray: false,
        };
        db.save_settings(&settings).unwrap();

        let loaded = db.load_settings().unwrap();
        assert_eq!(
            loaded.default_download_dir.as_deref(),
            Some("C:\\Downloads")
        );
        assert!(!loaded.close_to_tray);
    }

    #[test]
    fn history_is_keyed_by_task_and_attempt() {
        let (_dir, db) = database();
        let mut entry = TransferHistoryEntry {
            task_id: "task-1".into(),
            attempt: 1,
            connection_id: Some("a".into()),
            kind: "upload".into(),
            file_name: "a.txt".into(),
            source: "C:\\a.txt".into(),
            destination: "docs/a.txt".into(),
            status: "running".into(),
            bytes: 1,
            error_code: None,
            finished_at: 10,
        };
        db.record_task(&entry).unwrap();

        entry.status = "succeeded".into();
        entry.bytes = 100;
        db.record_task(&entry).unwrap();

        let history = db.list_history(10, None).unwrap().entries;
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].status, "succeeded");
        assert_eq!(history[0].bytes, 100);
    }

    #[test]
    fn pages_history_by_cursor_and_breaks_ties_with_rowid() {
        let (_dir, db) = database();
        for (task, finished_at) in [("a", 100), ("b", 100), ("c", 100), ("d", 90), ("e", 80)] {
            db.record_task(&history_entry(task, finished_at)).unwrap();
        }

        // Same-second rows sort by rowid descending (c was written last).
        let first = db.list_history(2, None).unwrap();
        assert_eq!(history_ids(&first), ["c", "b"]);
        let cursor = first.next_cursor.expect("first page has more");

        let second = db.list_history(2, Some(cursor)).unwrap();
        assert_eq!(history_ids(&second), ["a", "d"]);
        let cursor = second.next_cursor.expect("second page has more");

        let third = db.list_history(2, Some(cursor)).unwrap();
        assert_eq!(history_ids(&third), ["e"]);
        assert!(third.next_cursor.is_none());
    }

    #[test]
    fn cursor_pages_ignore_rows_archived_after_the_first_page() {
        let (_dir, db) = database();
        for (task, finished_at) in [("t1", 100), ("t2", 90), ("t3", 80), ("t4", 70)] {
            db.record_task(&history_entry(task, finished_at)).unwrap();
        }

        let first = db.list_history(2, None).unwrap();
        assert_eq!(history_ids(&first), ["t1", "t2"]);

        // A newer archive landing between requests must not shift the window:
        // resuming from t2 still yields t3 and t4, without duplicates.
        db.record_task(&history_entry("late", 200)).unwrap();

        let second = db.list_history(2, first.next_cursor).unwrap();
        assert_eq!(history_ids(&second), ["t3", "t4"]);
        assert!(second.next_cursor.is_none());
    }

    #[test]
    fn empty_history_has_no_next_cursor() {
        let (_dir, db) = database();

        let page = db.list_history(10, None).unwrap();

        assert!(page.entries.is_empty());
        assert!(page.next_cursor.is_none());
    }

    #[test]
    fn limit_one_walks_same_second_rows() {
        let (_dir, db) = database();
        for task in ["a", "b", "c"] {
            db.record_task(&history_entry(task, 100)).unwrap();
        }

        let mut cursor = None;
        let mut seen = Vec::new();
        loop {
            let page = db.list_history(1, cursor).unwrap();
            seen.extend(page.entries.into_iter().map(|entry| entry.task_id));
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => break,
            }
        }

        assert_eq!(seen, ["c", "b", "a"]);
    }

    #[test]
    fn duplicate_terminal_event_keeps_the_row_in_place() {
        let (_dir, db) = database();
        for (task, finished_at) in [("a", 100), ("b", 100), ("c", 100), ("d", 90)] {
            db.record_task(&history_entry(task, finished_at)).unwrap();
        }

        let first = db.list_history(2, None).unwrap();
        assert_eq!(history_ids(&first), ["c", "b"]);

        // A duplicate terminal event rewrites `a`; the upsert must keep its
        // rowid stable so it stays inside the cursor's remaining range.
        db.record_task(&history_entry("a", 100)).unwrap();

        let second = db.list_history(2, first.next_cursor).unwrap();
        assert_eq!(history_ids(&second), ["a", "d"]);
        assert!(second.next_cursor.is_none());
    }

    #[test]
    fn cursor_after_clearing_the_archive_returns_an_empty_page() {
        let (_dir, db) = database();
        db.record_task(&history_entry("a", 100)).unwrap();
        db.record_task(&history_entry("b", 90)).unwrap();
        let cursor = db.list_history(1, None).unwrap().next_cursor.unwrap();

        db.clear_history().unwrap();

        let page = db.list_history(1, Some(cursor)).unwrap();
        assert!(page.entries.is_empty());
        assert!(page.next_cursor.is_none());
    }

    #[test]
    fn limit_is_clamped_to_the_supported_range() {
        let (_dir, db) = database();
        // Enough rows that the upper clamp is observable.
        for index in 0..501 {
            let task = format!("t{index}");
            db.record_task(&history_entry(&task, 100 - i64::from(index)))
                .unwrap();
        }

        assert_eq!(db.list_history(0, None).unwrap().entries.len(), 1);
        assert_eq!(db.list_history(10_000, None).unwrap().entries.len(), 500);
    }

    #[test]
    fn clearing_history_removes_every_attempt() {
        let (_dir, db) = database();
        let mut entry = TransferHistoryEntry {
            task_id: "task-1".into(),
            attempt: 1,
            connection_id: Some("a".into()),
            kind: "download".into(),
            file_name: "a.txt".into(),
            source: "s3://docs/a.txt".into(),
            destination: "C:\\a.txt".into(),
            status: "succeeded".into(),
            bytes: 10,
            error_code: None,
            finished_at: 10,
        };
        db.record_task(&entry).unwrap();
        entry.attempt = 2;
        entry.status = "failed".into();
        entry.error_code = Some("TRANSFER_FAILED".into());
        db.record_task(&entry).unwrap();
        assert_eq!(db.list_history(10, None).unwrap().entries.len(), 2);

        db.clear_history().unwrap();

        assert!(db.list_history(10, None).unwrap().entries.is_empty());
    }

    #[test]
    fn history_stats_counts_terminal_attempts() {
        let (_dir, db) = database();
        let entry = |task: &str, attempt: i64, status: &str| TransferHistoryEntry {
            task_id: task.into(),
            attempt,
            connection_id: None,
            kind: "upload".into(),
            file_name: "a.txt".into(),
            source: "C:\\a.txt".into(),
            destination: "s3://docs/a.txt".into(),
            status: status.into(),
            bytes: 1,
            error_code: None,
            finished_at: 10,
        };
        db.record_task(&entry("a", 1, "succeeded")).unwrap();
        db.record_task(&entry("b", 1, "failed")).unwrap();
        db.record_task(&entry("b", 2, "cancelled")).unwrap();
        db.record_task(&entry("c", 1, "succeeded")).unwrap();

        let stats = db.history_stats().unwrap();

        assert_eq!(stats.succeeded, 2);
        assert_eq!(stats.failed, 1);
        assert_eq!(stats.cancelled, 1);

        db.clear_history().unwrap();
        let cleared = db.history_stats().unwrap();
        assert_eq!(cleared.succeeded, 0);
        assert_eq!(cleared.failed, 0);
        assert_eq!(cleared.cancelled, 0);
    }

    #[test]
    fn persists_the_credential_flag() {
        let (_dir, db) = database();
        let mut without_credentials = record("a");
        without_credentials.has_credential = false;
        db.upsert_connection(&without_credentials, true).unwrap();

        let stored = db.get_connection("a").unwrap().unwrap();
        assert!(!stored.has_credential);
    }

    #[test]
    fn recovers_from_a_corrupt_database_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("clouddesk.db");
        std::fs::write(&path, b"this is not a sqlite database").unwrap();

        let db = Database::open(&path).unwrap();

        assert!(db.list_connections().unwrap().is_empty());
        let backup = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .contains("clouddesk.db.corrupt-")
            });
        assert!(backup, "the unreadable file should be preserved");
    }

    #[test]
    fn history_survives_reopening_the_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        {
            let db = Database::open(&path).unwrap();
            db.upsert_connection(&record("a"), true).unwrap();
        }
        let db = Database::open(&path).unwrap();
        assert_eq!(db.list_connections().unwrap().len(), 1);
        assert_eq!(db.active_connection_id().unwrap().as_deref(), Some("a"));
    }
}
