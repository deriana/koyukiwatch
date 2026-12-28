pub mod response;
pub mod routes;

use std::sync::Arc;

use axum::Router;
use core_rust::CoreEngine;
use response::AppState;
use tower_http::cors::{Any, CorsLayer};

/// Builds the modular `/api/v1` REST API router grouped by `/anime`, `/film`, `/music`, `/local`, and `/system`.
pub fn build_router(engine: Arc<CoreEngine>) -> Router {
    let state = AppState { engine };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .nest("/api/v1", routes::api_v1_router())
        .layer(cors)
        .with_state(state)
}
