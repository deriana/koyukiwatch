use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use core_rust::error::CoreError;
use core_rust::CoreEngine;
use serde::{Deserialize, Serialize};
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone)]
pub struct AppState {
    pub engine: Arc<CoreEngine>,
}

#[derive(Serialize)]
struct ApiResponse<T: Serialize> {
    ok: bool,
    data: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    meta: Option<ApiMeta>,
}

#[derive(Serialize)]
struct ApiMeta {
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    count: Option<usize>,
}

#[derive(Serialize)]
struct ApiErrorBody {
    code: &'static str,
    message: String,
}

#[derive(Serialize)]
struct ApiErrorResponse {
    ok: bool,
    error: ApiErrorBody,
}

pub struct ApiError(CoreError);

impl From<CoreError> for ApiError {
    fn from(err: CoreError) -> Self {
        Self(err)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = match &self.0 {
            CoreError::Config { .. } => (StatusCode::BAD_REQUEST, "INVALID_CONFIG"),
            CoreError::NotFound { .. } => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            CoreError::Network { .. } => (StatusCode::BAD_GATEWAY, "UPSTREAM_NETWORK_ERROR"),
            CoreError::Parse { .. } => (StatusCode::BAD_GATEWAY, "UPSTREAM_PARSE_ERROR"),
            CoreError::Database { .. } | CoreError::Io { .. } => {
                (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_STORAGE_ERROR")
            }
        };

        let body = ApiErrorResponse {
            ok: false,
            error: ApiErrorBody {
                code,
                message: self.0.to_string(),
            },
        };
        (status, Json(body)).into_response()
    }
}

fn ok<T: Serialize>(data: T) -> Json<ApiResponse<T>> {
    Json(ApiResponse {
        ok: true,
        data,
        meta: None,
    })
}

fn ok_meta<T: Serialize>(data: T, meta: ApiMeta) -> Json<ApiResponse<T>> {
    Json(ApiResponse {
        ok: true,
        data,
        meta: Some(meta),
    })
}

/// Builds the complete `/api/v1` REST API router backed by `Arc<CoreEngine>`.
pub fn build_router(engine: Arc<CoreEngine>) -> Router {
    let state = AppState { engine };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        // System
        .route("/api/v1/health", get(health))
        // Home feeds
        .route("/api/v1/home", get(home_feed))
        .route("/api/v1/home/anime", get(home_anime))
        .route("/api/v1/home/movies", get(home_movies))
        // Anime schedule, listings, batch, seasons
        .route("/api/v1/anime/schedule", get(anime_schedule))
        .route("/api/v1/anime/ongoing", get(anime_ongoing))
        .route("/api/v1/anime/complete", get(anime_complete))
        .route("/api/v1/anime/batch", get(anime_batch))
        .route("/api/v1/anime/seasons", get(anime_seasons))
        .route("/api/v1/anime/seasons/{slug}", get(anime_season_browse))
        // Genres & Movies catalog/collections
        .route("/api/v1/genres", get(list_genres))
        .route("/api/v1/browse/genre/{slug}", get(browse_genre))
        .route("/api/v1/movies/catalog", get(movie_catalog))
        .route("/api/v1/movies/collections", get(movie_collections))
        // Search
        .route("/api/v1/search", get(search_media))
        // Detail, Metadata, Streams, Batch downloads
        .route("/api/v1/media/detail", get(media_detail))
        .route("/api/v1/metadata", get(fetch_metadata))
        .route("/api/v1/streams", get(get_streams))
        .route("/api/v1/streams/resolve-mirror", get(resolve_mirror))
        .route("/api/v1/batch-downloads", get(batch_downloads))
        // Playback & Watch History
        .route("/api/v1/playback/resolve", post(resolve_playback))
        .route("/api/v1/watch-history", get(list_watch_history).put(save_watch_history))
        .route(
            "/api/v1/watch-history/{media_id}/{episode_id}",
            delete(delete_watch_history),
        )
        // Downloads & Subtitles
        .route("/api/v1/downloads", get(list_downloads).post(start_download))
        .route(
            "/api/v1/downloads/{download_id}",
            get(get_download_status).delete(delete_download),
        )
        .route("/api/v1/subtitles", get(list_subtitles))
        .route("/api/v1/subtitles/local", post(attach_local_subtitle))
        .route("/api/v1/subtitles/download", post(download_subtitle))
        // Sources & Settings
        .route("/api/v1/sources", get(list_sources))
        .route("/api/v1/sources/ping", get(ping_all_sources))
        .route("/api/v1/sources/sync", post(sync_remote_config))
        .route("/api/v1/sources/{source_id}", patch(update_source))
        .route("/api/v1/sources/{source_id}/url", patch(update_source_url))
        .route("/api/v1/sources/{source_id}/ping", get(ping_source))
        .route("/api/v1/settings/{key}", get(get_setting).put(set_setting))
        .layer(cors)
        .with_state(state)
}

// --- Query & Request DTOs ---

#[derive(Deserialize)]
struct PageQuery {
    page: Option<u32>,
}

#[derive(Deserialize)]
struct ScheduleQuery {
    day: Option<String>,
}

#[derive(Deserialize)]
struct BatchQuery {
    #[serde(rename = "type")]
    batch_type: Option<String>,
    page: Option<u32>,
}

#[derive(Deserialize)]
struct CategoryQuery {
    category: Option<String>,
}

#[derive(Deserialize)]
struct BrowseGenreQuery {
    category: Option<String>,
    source_id: Option<String>,
    page: Option<u32>,
}

#[derive(Deserialize)]
struct MovieCatalogQuery {
    #[serde(rename = "type")]
    media_type: Option<String>,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
    category: Option<String>,
    source_id: Option<String>,
    page: Option<u32>,
}

#[derive(Deserialize)]
struct DetailQuery {
    source_id: String,
    page_url: String,
    enrich: Option<bool>,
}

#[derive(Deserialize)]
struct MetadataQuery {
    title: String,
    category: Option<String>,
}

#[derive(Deserialize)]
struct StreamQuery {
    source_id: String,
    page_url: String,
}

#[derive(Deserialize)]
struct ResolveMirrorQuery {
    source_id: String,
    data_content: String,
}

#[derive(Deserialize)]
struct PlaybackResolveBody {
    media_id: String,
    episode_id: String,
    fallback_stream: String,
}

#[derive(Deserialize)]
struct HistoryListQuery {
    limit: Option<u32>,
}

#[derive(Deserialize)]
struct WatchProgressBody {
    media_id: String,
    episode_id: String,
    position_ms: i64,
    duration_ms: i64,
}

#[derive(Deserialize)]
struct DownloadsQuery {
    status: Option<String>,
}

#[derive(Deserialize)]
struct StartDownloadBody {
    media_id: String,
    episode_id: String,
    stream_url: String,
    headers: Option<HashMap<String, String>>,
}

#[derive(Deserialize)]
struct SubtitlesQuery {
    media_id: String,
    episode_id: String,
}

#[derive(Deserialize)]
struct LocalSubtitleBody {
    media_id: String,
    episode_id: String,
    language: String,
    file_path: String,
}

#[derive(Deserialize)]
struct DownloadSubtitleBody {
    media_id: String,
    episode_id: String,
    language: String,
    sub_url: String,
}

#[derive(Deserialize)]
struct UpdateUrlBody {
    new_url: String,
}

#[derive(Deserialize)]
struct UpdateSourceBody {
    base_url: Option<String>,
    search_path_template: Option<String>,
    is_enabled: Option<bool>,
}

#[derive(Deserialize)]
struct SyncConfigBody {
    config_url: String,
}

#[derive(Deserialize)]
struct SetSettingBody {
    value: Option<String>,
}

// --- Route Handlers ---

async fn health(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let sources = state.engine.list_sources()?;
    Ok(ok(serde_json::json!({
        "status": "ok",
        "engine": "core-rust",
        "version": env!("CARGO_PKG_VERSION"),
        "sources_count": sources.len(),
    })))
}

async fn home_feed(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let feed = state.engine.get_home_feed().await?;
    Ok(ok(feed))
}

async fn home_anime(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let feed = state.engine.get_anime_home().await?;
    Ok(ok(feed))
}

async fn home_movies(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let feed = state.engine.get_movies_home().await?;
    Ok(ok(feed))
}

async fn anime_schedule(
    State(state): State<AppState>,
    Query(q): Query<ScheduleQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let days = state.engine.get_anime_schedule(q.day).await?;
    Ok(ok(serde_json::json!({
        "source_id": "src_anime_01",
        "days": days,
    })))
}

async fn anime_ongoing(
    State(state): State<AppState>,
    Query(q): Query<PageQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let page = q.page.unwrap_or(1);
    let items = state
        .engine
        .get_anime_list_section("ongoing".to_string(), page)
        .await?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: Some(page),
            source_id: Some("src_anime_01".to_string()),
            count: Some(count),
        },
    ))
}

