use std::collections::HashMap;
use std::path::Path as FsPath;

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use core_rust::error::CoreError;
use core_rust::models::{
    AddCollectionItemInput, QueueItemInput, SaveWatchHistoryInput, UpdateLocalMediaInput,
    UpsertLibraryItemInput,
};
use futures_util::StreamExt;
use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio_util::io::ReaderStream;
use uuid::Uuid;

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
        // Local Media Auto-Detect Folders, Import/Upload, Edit, Auto-Match & Range Streaming
        .route(
            "/folders",
            get(list_local_folders).post(add_local_folder),
        )
        .route("/folders/{folder_id}", delete(remove_local_folder))
        .route("/folders/{folder_id}/scan", post(scan_local_folder))
        .route("/media", get(list_local_media))
        .route("/media/import", post(import_local_file))
        .route(
            "/media/upload",
            post(upload_local_media).layer(DefaultBodyLimit::disable()),
        )
        .route(
            "/media/{local_id}",
            get(get_local_media)
                .patch(update_local_media)
                .delete(delete_local_media),
        )
        .route("/media/{local_id}/auto-match", post(auto_match_local_media))
        .route("/media/{local_id}/stream", get(stream_local_media))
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

// --- Feature 9: Local Media Auto-Detect, Import/Upload, Edit, Auto-Match & Streaming ---

#[derive(Deserialize)]
struct AddLocalFolderBody {
    path: String,
    media_type: Option<String>,
    recursive: Option<bool>,
}

#[derive(Deserialize)]
struct ScanLocalFolderBody {
    auto_match: Option<bool>,
    prune_missing: Option<bool>,
}

#[derive(Deserialize)]
struct ListLocalMediaQuery {
    media_type: Option<String>,
    q: Option<String>,
}

#[derive(Deserialize)]
struct ImportLocalFileBody {
    file_path: String,
    media_type: Option<String>,
    auto_match: Option<bool>,
}

#[derive(Deserialize)]
struct UploadLocalMediaQuery {
    filename: String,
    media_type: Option<String>,
    auto_match: Option<bool>,
}

#[derive(Deserialize)]
struct DeleteLocalMediaQuery {
    delete_file: Option<bool>,
}

#[derive(Deserialize)]
struct AutoMatchLocalMediaBody {
    query: Option<String>,
    media_type: Option<String>,
}

async fn list_local_folders(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let folders = state.engine.list_local_folders()?;
    let count = folders.len();
    Ok(ok_meta(
        folders,
        ApiMeta {
            page: None,
            source_id: None,
            count: Some(count),
        },
    ))
}

async fn add_local_folder(
    State(state): State<AppState>,
    Json(body): Json<AddLocalFolderBody>,
) -> Result<impl IntoResponse, ApiError> {
    let folder = state.engine.add_local_folder(
        body.path,
        body.media_type,
        body.recursive.unwrap_or(true),
    )?;
    Ok(ok(folder))
}

