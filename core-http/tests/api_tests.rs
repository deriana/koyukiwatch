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
async fn modular_rest_api_system_local_and_errors() {
    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init engine");
    let app = core_http::build_router(engine);

    // 1. GET /api/v1/health & /api/v1/system/health
    for path in ["/api/v1/health", "/api/v1/system/health"] {
        let resp = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).expect("req"))
            .await
            .expect("resp");
        let (status, json) = read_json(resp).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["ok"], true);
        assert_eq!(json["data"]["status"], "ok");
    }

    // 2. GET /api/v1/system/sources (check anime, film, and music seeded sources)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/system/sources")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    let sources = json["data"].as_array().expect("sources array");
    assert!(sources.iter().any(|s| s["source_id"] == "src_anime_01"));
    assert!(sources.iter().any(|s| s["source_id"] == "src_anime_02"));
    assert!(sources.iter().any(|s| s["source_id"] == "src_film_02"));
    assert!(sources.iter().any(|s| s["source_id"] == "src_music_01"));
    assert!(sources.iter().any(|s| s["source_id"] == "src_music_02"));

    // 3. PUT & GET /api/v1/system/settings/tmdb_api_key
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/system/settings/tmdb_api_key")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"value":"test_key_abc"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"]["value"], "test_key_abc");

    // 4. PATCH /api/v1/system/sources/src_film_02 + 404 ping
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/system/sources/src_film_02")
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

    // 5. Local module: watch-history & playback/resolve
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/local/watch-history")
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
                .method("POST")
                .uri("/api/v1/local/playback/resolve")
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
    assert_eq!(json["data"]["resume_position_ms"], 30000);

    // 6. Error mapping: 400 on empty music search & 404 on unknown download
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/music/search?q=")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"]["code"], "INVALID_CONFIG");

    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/local/downloads/does-not-exist")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(json["error"]["code"], "NOT_FOUND");
}
