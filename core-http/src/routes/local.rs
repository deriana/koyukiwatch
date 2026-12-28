use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::response::IntoResponse;
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use core_rust::models::{
    AddCollectionItemInput, QueueItemInput, SaveWatchHistoryInput, UpsertLibraryItemInput,
};
use serde::Deserialize;

use crate::response::{ok, ok_meta, ApiError, ApiMeta, AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        // Collections / Playlists (Unified across Music, Film, Anime)
        .route("/collections", get(list_collections).post(create_collection))
        .route(
            "/collections/{id}",
            patch(update_collection).delete(delete_collection),
        )
        .route(
            "/collections/{id}/items",
            get(list_collection_items).post(add_collection_item),
        )
        .route(
            "/collections/{id}/items/{media_id}",
            delete(remove_collection_item),
        )
        .route("/collections/{id}/reorder", put(reorder_collection_items))
        // Library & Favorites (Unified across Music, Film, Anime)
        .route("/library", get(list_library).put(upsert_library_item))
        .route("/library/{media_id}", delete(remove_library_item))
        .route("/library/{media_id}/favorite", post(toggle_favorite))
        // Playback Queue (Up Next)
        .route(
            "/queue",
            get(list_queue).post(enqueue_items).delete(clear_queue),
        )
        .route("/queue/{queue_id}", delete(remove_queue_item))
        // Search History (Unified across Music, Film, Anime)
        .route(
            "/search-history",
            get(list_search_history)
                .post(record_search_history)
                .delete(delete_search_history),
        )
        // Offline Storage & Cache Cleaner
        .route("/storage", get(storage_summary))
        .route("/storage/clean-cache", post(clean_cache))
        // Local Backup Export / Import JSON
        .route("/backup/export", get(export_backup))
        .route("/backup/import", post(import_backup))
        // Multi-Profile Lokal (Smart TV / Family profiles + PIN)
        .route("/profiles", get(list_profiles).post(create_profile))
        .route("/profiles/active", get(get_active_profile))
        .route(
            "/profiles/{id}",
            patch(update_profile).delete(delete_profile),
        )
        .route("/profiles/{id}/switch", post(switch_profile))
        // Playback, Watch History, Downloads, Subtitles
        .route("/playback/resolve", post(resolve_playback))
        .route(
            "/watch-history",
            get(list_watch_history)
                .put(save_watch_history)
                .delete(clear_watch_history),
        )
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
    media_type: Option<String>,
    sort: Option<String>,
    limit: Option<u32>,
}

#[derive(Deserialize)]
struct ClearHistoryQuery {
    media_type: Option<String>,
}

#[derive(Deserialize)]
struct WatchProgressBody {
    media_id: String,
    episode_id: String,
    position_ms: i64,
    duration_ms: i64,
    media_type: Option<String>,
    source_id: Option<String>,
    title: Option<String>,
    thumbnail_url: Option<String>,
    page_url: Option<String>,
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
struct CollectionsQuery {
    kind: Option<String>,
}

#[derive(Deserialize)]
struct CreateCollectionBody {
    name: String,
    description: Option<String>,
    kind: Option<String>,
    cover_url: Option<String>,
}

#[derive(Deserialize)]
struct UpdateCollectionBody {
    name: Option<String>,
    description: Option<String>,
    cover_url: Option<String>,
}

#[derive(Deserialize)]
struct CollectionItemsQuery {
    media_type: Option<String>,
}

#[derive(Deserialize)]
struct ReorderCollectionBody {
    media_ids: Vec<String>,
}

async fn list_collections(
    State(state): State<AppState>,
    Query(q): Query<CollectionsQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let items = state.engine.list_collections(q.kind)?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: None,
            source_id: None,
            count: Some(count),
        },
    ))
}

async fn create_collection(
    State(state): State<AppState>,
    Json(body): Json<CreateCollectionBody>,
) -> Result<impl IntoResponse, ApiError> {
    let created = state.engine.create_collection(
        body.name,
        body.description,
        body.kind,
        body.cover_url,
    )?;
    Ok(ok(created))
}

