use core_rust::CoreEngine;
use rusqlite::Connection;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn spawn_mock_http_server(status_line: &str, content_type: &str, body: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock server");
    let addr = listener.local_addr().expect("local addr");
    let status_line = status_line.to_string();
    let content_type = content_type.to_string();
    let body = body.to_string();

    tokio::spawn(async move {
        if let Ok((mut stream, _)) = listener.accept().await {
            let mut buf = [0u8; 2048];
            let _ = stream.read(&mut buf).await;
            let resp = format!(
                "{status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes()).await;
            let _ = stream.shutdown().await;
        }
    });

    format!("http://{addr}")
}

#[test]
fn phase1_init_creates_db_wal_and_tables() {
    let dir = tempdir().expect("tempdir");
    let data_dir = dir.path().to_string_lossy().to_string();

    let engine = CoreEngine::new(data_dir).expect("CoreEngine::new should succeed");
    assert!(engine.data_dir().join("engine.db").exists());
    assert!(engine.data_dir().join("downloads").is_dir());
    assert!(engine.data_dir().join("subtitles").is_dir());

    let conn = Connection::open(engine.data_dir().join("engine.db")).expect("open db");
    let journal_mode: String = conn
        .query_row("PRAGMA journal_mode;", [], |row| row.get(0))
        .expect("query journal_mode");
    assert_eq!(journal_mode.to_lowercase(), "wal");

    let expected_tables = [
        "settings",
        "scraping_sources",
        "metadata_cache",
        "watch_history",
        "downloads",
        "subtitles",
    ];
    for table in expected_tables {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |row| row.get(0),
            )
            .expect("query sqlite_master");
        assert_eq!(count, 1, "expected table {table} to exist");
    }
}

#[tokio::test]
async fn phase2_settings_and_remote_config_sync() {
    let dir = tempdir().expect("tempdir");
    let engine = CoreEngine::new(dir.path().to_string_lossy().to_string()).expect("init");

    // Seeded sources exist
    let sources = engine.list_sources().expect("list_sources");
    assert!(sources.iter().any(|s| s.source_id == "src_film_01"));
    assert!(sources
        .iter()
        .any(|s| s.source_id == "example_ref" && !s.is_enabled));

    // Settings CRUD
    engine
        .set_setting("tmdb_api_key".into(), Some("secret_123".into()))
        .expect("set_setting");
    assert_eq!(
        engine.get_setting("tmdb_api_key".into()).expect("get"),
        Some("secret_123".into())
    );

    // Manual source URL override + validation
    assert!(engine
        .update_source_url("src_film_01".into(), "not-a-url".into())
        .is_err());
    engine
        .update_source_url("src_film_01".into(), "https://new-film.example.com/".into())
        .expect("update_source_url");
    let updated = engine
        .list_sources()
        .expect("list")
        .into_iter()
        .find(|s| s.source_id == "src_film_01")
        .expect("src_film_01");
    assert_eq!(updated.base_url, "https://new-film.example.com");

    // Remote config sync: version 2 overwrites
    let v2_json = r#"{
        "config_version": 2,
        "updated_at": "2026-12-28T00:00:00Z",
        "sources": {
            "src_film_01": {
                "base_url": "https://v2-film.example.com",
                "search_path_template": "/?s={query}",
                "item_selector": "article.post",
                "is_enabled": true
            }
        }
    }"#;
    let url_v2 = spawn_mock_http_server("HTTP/1.1 200 OK", "application/json", v2_json).await;
    let active_ver = engine
        .sync_remote_config(format!("{url_v2}/config.json"))
        .await
        .expect("sync v2");
    assert_eq!(active_ver, 2);

    let after_v2 = engine
        .list_sources()
        .expect("list")
        .into_iter()
        .find(|s| s.source_id == "src_film_01")
        .expect("src_film_01");
    assert_eq!(after_v2.base_url, "https://v2-film.example.com");
    assert_eq!(after_v2.item_selector.as_deref(), Some("article.post"));

    // Remote config sync: version 2 again (same) or 1 (lower) is ignored
    let v1_json = r#"{
        "config_version": 1,
        "sources": {
            "src_film_01": {
                "base_url": "https://downgrade.example.com"
            }
        }
    }"#;
    let url_v1 = spawn_mock_http_server("HTTP/1.1 200 OK", "application/json", v1_json).await;
    let active_ver_after = engine
        .sync_remote_config(format!("{url_v1}/config.json"))
        .await
        .expect("sync v1");
    assert_eq!(active_ver_after, 2);

    let after_v1 = engine
        .list_sources()
        .expect("list")
        .into_iter()
        .find(|s| s.source_id == "src_film_01")
        .expect("src_film_01");
    assert_eq!(after_v1.base_url, "https://v2-film.example.com");
}
