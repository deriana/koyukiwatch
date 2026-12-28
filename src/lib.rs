pub mod db;
pub mod error;
pub mod models;

use std::path::PathBuf;
use std::sync::Arc;

use db::Database;
use error::CoreError;

uniffi::setup_scaffolding!();

/// Main embedded backend engine exposed to Desktop (Tauri) and Android Smart TV (UniFFI).
#[derive(uniffi::Object)]
pub struct CoreEngine {
    pub(crate) data_dir: PathBuf,
    pub(crate) db: Database,
}

#[uniffi::export]
impl CoreEngine {
    /// Initializes `downloads/` and `subtitles/` directories, opens SQLite WAL, and applies schema.
    #[uniffi::constructor]
    pub fn new(data_dir: String) -> Result<Arc<Self>, CoreError> {
        let root = PathBuf::from(&data_dir);
        std::fs::create_dir_all(&root)?;
        std::fs::create_dir_all(root.join("downloads"))?;
        std::fs::create_dir_all(root.join("subtitles"))?;

        let db = Database::init(&root)?;

        Ok(Arc::new(Self {
            data_dir: root,
            db,
        }))
    }
}

impl CoreEngine {
    /// Returns a reference to the underlying database wrapper (for internal modules and tests).
    pub fn database(&self) -> &Database {
        &self.db
    }

    /// Returns the engine's root data directory.
    pub fn data_dir(&self) -> &std::path::Path {
        &self.data_dir
    }
}