async fn anime_complete(
    State(state): State<AppState>,
    Query(q): Query<PageQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let page = q.page.unwrap_or(1);
    let items = state
        .engine
        .get_anime_list_section("complete".to_string(), page)
        .await?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: Some(page),
            source_id: Some("src_anime_01".to_string()),
            count: Some(count),
        },
    ))
}

async fn anime_batch(
    State(state): State<AppState>,
    Query(q): Query<BatchQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let page = q.page.unwrap_or(1);
    let items = state
        .engine
        .get_anime_batch_list(q.batch_type, page)
        .await?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: Some(page),
            source_id: Some("src_anime_02".to_string()),
            count: Some(count),
        },
    ))
}

async fn anime_seasons(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let items = state.engine.list_anime_seasons().await?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: None,
            source_id: Some("src_anime_02".to_string()),
            count: Some(count),
        },
    ))
}

async fn anime_season_browse(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Query(q): Query<PageQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let page = q.page.unwrap_or(1);
    let items = state.engine.browse_anime_season(slug, page).await?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: Some(page),
            source_id: Some("src_anime_02".to_string()),
            count: Some(count),
        },
    ))
}

async fn list_genres(
    State(state): State<AppState>,
    Query(q): Query<CategoryQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let genres = state.engine.list_genres(q.category).await?;
    let count = genres.len();
    Ok(ok_meta(
        genres,
        ApiMeta {
            page: None,
            source_id: None,
            count: Some(count),
        },
    ))
}

