use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

use crate::error::CoreError;

const SCHEMA_SQL: &str = include_str!("schema.sql");

/// Thread-safe SQLite database wrapper configured with WAL mode and foreign keys.
#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    /// Opens or creates `engine.db` inside `data_dir`, enables WAL + foreign keys, and runs migrations.
    pub fn init(data_dir: &Path) -> Result<Self, CoreError> {
        let db_path = data_dir.join("engine.db");
        let conn = Connection::open(&db_path)?;
        conn.execute_batch(SCHEMA_SQL)?;
        migrate_watch_history(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Executes a closure with a locked SQLite connection.
    pub fn with_conn<F, T>(&self, f: F) -> Result<T, CoreError>
    where
        F: FnOnce(&Connection) -> Result<T, CoreError>,
    {
        let guard = self.conn.lock().map_err(|e| CoreError::Database {
            msg: format!("Database mutex poisoned: {e}"),
        })?;
        f(&guard)
    }

    /// Executes a closure with a mutable locked SQLite connection (for transactions).
    pub fn with_conn_mut<F, T>(&self, f: F) -> Result<T, CoreError>
    where
        F: FnOnce(&mut Connection) -> Result<T, CoreError>,
    {
        let mut guard = self.conn.lock().map_err(|e| CoreError::Database {
            msg: format!("Database mutex poisoned: {e}"),
        })?;
        f(&mut guard)
    }
}

/// Returns current Unix timestamp in seconds.
pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Safely adds unified columns to legacy `watch_history` tables without data loss.
fn migrate_watch_history(conn: &Connection) -> Result<(), CoreError> {
    let mut existing = std::collections::HashSet::new();
    let mut stmt = conn.prepare("PRAGMA table_info(watch_history)")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
    for col in rows {
        existing.insert(col?);
    }

    let required = [
        ("media_type", "TEXT NOT NULL DEFAULT 'anime'"),
        ("source_id", "TEXT NOT NULL DEFAULT ''"),
        ("title", "TEXT NOT NULL DEFAULT ''"),
        ("thumbnail_url", "TEXT"),
        ("page_url", "TEXT NOT NULL DEFAULT ''"),
        ("play_count", "INTEGER NOT NULL DEFAULT 1"),
        ("is_completed", "INTEGER NOT NULL DEFAULT 0"),
    ];

    for (col_name, col_def) in required {
        if !existing.contains(col_name) {
            conn.execute(
                &format!("ALTER TABLE watch_history ADD COLUMN {col_name} {col_def}"),
                [],
            )?;
        }
    }
    Ok(())
}