async fn remove_local_folder(
    State(state): State<AppState>,
    Path(folder_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    state.engine.remove_local_folder(folder_id)?;
    Ok(ok(serde_json::json!({ "deleted": true })))
}

async fn scan_local_folder(
    State(state): State<AppState>,
    Path(folder_id): Path<String>,
    body: Option<Json<ScanLocalFolderBody>>,
) -> Result<impl IntoResponse, ApiError> {
    let (auto_match, prune_missing) = match body {
        Some(Json(b)) => (b.auto_match.unwrap_or(false), b.prune_missing.unwrap_or(true)),
        None => (false, true),
    };
    let summary = state
        .engine
        .scan_local_folder(folder_id, auto_match, prune_missing)
        .await?;
    Ok(ok(summary))
}

async fn list_local_media(
    State(state): State<AppState>,
    Query(q): Query<ListLocalMediaQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let items = state.engine.list_local_media(q.media_type, q.q)?;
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

async fn import_local_file(
    State(state): State<AppState>,
    Json(body): Json<ImportLocalFileBody>,
) -> Result<impl IntoResponse, ApiError> {
    let item = state
        .engine
        .import_local_file(
            body.file_path,
            body.media_type,
            body.auto_match.unwrap_or(false),
        )
        .await?;
    Ok(ok(item))
}

async fn upload_local_media(
    State(state): State<AppState>,
    Query(q): Query<UploadLocalMediaQuery>,
    body: Body,
) -> Result<impl IntoResponse, ApiError> {
    let sanitized = sanitize_upload_filename(&q.filename)?;
    if !is_supported_media_ext(&sanitized) {
        return Err(ApiError(CoreError::Config {
            msg: format!("Unsupported media file extension for '{sanitized}'"),
        }));
    }

    let upload_slot = state
        .engine
        .data_dir()
        .join("uploads")
        .join(Uuid::new_v4().to_string());
    tokio::fs::create_dir_all(&upload_slot)
        .await
        .map_err(|e| ApiError(CoreError::Io { msg: e.to_string() }))?;

    let dest_path = upload_slot.join(&sanitized);
    let mut file = tokio::fs::File::create(&dest_path)
        .await
        .map_err(|e| ApiError(CoreError::Io { msg: e.to_string() }))?;

    let mut total_written: u64 = 0;
    let mut stream = body.into_data_stream();
    while let Some(chunk_res) = stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                drop(file);
                let _ = tokio::fs::remove_dir_all(&upload_slot).await;
                return Err(ApiError(CoreError::Io {
                    msg: format!("Upload stream error: {e}"),
                }));
            }
        };
        if let Err(e) = file.write_all(&chunk).await {
            drop(file);
            let _ = tokio::fs::remove_dir_all(&upload_slot).await;
            return Err(ApiError(CoreError::Io { msg: e.to_string() }));
        }
        total_written = total_written.saturating_add(chunk.len() as u64);
    }

    if let Err(e) = file.flush().await {
        drop(file);
        let _ = tokio::fs::remove_dir_all(&upload_slot).await;
        return Err(ApiError(CoreError::Io { msg: e.to_string() }));
    }
    drop(file);

    if total_written == 0 {
        let _ = tokio::fs::remove_dir_all(&upload_slot).await;
        return Err(ApiError(CoreError::Config {
            msg: "Uploaded file body is empty".to_string(),
        }));
    }

    let path_str = dest_path.to_string_lossy().to_string();
    match state
        .engine
        .import_local_file(path_str, q.media_type, q.auto_match.unwrap_or(false))
        .await
    {
        Ok(item) => Ok(ok(item)),
        Err(e) => {
            let _ = tokio::fs::remove_dir_all(&upload_slot).await;
            Err(ApiError(e))
        }
    }
}

