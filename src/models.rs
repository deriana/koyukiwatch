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