async fn browse_genre(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Query(q): Query<BrowseGenreQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let page = q.page.unwrap_or(1);
    let items = state
        .engine
        .browse_by_genre(slug, q.source_id.clone(), q.category, page)
        .await?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: Some(page),
            source_id: q.source_id,
            count: Some(count),
        },
    ))
}

async fn movie_catalog(
    State(state): State<AppState>,
    Query(q): Query<MovieCatalogQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let items = state.engine.list_movie_catalog(q.media_type).await?;
    let count = items.len();
    let sid = items
        .first()
        .map(|i| i.source_id.clone())
        .unwrap_or_else(|| "src_film_02".to_string());
    Ok(ok_meta(
        items,
        ApiMeta {
            page: Some(1),
            source_id: Some(sid),
            count: Some(count),
        },
    ))
}

async fn movie_collections(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let items = state.engine.list_movie_collections().await?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: None,
            source_id: Some("src_film_01".to_string()),
            count: Some(count),
        },
    ))
}

async fn search_media(
    State(state): State<AppState>,
    Query(q): Query<SearchQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if q.q.trim().is_empty() {
        return Err(ApiError(CoreError::Config {
            msg: "Query parameter 'q' cannot be empty".to_string(),
        }));
    }
    let page = q.page.unwrap_or(1);
    let items = state
        .engine
        .search_all(q.q, q.category, q.source_id.clone(), page)
        .await?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: Some(page),
            source_id: q.source_id,
            count: Some(count),
        },
    ))
}

async fn media_detail(
    State(state): State<AppState>,
    Query(q): Query<DetailQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let detail = state
        .engine
        .get_media_detail(q.source_id, q.page_url, q.enrich.unwrap_or(true))
        .await?;
    Ok(ok(detail))
}

async fn fetch_metadata(
    State(state): State<AppState>,
    Query(q): Query<MetadataQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let category = q.category.unwrap_or_else(|| "movie".to_string());
    let detail = state.engine.fetch_metadata(q.title, category).await?;
    Ok(ok(detail))
}

async fn get_streams(
    State(state): State<AppState>,
    Query(q): Query<StreamQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let streams = state
        .engine
        .get_episode_streams(q.source_id, q.page_url)
        .await?;
    Ok(ok(streams))
}

async fn resolve_mirror(
    State(state): State<AppState>,
    Query(q): Query<ResolveMirrorQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let embed_url = state
        .engine
        .resolve_mirror_stream(q.source_id, q.data_content)
        .await?;
    Ok(ok(serde_json::json!({ "embed_url": embed_url })))
}

async fn batch_downloads(
    State(state): State<AppState>,
    Query(q): Query<StreamQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let packages = state
        .engine
        .get_batch_downloads(q.source_id, q.page_url)
        .await?;
    Ok(ok(packages))
}

async fn resolve_playback(
    State(state): State<AppState>,
    Json(body): Json<PlaybackResolveBody>,
) -> Result<impl IntoResponse, ApiError> {
    let target = state.engine.resolve_playback(
        body.media_id,
        body.episode_id,
        body.fallback_stream,
    )?;
    Ok(ok(target))
}