async fn update_collection(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateCollectionBody>,
) -> Result<impl IntoResponse, ApiError> {
    let updated =
        state
            .engine
            .update_collection(id, body.name, body.description, body.cover_url)?;
    Ok(ok(updated))
}

async fn delete_collection(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.delete_collection(id)?;
    Ok(ok(serde_json::json!({ "deleted": true })))
}

async fn list_collection_items(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<CollectionItemsQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let items = state.engine.list_collection_items(id, q.media_type)?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: None,
            source_id: None,
            count: Some(count),
        },
    ))
}

async fn add_collection_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<AddCollectionItemInput>,
) -> Result<impl IntoResponse, ApiError> {
    let entry = state.engine.add_collection_item(id, body)?;
    Ok(ok(entry))
}

async fn remove_collection_item(
    State(state): State<AppState>,
    Path((id, media_id)): Path<(String, String)>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.remove_collection_item(id, media_id)?;
    Ok(ok(serde_json::json!({ "deleted": true })))
}

async fn reorder_collection_items(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ReorderCollectionBody>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.reorder_collection_items(id, body.media_ids)?;
    Ok(ok(serde_json::json!({ "reordered": true })))
}

#[derive(Deserialize)]
struct LibraryQuery {
    media_type: Option<String>,
    status: Option<String>,
    favorite_only: Option<bool>,
}

#[derive(Deserialize)]
struct ToggleFavoriteBody {
    is_favorite: bool,
}

async fn list_library(
    State(state): State<AppState>,
    Query(q): Query<LibraryQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let items = state.engine.list_library(
        q.media_type,
        q.status,
        q.favorite_only.unwrap_or(false),
    )?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: None,
            source_id: None,
            count: Some(count),
        },
    ))
}

async fn upsert_library_item(
    State(state): State<AppState>,
    Json(body): Json<UpsertLibraryItemInput>,
) -> Result<impl IntoResponse, ApiError> {
    let saved = state.engine.upsert_library_item(body)?;
    Ok(ok(saved))
}

async fn toggle_favorite(
    State(state): State<AppState>,
    Path(media_id): Path<String>,
    Json(body): Json<ToggleFavoriteBody>,
) -> Result<impl IntoResponse, ApiError> {
    let updated = state.engine.toggle_favorite(media_id, body.is_favorite)?;
    Ok(ok(updated))
}

async fn remove_library_item(
    State(state): State<AppState>,
    Path(media_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.remove_library_item(media_id)?;
    Ok(ok(serde_json::json!({ "deleted": true })))
}

#[derive(Deserialize)]
struct EnqueueBody {
    items: Vec<QueueItemInput>,
    mode: Option<String>,
}

async fn list_queue(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let items = state.engine.list_queue()?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: None,
            source_id: None,
            count: Some(count),
        },
    ))
}

async fn enqueue_items(
    State(state): State<AppState>,
    Json(body): Json<EnqueueBody>,
) -> Result<impl IntoResponse, ApiError> {
    let mode = body.mode.unwrap_or_else(|| "append".to_string());
    let items = state.engine.enqueue_items(body.items, mode)?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: None,
            source_id: None,
            count: Some(count),
        },
    ))
}

async fn remove_queue_item(
    State(state): State<AppState>,
    Path(queue_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.remove_queue_item(queue_id)?;
    Ok(ok(serde_json::json!({ "deleted": true })))
}

async fn clear_queue(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    state.engine.clear_queue()?;
    Ok(ok(serde_json::json!({ "cleared": true })))
}

#[derive(Deserialize)]
struct SearchHistoryListQuery {
    scope: Option<String>,
    limit: Option<u32>,
}

#[derive(Deserialize)]
struct RecordSearchBody {
    query: String,
    scope: Option<String>,
}

#[derive(Deserialize)]
struct DeleteSearchQuery {
    query: Option<String>,
    scope: Option<String>,
}

async fn list_search_history(
    State(state): State<AppState>,
    Query(q): Query<SearchHistoryListQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let items = state
        .engine
        .list_search_history(q.scope, q.limit.unwrap_or(15))?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: None,
            source_id: None,
            count: Some(count),
        },
    ))
}

