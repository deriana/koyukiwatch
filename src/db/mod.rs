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
