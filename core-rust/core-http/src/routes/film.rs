use axum::extract::{Path, Query, State};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use core_rust::error::CoreError;
use serde::Deserialize;

use crate::response::{ok, ok_meta, ApiError, ApiMeta, AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/home", get(home_film))
        .route("/movies", get(movies))
        .route("/series", get(series))
        .route("/genres", get(genres))
        .route("/genre/{slug}", get(browse_genre))
        .route("/collections", get(collections))
        .route("/search", get(search))
        .route("/detail", get(detail))
        .route("/streams", get(streams))
        .route("/streams/resolve-mirror", get(resolve_mirror))
        .route("/metadata", get(metadata))
}

#[derive(Deserialize)]
struct SourceFilterQuery {
    source_id: Option<String>,
}

#[derive(Deserialize)]
struct CatalogQuery {
    source_id: Option<String>,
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

#[derive(Deserialize)]
struct MetadataQuery {
    title: String,
    #[serde(rename = "type")]
    media_type: Option<String>,
}

async fn home_film(
    State(state): State<AppState>,
    Query(q): Query<SourceFilterQuery>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(ok(state.engine.get_movies_home_filtered(q.source_id).await?))
}

async fn movies(
    State(state): State<AppState>,
    Query(q): Query<CatalogQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let page = q.page.unwrap_or(1);
    let items = state
        .engine
        .list_movie_catalog_filtered(Some("movie".to_string()), q.source_id.clone(), page)
        .await?;
    let count = items.len();
    let sid = q
        .source_id
        .filter(|s| !s.is_empty())
        .or_else(|| items.first().map(|i| i.source_id.clone()));
    Ok(ok_meta(
        items,
        ApiMeta {
            page: Some(page),
            source_id: sid,
            count: Some(count),
        },
    ))
}

async fn series(
    State(state): State<AppState>,
    Query(q): Query<CatalogQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let page = q.page.unwrap_or(1);
    let items = state
        .engine
        .list_movie_catalog_filtered(Some("series".to_string()), q.source_id.clone(), page)
        .await?;
    let count = items.len();
    let sid = q
        .source_id
        .filter(|s| !s.is_empty())
        .or_else(|| items.first().map(|i| i.source_id.clone()));
    Ok(ok_meta(
        items,
        ApiMeta {
            page: Some(page),
            source_id: sid,
            count: Some(count),
        },
    ))
}

async fn genres(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let items = state
        .engine
        .list_genres(Some("movie".to_string()))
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
    let sid = q.source_id.unwrap_or_else(|| "all".to_string());
    let items = state
        .engine
        .browse_by_genre(
            slug,
            Some(sid.clone()),
            Some("movie".to_string()),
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

async fn collections(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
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
        .search_all(q.q, Some("movie".to_string()), q.source_id.clone(), page)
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
    let sid = q.source_id.unwrap_or_else(|| "src_film_02".to_string());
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
    let sid = q.source_id.unwrap_or_else(|| "src_film_02".to_string());
    let res = state.engine.get_episode_streams(sid, q.page_url).await?;
    Ok(ok(res))
}

async fn resolve_mirror(
    State(state): State<AppState>,
    Query(q): Query<ResolveMirrorQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let sid = q.source_id.unwrap_or_else(|| "src_film_02".to_string());
    let embed_url = state
        .engine
        .resolve_mirror_stream(sid, q.data_content)
        .await?;
    Ok(ok(serde_json::json!({ "embed_url": embed_url })))
}

async fn metadata(
    State(state): State<AppState>,
    Query(q): Query<MetadataQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let cat = q.media_type.unwrap_or_else(|| "movie".to_string());
    let res = state.engine.fetch_metadata(q.title, cat).await?;
    Ok(ok(res))
}
