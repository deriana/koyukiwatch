use axum::body::Body;
use axum::http::{Request, StatusCode};
use core_rust::CoreEngine;
use http_body_util::BodyExt;
use serde_json::Value;
use tempfile::tempdir;
use tower::ServiceExt;

async fn read_json(resp: axum::response::Response) -> (StatusCode, Value) {
    let status = resp.status();
    let bytes = resp
        .into_body()
        .collect()
        .await
        .expect("collect body")
        .to_bytes();
    let json: Value = serde_json::from_slice(&bytes).expect("parse json");
    (status, json)
}

#[tokio::test]
async fn rest_api_health_sources_settings_history_and_errors() {
    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init engine");
    let app = core_http::build_router(engine);

    // 1. GET /api/v1/health
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/health")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["ok"], true);
    assert_eq!(json["data"]["status"], "ok");

    // 2. GET /api/v1/sources
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/sources")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    let sources = json["data"].as_array().expect("sources array");
    assert!(sources.iter().any(|s| s["source_id"] == "src_anime_01"));
    assert!(sources
        .iter()
        .any(|s| s["source_id"] == "src_anime_02" && s["base_url"] == "https://kusonime.com"));

    // 3. PUT & GET /api/v1/settings/tmdb_api_key
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/settings/tmdb_api_key")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"value":"test_key_abc"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"]["value"], "test_key_abc");

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/settings/tmdb_api_key")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"]["value"], "test_key_abc");

    // 4. PUT & GET /api/v1/watch-history + POST /api/v1/playback/resolve
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/watch-history")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"media_id":"m1","episode_id":"ep1","position_ms":30000,"duration_ms":60000}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::OK);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/watch-history?limit=10")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"][0]["last_position_ms"], 30000);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/playback/resolve")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"media_id":"m1","episode_id":"ep1","fallback_stream":"https://stream.test/v.mp4"}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"]["is_local"], false);
    assert_eq!(json["data"]["resume_position_ms"], 30000);

    // 5. Error mapping: 400 on invalid URL & 404 on unknown download
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/sources/src_anime_01/url")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"new_url":"invalid-url"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["ok"], false);
    assert_eq!(json["error"]["code"], "INVALID_CONFIG");

    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/downloads/does-not-exist")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(json["error"]["code"], "NOT_FOUND");
}

#[tokio::test]
async fn rest_api_edit_source_and_ping_unknown_returns_404() {
    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init engine");
    let app = core_http::build_router(engine);

    // PATCH /api/v1/sources/src_film_02 -> update base_url and is_enabled
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/sources/src_film_02")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"base_url":"https://new-lk21.example.com/","is_enabled":false}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"]["base_url"], "https://new-lk21.example.com");
    assert_eq!(json["data"]["is_enabled"], false);

    // GET /api/v1/sources/not_found/ping -> 404
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/sources/not_found/ping")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(json["error"]["code"], "NOT_FOUND");
}