async fn list_watch_history(
    State(state): State<AppState>,
    Query(q): Query<HistoryListQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let items = state.engine.list_watch_history(q.limit.unwrap_or(20))?;
    Ok(ok(items))
}

async fn save_watch_history(
    State(state): State<AppState>,
    Json(body): Json<WatchProgressBody>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.save_watch_progress(
        body.media_id,
        body.episode_id,
        body.position_ms,
        body.duration_ms,
    )?;
    Ok(ok(serde_json::json!({ "saved": true })))
}

async fn delete_watch_history(
    State(state): State<AppState>,
    Path((media_id, episode_id)): Path<(String, String)>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.delete_watch_history(media_id, episode_id)?;
    Ok(ok(serde_json::json!({ "deleted": true })))
}

async fn list_downloads(
    State(state): State<AppState>,
    Query(q): Query<DownloadsQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let items = state.engine.list_downloads(q.status)?;
    Ok(ok(items))
}

async fn start_download(
    State(state): State<AppState>,
    Json(body): Json<StartDownloadBody>,
) -> Result<impl IntoResponse, ApiError> {
    let download_id = state
        .engine
        .start_download(
            body.media_id,
            body.episode_id,
            body.stream_url,
            body.headers.unwrap_or_default(),
        )
        .await?;
    Ok(ok(serde_json::json!({ "download_id": download_id })))
}

async fn get_download_status(
    State(state): State<AppState>,
    Path(download_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let job = state.engine.get_download_status(download_id)?;
    Ok(ok(job))
}

async fn delete_download(
    State(state): State<AppState>,
    Path(download_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.delete_download(download_id).await?;
    Ok(ok(serde_json::json!({ "deleted": true })))
}

async fn list_subtitles(
    State(state): State<AppState>,
    Query(q): Query<SubtitlesQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let items = state.engine.list_subtitles(q.media_id, q.episode_id)?;
    Ok(ok(items))
}

async fn attach_local_subtitle(
    State(state): State<AppState>,
    Json(body): Json<LocalSubtitleBody>,
) -> Result<impl IntoResponse, ApiError> {
    let sub_id = state.engine.attach_local_subtitle(
        body.media_id,
        body.episode_id,
        body.language,
        body.file_path,
    )?;
    Ok(ok(serde_json::json!({ "sub_id": sub_id })))
}

async fn download_subtitle(
    State(state): State<AppState>,
    Json(body): Json<DownloadSubtitleBody>,
) -> Result<impl IntoResponse, ApiError> {
    let sub_id = state
        .engine
        .download_subtitle(body.media_id, body.episode_id, body.language, body.sub_url)
        .await?;
    Ok(ok(serde_json::json!({ "sub_id": sub_id })))
}

async fn list_sources(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let sources = state.engine.list_sources()?;
    Ok(ok(sources))
}

async fn update_source_url(
    State(state): State<AppState>,
    Path(source_id): Path<String>,
    Json(body): Json<UpdateUrlBody>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.update_source_url(source_id, body.new_url)?;
    Ok(ok(serde_json::json!({ "updated": true })))
}

async fn update_source(
    State(state): State<AppState>,
    Path(source_id): Path<String>,
    Json(body): Json<UpdateSourceBody>,
) -> Result<impl IntoResponse, ApiError> {
    let updated = state.engine.update_source(
        source_id,
        body.base_url,
        body.search_path_template,
        body.is_enabled,
    )?;
    Ok(ok(updated))
}

async fn ping_source(
    State(state): State<AppState>,
    Path(source_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let result = state.engine.ping_source(source_id).await?;
    Ok(ok(result))
}

async fn ping_all_sources(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let results = state.engine.ping_all_sources().await?;
    let count = results.len();
    Ok(ok_meta(
        results,
        ApiMeta {
            page: None,
            source_id: None,
            count: Some(count),
        },
    ))
}

async fn sync_remote_config(
    State(state): State<AppState>,
    Json(body): Json<SyncConfigBody>,
) -> Result<impl IntoResponse, ApiError> {
    let active_version = state.engine.sync_remote_config(body.config_url).await?;
    Ok(ok(serde_json::json!({ "config_version": active_version })))
}

async fn get_setting(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let value = state.engine.get_setting(key.clone())?;
    Ok(ok(serde_json::json!({ "key": key, "value": value })))
}

async fn set_setting(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Json(body): Json<SetSettingBody>,
) -> Result<impl IntoResponse, ApiError> {
    let value = state.engine.set_setting(key.clone(), body.value)?;
    Ok(ok(serde_json::json!({ "key": key, "value": value })))
}
