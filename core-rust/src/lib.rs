pub mod config;
pub mod db;
pub mod download;
pub mod error;
pub mod home;
pub mod library;
pub mod metadata;
pub mod models;
pub mod music;
pub mod scraper;
pub mod subtitle;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use db::Database;
use error::CoreError;
use models::{
    AddCollectionItemInput, ArtistDetail, BackupImportSummary, BatchPackage, CacheCleanResult,
    CollectionItem, CollectionItemEntry, CollectionSummary, DownloadJob, EpisodeStreamInfo,
    GenreItem, HomeCardItem, HomeFeed, LibraryItem, LocalMediaFolder, LocalMediaItem,
    LocalScanSummary, LocalSubtitle, LyricsResult, MediaDetailResponse, MediaItem, MetadataDetail,
    MusicHomeFeed, MusicStreamResult, MusicTrack, PlaybackTarget, ProfileInfo, QueueItem,
    QueueItemInput, SaveWatchHistoryInput, ScheduleDay, ScrapingSource, SearchHistoryEntry,
    SeasonItem, SourcePingResult, StorageSummary, StreamSource, UpdateLocalMediaInput,
    UpsertLibraryItemInput, WatchHistoryItem,
};
use scraper::generic::GenericHtmlProvider;
use scraper::MediaProvider;

uniffi::setup_scaffolding!();

