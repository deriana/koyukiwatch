pub mod config;
pub mod db;
pub mod error;
pub mod metadata;
pub mod models;
pub mod scraper;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use db::Database;
use error::CoreError;
use models::{MediaItem, MetadataDetail, ScrapingSource, StreamSource};
use scraper::generic::GenericHtmlProvider;
use scraper::MediaProvider;

uniffi::setup_scaffolding!();

const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Builds the shared rustls-backed HTTP client with 15s timeout and desktop User-Agent.
pub fn build_http_client() -> Result<reqwest::Client, CoreError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(DEFAULT_USER_AGENT)
        .gzip(true)
        .build()
        .map_err(CoreError::from)
}

/// Main embedded backend engine exposed to Desktop (Tauri) and Android Smart TV (UniFFI).
#[derive(uniffi::Object)]
pub struct CoreEngine {
    pub(crate) data_dir: PathBuf,
    pub(crate) db: Database,
    pub(crate) http_client: reqwest::Client,
}

#[uniffi::export]
impl CoreEngine {
    /// Initializes `downloads/` and `subtitles/` directories, opens SQLite WAL, applies schema, and seeds defaults.
    #[uniffi::constructor]
    pub fn new(data_dir: String) -> Result<Arc<Self>, CoreError> {
        let root = PathBuf::from(&data_dir);
        std::fs::create_dir_all(&root)?;
        std::fs::create_dir_all(root.join("downloads"))?;
        std::fs::create_dir_all(root.join("subtitles"))?;

        let db = Database::init(&root)?;
        config::defaults::seed_defaults(&db)?;
        let http_client = build_http_client()?;

        Ok(Arc::new(Self {
            data_dir: root,
            db,
            http_client,
        }))
    }

    pub fn set_setting(
        &self,
        key: String,
        value: Option<String>,
    ) -> Result<Option<String>, CoreError> {
        config::set_setting(&self.db, &key, value)
    }

    pub fn get_setting(&self, key: String) -> Result<Option<String>, CoreError> {
        config::get_setting(&self.db, &key)
    }

    pub fn update_source_url(&self, source_id: String, new_url: String) -> Result<(), CoreError> {
        config::update_source_url(&self.db, &source_id, &new_url)
    }

    pub fn list_sources(&self) -> Result<Vec<ScrapingSource>, CoreError> {
        config::list_sources(&self.db)
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl CoreEngine {
    pub async fn sync_remote_config(&self, config_url: String) -> Result<u32, CoreError> {
        config::sync_remote_config(&self.db, &self.http_client, &config_url).await
    }

    pub async fn search_media(
        &self,
        source_id: String,
        query: String,
        page: u32,
    ) -> Result<Vec<MediaItem>, CoreError> {
        let source = config::get_source(&self.db, &source_id)?;
        let provider = GenericHtmlProvider::new(DEFAULT_USER_AGENT);
        provider
            .search(&self.db, &self.http_client, &source, &query, page)
            .await
    }

    pub async fn get_stream_sources(
        &self,
        source_id: String,
        page_url: String,
    ) -> Result<Vec<StreamSource>, CoreError> {
        let source = config::get_source(&self.db, &source_id)?;
        let provider = GenericHtmlProvider::new(DEFAULT_USER_AGENT);
        provider
            .get_streams(&self.db, &self.http_client, &source, &page_url)
            .await
    }

    pub async fn fetch_metadata(
        &self,
        raw_title: String,
        category: String,
    ) -> Result<MetadataDetail, CoreError> {
        metadata::fetch_metadata(&self.db, &self.http_client, &raw_title, &category).await
    }
}

impl CoreEngine {
    /// Returns a reference to the underlying database wrapper.
    pub fn database(&self) -> &Database {
        &self.db
    }

    /// Returns the engine's root data directory.
    pub fn data_dir(&self) -> &std::path::Path {
        &self.data_dir
    }
}
