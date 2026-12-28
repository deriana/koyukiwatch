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
pub struct MetadataDetail {
    pub cache_key: String,
    pub provider: String,
    pub external_id: Option<String>,
    pub clean_title: String,
    pub overview: Option<String>,
    pub poster_url: Option<String>,
    pub rating: Option<f64>,
    pub release_year: Option<i32>,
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