const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Builds the shared rustls-backed HTTP client with 15s timeout and standard desktop browser headers.
pub fn build_http_client() -> Result<reqwest::Client, CoreError> {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        reqwest::header::ACCEPT,
        reqwest::header::HeaderValue::from_static(
            "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        ),
    );
    headers.insert(
        reqwest::header::ACCEPT_LANGUAGE,
        reqwest::header::HeaderValue::from_static("id-ID,id;q=0.9,en-US;q=0.8,en;q=0.7"),
    );

    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(DEFAULT_USER_AGENT)
        .default_headers(headers)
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
        std::fs::create_dir_all(root.join("uploads"))?;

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

    pub fn update_source(
        &self,
        source_id: String,
        base_url: Option<String>,
        search_path_template: Option<String>,
        is_enabled: Option<bool>,
    ) -> Result<ScrapingSource, CoreError> {
        config::update_source(
            &self.db,
            &source_id,
            base_url,
            search_path_template,
            is_enabled,
        )
    }

    pub fn list_sources(&self) -> Result<Vec<ScrapingSource>, CoreError> {
        config::list_sources(&self.db)
    }

    pub fn get_download_status(&self, download_id: String) -> Result<DownloadJob, CoreError> {
        download::get_download_status(&self.db, &download_id)
    }

    pub fn list_downloads(&self, status: Option<String>) -> Result<Vec<DownloadJob>, CoreError> {
        download::list_downloads(&self.db, status.as_deref())
    }

    pub fn list_watch_history(&self, limit: u32) -> Result<Vec<WatchHistoryItem>, CoreError> {
        download::list_watch_history(&self.db, limit)
    }

    pub fn list_watch_history_filtered(
        &self,
        media_type: Option<String>,
        sort: Option<String>,
        limit: u32,
    ) -> Result<Vec<WatchHistoryItem>, CoreError> {
        download::list_watch_history_filtered(
            &self.db,
            media_type.as_deref(),
            sort.as_deref(),
            limit,
        )
    }

    pub fn save_watch_history(&self, input: SaveWatchHistoryInput) -> Result<(), CoreError> {
        download::save_watch_history_rich(&self.db, input)
    }

    pub fn delete_watch_history(
        &self,
        media_id: String,
        episode_id: String,
    ) -> Result<(), CoreError> {
        download::delete_watch_history(&self.db, &media_id, &episode_id)
    }

    pub fn clear_watch_history(&self, media_type: Option<String>) -> Result<(), CoreError> {
        download::clear_watch_history(&self.db, media_type.as_deref())
    }

    pub fn list_subtitles(
        &self,
        media_id: String,
        ep_id: String,
    ) -> Result<Vec<LocalSubtitle>, CoreError> {
        subtitle::list_subtitles(&self.db, &media_id, &ep_id)
    }

    pub fn resolve_playback(
        &self,
        media_id: String,
        ep_id: String,
        fallback_stream: String,
    ) -> Result<PlaybackTarget, CoreError> {
        download::resolve_playback(&self.db, &media_id, &ep_id, &fallback_stream)
    }

    pub fn save_watch_progress(
        &self,
        media_id: String,
        ep_id: String,
        pos_ms: i64,
        dur_ms: i64,
    ) -> Result<(), CoreError> {
        download::save_watch_progress(&self.db, &media_id, &ep_id, pos_ms, dur_ms)
    }

    pub fn attach_local_subtitle(
        &self,
        media_id: String,
        ep_id: String,
        lang: String,
        file_path: String,
    ) -> Result<String, CoreError> {
        subtitle::attach_local_subtitle(&self.db, &media_id, &ep_id, &lang, &file_path)
    }

    // --- Feature 1: Unified Collections / Playlists ---

    pub fn list_collections(
        &self,
        kind: Option<String>,
    ) -> Result<Vec<CollectionSummary>, CoreError> {
        library::collections::list_collections(&self.db, kind.as_deref())
    }

    pub fn create_collection(
        &self,
        name: String,
        description: Option<String>,
        kind: Option<String>,
        cover_url: Option<String>,
    ) -> Result<CollectionSummary, CoreError> {
        library::collections::create_collection(&self.db, &name, description, kind, cover_url)
    }

    pub fn update_collection(
        &self,
        collection_id: String,
        name: Option<String>,
        description: Option<String>,
        cover_url: Option<String>,
    ) -> Result<CollectionSummary, CoreError> {
        library::collections::update_collection(
            &self.db,
            &collection_id,
            name,
            description,
            cover_url,
        )
    }

    pub fn delete_collection(&self, collection_id: String) -> Result<(), CoreError> {
        library::collections::delete_collection(&self.db, &collection_id)
    }

    pub fn list_collection_items(
        &self,
        collection_id: String,
        media_type: Option<String>,
    ) -> Result<Vec<CollectionItemEntry>, CoreError> {
        library::collections::list_collection_items(
            &self.db,
            &collection_id,
            media_type.as_deref(),
        )
    }

    pub fn add_collection_item(
        &self,
        collection_id: String,
        item: AddCollectionItemInput,
    ) -> Result<CollectionItemEntry, CoreError> {
        library::collections::add_collection_item(&self.db, &collection_id, item)
    }

    pub fn remove_collection_item(
        &self,
        collection_id: String,
        media_id: String,
    ) -> Result<(), CoreError> {
        library::collections::remove_collection_item(&self.db, &collection_id, &media_id)
    }

    pub fn reorder_collection_items(
        &self,
        collection_id: String,
        media_ids: Vec<String>,
    ) -> Result<(), CoreError> {
        library::collections::reorder_collection_items(&self.db, &collection_id, &media_ids)
    }

    // --- Feature 2: Unified Library & Favorites ---

    pub fn list_library(
        &self,
        media_type: Option<String>,
        status: Option<String>,
        favorite_only: bool,
    ) -> Result<Vec<LibraryItem>, CoreError> {
        library::favorites::list_library(
            &self.db,
            media_type.as_deref(),
            status.as_deref(),
            favorite_only,
        )
    }

    pub fn upsert_library_item(
        &self,
        item: UpsertLibraryItemInput,
    ) -> Result<LibraryItem, CoreError> {
        library::favorites::upsert_library_item(&self.db, item)
    }

    pub fn toggle_favorite(
        &self,
        media_id: String,
        is_favorite: bool,
    ) -> Result<LibraryItem, CoreError> {
        library::favorites::toggle_favorite(&self.db, &media_id, is_favorite)
    }

    pub fn remove_library_item(&self, media_id: String) -> Result<(), CoreError> {
        library::favorites::remove_library_item(&self.db, &media_id)
    }

    // --- Feature 4: Unified Playback Queue (Up Next) ---

    pub fn list_queue(&self) -> Result<Vec<QueueItem>, CoreError> {
        library::queue::list_queue(&self.db)
    }

    pub fn enqueue_items(
        &self,
        items: Vec<QueueItemInput>,
        mode: String,
    ) -> Result<Vec<QueueItem>, CoreError> {
        library::queue::enqueue_items(&self.db, items, &mode)
    }

    pub fn remove_queue_item(&self, queue_id: String) -> Result<(), CoreError> {
        library::queue::remove_queue_item(&self.db, &queue_id)
    }

    pub fn clear_queue(&self) -> Result<(), CoreError> {
        library::queue::clear_queue(&self.db)
    }

    // --- Feature 5: Unified Search History ---

    pub fn record_search_history(
        &self,
        query: String,
        scope: Option<String>,
    ) -> Result<SearchHistoryEntry, CoreError> {
        library::search_history::record_search(&self.db, &query, scope.as_deref())
    }

    pub fn list_search_history(
        &self,
        scope: Option<String>,
        limit: u32,
    ) -> Result<Vec<SearchHistoryEntry>, CoreError> {
        library::search_history::list_search_history(&self.db, scope.as_deref(), limit)
    }

    pub fn delete_search_history(
        &self,
        query: Option<String>,
        scope: Option<String>,
    ) -> Result<(), CoreError> {
        library::search_history::delete_search_history(
            &self.db,
            query.as_deref(),
            scope.as_deref(),
        )
    }

    // --- Feature 6: Offline Storage & Cache Cleaner ---

    pub fn get_storage_summary(&self) -> Result<StorageSummary, CoreError> {
        library::storage::get_storage_summary(&self.db, &self.data_dir)
    }

    pub fn clean_expired_cache(&self) -> Result<CacheCleanResult, CoreError> {
        library::storage::clean_expired_cache(&self.db)
    }

    // --- Feature 7: Local Backup Export / Import JSON ---

    pub fn export_backup_json(&self) -> Result<String, CoreError> {
        library::backup::export_backup_json(&self.db)
    }

    pub fn import_backup_json(
        &self,
        backup_json: String,
        merge: bool,
    ) -> Result<BackupImportSummary, CoreError> {
        library::backup::import_backup_json(&self.db, &backup_json, merge)
    }

    // --- Feature 8: Multi-Profile Lokal ---

    pub fn list_profiles(&self) -> Result<Vec<ProfileInfo>, CoreError> {
        library::profiles::list_profiles(&self.db)
    }

    pub fn get_active_profile(&self) -> Result<ProfileInfo, CoreError> {
        library::profiles::get_active_profile(&self.db)
    }

    pub fn create_profile(
        &self,
        name: String,
        avatar_color: Option<String>,
        pin: Option<String>,
        is_kids: bool,
    ) -> Result<ProfileInfo, CoreError> {
        library::profiles::create_profile(&self.db, &name, avatar_color, pin, is_kids)
    }

    pub fn update_profile(
        &self,
        profile_id: String,
        name: Option<String>,
        avatar_color: Option<String>,
        pin: Option<String>,
        is_kids: Option<bool>,
    ) -> Result<ProfileInfo, CoreError> {
        library::profiles::update_profile(&self.db, &profile_id, name, avatar_color, pin, is_kids)
    }

    pub fn switch_profile(
        &self,
        profile_id: String,
        pin: Option<String>,
    ) -> Result<ProfileInfo, CoreError> {
        library::profiles::switch_profile(&self.db, &profile_id, pin.as_deref())
    }

    pub fn delete_profile(&self, profile_id: String) -> Result<(), CoreError> {
        library::profiles::delete_profile(&self.db, &profile_id)
    }

    // --- Feature 9: Local Media Auto-Detect, Import, Edit & Auto-Match ---

    pub fn add_local_folder(
        &self,
        path: String,
        media_type: Option<String>,
        recursive: bool,
    ) -> Result<LocalMediaFolder, CoreError> {
        library::local_media::add_local_folder(&self.db, &path, media_type.as_deref(), recursive)
    }

    pub fn list_local_folders(&self) -> Result<Vec<LocalMediaFolder>, CoreError> {
        library::local_media::list_local_folders(&self.db)
    }

    pub fn remove_local_folder(&self, folder_id: String) -> Result<(), CoreError> {
        library::local_media::remove_local_folder(&self.db, &folder_id)
    }

    pub fn list_local_media(
        &self,
        media_type: Option<String>,
        query: Option<String>,
    ) -> Result<Vec<LocalMediaItem>, CoreError> {
        library::local_media::list_local_media(&self.db, media_type.as_deref(), query.as_deref())
    }

    pub fn get_local_media(&self, local_id: String) -> Result<LocalMediaItem, CoreError> {
        library::local_media::get_local_media(&self.db, &local_id)
    }

    pub fn update_local_media(
        &self,
        local_id: String,
        input: UpdateLocalMediaInput,
    ) -> Result<LocalMediaItem, CoreError> {
        library::local_media::update_local_media(&self.db, &local_id, input)
    }

    pub fn delete_local_media(
        &self,
        local_id: String,
        delete_file_from_disk: bool,
    ) -> Result<(), CoreError> {
        library::local_media::delete_local_media(&self.db, &local_id, delete_file_from_disk)
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl CoreEngine {
    pub async fn sync_remote_config(&self, config_url: String) -> Result<u32, CoreError> {
        config::sync_remote_config(&self.db, &self.http_client, &config_url).await
    }

    pub async fn ping_source(&self, source_id: String) -> Result<SourcePingResult, CoreError> {
        config::ping_source(&self.db, &self.http_client, &source_id).await
    }

    pub async fn ping_all_sources(&self) -> Result<Vec<SourcePingResult>, CoreError> {
        config::ping_all_sources(&self.db, &self.http_client).await
    }

    pub async fn search_media(
        &self,
        source_id: String,
        query: String,
        page: u32,
    ) -> Result<Vec<MediaItem>, CoreError> {
        let source = config::get_source(&self.db, &source_id)?;
        if source.source_id == "src_film_01" {
            return scraper::idlix::search_items(
                &self.db,
                &self.http_client,
                &source,
                &query,
                page,
                DEFAULT_USER_AGENT,
            )
            .await;
        }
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

    pub async fn start_download(
        &self,
        media_id: String,
        ep_id: String,
        stream_url: String,
        headers: HashMap<String, String>,
    ) -> Result<String, CoreError> {
        download::start_download(
            &self.db,
            &self.http_client,
            &self.data_dir,
            &media_id,
            &ep_id,
            &stream_url,
            headers,
        )
        .await
    }

    pub async fn delete_download(&self, download_id: String) -> Result<(), CoreError> {
        download::delete_download(&self.db, &download_id).await
    }

    pub async fn download_subtitle(
        &self,
        media_id: String,
        ep_id: String,
        lang: String,
        sub_url: String,
    ) -> Result<String, CoreError> {
        subtitle::download_subtitle(
            &self.db,
            &self.http_client,
            &self.data_dir,
            &media_id,
            &ep_id,
            &lang,
            &sub_url,
        )
        .await
    }

    pub async fn get_home_feed(&self) -> Result<HomeFeed, CoreError> {
        home::get_home_feed(&self.db, &self.http_client).await
    }

    pub async fn get_anime_home(&self) -> Result<HomeFeed, CoreError> {
        home::get_anime_home(&self.db, &self.http_client).await
    }

    pub async fn get_anime_home_filtered(
        &self,
        source_id: Option<String>,
    ) -> Result<HomeFeed, CoreError> {
        home::get_anime_home_filtered(&self.db, &self.http_client, source_id.as_deref()).await
    }

    pub async fn get_movies_home(&self) -> Result<HomeFeed, CoreError> {
        home::get_movies_home(&self.db, &self.http_client).await
    }

    pub async fn get_movies_home_filtered(
        &self,
        source_id: Option<String>,
    ) -> Result<HomeFeed, CoreError> {
        home::get_movies_home_filtered(&self.db, &self.http_client, source_id.as_deref()).await
    }

    pub async fn get_anime_schedule(
        &self,
        day: Option<String>,
    ) -> Result<Vec<ScheduleDay>, CoreError> {
        home::get_anime_schedule(&self.db, &self.http_client, day.as_deref()).await
    }

    pub async fn get_anime_list_section(
        &self,
        section: String,
        page: u32,
    ) -> Result<Vec<HomeCardItem>, CoreError> {
        home::get_anime_list_section(&self.db, &self.http_client, &section, page).await
    }

    pub async fn get_anime_batch_list(
        &self,
        batch_type: Option<String>,
        page: u32,
    ) -> Result<Vec<HomeCardItem>, CoreError> {
        home::get_anime_batch_list(&self.db, &self.http_client, batch_type.as_deref(), page).await
    }

    pub async fn list_genres(&self, category: Option<String>) -> Result<Vec<GenreItem>, CoreError> {
        home::list_genres(&self.db, &self.http_client, category.as_deref()).await
    }

    pub async fn browse_by_genre(
        &self,
        slug: String,
        source_id: Option<String>,
        category: Option<String>,
        page: u32,
    ) -> Result<Vec<HomeCardItem>, CoreError> {
        home::browse_by_genre(
            &self.db,
            &self.http_client,
            &slug,
            source_id.as_deref(),
            category.as_deref(),
            page,
        )
        .await
    }

    pub async fn list_anime_seasons(&self) -> Result<Vec<SeasonItem>, CoreError> {
        home::list_anime_seasons(&self.db, &self.http_client).await
    }

    pub async fn browse_anime_season(
        &self,
        slug: String,
        page: u32,
    ) -> Result<Vec<HomeCardItem>, CoreError> {
        home::browse_anime_season(&self.db, &self.http_client, &slug, page).await
    }

    pub async fn list_movie_catalog(
        &self,
        media_type: Option<String>,
    ) -> Result<Vec<HomeCardItem>, CoreError> {
        home::list_movie_catalog(&self.db, &self.http_client, media_type.as_deref()).await
    }

    pub async fn list_movie_catalog_filtered(
        &self,
        media_type: Option<String>,
        source_id: Option<String>,
        page: u32,
    ) -> Result<Vec<HomeCardItem>, CoreError> {
        home::list_movie_catalog_filtered(
            &self.db,
            &self.http_client,
            media_type.as_deref(),
            source_id.as_deref(),
            page,
        )
        .await
    }

    pub async fn list_movie_collections(&self) -> Result<Vec<CollectionItem>, CoreError> {
        home::list_movie_collections(&self.db, &self.http_client).await
    }

    pub async fn get_media_detail(
        &self,
        source_id: String,
        page_url: String,
        enrich: bool,
    ) -> Result<MediaDetailResponse, CoreError> {
        home::get_media_detail(&self.db, &self.http_client, &source_id, &page_url, enrich).await
    }

    pub async fn get_episode_streams(
        &self,
        source_id: String,
        page_url: String,
    ) -> Result<EpisodeStreamInfo, CoreError> {
        home::get_episode_streams(
            &self.db,
            &self.http_client,
            &source_id,
            &page_url,
            DEFAULT_USER_AGENT,
        )
        .await
    }

    pub async fn resolve_mirror_stream(
        &self,
        source_id: String,
        data_content: String,
    ) -> Result<Option<String>, CoreError> {
        home::resolve_mirror_stream(&self.db, &self.http_client, &source_id, &data_content).await
    }

    pub async fn get_batch_downloads(
        &self,
        source_id: String,
        page_url: String,
    ) -> Result<Vec<BatchPackage>, CoreError> {
        home::get_batch_downloads(&self.db, &self.http_client, &source_id, &page_url).await
    }

    pub async fn search_all(
        &self,
        query: String,
        category: Option<String>,
        source_id: Option<String>,
        page: u32,
    ) -> Result<Vec<MediaItem>, CoreError> {
        let scope = match category.as_deref() {
            Some("movie") | Some("series") => Some("film"),
            Some("anime") => Some("anime"),
            _ => Some("all"),
        };
        let _ = library::search_history::record_search(&self.db, &query, scope);
        home::search_all(
            &self.db,
            &self.http_client,
            &query,
            category.as_deref(),
            source_id.as_deref(),
            page,
            DEFAULT_USER_AGENT,
        )
        .await
    }

    pub async fn get_music_home(&self) -> Result<MusicHomeFeed, CoreError> {
        music::get_music_home(&self.db, &self.http_client).await
    }

    pub async fn get_music_home_filtered(
        &self,
        source: Option<String>,
    ) -> Result<MusicHomeFeed, CoreError> {
        music::get_music_home_filtered(&self.db, &self.http_client, source.as_deref()).await
    }

    pub async fn search_music(
        &self,
        query: String,
        source: Option<String>,
        limit: u32,
    ) -> Result<Vec<MusicTrack>, CoreError> {
        let _ = library::search_history::record_search(&self.db, &query, Some("music"));
        music::search_music(&self.db, &self.http_client, &query, source.as_deref(), limit).await
    }

    pub async fn get_music_stream(
        &self,
        source: String,
        track_id: String,
        stream_hint: Option<String>,
        title: Option<String>,
        artist: Option<String>,
    ) -> Result<MusicStreamResult, CoreError> {
        music::get_music_stream(
            &self.db,
            &self.http_client,
            &source,
            &track_id,
            stream_hint.as_deref(),
            title.as_deref(),
            artist.as_deref(),
        )
        .await
    }

    pub async fn get_lyrics(
        &self,
        track_name: String,
        artist_name: Option<String>,
        duration_secs: Option<u32>,
    ) -> Result<LyricsResult, CoreError> {
        music::get_lyrics(
            &self.db,
            &self.http_client,
            &track_name,
            artist_name.as_deref(),
            duration_secs,
        )
        .await
    }

    pub async fn get_artist_info(&self, artist_name: String) -> Result<ArtistDetail, CoreError> {
        music::get_artist_info(&self.http_client, &artist_name).await
    }

    pub async fn scan_local_folder(
        &self,
        folder_id: String,
        auto_match: bool,
        prune_missing: bool,
    ) -> Result<LocalScanSummary, CoreError> {
        library::local_media::scan_local_folder(
            &self.db,
            &self.http_client,
            &folder_id,
            auto_match,
            prune_missing,
        )
        .await
    }

    pub async fn import_local_file(
        &self,
        file_path: String,
        media_type: Option<String>,
        auto_match: bool,
    ) -> Result<LocalMediaItem, CoreError> {
        library::local_media::import_local_file(
            &self.db,
            &self.http_client,
            &file_path,
            media_type.as_deref(),
            auto_match,
        )
        .await
    }

    pub async fn auto_match_local_media(
        &self,
        local_id: String,
        custom_query: Option<String>,
        custom_media_type: Option<String>,
    ) -> Result<LocalMediaItem, CoreError> {
        library::local_media::auto_match_local_media(
            &self.db,
            &self.http_client,
            &local_id,
            custom_query.as_deref(),
            custom_media_type.as_deref(),
        )
        .await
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
