use std::collections::HashMap;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct ScrapingSource {
    pub source_id: String,
    pub category: String,
    pub base_url: String,
    pub search_path_template: String,
    pub item_selector: Option<String>,
    pub title_selector: Option<String>,
    pub link_selector: Option<String>,
    pub poster_selector: Option<String>,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct SourcePingResult {
    pub source_id: String,
    pub category: String,
    pub base_url: String,
    pub final_url: Option<String>,
    pub is_enabled: bool,
    pub reachable: bool,
    pub redirected: bool,
    pub http_status: Option<u32>,
    pub latency_ms: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct MediaItem {
    pub media_id: String,
    pub source_id: String,
    pub raw_title: String,
    pub page_url: String,
    pub thumbnail_url: Option<String>,
    pub category: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct RemoteSubtitle {
    pub url: String,
    pub language: String,
    pub format: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct StreamSource {
    pub stream_url: String,
    pub quality: String,
    pub is_hls: bool,
    pub headers: HashMap<String, String>,
    pub subtitles: Vec<RemoteSubtitle>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct LocalSubtitle {
    pub sub_id: String,
    pub language: String,
    pub local_path: String,
    pub format: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct PlaybackTarget {
    pub is_local: bool,
    pub uri: String,
    pub headers: HashMap<String, String>,
    pub subtitles: Vec<LocalSubtitle>,
    pub resume_position_ms: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct CreditPerson {
    /// "director" | "cast" | "character_va"
    pub role_type: String,
    pub name: String,
    pub character: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct MetadataDetail {
    pub cache_key: String,
    pub provider: String,
    pub external_id: Option<String>,
    pub clean_title: String,
    pub overview: Option<String>,
    pub poster_url: Option<String>,
    pub backdrop_url: Option<String>,
    pub rating: Option<f64>,
    pub release_year: Option<i32>,
    pub genres: Vec<String>,
    pub studios: Vec<String>,
    pub trailer_youtube_id: Option<String>,
    pub credits: Vec<CreditPerson>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct DownloadJob {
    pub download_id: String,
    pub media_id: String,
    pub episode_id: String,
    pub local_path: String,
    pub file_size_bytes: i64,
    pub downloaded_bytes: i64,
    pub status: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct WatchHistoryItem {
    pub media_id: String,
    pub episode_id: String,
    pub last_position_ms: i64,
    pub duration_ms: i64,
    pub updated_at: i64,
    pub media_type: String,
    pub source_id: String,
    pub title: String,
    pub thumbnail_url: Option<String>,
    pub page_url: String,
    pub play_count: i64,
    pub is_completed: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct SaveWatchHistoryInput {
    pub media_id: String,
    pub episode_id: String,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub media_type: Option<String>,
    pub source_id: Option<String>,
    pub title: Option<String>,
    pub thumbnail_url: Option<String>,
    pub page_url: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct HomeCardItem {
    pub media_id: String,
    pub source_id: String,
    pub category: String,
    pub raw_title: String,
    pub page_url: String,
    pub thumbnail_url: Option<String>,
    pub badge: Option<String>,
    pub subtitle_meta: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct HeroItem {
    pub media_id: String,
    pub source_id: String,
    pub category: String,
    pub title: String,
    pub overview: Option<String>,
    pub poster_url: Option<String>,
    pub backdrop_url: Option<String>,
    pub rating: Option<f64>,
    pub release_year: Option<i32>,
    pub page_url: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct HomeRow {
    pub row_id: String,
    pub title: String,
    /// "local_history" | "local_downloads" | "remote_carousel"
    pub kind: String,
    pub source_id: Option<String>,
    pub more_endpoint: Option<String>,
    pub items: Vec<HomeCardItem>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct HomeFeed {
    pub hero: Vec<HeroItem>,
    pub rows: Vec<HomeRow>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct ScheduleEntry {
    pub media_id: String,
    pub source_id: String,
    pub title: String,
    pub page_url: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct ScheduleDay {
    pub day: String,
    pub items: Vec<ScheduleEntry>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct GenreItem {
    pub slug: String,
    pub name: String,
    pub source_id: String,
    pub category: String,
    pub url: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct SeasonItem {
    pub slug: String,
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct CollectionItem {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct EpisodeEntry {
    pub episode_id: String,
    pub title: String,
    pub page_url: String,
    pub released_at: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct DownloadMirrorLink {
    pub host: String,
    pub url: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct BatchQualityGroup {
    pub quality: String,
    pub links: Vec<DownloadMirrorLink>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct BatchPackage {
    pub title: String,
    pub qualities: Vec<BatchQualityGroup>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct MirrorStreamOption {
    pub quality: String,
    pub server_name: String,
    pub data_content: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct EpisodeStreamInfo {
    pub title: String,
    pub default_embed_url: Option<String>,
    pub direct_streams: Vec<StreamSource>,
    pub mirrors: Vec<MirrorStreamOption>,
    pub download_groups: Vec<BatchQualityGroup>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct MediaDetailResponse {
    pub media_id: String,
    pub source_id: String,
    pub category: String,
    pub raw_title: String,
    pub page_url: String,
    pub poster_url: Option<String>,
    pub synopsis: Option<String>,
    pub scraped_info: HashMap<String, String>,
    pub metadata: Option<MetadataDetail>,
    pub episodes: Vec<EpisodeEntry>,
    pub batch_packages: Vec<BatchPackage>,
}

// --- Music Models ---

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct MusicTrack {
    pub track_id: String,
    /// "ytmusic" | "soundcloud"
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: i64,
    pub thumbnail_url: Option<String>,
    pub page_url: String,
    /// SoundCloud transcoding URL or YouTube Music videoId used by `get_music_stream`.
    pub stream_hint: Option<String>,
    pub play_count: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct MusicStreamResult {
    pub track_id: String,
    pub source: String,
    pub stream_url: Option<String>,
    pub is_hls: bool,
    pub embed_url: Option<String>,
    pub headers: HashMap<String, String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct LyricLine {
    pub time_ms: i64,
    pub text: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct LyricsResult {
    pub track_name: String,
    pub artist_name: String,
    pub album_name: Option<String>,
    pub duration_secs: Option<f64>,
    pub instrumental: bool,
    pub plain_lyrics: Option<String>,
    pub synced_lyrics: Option<String>,
    pub synced_lines: Vec<LyricLine>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct ArtistAlbum {
    pub album_id: String,
    pub title: String,
    pub cover_url: Option<String>,
    pub release_date: Option<String>,
    pub record_type: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct ArtistTopTrack {
    pub track_id: String,
    pub title: String,
    pub duration_secs: i64,
    pub preview_url: Option<String>,
    pub album_title: Option<String>,
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct ArtistDetail {
    pub artist_id: String,
    pub name: String,
    pub picture_url: Option<String>,
    pub bio: Option<String>,
    pub fans_count: i64,
    pub albums_count: i64,
    pub top_tracks: Vec<ArtistTopTrack>,
    pub albums: Vec<ArtistAlbum>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct MusicHomeShelf {
    pub shelf_id: String,
    pub title: String,
    pub source: String,
    pub items: Vec<MusicTrack>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct MusicHomeFeed {
    pub shelves: Vec<MusicHomeShelf>,
}

// --- Unified Cross-Module Local Models ---

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct CollectionSummary {
    pub collection_id: String,
    pub name: String,
    pub description: Option<String>,
    /// "mixed" | "music" | "anime" | "film"
    pub kind: String,
    pub cover_url: Option<String>,
    pub item_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct CollectionItemEntry {
    pub collection_id: String,
    pub media_id: String,
    /// "anime" | "movie" | "series" | "music"
    pub media_type: String,
    pub source_id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub thumbnail_url: Option<String>,
    pub page_url: String,
    pub stream_hint: Option<String>,
    pub position: i64,
    pub added_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct AddCollectionItemInput {
    pub media_id: String,
    pub media_type: String,
    pub source_id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub thumbnail_url: Option<String>,
    pub page_url: String,
    pub stream_hint: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct LibraryItem {
    pub media_id: String,
    /// "anime" | "movie" | "series" | "music"
    pub media_type: String,
    pub source_id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub thumbnail_url: Option<String>,
    pub page_url: String,
    /// "none" | "planned" | "active" | "completed" | "on_hold" | "dropped"
    pub status: String,
    pub is_favorite: bool,
    pub user_rating: Option<f64>,
    pub notes: Option<String>,
    pub added_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct UpsertLibraryItemInput {
    pub media_id: String,
    pub media_type: String,
    pub source_id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub thumbnail_url: Option<String>,
    pub page_url: String,
    pub status: Option<String>,
    pub is_favorite: Option<bool>,
    pub user_rating: Option<f64>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct QueueItem {
    pub queue_id: String,
    pub media_id: String,
    pub episode_id: String,
    pub media_type: String,
    pub source_id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub thumbnail_url: Option<String>,
    pub page_url: String,
    pub stream_hint: Option<String>,
    pub position: i64,
    pub added_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct QueueItemInput {
    pub media_id: String,
    pub episode_id: Option<String>,
    pub media_type: String,
    pub source_id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub thumbnail_url: Option<String>,
    pub page_url: String,
    pub stream_hint: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct SearchHistoryEntry {
    pub id: i64,
    pub query: String,
    /// "all" | "anime" | "film" | "music"
    pub scope: String,
    pub searched_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct StorageSummary {
    pub downloads_bytes: i64,
    pub downloads_count: i64,
    pub subtitles_bytes: i64,
    pub subtitles_count: i64,
    pub db_bytes: i64,
    pub metadata_cache_count: i64,
    pub lyrics_cache_count: i64,
    pub total_bytes: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct CacheCleanResult {
    pub expired_metadata_removed: i64,
    pub vacuumed: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct BackupImportSummary {
    pub collections_imported: i64,
    pub collection_items_imported: i64,
    pub library_imported: i64,
    pub history_imported: i64,
    pub sources_imported: i64,
    pub settings_imported: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct ProfileInfo {
    pub profile_id: String,
    pub name: String,
    pub avatar_color: Option<String>,
    pub has_pin: bool,
    pub is_kids: bool,
    pub is_active: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

// --- Local File Import / Auto-Detect Media Library ---

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct LocalMediaFolder {
    pub folder_id: String,
    pub path: String,
    /// "auto" | "movie" | "series" | "anime" | "music"
    pub media_type: String,
    pub recursive: bool,
    pub last_scanned_at: Option<i64>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct LocalMediaItem {
    pub local_id: String,
    pub file_path: String,
    pub file_name: String,
    pub file_size_bytes: i64,
    pub extension: String,
    /// "movie" | "series" | "anime" | "music"
    pub media_type: String,
    pub title: String,
    pub clean_title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub episode_label: Option<String>,
    pub overview: Option<String>,
    pub poster_url: Option<String>,
    pub backdrop_url: Option<String>,
    pub rating: Option<f64>,
    pub release_year: Option<i32>,
    pub external_id: Option<String>,
    pub metadata_provider: Option<String>,
    pub subtitle_path: Option<String>,
    pub added_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct UpdateLocalMediaInput {
    pub title: Option<String>,
    pub media_type: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub episode_label: Option<String>,
    pub overview: Option<String>,
    pub poster_url: Option<String>,
    pub release_year: Option<i32>,
    pub subtitle_path: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct LocalScanSummary {
    pub folder_id: String,
    pub scanned_files: i64,
    pub added_or_updated: i64,
    pub matched_metadata: i64,
    pub pruned_missing: i64,
}