async fn get_local_media(
    State(state): State<AppState>,
    Path(local_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(ok(state.engine.get_local_media(local_id)?))
}

async fn update_local_media(
    State(state): State<AppState>,
    Path(local_id): Path<String>,
    Json(body): Json<UpdateLocalMediaInput>,
) -> Result<impl IntoResponse, ApiError> {
    let updated = state.engine.update_local_media(local_id, body)?;
    Ok(ok(updated))
}

async fn delete_local_media(
    State(state): State<AppState>,
    Path(local_id): Path<String>,
    Query(q): Query<DeleteLocalMediaQuery>,
) -> Result<impl IntoResponse, ApiError> {
    state
        .engine
        .delete_local_media(local_id, q.delete_file.unwrap_or(false))?;
    Ok(ok(serde_json::json!({ "deleted": true })))
}

async fn auto_match_local_media(
    State(state): State<AppState>,
    Path(local_id): Path<String>,
    body: Option<Json<AutoMatchLocalMediaBody>>,
) -> Result<impl IntoResponse, ApiError> {
    let (query, media_type) = match body {
        Some(Json(b)) => (b.query, b.media_type),
        None => (None, None),
    };
    let updated = state
        .engine
        .auto_match_local_media(local_id, query, media_type)
        .await?;
    Ok(ok(updated))
}

async fn stream_local_media(
    State(state): State<AppState>,
    Path(local_id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let item = state.engine.get_local_media(local_id)?;
    let path = FsPath::new(&item.file_path);

    let mut file = tokio::fs::File::open(path).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            ApiError(CoreError::NotFound {
                msg: format!("Local media file missing on disk: '{}'", item.file_path),
            })
        } else {
            ApiError(CoreError::Io { msg: e.to_string() })
        }
    })?;

    let file_size = file
        .metadata()
        .await
        .map_err(|e| ApiError(CoreError::Io { msg: e.to_string() }))?
        .len();

    let mime = mime_for_path(path);

    if let Some(range_header) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        match parse_byte_range(range_header, file_size) {
            Some((start, end)) => {
                let chunk_len = end.saturating_sub(start).saturating_add(1);
                file.seek(std::io::SeekFrom::Start(start))
                    .await
                    .map_err(|e| ApiError(CoreError::Io { msg: e.to_string() }))?;
                let stream = ReaderStream::with_capacity(file.take(chunk_len), 64 * 1024);
                let content_range = format!("bytes {start}-{end}/{file_size}");
                let response = Response::builder()
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(header::CONTENT_TYPE, HeaderValue::from_static(mime))
                    .header(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"))
                    .header(header::CONTENT_RANGE, content_range)
                    .header(header::CONTENT_LENGTH, chunk_len.to_string())
                    .body(Body::from_stream(stream))
                    .map_err(|e| ApiError(CoreError::Io { msg: e.to_string() }))?;
                Ok(response)
            }
            None => {
                let content_range = format!("bytes */{file_size}");
                let response = Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, content_range)
                    .body(Body::empty())
                    .map_err(|e| ApiError(CoreError::Io { msg: e.to_string() }))?;
                Ok(response)
            }
        }
    } else {
        let stream = ReaderStream::with_capacity(file, 64 * 1024);
        let response = Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, HeaderValue::from_static(mime))
            .header(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"))
            .header(header::CONTENT_LENGTH, file_size.to_string())
            .body(Body::from_stream(stream))
            .map_err(|e| ApiError(CoreError::Io { msg: e.to_string() }))?;
        Ok(response)
    }
}

fn sanitize_upload_filename(raw: &str) -> Result<String, ApiError> {
    let base = FsPath::new(raw.trim())
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .trim();
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ' | '(' | ')' | '[' | ']') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return Err(ApiError(CoreError::Config {
            msg: "Invalid upload filename".to_string(),
        }));
    }
    Ok(cleaned)
}

fn is_supported_media_ext(filename: &str) -> bool {
    let ext = FsPath::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "mp4"
            | "mkv"
            | "webm"
            | "avi"
            | "mov"
            | "m4v"
            | "mp3"
            | "flac"
            | "m4a"
            | "wav"
            | "ogg"
            | "opus"
            | "aac"
    )
}

fn mime_for_path(path: &FsPath) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "mp4" => "video/mp4",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "avi" => "video/x-msvideo",
        "mov" => "video/quicktime",
        "m4v" => "video/x-m4v",
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "opus" => "audio/opus",
        "aac" => "audio/aac",
        _ => "application/octet-stream",
    }
}

fn parse_byte_range(header_val: &str, file_size: u64) -> Option<(u64, u64)> {
    if file_size == 0 {
        return None;
    }
    let spec = header_val.trim().strip_prefix("bytes=")?;
    let first_range = spec.split(',').next()?.trim();
    let (start_str, end_str) = first_range.split_once('-')?;

    if start_str.is_empty() {
        let suffix: u64 = end_str.trim().parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = file_size.saturating_sub(suffix);
        Some((start, file_size - 1))
    } else {
        let start: u64 = start_str.trim().parse().ok()?;
        if start >= file_size {
            return None;
        }
        let end = if end_str.trim().is_empty() {
            file_size - 1
        } else {
            let parsed_end: u64 = end_str.trim().parse().ok()?;
            parsed_end.min(file_size - 1)
        };
        if end < start {
            return None;
        }
        Some((start, end))
    }
}
