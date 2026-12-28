use std::sync::Arc;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use core_rust::error::CoreError;
use core_rust::CoreEngine;
use serde::Serialize;

#[derive(Clone)]
pub struct AppState {
    pub engine: Arc<CoreEngine>,
}

#[derive(Serialize)]
pub struct ApiResponse<T: Serialize> {
    pub ok: bool,
    pub data: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<ApiMeta>,
}

#[derive(Serialize)]
pub struct ApiMeta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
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

pub struct ApiError(pub CoreError);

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

pub fn ok<T: Serialize>(data: T) -> Json<ApiResponse<T>> {
    Json(ApiResponse {
        ok: true,
        data,
        meta: None,
    })
}

pub fn ok_meta<T: Serialize>(data: T, meta: ApiMeta) -> Json<ApiResponse<T>> {
    Json(ApiResponse {
        ok: true,
        data,
        meta: Some(meta),
    })
}
