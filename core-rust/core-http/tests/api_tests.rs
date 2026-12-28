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

#[tokio::test]
async fn feature1_rest_collections_crud_and_reorder() {
    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init engine");
    let app = core_http::build_router(engine);

    // Create playlist
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/local/collections")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"name":"My Mix","kind":"mixed"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    let cid = json["data"]["collection_id"]
        .as_str()
        .expect("cid")
        .to_string();

    // Add 2 items (music + anime)
    for body in [
        r#"{"media_id":"m1","media_type":"music","source_id":"soundcloud","title":"Idol","page_url":"https://sc.test/1"}"#,
        r#"{"media_id":"a1","media_type":"anime","source_id":"src_anime_01","title":"Frieren","page_url":"https://otaku.test/1"}"#,
    ] {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/local/collections/{cid}/items"))
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(resp.status(), StatusCode::OK);
    }

    // Reorder: a1 first, then m1
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/api/v1/local/collections/{cid}/reorder"))
                .header("content-type", "application/json")
                .body(Body::from(r#"{"media_ids":["a1","m1"]}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::OK);

    // Verify order
    let resp = app
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/local/collections/{cid}/items"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"][0]["media_id"], "a1");
    assert_eq!(json["data"][1]["media_id"], "m1");
}

#[tokio::test]
async fn features2_to_7_rest_library_queue_search_storage_and_backup() {
    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init engine");
    let app = core_http::build_router(engine);

    // Library upsert + favorite
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/local/library")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"media_id":"m9","media_type":"movie","source_id":"src_film_02","title":"Inception","page_url":"https://lk21.test/inc","status":"planned","is_favorite":true,"user_rating":9.0}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::OK);

    // Queue enqueue
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/local/queue")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"mode":"append","items":[{"media_id":"m9","media_type":"movie","source_id":"src_film_02","title":"Inception","page_url":"https://lk21.test/inc"}]}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, json) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"].as_array().expect("arr").len(), 1);

    // Search history record
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/local/search-history")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"query":"Frieren","scope":"anime"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::OK);

    // Storage summary & clean cache
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/local/storage")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::OK);

    // Backup export + import
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/local/backup/export")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, exported) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    let backup_str = serde_json::to_string(&exported["data"]).expect("str");

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/local/backup/import")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "backup_json": backup_str, "merge": true }).to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, imported) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(imported["data"]["library_imported"], 1);
}

#[tokio::test]
async fn feature8_profiles_rest_and_openapi_endpoint() {
    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init engine");
    let app = core_http::build_router(engine);

    // 1. OpenAPI 3.1 endpoint serves valid spec
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/system/openapi.json")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, spec) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(spec["openapi"], "3.1.0");
    assert!(spec["paths"]["/api/v1/music/lyrics"].is_object());

    // 2. Create PIN-protected profile + switch via REST
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/local/profiles")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"name":"Kids TV","pin":"4321","is_kids":true}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, created) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    let pid = created["data"]["profile_id"]
        .as_str()
        .expect("pid")
        .to_string();

    // Wrong PIN -> 400
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/local/profiles/{pid}/switch"))
                .header("content-type", "application/json")
                .body(Body::from(r#"{"pin":"0000"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // Right PIN -> 200
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/local/profiles/{pid}/switch"))
                .header("content-type", "application/json")
                .body(Body::from(r#"{"pin":"4321"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, switched) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(switched["data"]["is_active"], true);
}

#[tokio::test]
async fn feature9_rest_local_media_upload_edit_and_range_stream() {
    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init engine");
    let app = core_http::build_router(engine);

    // 1. Upload raw video payload via POST /api/v1/local/media/upload
    let payload = b"0123456789ABCDEF";
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/local/media/upload?filename=Interstellar.2014.1080p.mp4&media_type=movie")
                .header("content-type", "application/octet-stream")
                .body(Body::from(payload.as_slice()))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, uploaded) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    let local_id = uploaded["data"]["local_id"]
        .as_str()
        .expect("local_id")
        .to_string();
    let file_path = uploaded["data"]["file_path"]
        .as_str()
        .expect("file_path")
        .to_string();
    assert_eq!(uploaded["data"]["title"], "Interstellar");
    assert_eq!(uploaded["data"]["release_year"], 2014);
    assert!(std::path::Path::new(&file_path).exists());

    // 2. Manual metadata edit via PATCH /api/v1/local/media/{local_id}
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/v1/local/media/{local_id}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"title":"Interstellar (4K Local)","overview":"Space exploration"}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    let (status, edited) = read_json(resp).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(edited["data"]["title"], "Interstellar (4K Local)");

    // 3. Full stream (200 OK)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/local/media/{local_id}/stream"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("video/mp4")
    );
    let full_bytes = resp
        .into_body()
        .collect()
        .await
        .expect("collect")
        .to_bytes();
    assert_eq!(full_bytes.as_ref(), payload);

    // 4. Range stream (206 Partial Content) for seeking
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/local/media/{local_id}/stream"))
                .header("range", "bytes=2-5")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        resp.headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok()),
        Some("bytes 2-5/16")
    );
    let partial_bytes = resp
        .into_body()
        .collect()
        .await
        .expect("collect")
        .to_bytes();
    assert_eq!(partial_bytes.as_ref(), b"2345");

    // 5. Out-of-bounds Range -> 416 Range Not Satisfiable
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/local/media/{local_id}/stream"))
                .header("range", "bytes=999-")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::RANGE_NOT_SATISFIABLE);

    // 6. Delete local media + physical file on disk
    let resp = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/local/media/{local_id}?delete_file=true"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(!std::path::Path::new(&file_path).exists());
}
