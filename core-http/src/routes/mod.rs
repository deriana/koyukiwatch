pub mod anime;
pub mod film;
pub mod local;
pub mod music;
pub mod system;

use axum::extract::{Query, State};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use core_rust::error::CoreError;
use serde::Deserialize;

use crate::response::{ok, ok_meta, ApiError, ApiMeta, AppState};

#[derive(Deserialize)]
struct GlobalSearchQuery {
    q: String,
    category: Option<String>,
    source_id: Option<String>,
    page: Option<u32>,
}

/// Composes all modular route groups under `/api/v1/{anime,film,music,local,system}` plus top-level `/home`, `/search`, `/health`.
pub fn api_v1_router() -> Router<AppState> {
    Router::new()
        .route("/health", get(system::health))
        .route("/home", get(unified_home))
        .route("/search", get(global_search))
        .nest("/anime", anime::router())
        .nest("/film", film::router())
        .nest("/music", music::router())
        .nest("/local", local::router())
        .nest("/system", system::router())
}

async fn unified_home(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    Ok(ok(state.engine.get_home_feed().await?))
}

async fn global_search(
    State(state): State<AppState>,
    Query(q): Query<GlobalSearchQuery>,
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
