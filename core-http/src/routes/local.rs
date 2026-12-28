use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::response::IntoResponse;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::response::{ok, ApiError, AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/playback/resolve", post(resolve_playback))
        .route("/watch-history", get(list_watch_history).put(save_watch_history))
        .route(
            "/watch-history/{media_id}/{episode_id}",
            delete(delete_watch_history),
        )
        .route("/downloads", get(list_downloads).post(start_download))
        .route(
            "/downloads/{download_id}",
            get(get_download_status).delete(delete_download),
        )
        .route("/subtitles", get(list_subtitles))
        .route("/subtitles/local", post(attach_local_subtitle))
        .route("/subtitles/download", post(download_subtitle))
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
    Ok(ok(state.engine.list_watch_history(q.limit.unwrap_or(20))?))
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
    Ok(ok(state.engine.list_downloads(q.status)?))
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
    Ok(ok(state.engine.get_download_status(download_id)?))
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
    Ok(ok(state.engine.list_subtitles(q.media_id, q.episode_id)?))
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