async fn record_search_history(
    State(state): State<AppState>,
    Json(body): Json<RecordSearchBody>,
) -> Result<impl IntoResponse, ApiError> {
    let entry = state.engine.record_search_history(body.query, body.scope)?;
    Ok(ok(entry))
}

async fn delete_search_history(
    State(state): State<AppState>,
    Query(q): Query<DeleteSearchQuery>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.delete_search_history(q.query, q.scope)?;
    Ok(ok(serde_json::json!({ "deleted": true })))
}

async fn storage_summary(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    Ok(ok(state.engine.get_storage_summary()?))
}

async fn clean_cache(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    Ok(ok(state.engine.clean_expired_cache()?))
}

#[derive(Deserialize)]
struct ImportBackupBody {
    backup_json: String,
    merge: Option<bool>,
}

async fn export_backup(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let raw = state.engine.export_backup_json()?;
    let val: serde_json::Value = serde_json::from_str(&raw).map_err(core_rust::error::CoreError::from)?;
    Ok(ok(val))
}

async fn import_backup(
    State(state): State<AppState>,
    Json(body): Json<ImportBackupBody>,
) -> Result<impl IntoResponse, ApiError> {
    let summary = state
        .engine
        .import_backup_json(body.backup_json, body.merge.unwrap_or(true))?;
    Ok(ok(summary))
}

#[derive(Deserialize)]
struct CreateProfileBody {
    name: String,
    avatar_color: Option<String>,
    pin: Option<String>,
    is_kids: Option<bool>,
}

#[derive(Deserialize)]
struct UpdateProfileBody {
    name: Option<String>,
    avatar_color: Option<String>,
    pin: Option<String>,
    is_kids: Option<bool>,
}

#[derive(Deserialize)]
struct SwitchProfileBody {
    pin: Option<String>,
}

async fn list_profiles(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let profiles = state.engine.list_profiles()?;
    let count = profiles.len();
    Ok(ok_meta(
        profiles,
        ApiMeta {
            page: None,
            source_id: None,
            count: Some(count),
        },
    ))
}

async fn get_active_profile(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    Ok(ok(state.engine.get_active_profile()?))
}

async fn create_profile(
    State(state): State<AppState>,
    Json(body): Json<CreateProfileBody>,
) -> Result<impl IntoResponse, ApiError> {
    let created = state.engine.create_profile(
        body.name,
        body.avatar_color,
        body.pin,
        body.is_kids.unwrap_or(false),
    )?;
    Ok(ok(created))
}

async fn update_profile(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateProfileBody>,
) -> Result<impl IntoResponse, ApiError> {
    let updated = state.engine.update_profile(
        id,
        body.name,
        body.avatar_color,
        body.pin,
        body.is_kids,
    )?;
    Ok(ok(updated))
}

async fn switch_profile(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Option<Json<SwitchProfileBody>>,
) -> Result<impl IntoResponse, ApiError> {
    let pin = body.and_then(|Json(b)| b.pin);
    let active = state.engine.switch_profile(id, pin)?;
    Ok(ok(active))
}

async fn delete_profile(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.delete_profile(id)?;
    Ok(ok(serde_json::json!({ "deleted": true })))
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
    let items = state.engine.list_watch_history_filtered(
        q.media_type,
        q.sort,
        q.limit.unwrap_or(20),
    )?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: None,
            source_id: None,
            count: Some(count),
        },
    ))
}

async fn save_watch_history(
    State(state): State<AppState>,
    Json(body): Json<WatchProgressBody>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.save_watch_history(SaveWatchHistoryInput {
        media_id: body.media_id,
        episode_id: body.episode_id,
        position_ms: body.position_ms,
        duration_ms: body.duration_ms,
        media_type: body.media_type,
        source_id: body.source_id,
        title: body.title,
        thumbnail_url: body.thumbnail_url,
        page_url: body.page_url,
    })?;
    Ok(ok(serde_json::json!({ "saved": true })))
}

async fn clear_watch_history(
    State(state): State<AppState>,
    Query(q): Query<ClearHistoryQuery>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.clear_watch_history(q.media_type)?;
    Ok(ok(serde_json::json!({ "cleared": true })))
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
