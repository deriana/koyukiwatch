use axum::extract::{Query, State};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use core_rust::error::CoreError;
use serde::Deserialize;

use crate::response::{ok, ok_meta, ApiError, ApiMeta, AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/home", get(home_music))
        .route("/search", get(search))
        .route("/stream", get(stream))
        .route("/lyrics", get(lyrics))
        .route("/artist", get(artist))
}

#[derive(Deserialize)]
struct MusicHomeQuery {
    source: Option<String>,
}

#[derive(Deserialize)]
struct MusicSearchQuery {
    q: String,
    source: Option<String>,
    limit: Option<u32>,
}

#[derive(Deserialize)]
struct MusicStreamQuery {
    source: String,
    track_id: String,
    stream_hint: Option<String>,
    title: Option<String>,
    artist: Option<String>,
}

#[derive(Deserialize)]
struct LyricsQuery {
    track: String,
    artist: Option<String>,
    duration: Option<u32>,
}

#[derive(Deserialize)]
struct ArtistQuery {
    name: String,
}

async fn home_music(
    State(state): State<AppState>,
    Query(q): Query<MusicHomeQuery>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(ok(state.engine.get_music_home_filtered(q.source).await?))
}

async fn search(
    State(state): State<AppState>,
    Query(q): Query<MusicSearchQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if q.q.trim().is_empty() {
        return Err(ApiError(CoreError::Config {
            msg: "Query parameter 'q' cannot be empty".to_string(),
        }));
    }
    let items = state
        .engine
        .search_music(q.q, q.source.clone(), q.limit.unwrap_or(10))
        .await?;
    let count = items.len();
    Ok(ok_meta(
        items,
        ApiMeta {
            page: Some(1),
            source_id: q.source,
            count: Some(count),
        },
    ))
}

async fn stream(
    State(state): State<AppState>,
    Query(q): Query<MusicStreamQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let res = state
        .engine
        .get_music_stream(q.source, q.track_id, q.stream_hint, q.title, q.artist)
        .await?;
    Ok(ok(res))
}

async fn lyrics(
    State(state): State<AppState>,
    Query(q): Query<LyricsQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if q.track.trim().is_empty() {
        return Err(ApiError(CoreError::Config {
            msg: "Query parameter 'track' cannot be empty".to_string(),
        }));
    }
    let res = state
        .engine
        .get_lyrics(q.track, q.artist, q.duration)
        .await?;
    Ok(ok(res))
}

async fn artist(
    State(state): State<AppState>,
    Query(q): Query<ArtistQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if q.name.trim().is_empty() {
        return Err(ApiError(CoreError::Config {
            msg: "Query parameter 'name' cannot be empty".to_string(),
        }));
    }
    let res = state.engine.get_artist_info(q.name).await?;
    Ok(ok(res))
}
