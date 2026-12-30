use axum::extract::{Path, Query, State};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use core_rust::error::CoreError;
use serde::Deserialize;

use crate::response::{ok, ok_meta, ApiError, ApiMeta, AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/home", get(home_anime))
        .route("/schedule", get(schedule))
        .route("/ongoing", get(ongoing))
        .route("/complete", get(complete))
        .route("/batch", get(batch))
        .route("/seasons", get(seasons))
        .route("/seasons/{slug}", get(season_browse))
        .route("/genres", get(genres))
        .route("/genre/{slug}", get(browse_genre))
        .route("/search", get(search))
        .route("/detail", get(detail))
        .route("/streams", get(streams))
        .route("/streams/resolve-mirror", get(resolve_mirror))
        .route("/batch-downloads", get(batch_downloads))
}

#[derive(Deserialize)]
struct SourceFilterQuery {
    source_id: Option<String>,
}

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
struct GenreBrowseQuery {
    source_id: Option<String>,
    page: Option<u32>,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
    source_id: Option<String>,
    page: Option<u32>,
}

#[derive(Deserialize)]
struct DetailQuery {
    source_id: Option<String>,
    page_url: String,
    enrich: Option<bool>,
}

#[derive(Deserialize)]
struct StreamQuery {
    source_id: Option<String>,
    page_url: String,
}

#[derive(Deserialize)]
struct ResolveMirrorQuery {
    source_id: Option<String>,
    data_content: String,
}

async fn home_anime(
    State(state): State<AppState>,
    Query(q): Query<SourceFilterQuery>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(ok(state.engine.get_anime_home_filtered(q.source_id).await?))
}

async fn schedule(
    State(state): State<AppState>,
    Query(q): Query<ScheduleQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let days = state.engine.get_anime_schedule(q.day).await?;
    Ok(ok(serde_json::json!({
        "source_id": "src_anime_01",
        "days": days,
    })))
}

async fn ongoing(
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

async fn complete(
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

async fn batch(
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

async fn seasons(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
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

async fn season_browse(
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

async fn genres(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let items = state
        .engine
        .list_genres(Some("anime".to_string()))
        .await?;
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

async fn browse_genre(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Query(q): Query<GenreBrowseQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let page = q.page.unwrap_or(1);
    let sid = q.source_id.unwrap_or_else(|| "src_anime_01".to_string());
    let items = state
        .engine
        .browse_by_genre(
            slug,
            Some(sid.clone()),
            Some("anime".to_string()),
            page,
        )
        .await?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: Some(page),
            source_id: Some(sid),
            count: Some(count),
        },
    ))
}

async fn search(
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
        .search_all(q.q, Some("anime".to_string()), q.source_id.clone(), page)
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

async fn detail(
    State(state): State<AppState>,
    Query(q): Query<DetailQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let sid = q.source_id.unwrap_or_else(|| "src_anime_01".to_string());
    let res = state
        .engine
        .get_media_detail(sid, q.page_url, q.enrich.unwrap_or(true))
        .await?;
    Ok(ok(res))
}

async fn streams(
    State(state): State<AppState>,
    Query(q): Query<StreamQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let sid = q.source_id.unwrap_or_else(|| "src_anime_01".to_string());
    let res = state.engine.get_episode_streams(sid, q.page_url).await?;
    Ok(ok(res))
}

async fn resolve_mirror(
    State(state): State<AppState>,
    Query(q): Query<ResolveMirrorQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let sid = q.source_id.unwrap_or_else(|| "src_anime_01".to_string());
    let embed_url = state
        .engine
        .resolve_mirror_stream(sid, q.data_content)
        .await?;
    Ok(ok(serde_json::json!({ "embed_url": embed_url })))
}

async fn batch_downloads(
    State(state): State<AppState>,
    Query(q): Query<StreamQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let sid = q.source_id.unwrap_or_else(|| "src_anime_02".to_string());
    let res = state.engine.get_batch_downloads(sid, q.page_url).await?;
    Ok(ok(res))
}
