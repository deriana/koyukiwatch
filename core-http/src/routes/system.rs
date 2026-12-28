use axum::extract::{Path, State};
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::response::{ok, ok_meta, ApiError, ApiMeta, AppState};

const OPENAPI_SPEC_JSON: &str = include_str!("../../../docs/openapi.json");

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/openapi.json", get(openapi_spec))
        .route("/sources", get(list_sources))
        .route("/sources/ping", get(ping_all_sources))
        .route("/sources/sync", post(sync_remote_config))
        .route("/sources/{source_id}", patch(update_source))
        .route("/sources/{source_id}/url", patch(update_source_url))
        .route("/sources/{source_id}/ping", get(ping_source))
        .route("/settings/{key}", get(get_setting).put(set_setting))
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

pub async fn health(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let sources = state.engine.list_sources()?;
    Ok(ok(serde_json::json!({
        "status": "ok",
        "engine": "core-rust",
        "version": env!("CARGO_PKG_VERSION"),
        "sources_count": sources.len(),
        "modules": ["anime", "film", "music", "local", "system"],
    })))
}

async fn openapi_spec() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        OPENAPI_SPEC_JSON,
    )
}

async fn list_sources(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    Ok(ok(state.engine.list_sources()?))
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
    Ok(ok(state.engine.ping_source(source_id).await?))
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
